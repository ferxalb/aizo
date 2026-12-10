# AiZO architecture overview (Milestones 001–003)

```
 host (macOS Intel / Linux / later Windows, Apple Silicon)
 ┌──────────────────────────────────────────────────────────────┐
 │ aizo CLI ── aizo-runtime ── QEMU (HVF | KVM | TCG, explicit) │
 │   config validation • accel resolution • lifecycle • QMP     │
 │        │ newline-JSON over virtio-serial (unix socket 0700)  │
 └────────┼─────────────────────────────────────────────────────┘
          │  guest (Linux 6.18 LTS, -aizo-m001, initramfs + optional gfx overlay)
 ┌────────▼─────────────────────────────────────────────────────┐
 │ PID 1: BusyBox init (baseline)  |  aizo-init (Rust, selectable)│
 │   ├─ aizo-guest-agent: readiness, Status, SpaceTest, GfxTest │
 │   ├─ aizo-pulse (gfx overlay): real /proc telemetry (1 Hz)   │
 │   └─ aizo-shell (gfx overlay): KMS/DRM + evdev desktop       │
 │        └─ aizo-ui (#![forbid(unsafe_code)]): tokens,         │
 │           OpenMono/Inter typography, blur materials, widgets │
 │ Spaces: cgroup v2 + mnt/pid/uts/ipc/net ns + bounded tmpfs   │
 └──────────────────────────────────────────────────────────────┘
```

## Boundaries and invariants
* **Control channel**: `org.aizo.agent.0` virtio-serial port ⇄ unix socket in a `0700` run dir under the project
  workspace. No TCP listener exists anywhere. The request set is closed (`aizo-protocol::Request`); there is no
  "run command" request. Lines are capped at 64 KiB. The guest treats host input as untrusted anyway.
* **Readiness** (`AIZO_READY`): printed and returned *only* after the agent verified proc, sysfs, devtmpfs, bounded
  tmpfs, cgroup v2 with cpu/memory/pids, all six namespace kinds, seccomp, required filesystems, `/dev/urandom` and
  the control port. The host additionally requires `ready == true` in the structured event (a reply alone fails).
* **Accelerator policy**: explicit; `auto` = best hardware; TCG only with `allow_emulation = true`.
* **Workspace containment**: sockets/logs under `workspace` (default `build/run`); no host disks or directories
  are ever attached (`qemu_extra_args` rejects `-drive/-virtfs/-hda/...`). Networking is off unless enabled.
* **Space isolation is container-level**: all Spaces share the guest kernel. A kernel exploit inside a Space
  compromises the guest, not just the Space; the VM boundary (QEMU + HVF/KVM) is the second layer. Tmpfs-backed Space
  state is RAM-backed and is **not** claimed to be securely erased (no swap is configured in the guest, but host swap
  may page guest RAM; erasure semantics are unvalidated).

## Future integration boundaries (design only — nothing below is implemented)
```
 agent / UI ──► AiZO Model Gateway (host, holds provider keys) ──► local inference | remote lab APIs
      │ structured tool calls (typed, schema-validated)
      ▼
 Policy engine (deterministic, capability tokens, audit log) ──► aizo runtime API ──► Space lifecycle / guest agent
```
* **Keys never enter the guest**; the gateway lives on the host and injects/proxies. Guests reach it only through a
  dedicated virtio-serial/vsock channel with per-Space capability tokens.
* **Agent Spaces** are ephemeral Spaces (or per-Space microVMs) with explicit persistence/export, memory-only
  scratch, and resource caps from `aizo-resource::SpaceLimits`.
* **Structured tool execution**: model output → typed `Request` variants → policy engine → runtime. Model text is
  never interpreted as a shell command by privileged code.
* **Persistent agent memory / selective restoration**: versioned, exported-by-capability stores on a host-managed
  volume; restore = new Space seeded from an explicitly selected snapshot (overlayfs lower layers: EROFS/SquashFS).
* **Kernel stays AI-free**; all of the above are disableable and the system boots and works without them.
