#!/usr/bin/env bash
# M001.1 remaining-kselftest matrix on the ext4 test root (identical virtual hardware: TCG, 512M, 2 vCPUs).
# Control = production kernel (bzImage-min). Each variant kernel differs from it by exactly one fragment (kernel/experiments/).
cd "$(dirname "$0")/../.."; V="python3 tests/kernel/ksft_variant.py --root ext4 --outdir tests/kernel/ksft"
ALL="seccomp.seccomp_bpf,cgroup.test_core,cgroup.test_pids,cgroup.test_kill,cgroup.test_freezer,cgroup.test_cpu,landlock.base_test,landlock.fs_test,clone3.clone3,mount_setattr.mount_setattr_test"
$V --tag K0-min-ext4-all --kernel artifacts/bzImage-min --only "$ALL" --timeout 2400 &
$V --tag K1-keys-landlock-base --kernel artifacts/bzImage-min-keys --only landlock.base_test &
$V --tag K2-audit-landlock-fs --kernel artifacts/bzImage-min-audit --only landlock.fs_test --timeout 1500 &
wait
$V --tag K3-uprobes-seccomp --kernel artifacts/bzImage-min-uprobes --only seccomp.seccomp_bpf --timeout 1500 &
$V --tag K4-testfeat-landlock --kernel artifacts/bzImage-min-testfeat --only landlock.base_test,landlock.fs_test --timeout 1500 &
wait
