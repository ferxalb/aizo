// SPDX-License-Identifier: GPL-2.0
// AiZO memcg diagnostic probe (test rootfs only). Reproduces the *preconditions* of the failing test_memcontrol
// checks and prints observed values; asserts nothing. Usage: memcg_probe  (run with cwd on the filesystem under test)
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/wait.h>
#include <unistd.h>
#define CG "/sys/fs/cgroup/aizo-probe"
#define MB(x) ((long)(x) << 20)
static void rd(const char *f, const char *keys) {  // print whole file or only listed keys
	char p[256], line[256]; snprintf(p, sizeof p, CG "/%s", f);
	FILE *fp = fopen(p, "r"); if (!fp) { printf("  %-18s <missing: %s>\n", f, strerror(errno)); return; }
	while (fgets(line, sizeof line, fp)) {
		if (!keys) { printf("  %-18s %s", f, line); continue; }
		char k[64]; sscanf(line, "%63s", k);
		if (strstr(keys, k)) printf("  %-18s %s", f, line);
	}
	fclose(fp);
}
static void wr(const char *f, const char *v) {
	char p[256]; snprintf(p, sizeof p, CG "/%s", f); int fd = open(p, O_WRONLY);
	if (fd < 0 || write(fd, v, strlen(v)) < 0) printf("  write %s=%s FAILED: %s\n", f, v, strerror(errno));
	if (fd >= 0) close(fd);
}
static void dump(const char *when) {
	printf(" [%s]\n", when);
	rd("memory.current", NULL); rd("memory.peak", NULL);
	rd("memory.stat", "anon file shmem file_mapped file_dirty file_writeback active_file inactive_file unevictable");
	rd("memory.events", NULL);
}
static void child_pagecache(long mb, int write_mode) {
	char buf[4096]; int fd = open(".", O_TMPFILE | O_RDWR | O_EXCL, 0600);
	if (fd < 0) { printf("  O_TMPFILE failed: %s\n", strerror(errno)); _exit(1); }
	if (write_mode) { memset(buf, 1, sizeof buf); for (long i = 0; i < MB(mb); i += sizeof buf) if (write(fd, buf, sizeof buf) < 0) { printf("  write: %s\n", strerror(errno)); break; } }
	else { if (ftruncate(fd, MB(mb))) printf("  ftruncate: %s\n", strerror(errno)); for (long i = 0; i < MB(mb); i += sizeof buf) if (read(fd, buf, sizeof buf) < 0) break; }
	dump(write_mode ? "after writing file data" : "after ftruncate+read of sparse file (what alloc_pagecache() does)");
	_exit(0);
}
static void run(const char *title, long mb, int write_mode, const char *max) {
	printf("== %s\n", title);
	mkdir(CG, 0755); if (max) wr("memory.max", max);
	pid_t p = fork();
	if (!p) { char pid[16]; snprintf(pid, sizeof pid, "%d", getpid()); wr("cgroup.procs", pid); child_pagecache(mb, write_mode); }
	int st; waitpid(p, &st, 0);
	printf("  child exit=%d signaled=%d sig=%d\n", WEXITSTATUS(st), WIFSIGNALED(st), WIFSIGNALED(st) ? WTERMSIG(st) : 0);
	dump("after child exit"); rmdir(CG);
}
// D: replicate alloc_pagecache_50M_noexit() x3 on ONE shared fd, as test_memcg_protection() does, and report the final file size
static void shared_fd_race(void) {
	printf("== D: 3 children, one shared O_TMPFILE fd, each does fstat->size+=50M->ftruncate->read loop (test_memcg_protection fill)\n");
	mkdir(CG, 0755); int fd = open(".", O_TMPFILE | O_RDWR | O_EXCL, 0600); pid_t pid[3];
	for (int i = 0; i < 3; i++) {
		if (!(pid[i] = fork())) {
			char b[4096], pidbuf[16]; struct stat st; snprintf(pidbuf, sizeof pidbuf, "%d", getpid()); wr("cgroup.procs", pidbuf);
			fstat(fd, &st); long size = MB(50) + st.st_size; ftruncate(fd, size);
			for (long j = 0; j < size; j += sizeof b) if (read(fd, b, sizeof b) < 0) break;
			_exit(0);
		}
	}
	for (int i = 0; i < 3; i++) waitpid(pid[i], NULL, 0);
	struct stat st; fstat(fd, &st);
	printf("  final st_size=%ld MiB (test waits for memory.current ~150 MiB)\n", st.st_size >> 20);
	rd("memory.current", NULL); rd("memory.stat", "file"); close(fd); rmdir(CG);
}
int main(void) {
	struct statfs s; statfs(".", &s); char cwd[256]; if (!getcwd(cwd, sizeof cwd)) cwd[0] = 0;
	printf("PROBE cwd=%s fs_magic=0x%lx\n", cwd, (long)s.f_type);
	mkdir(CG, 0755);
	printf("== memory.* files present in a fresh cgroup\n");
	const char *want[] = {"memory.current","memory.peak","memory.max","memory.high","memory.low","memory.min","memory.swap.max","memory.swap.current","memory.swap.peak","memory.swap.events","memory.reclaim","memory.events","memory.stat","memory.oom.group"};
	for (unsigned i = 0; i < sizeof want / sizeof *want; i++) { char p[256]; snprintf(p, sizeof p, CG "/%s", want[i]); printf("  %-22s %s\n", want[i], access(p, F_OK) ? "ABSENT" : "present"); }
	rmdir(CG);
	run("A: sparse file ftruncate(50M)+read (test_memcg_current_peak precondition)", 50, 0, NULL);
	run("B: write 50M of file data, no limit", 50, 1, NULL);
	run("C: write 50M of file data under memory.max=30M (reclaimable page cache?)", 50, 1, "31457280");
	shared_fd_race(); shared_fd_race(); shared_fd_race(); shared_fd_race(); shared_fd_race();
	return 0;
}
