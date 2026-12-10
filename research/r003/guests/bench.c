/* R003 execution-engine benchmark kernels. Each prints: <name> result=<checksum> ns=<guest-measured time>.
 * The checksum is the correctness check: native, DBT and TCG runs must print identical results. */
#include "rt.h"
#include <immintrin.h>

static u64 arith(u64 n) { /* integer multiply/add/xor/shift/divide chain */
  u64 x = 88172645463325252ull, acc = 0;
  for (u64 i = 0; i < n; i++) {
    x = x * 6364136223846793005ull + 1442695040888963407ull;
    acc ^= (x >> 17) + (x << 7);
    if ((i & 1023) == 0) acc += x / ((i | 1) + 3);
  }
  return acc;
}

#define MEM_N (8u << 20) /* 8 Mi u64 = 64 MiB: larger than any LLC on the test hosts */
static u64 buf[MEM_N];
static u64 mem_stream(u64 reps) { /* sequential read-modify-write: bandwidth */
  for (u64 i = 0; i < MEM_N; i++) buf[i] = i * 2654435761u;
  u64 s = 0;
  for (u64 r = 0; r < reps; r++)
    for (u64 i = 0; i < MEM_N; i++) { s += buf[i]; buf[i] = s ^ i; }
  return s;
}
static u64 mem_chase(u64 steps) { /* dependent random loads: latency (Sattolo cycle over 64 MiB) */
  u64 x = 1;
  for (u64 i = 0; i < MEM_N; i++) buf[i] = i;
  for (u64 i = MEM_N - 1; i > 0; i--) {
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    u64 j = x % i, t = buf[i]; buf[i] = buf[j]; buf[j] = t;
  }
  u64 p = 0;
  for (u64 i = 0; i < steps; i++) p = buf[p];
  return p;
}

static u64 branch_rand(u64 n) { /* data-dependent, unpredictable branches */
  u64 x = 0x9E3779B97F4A7C15ull, a = 0, b = 0, c = 0;
  for (u64 i = 0; i < n; i++) {
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    if (x & 1) a += x; else b ^= x;
    if ((x >> 8) & 1) { c++; if ((x >> 9) & 1) a ^= c; } else b += 3;
  }
  return a ^ (b << 1) ^ c;
}

__attribute__((noinline)) static u64 fib(u64 n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
static u64 calls(u64 n) { return fib(n); } /* call/ret heavy: every return is an indirect branch for a DBT */

typedef u64 (*op_t)(u64);
__attribute__((noinline)) static u64 op_a(u64 x) { return x * 3 + 1; }
__attribute__((noinline)) static u64 op_b(u64 x) { return x ^ (x >> 3); }
__attribute__((noinline)) static u64 op_c(u64 x) { return x + 0x12345; }
__attribute__((noinline)) static u64 op_d(u64 x) { return (x << 5) | (x >> 59); }
static u64 indirect(u64 n) { /* function-pointer dispatch (jump-table-like indirect calls) */
  static op_t ops[4] = {op_a, op_b, op_c, op_d};
  u64 x = 7;
  for (u64 i = 0; i < n; i++) x = ops[(x >> 7) & 3](x);
  return x;
}

#define F_N 4096
static float fa[F_N] __attribute__((aligned(32))), fb[F_N] __attribute__((aligned(32)));
static u64 simd_sse(u64 reps) { /* SSE2 packed float dot products + integer SAD */
  for (int i = 0; i < F_N; i++) { fa[i] = (float)(i % 97) * 0.25f; fb[i] = (float)(i % 89) * 0.5f; }
  __m128 acc = _mm_setzero_ps(); __m128i iacc = _mm_setzero_si128();
  for (u64 r = 0; r < reps; r++) {
    for (int i = 0; i < F_N; i += 4) {
      __m128 a = _mm_load_ps(fa + i), b = _mm_load_ps(fb + i);
      acc = _mm_add_ps(acc, _mm_mul_ps(a, b));
      iacc = _mm_add_epi64(iacc, _mm_sad_epu8(_mm_castps_si128(a), _mm_castps_si128(b)));
    }
    acc = _mm_mul_ps(acc, _mm_set1_ps(0.5f));
  }
  float o[4]; _mm_storeu_ps(o, acc); u64 io[2]; _mm_storeu_si128((__m128i *)io, iacc);
  u32 bits[4]; memcpy(bits, o, 16);
  return ((u64)bits[0] << 32 ^ bits[1] ^ (u64)bits[2] << 16 ^ bits[3]) + io[0] + io[1];
}
__attribute__((target("avx2,fma"))) static u64 simd_avx2(u64 reps) { /* AVX2 + FMA */
  for (int i = 0; i < F_N; i++) { fa[i] = (float)(i % 97) * 0.25f; fb[i] = (float)(i % 89) * 0.5f; }
  __m256 acc = _mm256_setzero_ps(); __m256i iacc = _mm256_setzero_si256();
  for (u64 r = 0; r < reps; r++) {
    for (int i = 0; i < F_N; i += 8) {
      __m256 a = _mm256_load_ps(fa + i), b = _mm256_load_ps(fb + i);
      acc = _mm256_fmadd_ps(a, b, acc);
      iacc = _mm256_add_epi64(iacc, _mm256_sad_epu8(_mm256_castps_si256(a), _mm256_castps_si256(b)));
    }
    acc = _mm256_mul_ps(acc, _mm256_set1_ps(0.5f));
  }
  float o[8]; _mm256_storeu_ps(o, acc); u64 io[4]; _mm256_storeu_si256((__m256i *)io, iacc);
  u32 bits[8]; memcpy(bits, o, 32);
  u64 h = 0; for (int i = 0; i < 8; i++) h = h * 1000003 ^ bits[i];
  return h + io[0] + io[1] + io[2] + io[3];
}
static int has_avx2(void) {
  u32 a, b, c, d;
  __asm__("cpuid" : "=a"(a), "=b"(b), "=c"(c), "=d"(d) : "a"(7), "c"(0));
  u32 b7 = b;
  __asm__("cpuid" : "=a"(a), "=b"(b), "=c"(c), "=d"(d) : "a"(1), "c"(0));
  if (!(c & (1u << 27)) || !(c & (1u << 12))) return 0; /* OSXSAVE, FMA */
  u32 lo, hi; __asm__("xgetbv" : "=a"(lo), "=d"(hi) : "c"(0));
  return (b7 & (1u << 5)) && (lo & 6) == 6;
}

struct k { const char *name; u64 (*f)(u64); u64 n; };
static struct k ks[] = {
  {"arith", arith, 200000000}, {"mem_stream", mem_stream, 8}, {"mem_chase", mem_chase, 5000000},
  {"branch", branch_rand, 100000000}, {"calls", calls, 32}, {"indirect", indirect, 100000000},
  {"simd_sse", simd_sse, 20000}, {"simd_avx2", simd_avx2, 20000},
};

int main(int argc, char **argv) {
  const char *want = argc > 1 ? argv[1] : "all";
  for (u64 i = 0; i < sizeof ks / sizeof ks[0]; i++) {
    if (!streq(want, "all") && !streq(want, ks[i].name)) continue;
    if (ks[i].f == simd_avx2 && !has_avx2()) { puts_(ks[i].name); puts_(" skipped=no-avx2\n"); continue; }
    u64 t0 = now_ns(); u64 r = ks[i].f(ks[i].n); u64 t1 = now_ns();
    puts_(ks[i].name); puts_(" result="); puthex(r); puts_(" ns="); putu(t1 - t0); puts_("\n");
  }
  return 0;
}
