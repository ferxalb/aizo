//! Basic-block translator for same-ISA (x86-64 guest on x86-64 host) execution.
//!
//! Policy: ordinary instructions are copied and re-encoded by iced-x86's BlockEncoder at their new address
//! (RIP-relative operands keep pointing at the guest's real data, which is mapped at its linked address).
//! Only four things are rewritten:
//!   * direct jmp/jcc/loop/jrcxz  -> exit stubs, later patched into direct jumps (block chaining)
//!   * call                        -> push of the *guest* return address + exit stub / indirect lookup
//!   * ret / indirect jmp / call   -> in-cache lookup table (`emit::trampolines::indirect`)
//!   * syscall                     -> exit to the Rust syscall dispatcher (the Linux ABI boundary)
//!
//! Refused (translation error, never silently executed): privileged/OS-boundary instructions (int, sysenter,
//! iret, hlt, far branches), FS/GS segment overrides and FS/GS base writes (guest TLS would alias host TLS),
//! xbegin (RIP-relative abort target), and undecodable bytes.
use iced_x86::{
    Code, Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind, Register,
};

use crate::emit::{self, R, Seq, mem, off, rip};

/// An exit stub that may later be chained: `site` is filled in after encoding.
#[derive(Debug, Clone, Copy)]
pub struct ExitSite {
    pub guest_target: u64,
    pub stub_ip: u64,
}

pub struct Translated {
    pub code: Vec<u8>,
    /// (guest target, offset of the stub's first byte within `code`) for chainable exits.
    pub exits: Vec<(u64, u32)>,
    pub guest_len: u64,
    pub n_guest_insns: usize,
}

pub const MAX_BLOCK_INSNS: usize = 128;

pub struct Ctx {
    pub ctx: u64,
    /// Number of chainable exit stubs already emitted (global id base).
    pub next_exit_id: u32,
    pub common_exit: u64,
    pub indirect: u64,
}

fn reject(i: &Instruction) -> Option<String> {
    let why = match i.mnemonic() {
        Mnemonic::Int | Mnemonic::Int1 | Mnemonic::Int3 | Mnemonic::Into => "software interrupt",
        Mnemonic::Sysenter
        | Mnemonic::Sysexit
        | Mnemonic::Sysret
        | Mnemonic::Iret
        | Mnemonic::Iretd
        | Mnemonic::Iretq => "OS boundary",
        Mnemonic::Hlt => "hlt",
        Mnemonic::Wrfsbase | Mnemonic::Wrgsbase | Mnemonic::Rdfsbase | Mnemonic::Rdgsbase => {
            "FS/GS base (guest TLS not virtualised)"
        }
        Mnemonic::Xbegin => "xbegin (RTM abort target is RIP-relative)",
        Mnemonic::Swapgs | Mnemonic::Lgdt | Mnemonic::Lidt | Mnemonic::Ltr | Mnemonic::Lldt => {
            "privileged"
        }
        _ => "",
    };
    if !why.is_empty() {
        return Some(why.into());
    }
    if i.is_jmp_far()
        || i.is_call_far()
        || matches!(
            i.code(),
            Code::Retfq
                | Code::Retfq_imm16
                | Code::Retfd
                | Code::Retfd_imm16
                | Code::Retfw
                | Code::Retfw_imm16
        )
    {
        return Some("far control transfer".into());
    }
    for k in 0..i.op_count() {
        if i.op_kind(k) == OpKind::Memory
            && matches!(i.segment_prefix(), Register::FS | Register::GS)
        {
            return Some("FS/GS-relative memory (guest TLS not virtualised)".into());
        }
    }
    if i.code() == Code::INVALID {
        return Some("undecodable instruction".into());
    }
    None
}

/// Push the 64-bit guest return address without a scratch register: two dword stores, then adjust rsp.
fn push_guest_ret(s: &mut Seq, ret: u64) -> R<()> {
    s.store_imm32(mem(Register::RSP, -8), ret as u32)?;
    s.store_imm32(mem(Register::RSP, -4), (ret >> 32) as u32)?;
    s.lea(Register::RSP, mem(Register::RSP, -8))?;
    Ok(())
}

/// Exit stub to a known guest target; chainable. First instruction (7 bytes) is the patch site.
fn direct_exit(s: &mut Seq, c: &Ctx, target: u64, exits: &mut Vec<ExitSite>) -> R<u64> {
    let ip = s.st(c.ctx + off::GPR, Register::RAX)?;
    // Global stub id (+1 so that 0 means "not chainable"); the engine numbers patch sites in this order.
    let id = c.next_exit_id + exits.len() as u32 + 1;
    s.mov_imm32(Register::EAX, id)?;
    s.st(c.ctx + off::LINK, Register::RAX)?;
    s.mov_imm64(Register::RAX, target)?;
    s.jmp(c.common_exit)?;
    exits.push(ExitSite {
        guest_target: target,
        stub_ip: ip,
    });
    Ok(ip)
}

