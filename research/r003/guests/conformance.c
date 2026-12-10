/* R003 DBT conformance probes. Output must be byte-identical between native, the engine, and qemu-x86_64. */
#include "rt.h"
#include <immintrin.h>

static void out(const char *n, u64 v) { puts_(n); puts_(" "); puthex(v); puts_("\n"); }

/* switch -> RIP-relative jump table + indirect jmp */
__attribute__((noinline)) static u64 sw(u64 x) {
  switch (x & 15) {
    case 0: return x * 3; case 1: return x ^ 0x55; case 2: return x + 7; case 3: return x << 2;
    case 4: return x - 9; case 5: return ~x; case 6: return x * x; case 7: return x >> 1;
    case 8: return x | 0x100; case 9: return x & 0xff; case 10: return x + x; case 11: return 42;
    case 12: return x ^ (x >> 4); case 13: return x * 5 + 1; case 14: return x - 1; default: return 0;
  }
}
__attribute__((noinline)) static u64 deep(u64 n) { volatile u64 pad[4] = {n, n, n, n}; return n ? deep(n - 1) + pad[2] % 7 : 0; }

/* callee pops its 16 bytes of stack arguments with `ret $16` */
__asm__(".text\nret16_fn:\n mov 8(%rsp),%rax\n add 16(%rsp),%rax\n ret $16\n");
static u64 ret_imm16(u64 a, u64 b) {
  u64 r;
  __asm__ volatile("push %2\n push %1\n call ret16_fn\n" : "=a"(r) : "r"(a), "r"(b) : "memory", "cc");
  return r;
}
static u64 loop_insn(u64 n) { u64 acc = 0; __asm__ volatile("1: add %%rcx,%0\n loop 1b\n" : "+r"(acc), "+c"(n) :: "cc"); return acc; }
static u64 jrcxz_insn(u64 c) { u64 r = 1; __asm__ volatile("jrcxz 1f\n mov $2,%0\n1:\n" : "+r"(r) : "c"(c)); return r; }

/* Flags written before a syscall must be intact after it (cmp; syscall; setb). */
__attribute__((unused)) static u64 flags_across_syscall(void) {
  u64 r; static const char m[1] = {0};
  __asm__ volatile("mov $1,%%eax\n mov $1,%%edi\n lea %1,%%rsi\n xor %%edx,%%edx\n"
                   "mov $3,%%r8\n cmp $5,%%r8\n syscall\n setb %%al\n movzbl %%al,%%eax\n"
                   : "=&a"(r) : "m"(m) : "rdi", "rsi", "rdx", "rcx", "r8", "r11", "memory", "cc");
  return r;
}
/* An XMM value must survive a syscall exit and a dispatcher round trip. */
__attribute__((unused)) static u64 xmm_across_syscall(void) {
  u64 lo; static const char m[1] = {0};
  __asm__ volatile("mov $0x1122334455667788,%%rax\n movq %%rax,%%xmm7\n pshufd $0x44,%%xmm7,%%xmm7\n"
                   "mov $1,%%eax\n mov $1,%%edi\n lea %1,%%rsi\n xor %%edx,%%edx\n syscall\n"
                   "paddq %%xmm7,%%xmm7\n movq %%xmm7,%0\n"
                   : "=r"(lo) : "m"(m) : "rax", "rdi", "rsi", "rdx", "rcx", "r11", "xmm7", "memory");
  return lo;
}
/* MXCSR round-toward-zero must persist across a syscall, then be restored. */
__attribute__((unused)) static u64 mxcsr_mode(void) {
  /* Whole sequence in asm: the compiler may not reorder FP ops across an MXCSR write it cannot see. */
  u32 old, rz, x, y; static const char m[1] = {0}; float one = 1.0f, three = 3.0f;
  __asm__ volatile("stmxcsr %0" : "=m"(old)); rz = (old & ~0x6000u) | 0x6000u;
  __asm__ volatile("ldmxcsr %4\n mov $1,%%eax\n mov $1,%%edi\n lea %5,%%rsi\n xor %%edx,%%edx\n syscall\n"
                   "movss %2,%%xmm0\n divss %3,%%xmm0\n movd %%xmm0,%0\n ldmxcsr %6\n"
                   "movss %2,%%xmm0\n divss %3,%%xmm0\n movd %%xmm0,%1\n"
                   : "=r"(x), "=r"(y) : "m"(one), "m"(three), "m"(rz), "m"(m), "m"(old)
                   : "rax", "rdi", "rsi", "rdx", "rcx", "r11", "xmm0", "memory");
  return (u64)x << 32 | y;
}
/* DF=1 while a block exit happens (call into another block), string op runs backwards. */
static u64 df_backwards(void) {
  static u8 src[8] = {1, 2, 3, 4, 5, 6, 7, 8}; static u8 dst[8];
  __asm__ volatile("std\n call 1f\n jmp 2f\n1: ret\n2: lea 7+%1,%%rsi\n lea 7+%0,%%rdi\n mov $8,%%ecx\n rep movsb\n cld\n"
                   : "=m"(dst) : "m"(src) : "rsi", "rdi", "rcx", "memory");
  u64 v; memcpy(&v, dst, 8); return v;
}
static u64 adc_chain(u64 n) { unsigned __int128 a = 1; for (u64 i = 0; i < n; i++) a = a * 3 + (a >> 64); return (u64)a ^ (u64)(a >> 64); }
static u64 cmov_setcc(u64 n) { u64 s = 0; for (u64 i = 0; i < n; i++) { u64 t = i * 0x9E3779B97F4A7C15ull; s += t > s ? t - s : s - t; s += (t & 1) == 0; } return s; }
static u64 rep_stos(void) { static u8 b[4096]; memset(b, 0xA5, sizeof b); u64 s = 0; for (int i = 0; i < 4096; i++) s += b[i] * (u64)(i + 1); return s; }
static u64 cpuid_vendor(void) { u32 a, b, c, d; __asm__("cpuid" : "=a"(a), "=b"(b), "=c"(c), "=d"(d) : "a"(0)); return (u64)b << 32 | d; }

int main(int argc, char **argv) {
  u64 h = 0; for (u64 i = 0; i < 1000; i++) h = h * 31 + sw(i * 7919);
  out("jump_table", h);
  out("deep_recursion_20000", deep(20000));
  out("ret_imm16", ret_imm16(40, 2));
  out("loop", loop_insn(1000));
  out("jrcxz_taken", jrcxz_insn(0));
  out("jrcxz_not_taken", jrcxz_insn(5));
#if defined(NATIVE) && defined(__APPLE__)
  /* These probes issue raw *Linux* syscalls (and test Linux's guarantee that RFLAGS survive a syscall; Darwin sets
   * CF on return by design). A Darwin-native build cannot produce a Linux baseline for them: print n/a. The engine's
   * values are still checked against native Linux in the Linux CI job. */
  puts_("flags_across_syscall n/a\nxmm_across_syscall n/a\nmxcsr_rz_then_rn n/a\n");
#else
  out("flags_across_syscall", flags_across_syscall());
  out("xmm_across_syscall", xmm_across_syscall());
  out("mxcsr_rz_then_rn", mxcsr_mode());
#endif
  out("df_backwards_copy", df_backwards());
  out("adc_chain", adc_chain(1000));
  out("cmov_setcc", cmov_setcc(100000));
  out("rep_stos", rep_stos());
  out("cpuid_vendor", cpuid_vendor());
  out("argc", (u64)argc);
  out("argv1_len", argc > 1 ? slen(argv[1]) : 0);
  return 7; /* exit status is checked too */
}
