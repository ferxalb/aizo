//! Machine-code generation helpers and the three shared routines placed at the start of the code cache:
//! `enter` (host -> guest), `common_exit` (guest -> host) and `indirect` (in-cache lookup for computed jumps).
//!
//! All guest-visible state lives in a context block at a fixed address inside the code cache, addressed
//! RIP-relatively, so generated code never needs a free register to find it (every GPR belongs to the guest).
use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Code, Instruction, InstructionBlock, MemoryOperand, Register,
};

/// Guest GPRs in hardware encoding order (rax=0 … r15=15).
pub const GPRS: [Register; 16] = [
    Register::RAX,
    Register::RCX,
    Register::RDX,
    Register::RBX,
    Register::RSP,
    Register::RBP,
    Register::RSI,
    Register::RDI,
    Register::R8,
    Register::R9,
    Register::R10,
    Register::R11,
    Register::R12,
    Register::R13,
    Register::R14,
    Register::R15,
];

/// Context block layout (byte offsets from `ctx` base). Keep in sync with `Ctx` in engine.rs.
pub mod off {
    pub const GPR: u64 = 0; // 16 x u64
    pub const RFLAGS: u64 = 128;
    pub const NEXT_RIP: u64 = 136;
    pub const TARGET: u64 = 144;
    pub const HOST_RSP: u64 = 152;
    pub const LINK: u64 = 160; // exit-stub id + 1 (0 = not chainable)
    pub const REASON: u64 = 168; // 0 branch, 1 syscall, 2 fault
    pub const HOST_MXCSR: u64 = 176;
    pub const HOST_FCW: u64 = 180;
    pub const TABLE: u64 = 184; // pointer to the indirect-branch table
    pub const JMP: u64 = 192; // scratch for the indirect hit path
    pub const XMASK: u64 = 200;
    pub const SCRATCH: u64 = 208;
    pub const XSAVE: u64 = 256; // 64-byte aligned, XSAVE_SIZE bytes
    pub const XSAVE_SIZE: u64 = 1024;
    pub const SIZE: u64 = XSAVE + XSAVE_SIZE;
}

pub const REASON_BRANCH: u64 = 0;
pub const REASON_SYSCALL: u64 = 1;
pub const REASON_FAULT: u64 = 2;

/// Indirect-branch table: 2^16 entries of (-guest rip, host address), direct-mapped on the low 16 bits.
/// Empty slots hold a negated key that no address mapping to that slot can cancel (see `Engine::new`).
pub const TABLE_BITS: u32 = 16;
pub const TABLE_ENTRIES: u64 = 1 << TABLE_BITS;

/// Synthetic instruction IPs (identifiers for BlockEncoder label resolution). Non-canonical, so they can never
/// equal a guest address.
pub struct Ips(u64);
impl Ips {
    pub fn new() -> Self {
        Ips(0x8000_0000_0000_0000)
    }
    pub fn fresh(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}
impl Default for Ips {
    fn default() -> Self {
        Self::new()
    }
}

pub fn rip(addr: u64) -> MemoryOperand {
    MemoryOperand::with_base_displ(Register::RIP, addr as i64)
}

pub fn mem(base: Register, displ: i64) -> MemoryOperand {
    MemoryOperand::with_base_displ(base, displ)
}

pub type R<T> = Result<T, String>;

fn e<T>(r: Result<T, iced_x86::IcedError>) -> R<T> {
    r.map_err(|e| e.to_string())
}

/// Builder for one encodable sequence: assigns synthetic IPs.
pub struct Seq<'a> {
    pub ins: Vec<Instruction>,
    pub ips: &'a mut Ips,
}

