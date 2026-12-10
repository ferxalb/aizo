//! Loader + dispatcher. Ties the ELF plan, the code cache, the translator and a [`Kernel`] together.
//!
//! Address-space layout (all fixed, chosen so RIP-relative guest operands stay encodable from the code cache):
//!   [lo, hi)                       guest image at its linked address (static, non-PIE, linked >= 4 GiB)
//!   [hi', hi' + BRK_MAX)           brk heap, grown in place
//!   cache = hi' + BRK_MAX + 2 MiB  code cache: [ctx block | trampolines | translated blocks]   (RWX)
//!   anywhere                       stack (8 MiB), indirect-branch table, guest mmap()s
use std::collections::HashMap;

use r003_elf::{LoadPlan, plan};

use crate::emit::{self, Routines, off};
use crate::kernel::{Kernel, MemServices, Sys};
use crate::sys::{self, GuestMem, Protection, Region};
use crate::translate::{self, Ctx as TCtx};

pub const BRK_MAX: u64 = 1 << 30;
pub const CACHE_SIZE: u64 = 64 << 20;
pub const STACK_SIZE: u64 = 8 << 20;
const CTX_BYTES: u64 = 8192;

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub blocks: u64,
    pub guest_insns_translated: u64,
    pub guest_bytes_translated: u64,
    pub cache_bytes: u64,
    pub dispatches: u64,
    pub chain_patches: u64,
    pub syscalls: u64,
    pub indirect_misses: u64,
    pub translate_ns: u64,
}

pub struct Engine {
    pub plan: LoadPlan,
    pub mem: GuestMem,
    cache: Region,
    _table: Region,
    table_base: u64,
    ctx: u64,
    routines: Routines,
    cursor: u64,
    map: HashMap<u64, u64>,
    patch_sites: Vec<u64>,
    exec: Vec<(u64, u64)>,
    pub stats: Stats,
    pub brk_base: u64,
}

const RWX: Protection = Protection {
    r: true,
    w: true,
    x: true,
};
const RW: Protection = Protection {
    r: true,
    w: true,
    x: false,
};

fn page_up(x: u64) -> u64 {
    x.div_ceil(4096) * 4096
}

impl Engine {
    /// Map `elf` (a static x86-64 Linux executable) and prepare its initial stack.
    pub fn load(elf: &[u8], argv: &[&str], envp: &[&str]) -> Result<Engine, String> {
        if !cfg!(target_arch = "x86_64") {
            return Err("the same-ISA engine requires an x86-64 host".into());
        }
        let xmask =
            sys::xsave_mask().ok_or("CPU/OS without XSAVE: FP/SIMD state cannot be preserved")?;
        let plan = plan(elf).map_err(|e| e.to_string())?;
        let mut mem = GuestMem::default();
        for s in &plan.segments {
            // Map RW first, copy, then apply the segment's protection. Guest code is never executed in place
            // (only translated copies run), so text stays non-executable: W^X for the original image.
            let r = Region::fixed(s.map_start, s.map_len, RW)
                .map_err(|e| format!("map segment {:#x}: {e}", s.map_start))?;
            let o = s.vaddr - s.map_start;
            r.write_bytes(
                o,
                &elf[s.file_off as usize..(s.file_off + s.filesz) as usize],
            );
            sys::protect(
                s.map_start,
                s.map_len,
                Protection {
                    r: true,
                    w: s.prot.w,
                    x: false,
                },
            )
            .map_err(|e| e.to_string())?;
            mem.add(r);
        }
        let exec: Vec<(u64, u64)> = plan
            .segments
            .iter()
            .filter(|s| s.prot.x)
            .map(|s| (s.vaddr, s.vaddr + s.memsz))
            .collect();
        let brk_base = page_up(plan.hi);
        let cache_at = (brk_base + BRK_MAX + (2 << 20)) & !((2 << 20) - 1);
        let cache = Region::fixed(cache_at, CACHE_SIZE, RWX)
            .map_err(|e| format!("map code cache at {cache_at:#x}: {e}"))?;
        let table = Region::anywhere(emit::TABLE_ENTRIES * 16, RW).map_err(|e| e.to_string())?;
        // Empty-slot sentinels for the flag-free lookup (hit iff stored + rip == 0). Slot i only ever sees rips whose
        // low 16 bits are i. Storing 1 could match rip = 2^64-1, whose low bits are 0xffff; storing 2 could match
        // 2^64-2, whose low bits are 0xfffe. So slot 0xffff stores 2 and all others store 1: no rip matches an
        // empty slot.
        for i in 0..emit::TABLE_ENTRIES {
            let sentinel = if i == emit::TABLE_ENTRIES - 1 { 2 } else { 1 };
            table.write_u64(i * 16, sentinel);
        }
        let ctx = cache.base;
        let (tramp, routines) = emit::trampolines(ctx, ctx + CTX_BYTES)?;
        cache.write_bytes(CTX_BYTES, &tramp);
        cache.write_u64(off::XMASK, xmask);
        // XRSTOR loads MXCSR from the legacy area (offset 24) whenever SSE or AVX is requested, even in init state:
        // a zeroed area would unmask every FP exception (observed: SIGFPE). Use the architectural reset value.
        cache.write_u64(off::XSAVE + 24, 0x1F80);
        cache.write_u64(off::TABLE, table.base);
        cache.write_u64(off::RFLAGS, 0x202);
        cache.write_u64(off::NEXT_RIP, plan.entry);

        let stack = Region::anywhere(STACK_SIZE, RW).map_err(|e| e.to_string())?;
        let top = stack.base + stack.len;
        let mut rnd = [0u8; 16];
        let (s, ns) = sys::host_clock(true);
        rnd[..8].copy_from_slice(&s.to_le_bytes());
        rnd[8..].copy_from_slice(&ns.to_le_bytes());
        let (img, rsp) = r003_elf::initial_stack(top, argv, envp, &plan, rnd);
        stack.write_bytes(rsp - stack.base, &img);
        cache.write_u64(off::GPR + 8 * 4, rsp);
        mem.add(stack);
        let cursor = page_up(ctx + CTX_BYTES + tramp.len() as u64);
        Ok(Engine {
            plan,
            mem,
            table_base: table.base,
            _table: table,
            ctx,
            routines,
            cursor,
            map: HashMap::new(),
            patch_sites: Vec::new(),
            exec,
            stats: Stats::default(),
            brk_base,
            cache,
        })
    }

