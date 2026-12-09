#!/usr/bin/env python3
"""Boot one kselftest variant on identical virtual hardware and write the raw serial log.
usage: ksft_variant.py --tag T --kernel artifacts/bzImage-min --root initramfs|ext4 [--mem 512M --smp 2 --cwd /ksft --only cgroup.test_memcontrol --append '...']
Accelerator is always TCG here (no /dev/kvm in the build environment); the log header records it."""
import argparse, os, subprocess, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ap = argparse.ArgumentParser()
ap.add_argument("--tag", required=True); ap.add_argument("--kernel", default="artifacts/bzImage-min")
ap.add_argument("--root", choices=["initramfs", "ext4"], default="ext4"); ap.add_argument("--mem", default="512M")
ap.add_argument("--smp", default="2"); ap.add_argument("--cwd", default="/ksft"); ap.add_argument("--only", default="cgroup.test_memcontrol")
ap.add_argument("--append", default=""); ap.add_argument("--timeout", type=int, default=1500); ap.add_argument("--img-tag", default="")
ap.add_argument("--outdir", default="tests/kernel/memcg")
a = ap.parse_args()
os.makedirs(os.path.join(ROOT, a.outdir), exist_ok=True)
log = os.path.join(ROOT, a.outdir, a.tag + ".log")
cmd = ["qemu-system-x86_64", "-nodefaults", "-no-user-config", "-no-reboot", "-display", "none", "-machine", "pc,accel=tcg", "-cpu", "qemu64",
       "-smp", a.smp, "-m", a.mem, "-kernel", os.path.join(ROOT, a.kernel), "-nic", "none", "-serial", "file:" + log]
k = f"console=ttyS0 panic=-1 loglevel=4 ksft.only={a.only} ksft.cwd={a.cwd} {a.append}"
if a.root == "initramfs":
    cmd += ["-initrd", os.path.join(ROOT, f"artifacts/testroot{a.img_tag}-initramfs.cpio.zst"), "-append", k + " rdinit=/ksft/run.sh"]
else:
    img = os.path.join(ROOT, f"artifacts/testroot{a.img_tag}-ext4.img")
    cmd += ["-drive", f"file={img},if=none,id=d0,format=raw,snapshot=on", "-device", "virtio-blk-pci,drive=d0",
            "-append", k + " root=/dev/vda rootfstype=ext4 rw init=/ksft/run.sh"]
t0 = time.time()
try: subprocess.run(cmd, timeout=a.timeout)
except subprocess.TimeoutExpired: print("TIMEOUT", file=sys.stderr)
dt = time.time() - t0
txt = open(log, errors="replace").read()
hdr = f"# host-accel=TCG(qemu 8.2.2) tag={a.tag} kernel={a.kernel} root={a.root} mem={a.mem} smp={a.smp} cwd={a.cwd} only={a.only} wall={dt:.0f}s\n# cmd: {' '.join(cmd)}\n"
open(log, "w").write(hdr + txt)
print(a.tag, "done in %.0fs completed=%s" % (dt, "KSFT-DONE" in txt))