impl<'a> Seq<'a> {
    pub fn new(ips: &'a mut Ips) -> Self {
        Seq { ins: vec![], ips }
    }
    /// Push a synthesized instruction; returns its synthetic IP (usable as a branch target).
    pub fn push(&mut self, mut i: Instruction) -> u64 {
        let ip = self.ips.fresh();
        i.set_ip(ip);
        self.ins.push(i);
        ip
    }
    /// Push an instruction keeping its own IP (relocated guest instruction).
    pub fn push_guest(&mut self, i: Instruction) {
        self.ins.push(i);
    }
    pub fn st(&mut self, addr: u64, r: Register) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_rm64_r64, rip(addr), r))?))
    }
    pub fn ld(&mut self, r: Register, addr: u64) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_r64_rm64, r, rip(addr)))?))
    }
    pub fn mov_imm64(&mut self, r: Register, v: u64) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_r64_imm64, r, v))?))
    }
    pub fn mov_imm32(&mut self, r32: Register, v: u32) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_r32_imm32, r32, v))?))
    }
    pub fn store_imm32(&mut self, m: MemoryOperand, v: u32) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_rm32_imm32, m, v))?))
    }
    pub fn store_qimm(&mut self, m: MemoryOperand, v: i32) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Mov_rm64_imm32, m, v))?))
    }
    pub fn lea(&mut self, r: Register, m: MemoryOperand) -> R<u64> {
        Ok(self.push(e(Instruction::with2(Code::Lea_r64_m, r, m))?))
    }
    pub fn jmp(&mut self, target: u64) -> R<u64> {
        Ok(self.push(e(Instruction::with_branch(Code::Jmp_rel32_64, target))?))
    }
    pub fn jmp_mem(&mut self, m: MemoryOperand) -> R<u64> {
        Ok(self.push(e(Instruction::with1(Code::Jmp_rm64, m))?))
    }
    pub fn op0(&mut self, c: Code) -> R<u64> {
        Ok(self.push(Instruction::with(c)))
    }
    pub fn op1r(&mut self, c: Code, r: Register) -> R<u64> {
        Ok(self.push(e(Instruction::with1(c, r))?))
    }
    pub fn op1m(&mut self, c: Code, m: MemoryOperand) -> R<u64> {
        Ok(self.push(e(Instruction::with1(c, m))?))
    }
}

/// Encode `ins` to run at `at`. Returns the bytes and each instruction's offset (for patch sites).
pub fn encode(ins: &[Instruction], at: u64) -> R<(Vec<u8>, Vec<u32>)> {
    let block = InstructionBlock::new(ins, at);
    let r = e(BlockEncoder::encode(
        64,
        block,
        BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS,
    ))?;
    Ok((r.code_buffer, r.new_instruction_offsets))
}

/// Addresses of the shared routines once placed.
#[derive(Debug, Clone, Copy)]
pub struct Routines {
    pub enter: u64,
    pub common_exit: u64,
    pub indirect: u64,
}

const CALLEE_SAVED: [Register; 6] = [
    Register::RBX,
    Register::RBP,
    Register::R12,
    Register::R13,
    Register::R14,
    Register::R15,
];

