# ADR-0008 Spaces: container-level isolation, honest persistence semantics
A Space = cgroup v2 (`memory.max`, `pids.max`, `cpu.max`) + mount/PID/UTS/IPC/net namespaces + size-bounded tmpfs
workspace + explicit export directory. It is **not** a security boundary equal to a VM: Spaces share the guest kernel.
User namespaces are compiled in but unused in M001 (the agent is root inside a single-tenant guest); enabling them for
untrusted code is gated on a security-policy decision (unprivileged userns has a history of kernel LPEs).
Persistence in M001 is "survives Space destruction" (a directory outside the Space's tmpfs inside the guest);
durable storage on a virtio-blk volume is deferred. tmpfs is RAM-backed, the guest has no swap, but the host may swap
QEMU's memory: **no secure-erase claim is made**.
