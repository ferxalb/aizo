//! Portable engine tests: hand-assembled guest programs (no Linux toolchain needed, so they run on macOS CI).
//! Each test uses its own image address: the engine maps guests (and its code cache) at fixed addresses, and
//! test threads share one address space.
use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Code, Instruction, InstructionBlock, MemoryOperand, Register,
};
use r003_dbt::{Engine, HostKernel};
use r003_elf::{ELF_STUB_HDR, build_static_elf};

/// Assemble `ins` (whose IPs are labels 1, 2, …) to run at `at`.
fn asm(ins: &[Instruction], at: u64) -> Vec<u8> {
    BlockEncoder::encode(
        64,
        InstructionBlock::new(ins, at),
        BlockEncoderOptions::NONE,
    )
    .unwrap()
    .code_buffer
}

struct L(Vec<Instruction>);
impl L {
    fn i(&mut self, mut x: Instruction) -> u64 {
        let ip = self.0.len() as u64 + 1;
        x.set_ip(ip);
        self.0.push(x);
        ip
    }
    fn exit_with_rax(&mut self) {
        self.i(Instruction::with2(Code::Mov_r64_rm64, Register::RDI, Register::RAX).unwrap());
        self.i(Instruction::with2(Code::Mov_r32_imm32, Register::EAX, 231u32).unwrap());
        self.i(Instruction::with(Code::Syscall));
    }
}

fn run(
    base: u64,
    ins: &[Instruction],
    data: &[u8],
) -> (Result<i32, String>, Vec<u8>, r003_dbt::Stats) {
    let mut code = asm(ins, base + ELF_STUB_HDR);
    code.extend_from_slice(data);
    let elf = build_static_elf(base, &code, 0);
    let mut e = Engine::load(&elf, &["t"], &[]).expect("load");
    let mut k = HostKernel::new(e.mem_services(), true);
    let r = e.run(&mut k);
    (r, k.stdout, e.stats.clone())
}

#[test]
fn loop_and_exit_status() {
    // rcx = 100; rax = 0; L: rax += rcx; loop L; exit(rax)  -> 5050
    let mut l = L(vec![]);
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::ECX, 100u32).unwrap());
    l.i(Instruction::with2(Code::Xor_r32_rm32, Register::EAX, Register::EAX).unwrap());
    let top = l.i(Instruction::with2(Code::Add_r64_rm64, Register::RAX, Register::RCX).unwrap());
    l.i(Instruction::with_branch(Code::Loop_rel8_64_RCX, top).unwrap());
    l.exit_with_rax();
    let (r, _, st) = run(0x2_0000_0000, &l.0, &[]);
    assert_eq!(r, Ok(5050));
    assert!(
        st.chain_patches >= 1,
        "the loop back-edge must be chained: {st:?}"
    );
    assert!(
        st.dispatches < 10,
        "a chained loop must not return to the dispatcher per iteration: {st:?}"
    );
}

#[test]
fn direct_and_indirect_calls_and_ret() {
    // f(x) = 2x. main: edi=20; call f; ebx = rax; lea rcx,[f]; edi = 1; call rcx; exit(rbx + rax) -> 42
    let mut l = L(vec![]);
    let f_ip = 1000;
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::EDI, 20u32).unwrap());
    l.i(Instruction::with_branch(Code::Call_rel32_64, f_ip).unwrap());
    l.i(Instruction::with2(Code::Mov_r64_rm64, Register::RBX, Register::RAX).unwrap());
    // lea rcx, [f] via a RIP-relative operand to the label: BlockEncoder resolves IP-based memory targets only
    // for branches, so load f's absolute address with mov r64, imm64 fixed up after encoding instead.
    let mov_idx = l.0.len();
    l.i(Instruction::with2(Code::Mov_r64_imm64, Register::RCX, 0u64).unwrap());
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::EDI, 1u32).unwrap());
    l.i(Instruction::with1(Code::Call_rm64, Register::RCX).unwrap());
    l.i(Instruction::with2(Code::Add_r64_rm64, Register::RAX, Register::RBX).unwrap());
    l.exit_with_rax();
    let mut f = Instruction::with2(
        Code::Lea_r64_m,
        Register::RAX,
        MemoryOperand::with_base_index_scale_displ_size(Register::RDI, Register::RDI, 1, 0, 0),
    )
    .unwrap();
    f.set_ip(f_ip);
    l.0.push(f);
    let mut r = Instruction::with(Code::Retnq);
    r.set_ip(f_ip + 1);
    l.0.push(r);
    // Two-pass: find f's address, then patch the imm64.
    let base = 0x3_0000_0000;
    let at = base + ELF_STUB_HDR;
    let r0 = BlockEncoder::encode(
        64,
        InstructionBlock::new(&l.0, at),
        BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS,
    )
    .unwrap();
    let f_pos = l.0.iter().position(|x| x.ip() == f_ip).unwrap();
    let f_addr = at + r0.new_instruction_offsets[f_pos] as u64;
    l.0[mov_idx].set_immediate64(f_addr);
    let (res, _, st) = run(base, &l.0, &[]);
    assert_eq!(res, Ok(42));
    assert!(st.blocks >= 4, "{st:?}");
}

#[test]
fn write_syscall_reaches_the_kernel() {
    // write(1, msg, 5); exit(0). msg follows the code: address patched after a first encoding pass.
    let base = 0x4_0000_0000;
    let mut l = L(vec![]);
    let idx = l.0.len();
    l.i(Instruction::with2(Code::Mov_r64_imm64, Register::RSI, 0u64).unwrap());
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::EDX, 5u32).unwrap());
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::EDI, 1u32).unwrap());
    l.i(Instruction::with2(Code::Mov_r32_imm32, Register::EAX, 1u32).unwrap());
    l.i(Instruction::with(Code::Syscall));
    l.i(Instruction::with2(Code::Xor_r32_rm32, Register::EAX, Register::EAX).unwrap());
    l.exit_with_rax();
    let len = asm(&l.0, base + ELF_STUB_HDR).len() as u64;
    l.0[idx].set_immediate64(base + ELF_STUB_HDR + len);
    let (r, out, st) = run(base, &l.0, b"hello");
    assert_eq!(r, Ok(0));
    assert_eq!(out, b"hello");
    assert_eq!(st.syscalls, 2);
}

#[test]
fn os_boundary_and_tls_instructions_are_refused() {
    for (k, ins) in [
        Instruction::with(Code::Int3),
        Instruction::with(Code::Hlt),
        // mov rax, fs:[0]  (guest TLS would alias the host thread's TLS)
        {
            let mut m = Instruction::with2(
                Code::Mov_r64_rm64,
                Register::RAX,
                MemoryOperand::with_base_displ(Register::None, 0),
            )
            .unwrap();
            m.set_segment_prefix(Register::FS);
            m
        },
    ]
    .into_iter()
    .enumerate()
    {
        let mut l = L(vec![]);
        l.i(ins);
        l.exit_with_rax();
        let (r, _, _) = run(0x5_0000_0000 + (k as u64) * 0x1_0000_0000, &l.0, &[]);
        let e = r.expect_err("must be refused");
        assert!(e.contains("unsupported instruction"), "{e}");
    }
}
