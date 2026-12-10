//! R003: portable ELF64 load planning (no unsafe, no I/O, no host dependencies).
//!
//! Turns the bytes of a static x86-64 Linux executable into a [`LoadPlan`]: which address ranges to map, with
//! which protections, what to copy where, and the auxiliary-vector facts the initial stack needs. Mapping the
//! plan is the host's job (r003-dbt `sys.rs`), so the same planner serves Linux and Darwin hosts.
//!
//! Deliberately refused (each is a known gap documented in docs/research/r003): dynamically linked programs
//! (`PT_INTERP`), PIE (`ET_DYN`, needs relocation), TLS (`PT_TLS`, needs FS-base virtualisation), non-x86-64.

pub const PAGE: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prot {
    pub r: bool,
    pub w: bool,
    pub x: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Page-aligned start of the mapping.
    pub map_start: u64,
    /// Page-aligned length of the mapping.
    pub map_len: u64,
    /// Where file bytes go and how many (the rest of `memsz` is zero-filled, i.e. .bss).
    pub vaddr: u64,
    pub file_off: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub prot: Prot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadPlan {
    pub entry: u64,
    pub segments: Vec<Segment>,
    /// For AT_PHDR / AT_PHENT / AT_PHNUM.
    pub phdr_vaddr: Option<u64>,
    pub phent: u16,
    pub phnum: u16,
    /// Lowest and highest mapped address (end exclusive).
    pub lo: u64,
    pub hi: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ElfError {
    Truncated(&'static str),
    NotElf,
    Unsupported(String),
    Invalid(String),
}

impl std::fmt::Display for ElfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated(w) => write!(f, "truncated ELF ({w})"),
            Self::NotElf => write!(f, "not an ELF file"),
            Self::Unsupported(w) => write!(f, "unsupported ELF: {w}"),
            Self::Invalid(w) => write!(f, "invalid ELF: {w}"),
        }
    }
}
impl std::error::Error for ElfError {}

fn u16_at(b: &[u8], o: usize) -> Result<u16, ElfError> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or(ElfError::Truncated("u16"))
}
fn u32_at(b: &[u8], o: usize) -> Result<u32, ElfError> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or(ElfError::Truncated("u32"))
}
fn u64_at(b: &[u8], o: usize) -> Result<u64, ElfError> {
    b.get(o..o + 8)
        .map(|s| u64::from_le_bytes(s.try_into().unwrap()))
        .ok_or(ElfError::Truncated("u64"))
}

const PT_LOAD: u32 = 1;
const PT_INTERP: u32 = 3;
const PT_PHDR: u32 = 6;
const PT_TLS: u32 = 7;
const PT_GNU_STACK: u32 = 0x6474_e551;

/// Lowest address a guest image may use. Darwin reserves the low 4 GiB (__PAGEZERO), so images are linked high.
pub const MIN_VADDR: u64 = 1 << 32;
/// Highest address (user canonical half, minus a guard).
pub const MAX_VADDR: u64 = 0x7f00_0000_0000;

