/* R003 guest runtime: the only OS interface the test programs use.
 * GUEST build: raw x86-64 Linux syscalls (runs under the DBT engine, qemu-x86_64, or natively on Linux).
 * NATIVE build: host libc (Linux or Darwin) — the "native execution" baseline. Same kernels, same compiler flags. */
#pragma once
typedef unsigned long u64; typedef long i64; typedef unsigned int u32; typedef unsigned char u8;
#ifdef NATIVE
#include <unistd.h>
#include <time.h>
#include <stdlib.h>
#include <string.h>
static inline i64 sys_write(int fd, const void *b, u64 n) { return write(fd, b, n); }
static inline u64 now_ns(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (u64)t.tv_sec * 1000000000ull + t.tv_nsec; }
static inline void sys_exit(int c) { exit(c); }
#else
static inline i64 sc3(i64 n, i64 a, i64 b, i64 c) { i64 r; __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c) : "rcx", "r11", "memory"); return r; }
static inline i64 sys_write(int fd, const void *b, u64 n) { return sc3(1, fd, (i64)b, n); }
static inline u64 now_ns(void) { i64 t[2]; sc3(228, 1, (i64)t, 0); return (u64)t[0] * 1000000000ull + t[1]; }
static inline void sys_exit(int c) { sc3(231, c, 0, 0); for (;;) {} }
void *memcpy(void *d, const void *s, u64 n) { u8 *a = d; const u8 *b = s; while (n--) *a++ = *b++; return d; }
void *memset(void *d, int c, u64 n) { u8 *a = d; while (n--) *a++ = (u8)c; return d; }
int main(int argc, char **argv);
__asm__(".globl _start\n_start:\n xor %rbp,%rbp\n mov (%rsp),%rdi\n lea 8(%rsp),%rsi\n and $-16,%rsp\n call main\n mov %eax,%edi\n mov $231,%eax\n syscall\n hlt\n");
#endif
static u64 slen(const char *s) { u64 n = 0; while (s[n]) n++; return n; }
static void puts_(const char *s) { sys_write(1, s, slen(s)); }
static void putu(u64 v) { char b[24]; int i = 23; b[i] = 0; do { b[--i] = '0' + v % 10; v /= 10; } while (v); puts_(b + i); }
static void puthex(u64 v) { char b[19] = "0x"; for (int i = 0; i < 16; i++) b[2 + i] = "0123456789abcdef"[(v >> (60 - 4 * i)) & 15]; b[18] = 0; puts_(b); }
static int streq(const char *a, const char *b) { while (*a && *a == *b) a++, b++; return *a == *b; }
