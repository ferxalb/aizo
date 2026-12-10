#!/usr/bin/env python3
"""Write Contents/Resources/manifest.json: sha256 + size of every regular file in the sealed directories.
Generated *after* inner code signing (signatures change the bytes) and *before* the outer bundle is signed,
so the outer signature seals the manifest. Verified on every launch by `AiZO --verify` / the app itself."""
import hashlib, json, os, sys

SEALED = ["Resources/guest", "Resources/qemu", "Frameworks", "Helpers"]  # keep in sync with manifest.rs SEALED_DIRS

def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def main():
    contents, app_version, qemu_version, kernel_version = sys.argv[1:5]
    files = {}
    for d in SEALED:
        root = os.path.join(contents, d)
        for dp, _, fns in os.walk(root):
            for fn in fns:
                p = os.path.join(dp, fn)
                if os.path.islink(p) or not os.path.isfile(p):
                    continue
                files[os.path.relpath(p, contents)] = {"sha256": sha256(p), "size": os.path.getsize(p)}
    out = {"schema": 1, "app_version": app_version, "qemu_version": qemu_version,
           "kernel_version": kernel_version, "files": dict(sorted(files.items()))}
    dest = os.path.join(contents, "Resources", "manifest.json")
    with open(dest, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    print(f"manifest: {len(files)} files -> {dest}")

if __name__ == "__main__":
    main()