pub fn plan(b: &[u8]) -> Result<LoadPlan, ElfError> {
    if b.len() < 64 {
        return Err(ElfError::Truncated("header"));
    }
    if &b[0..4] != b"\x7fELF" {
        return Err(ElfError::NotElf);
    }
    if b[4] != 2 || b[5] != 1 {
        return Err(ElfError::Unsupported("not ELFCLASS64 little-endian".into()));
    }
    let e_type = u16_at(b, 16)?;
    let e_machine = u16_at(b, 18)?;
    if e_machine != 62 {
        return Err(ElfError::Unsupported(format!(
            "e_machine {e_machine} (need 62 = x86-64)"
        )));
    }
    match e_type {
        2 => {}
        3 => {
            return Err(ElfError::Unsupported(
                "ET_DYN (PIE / shared object): relocation not implemented".into(),
            ));
        }
        t => return Err(ElfError::Unsupported(format!("e_type {t}"))),
    }
    let entry = u64_at(b, 24)?;
    let phoff = u64_at(b, 32)? as usize;
    let phent = u16_at(b, 54)?;
    let phnum = u16_at(b, 56)?;
    if phent != 56 {
        return Err(ElfError::Invalid(format!("e_phentsize {phent}")));
    }
    if phnum == 0 || phnum > 64 {
        return Err(ElfError::Invalid(format!("e_phnum {phnum}")));
    }
    let mut segs: Vec<Segment> = Vec::new();
    let mut phdr_vaddr = None;
    for i in 0..phnum as usize {
        let o = phoff
            .checked_add(i * 56)
            .ok_or(ElfError::Invalid("phoff overflow".into()))?;
        let p_type = u32_at(b, o)?;
        let flags = u32_at(b, o + 4)?;
        let off = u64_at(b, o + 8)?;
        let vaddr = u64_at(b, o + 16)?;
        let filesz = u64_at(b, o + 32)?;
        let memsz = u64_at(b, o + 40)?;
        match p_type {
            PT_INTERP => {
                return Err(ElfError::Unsupported(
                    "PT_INTERP: dynamically linked; only static executables are loaded".into(),
                ));
            }
            PT_TLS => {
                return Err(ElfError::Unsupported(
                    "PT_TLS: thread-local storage needs FS-base virtualisation (not implemented)"
                        .into(),
                ));
            }
            PT_PHDR => phdr_vaddr = Some(vaddr),
            PT_GNU_STACK if flags & 1 != 0 => {
                return Err(ElfError::Unsupported("executable stack requested".into()));
            }
            PT_LOAD => {
                if filesz > memsz {
                    return Err(ElfError::Invalid(format!("segment {i}: filesz > memsz")));
                }
                let fend = off
                    .checked_add(filesz)
                    .ok_or(ElfError::Invalid("file range overflow".into()))?;
                if fend > b.len() as u64 {
                    return Err(ElfError::Truncated("segment data"));
                }
                if vaddr % PAGE != off % PAGE {
                    return Err(ElfError::Invalid(format!(
                        "segment {i}: vaddr/offset not congruent"
                    )));
                }
                let end = vaddr
                    .checked_add(memsz)
                    .ok_or(ElfError::Invalid("vaddr overflow".into()))?;
                let map_start = vaddr & !(PAGE - 1);
                let map_end = end.div_ceil(PAGE) * PAGE;
                if map_start < MIN_VADDR || map_end > MAX_VADDR {
                    return Err(ElfError::Unsupported(format!(
                        "segment {i} at {vaddr:#x}: guest images must be linked inside [{MIN_VADDR:#x}, {MAX_VADDR:#x}) (Darwin __PAGEZERO covers the low 4 GiB)"
                    )));
                }
                let prot = Prot {
                    r: flags & 4 != 0,
                    w: flags & 2 != 0,
                    x: flags & 1 != 0,
                };
                if prot.w && prot.x {
                    return Err(ElfError::Unsupported(format!(
                        "segment {i} is writable and executable"
                    )));
                }
                segs.push(Segment {
                    map_start,
                    map_len: map_end - map_start,
                    vaddr,
                    file_off: off,
                    filesz,
                    memsz,
                    prot,
                });
            }
            _ => {}
        }
    }
    if segs.is_empty() {
        return Err(ElfError::Invalid("no PT_LOAD segments".into()));
    }
    segs.sort_by_key(|s| s.map_start);
    for w in segs.windows(2) {
        if w[0].map_start + w[0].map_len > w[1].map_start {
            return Err(ElfError::Invalid("overlapping PT_LOAD pages".into()));
        }
    }
    if !segs
        .iter()
        .any(|s| s.prot.x && entry >= s.vaddr && entry < s.vaddr + s.memsz)
    {
        return Err(ElfError::Invalid(format!(
            "entry {entry:#x} is not in an executable segment"
        )));
    }
    let lo = segs[0].map_start;
    let hi = segs.iter().map(|s| s.map_start + s.map_len).max().unwrap();
    // AT_PHDR fallback: headers inside the first segment's file image.
    if phdr_vaddr.is_none() {
        let s = &segs[0];
        if (phoff as u64) >= s.file_off && (phoff as u64) < s.file_off + s.filesz {
            phdr_vaddr = Some(s.vaddr + phoff as u64 - s.file_off);
        }
    }
    Ok(LoadPlan {
        entry,
        segments: segs,
        phdr_vaddr,
        phent,
        phnum,
        lo,
        hi,
    })
}

/// Linux auxv tags used by the initial stack.
pub mod auxv {
    pub const AT_NULL: u64 = 0;
    pub const AT_PHDR: u64 = 3;
    pub const AT_PHENT: u64 = 4;
    pub const AT_PHNUM: u64 = 5;
    pub const AT_PAGESZ: u64 = 6;
    pub const AT_ENTRY: u64 = 9;
    pub const AT_UID: u64 = 11;
    pub const AT_EUID: u64 = 12;
    pub const AT_GID: u64 = 13;
    pub const AT_EGID: u64 = 14;
    pub const AT_SECURE: u64 = 23;
    pub const AT_RANDOM: u64 = 25;
}