/// rax <- value of the indirect operand of `i` (op0 of jmp/call r/m64), keeping its IP for RIP-relative fix-up.
fn load_target(s: &mut Seq, i: &Instruction) -> R<()> {
    match i.op0_kind() {
        OpKind::Register => {
            let r = i.op0_register();
            s.push(
                Instruction::with2(Code::Mov_r64_rm64, Register::RAX, r)
                    .map_err(|e| e.to_string())?,
            );
        }
        OpKind::Memory => {
            let mut m = *i;
            m.set_code(Code::Mov_r64_rm64);
            m.set_op0_kind(OpKind::Register);
            m.set_op0_register(Register::RAX);
            m.set_op1_kind(OpKind::Memory);
            s.push_guest(m); // keeps the guest IP: BlockEncoder relocates a RIP-relative operand correctly
        }
        k => return Err(format!("indirect branch operand kind {k:?}")),
    }
    Ok(())
}

/// Translate the guest block starting at `pc`, to be placed at host address `at`.
/// `bytes` must cover the guest code from `pc` (up to the end of its executable segment).
pub fn translate(c: &Ctx, pc: u64, bytes: &[u8], at: u64) -> R<Translated> {
    let mut dec = Decoder::with_ip(64, bytes, pc, DecoderOptions::NONE);
    let mut ips = emit::Ips::new();
    let mut s = Seq::new(&mut ips);
    let mut exits: Vec<ExitSite> = Vec::new();
    let mut n = 0usize;
    let mut end = pc;
    loop {
        if !dec.can_decode() {
            return Err(format!(
                "guest code at {end:#x} runs off the end of its segment"
            ));
        }
        let i = dec.decode();
        if let Some(why) = reject(&i) {
            return Err(format!(
                "unsupported instruction at {:#x}: {:?} ({why})",
                i.ip(),
                i.code()
            ));
        }
        n += 1;
        end = i.next_ip();
        // iced-x86 classifies SYSCALL as FlowControl::Call (it transfers control), so it is matched first.
        if i.mnemonic() == Mnemonic::Syscall {
            s.st(c.ctx + off::GPR, Register::RAX)?;
            s.store_qimm(rip(c.ctx + off::REASON), emit::REASON_SYSCALL as i32)?;
            s.store_qimm(rip(c.ctx + off::LINK), 0)?;
            s.mov_imm64(Register::RAX, end)?;
            s.jmp(c.common_exit)?;
            break;
        }
        match i.flow_control() {
            FlowControl::Next => {
                s.push_guest(i);
                if n >= MAX_BLOCK_INSNS {
                    direct_exit(&mut s, c, end, &mut exits)?;
                    break;
                }
            }
            FlowControl::UnconditionalBranch => {
                direct_exit(&mut s, c, i.near_branch_target(), &mut exits)?;
                break;
            }
            FlowControl::ConditionalBranch => {
                // jcc/loop/jrcxz: keep the instruction (and its condition), retarget it to the taken stub.
                let taken_ip = s.ips.fresh();
                let mut j = i;
                j.set_ip(s.ips.fresh());
                j.set_near_branch64(taken_ip);
                s.push_guest(j);
                direct_exit(&mut s, c, end, &mut exits)?; // fall-through
                // taken stub, labelled taken_ip
                let first = s.ins.len();
                direct_exit(&mut s, c, i.near_branch_target(), &mut exits)?;
                s.ins[first].set_ip(taken_ip);
                let last = exits.len() - 1;
                exits[last].stub_ip = taken_ip;
                break;
            }
            FlowControl::Call if i.is_call_near() => {
                push_guest_ret(&mut s, end)?;
                direct_exit(&mut s, c, i.near_branch_target(), &mut exits)?;
                break;
            }
            FlowControl::IndirectCall => {
                s.st(c.ctx + off::GPR, Register::RAX)?;
                load_target(&mut s, &i)?;
                push_guest_ret(&mut s, end)?;
                s.jmp(c.indirect)?;
                break;
            }
            FlowControl::IndirectBranch => {
                s.st(c.ctx + off::GPR, Register::RAX)?;
                load_target(&mut s, &i)?;
                s.jmp(c.indirect)?;
                break;
            }
            FlowControl::Return => {
                s.st(c.ctx + off::GPR, Register::RAX)?;
                s.op1r(Code::Pop_r64, Register::RAX)?;
                if i.code() == Code::Retnq_imm16 {
                    s.lea(Register::RSP, mem(Register::RSP, i.immediate16() as i64))?;
                } else if i.code() != Code::Retnq {
                    return Err(format!(
                        "unsupported return form at {:#x}: {:?}",
                        i.ip(),
                        i.code()
                    ));
                }
                s.jmp(c.indirect)?;
                break;
            }
            FlowControl::Call
            | FlowControl::XbeginXabortXend
            | FlowControl::Exception
            | FlowControl::Interrupt => {
                return Err(format!(
                    "unsupported instruction at {:#x}: {:?}",
                    i.ip(),
                    i.code()
                ));
            }
        }
    }
    let ins = s.ins;
    let (code, offs) = emit::encode(&ins, at)?;
    let mut out = Vec::with_capacity(exits.len());
    for x in &exits {
        let k = ins
            .iter()
            .position(|q| q.ip() == x.stub_ip)
            .ok_or("exit stub lost")?;
        out.push((x.guest_target, offs[k]));
    }
    Ok(Translated {
        code,
        exits: out,
        guest_len: end - pc,
        n_guest_insns: n,
    })
}
