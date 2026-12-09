"""Shared helpers for AiZO integration tests (stdlib only)."""
import json, os, re, shutil, subprocess, tempfile, textwrap
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
AIZO = os.environ.get("AIZO_BIN", os.path.join(ROOT, "runtime/target/release/aizo"))
PROFILE = os.path.join(ROOT, "virtualization/profiles/tcg-min-128.toml")
BAD_KERNEL_MARKERS = ("Kernel panic", "Oops:", "BUG:", "WARNING:", "general protection fault", "Call Trace:")

def have_artifacts():
    return all(os.path.isfile(os.path.join(ROOT, p)) for p in ("artifacts/bzImage-min", "artifacts/initramfs-min.cpio.zst"))

def write_cfg(**vm):
    """Write a temp profile derived from the default one. vm keys override [vm] (TOML literals as str)."""
    base = {"name": '"t"', "memory_mib": "128", "vcpus": "1", "accel": '"tcg"', "allow_emulation": "true",
            "kernel": '"artifacts/bzImage-min"', "initrd": '"artifacts/initramfs-min.cpio.zst"',
            "init": '"' + os.environ.get('AIZO_TEST_INIT', 'busybox') + '"', "cmdline_extra": '""'}
    extra = vm.pop("_extra", "")
    base.update({k: str(v) for k, v in vm.items()})
    body = "[vm]\n" + "".join(f"{k} = {v}\n" for k, v in base.items()) + extra
    fd, path = tempfile.mkstemp(suffix=".toml", prefix="aizo-test-")
    with os.fdopen(fd, "w") as f:
        f.write(body)
    return path

def aizo(*args, timeout=240):
    return subprocess.run([AIZO, *args], cwd=ROOT, capture_output=True, text=True, timeout=timeout)

def serial_problems(path):
    with open(path, errors="replace") as f:
        txt = f.read()
    return [m for m in BAD_KERNEL_MARKERS if m in txt], txt
