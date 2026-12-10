# ADR 0017 — Native macOS host application (AiZO.app)

Status: accepted (M005). Hardware acceptance on a real Intel Mac: see `docs/m005-report.md`.

## Context

M001–M004.1 produce a Linux guest (kernel, Rust init/agent/shell) that a developer boots with a locally installed QEMU
and manually placed artifacts. AiZO is meant to ship as "a second computer delivered as an application": install, open,
it boots, close, nothing is left running. The existing engine (`aizo-runtime`) already owns configuration validation,
accelerator resolution (no silent TCG fallback), the readiness protocol over virtio-serial, QMP and graceful shutdown.

## Decision

1. **One new crate, `aizo-host` (binary `aizo-app`, shipped as `Contents/MacOS/AiZO`).** It contains only what the
   product needs on top of the runtime: bundle layout and integrity verification, state directories, a supervisor,
   a watchdog, native alerts and a headless acceptance mode. VM construction, accelerator choice, readiness and
   shutdown are *calls into `aizo-runtime`*; nothing was duplicated. The runtime gained three additive, default-off
   config knobs (`[display] backend/width/height/input`, `vm.firmware_dir`); the headless command lines and all
   existing tests are byte-for-byte unchanged.
2. **Presentation: QEMU's Cocoa display in an application-managed helper bundle** (`Contents/Helpers/AiZO Display.app`,
   executable `qemu-system-x86_64`, own `Info.plist`/icon/entitlements). The supervisor is an agent app (`LSUIElement`),
   so the user sees exactly one Dock tile and one window ("AiZO"), both owned by the display helper. Keyboard and pointer
   are forwarded by Cocoa to `virtio-keyboard-pci` / `virtio-tablet-pci` (absolute pointer: no grab needed). The guest
   renderer (`aizo-shell` on DRM/KMS) is untouched.
   *Path to an embedded surface:* `DisplayBackend` is an enum in the runtime config. The next backend (not built here)
   is a QEMU `-display dbus`/shared-memory or a vhost-user-gpu scanout consumed by an AiZO-owned `NSView`/`CAMetalLayer`
   in the supervisor, which then becomes a regular (non-agent) app. No guest or protocol change is required.
3. **QEMU is built from the pinned upstream tarball** (`versions.env`: version + sha256, PGP verified in CI) with
   `--without-default-features --enable-cocoa --enable-hvf --enable-tcg`, together with its four dependencies, all
   statically linked. Result: one Mach-O that references only `/usr/lib` and `/System/Library`; there are no bundled
   dylibs to relocate or re-sign, and `scripts/app-verify.sh` rejects any other dependency or any Homebrew/MacPorts path.
   No QEMU patches (AGENTS.md #3). Known cosmetic consequence: the window title is QEMU's (`QEMU aizo-desktop-hvf`);
   changing it would require a downstream patch, deferred to the embedded-surface work.
4. **Accelerator policy:** default is HVF, explicit, `allow_emulation=false`. If it is unavailable the user gets a
   dialog and may opt into **Compatibility Mode (TCG)** for that session; the mode is visible in the VM name/window title,
   in logs and in every smoke report. `--compat-tcg` forces it. Never silent.
5. **State outside the bundle:** `~/Library/Application Support/AiZO/{runs,aizo.lock}` (0700) and
   `~/Library/Logs/AiZO/`. The bundle is read-only at run time. One instance per user (flock).
6. **Integrity:** `Resources/manifest.json` (sha256 + size of every file under `guest/`, `qemu/`, `Frameworks/`,
   `Helpers/`, rejecting extra files) is created after inner signing and before outer signing, so the code signature
   seals it. The host re-verifies it with its own SHA-256 on every launch and refuses to start on any mismatch.
   `make_manifest.py` (Python) and `manifest.rs` (Rust) are independent implementations.
7. **Process hygiene:** SIGINT/SIGTERM/SIGHUP → guest-initiated power-off → forced kill only after the runtime's timeout.
   A re-exec'd watchdog (`AiZO --reaper <pid>`) holds a pipe to the supervisor and kills QEMU on EOF, which covers
   SIGKILL/crash of the supervisor; stale run dirs are swept at start. Closing the window ends QEMU immediately; this
   is safe because the guest has no persistent disk in this milestone.
8. **Signing/notarization:** inner helper signed with `Display.entitlements` (`com.apple.security.hypervisor`, plus
   `allow-unsigned-executable-memory` and `allow-jit` solely for TCG's RWX code buffer), outer app with an empty
   entitlement set; hardened runtime + secure timestamp when `AIZO_SIGN_IDENTITY` is a Developer ID, ad-hoc otherwise
   (clearly reported as development-only). `app-notarize.sh` fails without credentials rather than pretending.
   Distribution is direct (DMG), not the Mac App Store (GPL terms are incompatible with App Store terms).
9. **Artifact pipeline:** Linux job builds kernel + rootfs + graphical initramfs and publishes
   `GUEST.sha256`; macOS job downloads them, builds QEMU, assembles, verifies, smokes, makes the DMG. Nothing generated
   is committed.

## Consequences

* Two QEMU limitations are accepted for now: no network (slirp not built; guests have no NIC by default anyway), and a
  QEMU-branded window title.
* Hosted macOS CI runners cannot run HVF; CI proves assembly, dependency closure, signing and the TCG smoke only.
  HVF acceptance is a hardware check (`make macos MACOS_SMOKE=1` on an Intel Mac).
* Intel-only: the bundle is x86_64 because the guest is x86_64 and HVF accelerates only same-architecture guests.
  Apple Silicon would run it under TCG only and is out of scope. Windows follows the same shape with WHPX
  (`Accel::Whpx` already exists in the runtime).
