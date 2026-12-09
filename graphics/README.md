# Graphics foundation (Milestone 001 scope: smoke test only)

**Verified (TCG, QEMU 8.2.2):** guest kernel binds `virtio_gpudrmfb` (DRM/KMS + fbdev emulation, 1280x800 XRGB8888); the
guest agent draws four colour bands into `/dev/fb0`; the host asks QEMU (QMP `screendump`) for the scanout and verifies the
pixels (`make test-gfx`, code: `aizo-guest-agent/src/gfx.rs`, `aizo-cli/src/gfx.rs`). Nothing is mocked on the host.

Findings worth keeping:
* With `CONFIG_VT=n` (no fbcon) **nothing performs the initial modeset**: QEMU saw a placeholder 640x480 surface and no
  `set_scanout` until userspace issued `FBIOPUT_VSCREENINFO` with `FB_ACTIVATE_FORCE` (an identical mode is otherwise a no-op).
  A real compositor does its own KMS modeset, so this only affects the smoke test.
* virtio-gpu `-display none` still supports QMP `screendump`; no display backend is required (CI-friendly).
* Software rendering only: no `/dev/dri` render node or virgl on this host; 3D acceleration, a compositor and Wayland are deferred.

Next (not done): DRM dumb-buffer client (`/dev/dri/card0`) instead of fbdev; a minimal Wayland compositor (e.g. cage/weston
with pixman renderer) in the rootfs; virtio-input event delivery test; HVF display backend (cocoa/`-display none` + VNC) on macOS.