/// Generate the three routines at `at`. `ctx` is the context base address.
pub fn trampolines(ctx: u64, at: u64) -> R<(Vec<u8>, Routines)> {
    let g = |i: usize| ctx + off::GPR + 8 * i as u64;
    let mut ips = Ips::new();
    let mut s = Seq::new(&mut ips);

    // ---- enter: host -> guest -------------------------------------------------------------------------------
    let enter_ip = s.op1r(Code::Push_r64, CALLEE_SAVED[0])?;
    for r in &CALLEE_SAVED[1..] {
        s.op1r(Code::Push_r64, *r)?;
    }
    s.st(ctx + off::HOST_RSP, Register::RSP)?;
    s.op1m(Code::Stmxcsr_m32, rip(ctx + off::HOST_MXCSR))?;
    s.op1m(Code::Fnstcw_m2byte, rip(ctx + off::HOST_FCW))?;
    s.push(e(Instruction::with2(
        Code::Mov_r32_rm32,
        Register::EAX,
        rip(ctx + off::XMASK),
    ))?);
    s.push(e(Instruction::with2(
        Code::Xor_r32_rm32,
        Register::EDX,
        Register::EDX,
    ))?);
    s.op1m(Code::Xrstor64_mem, rip(ctx + off::XSAVE))?;
    s.op1m(Code::Push_rm64, rip(ctx + off::RFLAGS))?;
    s.op0(Code::Popfq)?;
    for (i, r) in GPRS.iter().enumerate() {
        if *r != Register::RAX && *r != Register::RSP {
            s.ld(*r, g(i))?;
        }
    }
    s.ld(Register::RSP, g(4))?;
    s.ld(Register::RAX, g(0))?;
    s.jmp_mem(rip(ctx + off::TARGET))?;

    // ---- common_exit: rax = next guest rip, guest rax already saved ------------------------------------------
    let exit_ip = s.st(ctx + off::NEXT_RIP, Register::RAX)?;
    for (i, r) in GPRS.iter().enumerate() {
        if *r != Register::RAX {
            s.st(g(i), *r)?;
        }
    }
    s.lea(Register::RSP, mem(Register::RSP, -128))?; // skip the guest's red zone
    s.op0(Code::Pushfq)?;
    s.op1m(Code::Pop_rm64, rip(ctx + off::RFLAGS))?;
    s.op0(Code::Cld)?; // host ABI requires DF=0
    s.ld(Register::RSP, ctx + off::HOST_RSP)?;
    s.push(e(Instruction::with2(
        Code::Mov_r32_rm32,
        Register::EAX,
        rip(ctx + off::XMASK),
    ))?);
    s.push(e(Instruction::with2(
        Code::Xor_r32_rm32,
        Register::EDX,
        Register::EDX,
    ))?);
    s.op1m(Code::Xsave64_mem, rip(ctx + off::XSAVE))?;
    s.op1m(Code::Ldmxcsr_m32, rip(ctx + off::HOST_MXCSR))?;
    s.op1m(Code::Fldcw_m2byte, rip(ctx + off::HOST_FCW))?;
    for r in CALLEE_SAVED.iter().rev() {
        s.op1r(Code::Pop_r64, *r)?;
    }
    s.op0(Code::Retnq)?;

    // ---- indirect: rax = guest target, guest rax saved. Hit -> jump straight to translated code. -------------
    // Flag-free (v1): entries hold (-guest_rip, host). `rcx = -key + rax` is zero exactly on a hit, tested with
    // jrcxz, so guest RFLAGS are never touched and no pushfq/popfq (or stack/red-zone adjustment) is needed.
    let ind_ip = s.st(ctx + off::SCRATCH, Register::RCX)?;
    s.st(ctx + off::SCRATCH + 8, Register::RDX)?;
    s.push(e(Instruction::with2(
        Code::Movzx_r32_rm16,
        Register::ECX,
        Register::AX,
    ))?);
    s.ld(Register::RDX, ctx + off::TABLE)?;
    s.lea(
        Register::RCX,
        MemoryOperand::with_base_index_scale_displ_size(Register::RCX, Register::RCX, 1, 0, 0),
    )?;
    s.lea(
        Register::RDX,
        MemoryOperand::with_base_index_scale_displ_size(Register::RDX, Register::RCX, 8, 0, 0),
    )?;
    s.push(e(Instruction::with2(
        Code::Mov_r64_rm64,
        Register::RCX,
        mem(Register::RDX, 0),
    ))?);
    s.lea(
        Register::RCX,
        MemoryOperand::with_base_index_scale_displ_size(Register::RCX, Register::RAX, 1, 0, 0),
    )?;
    let hit_ip = s.ips.fresh();
    s.push(e(Instruction::with_branch(Code::Jrcxz_rel8_64, hit_ip))?);
    // miss: restore and leave through common_exit (rax still = target, not chainable)
    s.ld(Register::RCX, ctx + off::SCRATCH)?;
    s.ld(Register::RDX, ctx + off::SCRATCH + 8)?;
    s.store_qimm(rip(ctx + off::LINK), 0)?;
    s.jmp(exit_ip)?;
    let mut hit = e(Instruction::with2(
        Code::Mov_r64_rm64,
        Register::RCX,
        mem(Register::RDX, 8),
    ))?;
    hit.set_ip(hit_ip);
    s.ins.push(hit);
    s.st(ctx + off::JMP, Register::RCX)?;
    s.ld(Register::RCX, ctx + off::SCRATCH)?;
    s.ld(Register::RDX, ctx + off::SCRATCH + 8)?;
    s.ld(Register::RAX, g(0))?;
    s.jmp_mem(rip(ctx + off::JMP))?;

    let ins = s.ins;
    let (code, offs) = encode(&ins, at)?;
    let pos = |ip: u64| -> u64 {
        let i = ins.iter().position(|x| x.ip() == ip).unwrap();
        at + offs[i] as u64
    };
    Ok((
        code,
        Routines {
            enter: pos(enter_ip),
            common_exit: pos(exit_ip),
            indirect: pos(ind_ip),
        },
    ))
}