    pub fn mem_services(&self) -> MemServices {
        MemServices {
            brk_base: self.brk_base,
            brk_cur: self.brk_base,
            brk_max: self.brk_base + BRK_MAX,
        }
    }

    fn gpr(&self, i: usize) -> u64 {
        self.cache.read_u64(off::GPR + 8 * i as u64)
    }
    fn set_gpr(&self, i: usize, v: u64) {
        self.cache.write_u64(off::GPR + 8 * i as u64, v)
    }

    fn lookup_or_translate(&mut self, pc: u64) -> Result<u64, String> {
        if let Some(&h) = self.map.get(&pc) {
            return Ok(h);
        }
        let &(_, seg_end) = self
            .exec
            .iter()
            .find(|(s, e)| pc >= *s && pc < *e)
            .ok_or_else(|| format!("jump to non-executable guest address {pc:#x}"))?;
        let n = (seg_end - pc).min(4096);
        let bytes = self
            .mem
            .slice(pc, n)
            .ok_or_else(|| format!("guest code at {pc:#x} not mapped"))?
            .to_vec();
        let t0 = std::time::Instant::now();
        let c = TCtx {
            ctx: self.ctx,
            next_exit_id: self.patch_sites.len() as u32,
            common_exit: self.routines.common_exit,
            indirect: self.routines.indirect,
        };
        let at = self.cursor;
        let t = translate::translate(&c, pc, &bytes, at)?;
        if at + t.code.len() as u64 > self.cache.base + self.cache.len {
            return Err("code cache full (no eviction in R003)".into());
        }
        self.cache.write_bytes(at - self.cache.base, &t.code);
        for (_, o) in &t.exits {
            self.patch_sites.push(at + *o as u64);
        }
        self.cursor = (at + t.code.len() as u64 + 15) & !15;
        self.map.insert(pc, at);
        // Indirect-branch table: direct-mapped on the low bits of the guest address.
        let slot = (pc & (emit::TABLE_ENTRIES - 1)) * 16;
        self.mem_table_write(slot, pc.wrapping_neg(), at);
        let s = &mut self.stats;
        s.blocks += 1;
        s.guest_insns_translated += t.n_guest_insns as u64;
        s.guest_bytes_translated += t.guest_len;
        s.cache_bytes = self.cursor - self.cache.base;
        s.translate_ns += t0.elapsed().as_nanos() as u64;
        Ok(at)
    }

    fn mem_table_write(&mut self, slot: u64, key: u64, val: u64) {
        self._table.write_u64(slot, key);
        self._table.write_u64(slot + 8, val);
        let _ = self.table_base;
    }

    /// Run until the guest calls exit/exit_group. Returns its exit status.
    pub fn run(&mut self, k: &mut dyn Kernel) -> Result<i32, String> {
        let trace = std::env::var_os("R003_TRACE").is_some();
        loop {
            let reason = self.cache.read_u64(off::REASON);
            let link = self.cache.read_u64(off::LINK);
            let next = self.cache.read_u64(off::NEXT_RIP);
            if trace {
                eprintln!(
                    "dispatch reason={reason} link={link} next={next:#x} rsp={:#x} rax={:#x}",
                    self.gpr(4),
                    self.gpr(0)
                );
            }
            if reason == emit::REASON_SYSCALL {
                self.stats.syscalls += 1;
                let nr = self.gpr(0);
                let a = [
                    self.gpr(7),
                    self.gpr(6),
                    self.gpr(2),
                    self.gpr(10),
                    self.gpr(8),
                    self.gpr(9),
                ];
                match k.syscall(nr, a, &mut self.mem) {
                    Sys::Exit(code) => return Ok(code),
                    Sys::Ret(v) => {
                        self.set_gpr(0, v as u64);
                        // Hardware `syscall` semantics: rcx = return rip, r11 = rflags.
                        self.set_gpr(1, next);
                        self.set_gpr(11, self.cache.read_u64(off::RFLAGS));
                    }
                }
            } else if link == 0 && self.stats.dispatches > 0 {
                self.stats.indirect_misses += 1;
            }
            let host = self.lookup_or_translate(next)?;
            if reason == emit::REASON_BRANCH && link != 0 {
                let site = self.patch_sites[(link - 1) as usize];
                self.patch(site, host);
            }
            self.cache.write_u64(off::TARGET, host);
            self.cache.write_u64(off::REASON, 0);
            self.cache.write_u64(off::LINK, 0);
            self.stats.dispatches += 1;
            self.enter();
        }
    }

    fn patch(&mut self, site: u64, host: u64) {
        // `site` was recorded from the encoder's instruction offsets of an exit stub in this cache.
        sys::chain(&self.cache, self.cursor, site, host);
        self.stats.chain_patches += 1;
    }

    fn enter(&mut self) {
        sys::run_translated(&self.cache, self.routines.enter);
    }
}
