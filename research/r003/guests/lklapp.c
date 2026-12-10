/* R003: a Linux application whose file-system syscalls are served by the hosted Linux kernel (LKL) when run
 * under `lkl-run`. Plain x86-64 Linux syscalls (open/write/fsync/rename/getdents64/unlink/mkdir); fd 1 is the
 * host console. argv[1] = directory on the LKL-mounted ext4 volume. */
#include "rt.h"
static i64 sc(i64 n, i64 a, i64 b, i64 c) { return sc3(n, a, b, c); }
static i64 sc4(i64 n, i64 a, i64 b, i64 c, i64 d) {
  i64 r; register i64 r10 __asm__("r10") = d;
  __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10) : "rcx", "r11", "memory"); return r;
}
static char path[256];
static const char *cat(const char *a, const char *b) { u64 i = 0, j = 0; while (a[i]) { path[i] = a[i]; i++; } while (b[j]) path[i++] = b[j++]; path[i] = 0; return path; }
static int fail(const char *what, i64 r) { puts_("FAIL "); puts_(what); puts_(" errno="); putu((u64)-r); puts_("\n"); return 1; }
int main(int argc, char **argv) {
  if (argc < 2) return fail("usage", -22);
  const char *d = argv[1];
  struct { u64 s, ns; } t0, t1; (void)t1;
  i64 r = sc(83, (i64)cat(d, "/app"), 0755, 0);           /* mkdir */
  if (r < 0 && r != -17) return fail("mkdir", r);
  static u8 data[1 << 20]; u64 x = 12345, h = 1469598103934665603ull;
  for (u64 i = 0; i < sizeof data; i++) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; data[i] = (u8)x; h = (h ^ data[i]) * 1099511628211ull; }
  i64 fd = sc4(257, -100, (i64)cat(d, "/app/tmp"), 01 | 0100 | 01000, 0644); /* openat O_WRONLY|O_CREAT|O_TRUNC */
  if (fd < 0) return fail("openat", fd);
  for (u64 o = 0; o < sizeof data; o += 65536) { r = sc(1, fd, (i64)(data + o), 65536); if (r != 65536) return fail("write", r); }
  if ((r = sc(74, fd, 0, 0)) < 0) return fail("fsync", r);
  sc(3, fd, 0, 0);
  static char p2[256]; const char *q = cat(d, "/app/tmp"); u64 k = 0; while (q[k]) { p2[k] = q[k]; k++; } p2[k] = 0;
  if ((r = sc(82, (i64)p2, (i64)cat(d, "/app/data.bin"), 0)) < 0) return fail("rename", r);
  fd = sc(2, (i64)cat(d, "/app/data.bin"), 0, 0);          /* open O_RDONLY */
  if (fd < 0) return fail("open", fd);
  static u8 back[1 << 20]; u64 got = 0;
  while ((r = sc(0, fd, (i64)(back + got), 65536)) > 0) got += r;
  sc(3, fd, 0, 0);
  u64 h2 = 1469598103934665603ull; for (u64 i = 0; i < got; i++) h2 = (h2 ^ back[i]) * 1099511628211ull;
  fd = sc4(257, -100, (i64)cat(d, "/app"), 0200000, 0);    /* O_DIRECTORY */
  static u8 dents[4096]; r = sc(217, fd, (i64)dents, sizeof dents); sc(3, fd, 0, 0);
  int n = 0; for (i64 o = 0; o < r; o += *(unsigned short *)(dents + o + 16)) n++;
  static struct { char sys[65], node[65], rel[65], ver[65], mach[65], dom[65]; } u; sc(63, (i64)&u, 0, 0);
  puts_("uname="); puts_(u.rel); puts_(" bytes="); putu(got); puts_(" fnv_written="); puthex(h); puts_(" fnv_read="); puthex(h2);
  puts_(" dirents="); putu(n); puts_(h == h2 && got == sizeof data ? " OK\n" : " MISMATCH\n");
  (void)t0;
  return h == h2 && got == sizeof data ? 0 : 1;
}
