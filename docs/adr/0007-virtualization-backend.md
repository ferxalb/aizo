# ADR-0007 QEMU first; pc machine; virtio-serial control channel
**QEMU** is the reference backend because it provides HVF (Intel macOS), KVM, TCG and WHPX with one device model, so
the same kernel/initramfs run everywhere. **Machine `pc`** (i440FX + SeaBIOS direct kernel boot) rather than `q35`/
`microvm`: virtio-PCI is required by the spec (microvm = virtio-mmio only) and `pc` is lighter than `q35`; revisit
with measurements. **Control channel: virtio-serial** (`virtserialport` named `org.aizo.agent.0` backed by a unix
socket) works identically on every backend and QEMU build. **vsock** is compiled into the kernel but not used:
QEMU's `vhost-vsock-pci` needs host kernel vhost (Linux only; absent on macOS/HVF), so vsock must be evaluated
per backend (Apple Virtualization.framework and Hyper-V provide their own). **Accelerator policy:** explicit; never
silently degrade to TCG. **Network:** `-nic none` by default; opt-in `-netdev user,restrict=on`.