/// Build the System V initial process stack image (argc, argv, envp, auxv, strings, 16 random bytes) for a stack
/// whose top is `top`. Returns (bytes to place at `top - bytes.len()`, initial rsp). Pure, so it is unit-tested.
pub fn initial_stack(
    top: u64,
    argv: &[&str],
    envp: &[&str],
    plan: &LoadPlan,
    random: [u8; 16],
) -> (Vec<u8>, u64) {
    // String area at the very top.
    let mut strings: Vec<u8> = Vec::new();
    let mut str_off = Vec::new();
    for s in argv.iter().chain(envp.iter()) {
        str_off.push(strings.len());
        strings.extend_from_slice(s.as_bytes());
        strings.push(0);
    }
    let rand_off = strings.len();
    strings.extend_from_slice(&random);
    let str_base = (top - strings.len() as u64) & !15;
    let mut aux: Vec<(u64, u64)> = vec![
        (auxv::AT_PAGESZ, PAGE),
        (auxv::AT_ENTRY, plan.entry),
        (auxv::AT_PHENT, plan.phent as u64),
        (auxv::AT_PHNUM, plan.phnum as u64),
        (auxv::AT_UID, 0),
        (auxv::AT_EUID, 0),
        (auxv::AT_GID, 0),
        (auxv::AT_EGID, 0),
        (auxv::AT_SECURE, 0),
        (auxv::AT_RANDOM, str_base + rand_off as u64),
    ];
    if let Some(p) = plan.phdr_vaddr {
        aux.push((auxv::AT_PHDR, p));
    }
    aux.push((auxv::AT_NULL, 0));
    let words = 1 + argv.len() + 1 + envp.len() + 1 + aux.len() * 2;
    let rsp = (str_base - (words as u64) * 8) & !15;
    let mut img = vec![0u8; (top - rsp) as usize];
    let mut w = |i: usize, v: u64| img[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    let mut i = 0;
    w(i, argv.len() as u64);
    i += 1;
    for o in &str_off[..argv.len()] {
        w(i, str_base + *o as u64);
        i += 1;
    }
    w(i, 0);
    i += 1;
    for o in &str_off[argv.len()..] {
        w(i, str_base + *o as u64);
        i += 1;
    }
    w(i, 0);
    i += 1;
    for (t, v) in aux {
        w(i, t);
        w(i + 1, v);
        i += 2;
    }
    let so = (str_base - rsp) as usize;
    img[so..so + strings.len()].copy_from_slice(&strings);
    (img, rsp)
}

/// Build a minimal static x86-64 ELF: one R+X PT_LOAD at `vaddr` holding the headers followed by `code`, plus
/// `bss` zero bytes. The entry point is the first byte of `code`, i.e. `vaddr + ELF_STUB_HDR`. Used by tests.
pub const ELF_STUB_HDR: u64 = 64 + 56;
pub fn build_static_elf(vaddr: u64, code: &[u8], bss: u64) -> Vec<u8> {
    let hdr = ELF_STUB_HDR as usize;
    let mut b = vec![0u8; hdr];
    b[0..4].copy_from_slice(b"\x7fELF");
    b[4] = 2;
    b[5] = 1;
    b[6] = 1;
    b[16..18].copy_from_slice(&2u16.to_le_bytes());
    b[18..20].copy_from_slice(&62u16.to_le_bytes());
    b[24..32].copy_from_slice(&(vaddr + hdr as u64).to_le_bytes());
    b[32..40].copy_from_slice(&64u64.to_le_bytes());
    b[52..54].copy_from_slice(&64u16.to_le_bytes());
    b[54..56].copy_from_slice(&56u16.to_le_bytes());
    b[56..58].copy_from_slice(&1u16.to_le_bytes());
    let total = (hdr + code.len()) as u64;
    let ph = &mut b[64..120];
    ph[0..4].copy_from_slice(&PT_LOAD.to_le_bytes());
    ph[4..8].copy_from_slice(&5u32.to_le_bytes());
    ph[16..24].copy_from_slice(&vaddr.to_le_bytes());
    ph[32..40].copy_from_slice(&total.to_le_bytes());
    ph[40..48].copy_from_slice(&(total + bss).to_le_bytes());
    b.extend_from_slice(code);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal valid static ELF: one R+X PT_LOAD at 0x1_0000_0000 holding the headers and `code`.
    pub fn tiny_elf(vaddr: u64, code: &[u8], extra_ph: &[(u32, u32)]) -> Vec<u8> {
        let phnum = 1 + extra_ph.len();
        let hdr = 64 + 56 * phnum;
        let mut b = vec![0u8; hdr];
        b[0..4].copy_from_slice(b"\x7fELF");
        b[4] = 2;
        b[5] = 1;
        b[6] = 1;
        b[16..18].copy_from_slice(&2u16.to_le_bytes());
        b[18..20].copy_from_slice(&62u16.to_le_bytes());
        b[24..32].copy_from_slice(&(vaddr + hdr as u64).to_le_bytes());
        b[32..40].copy_from_slice(&64u64.to_le_bytes());
        b[52..54].copy_from_slice(&64u16.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&(phnum as u16).to_le_bytes());
        let total = (hdr + code.len()) as u64;
        let ph = &mut b[64..120];
        ph[0..4].copy_from_slice(&PT_LOAD.to_le_bytes());
        ph[4..8].copy_from_slice(&5u32.to_le_bytes());
        ph[16..24].copy_from_slice(&vaddr.to_le_bytes());
        ph[32..40].copy_from_slice(&total.to_le_bytes());
        ph[40..48].copy_from_slice(&(total + 8192).to_le_bytes());
        for (k, (t, f)) in extra_ph.iter().enumerate() {
            let o = 120 + 56 * k;
            b[o..o + 4].copy_from_slice(&t.to_le_bytes());
            b[o + 4..o + 8].copy_from_slice(&f.to_le_bytes());
        }
        b.extend_from_slice(code);
        b
    }

    #[test]
    fn plans_a_static_executable() {
        let e = tiny_elf(1 << 32, &[0xc3], &[]);
        let p = plan(&e).unwrap();
        assert_eq!(p.entry, (1 << 32) + 120);
        assert_eq!(p.segments.len(), 1);
        let s = &p.segments[0];
        assert!(s.prot.r && s.prot.x && !s.prot.w);
        assert_eq!(s.map_len % PAGE, 0);
        assert!(s.memsz > s.filesz, ".bss is zero-filled");
        assert_eq!(p.phdr_vaddr, Some((1 << 32) + 64));
    }

    #[test]
    fn refuses_what_is_not_implemented() {
        assert_eq!(plan(b"nope"), Err(ElfError::Truncated("header")));
        let mut e = tiny_elf(1 << 32, &[0xc3], &[]);
        e[16] = 3;
        assert!(matches!(plan(&e), Err(ElfError::Unsupported(m)) if m.contains("ET_DYN")));
        let e = tiny_elf(1 << 32, &[0xc3], &[(PT_INTERP, 4)]);
        assert!(matches!(plan(&e), Err(ElfError::Unsupported(m)) if m.contains("dynamically")));
        let e = tiny_elf(1 << 32, &[0xc3], &[(PT_TLS, 4)]);
        assert!(matches!(plan(&e), Err(ElfError::Unsupported(m)) if m.contains("TLS")));
        let e = tiny_elf(1 << 32, &[0xc3], &[(PT_GNU_STACK, 7)]);
        assert!(plan(&e).is_err());
        // Low addresses are refused: Darwin's __PAGEZERO.
        let e = tiny_elf(0x40_0000, &[0xc3], &[]);
        assert!(matches!(plan(&e), Err(ElfError::Unsupported(m)) if m.contains("PAGEZERO")));
        let mut e = tiny_elf(1 << 32, &[0xc3], &[]);
        e[18] = 183; // aarch64
        assert!(plan(&e).is_err());
    }

    #[test]
    fn truncated_segment_is_rejected() {
        let mut e = tiny_elf(1 << 32, &[0xc3; 16], &[]);
        e.truncate(e.len() - 8);
        assert_eq!(plan(&e), Err(ElfError::Truncated("segment data")));
    }

    #[test]
    fn initial_stack_layout() {
        let e = tiny_elf(1 << 32, &[0xc3], &[]);
        let p = plan(&e).unwrap();
        let top = 0x7000_0000_0000u64;
        let (img, rsp) = initial_stack(top, &["prog", "a1"], &["K=V"], &p, [7; 16]);
        assert_eq!(rsp % 16, 0);
        assert_eq!(top - rsp, img.len() as u64);
        let rd = |i: usize| u64::from_le_bytes(img[i * 8..i * 8 + 8].try_into().unwrap());
        assert_eq!(rd(0), 2, "argc");
        let s = |a: u64| {
            let o = (a - rsp) as usize;
            let e = img[o..].iter().position(|&c| c == 0).unwrap();
            String::from_utf8(img[o..o + e].to_vec()).unwrap()
        };
        assert_eq!(s(rd(1)), "prog");
        assert_eq!(s(rd(2)), "a1");
        assert_eq!(rd(3), 0);
        assert_eq!(s(rd(4)), "K=V");
        assert_eq!(rd(5), 0);
        // auxv pairs until AT_NULL; AT_ENTRY must be there.
        let mut i = 6;
        let mut seen_entry = false;
        while rd(i) != auxv::AT_NULL {
            if rd(i) == auxv::AT_ENTRY {
                assert_eq!(rd(i + 1), p.entry);
                seen_entry = true;
            }
            i += 2;
        }
        assert!(seen_entry);
    }
}
