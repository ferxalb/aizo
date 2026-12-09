# ADR-0009 PID 1: BusyBox baseline, aizo-init selectable
BusyBox init remains the default reference. `aizo-init` (Rust) is selected with `rdinit=/sbin/aizo-init`
(`init = "aizo"` in a profile). It is not made default until equivalent behaviour is *tested*: both are exercised by
the same boot, isolation and crash-recovery tests (`tests/`). aizo-init: mounts the essential filesystems; blocks
signals and consumes them through a `signalfd` (SIGCHLD reap-all loop; USR2/PWR poweroff, USR1 halt, TERM/INT reboot,
BusyBox-compatible); supervises the agent with exponential backoff and gives up after 5 failures in 30 s (system stays
up, degraded; logic in `policy.rs`, unit-tested); shutdown = SIGTERM all → 2 s grace → SIGKILL → sync → `reboot(2)`.
Known gap: no per-service dependency graph or readiness notification beyond the agent; deliberately minimal.
