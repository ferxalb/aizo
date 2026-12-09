# ADR 0012 — Graphics reference architecture (provisional)
Status: provisional (M002). Decision: Profile A — native Rust shell on raw DRM/KMS + evdev with a software rasteriser, shipped as a gfx overlay;
the `min` kernel is unchanged (already has DRM/virtio-gpu/evdev). Evidence: `docs/m002-report.md` (TCG, 5 runs, preliminary).
Why: only profile built and measured; ≈0.4 MB (Pulse) + 1.8–8.8 MB (shell) RSS; no C++/Mesa dependency; fits minimal-dependency rule.
Not evaluated: B (labwc/wlroots: no Buildroot labwc, wlroots needs EGL/GLES/GBM) and C (Smithay). Revisit when Wayland app compatibility is required.
Security: no host dirs/disks exposed; shell shutdown = kill(1,SIGUSR2) to guest init; services restricted to fixed sbin paths.
