# R003 guest programs. GUEST = static x86-64 Linux ELF linked at 1 TiB (Darwin reserves the low 4 GiB, and the
# engine maps images at their linked address). Compiled -fpie (RIP-relative, same codegen model as native PIE
# builds) but linked non-PIE at 1 TiB, so no relocation is needed at load time. NATIVE = same source against host libc (Linux or Darwin).
CC ?= cc
OUT ?= out
CFLAGS_COMMON = -O2 -fno-strict-aliasing -msse2
GUEST_FLAGS = $(CFLAGS_COMMON) -static -nostdlib -ffreestanding -fno-builtin -fno-stack-protector -fpie -no-pie \
  -fcf-protection=none -Wl,-Ttext-segment=0x10000000000 -Wl,-z,noexecstack -Wl,--build-id=none
PROGS = bench conformance lklapp
all: $(PROGS:%=$(OUT)/%.elf) $(OUT)/bench.native $(OUT)/conformance.native
guest: $(PROGS:%=$(OUT)/%.elf)
native: $(OUT)/bench.native $(OUT)/conformance.native
$(OUT)/%.elf: %.c rt.h
	@mkdir -p $(OUT)
	$(CC) $(GUEST_FLAGS) -o $@ $<
$(OUT)/%.native: %.c rt.h
	@mkdir -p $(OUT)
	$(CC) $(CFLAGS_COMMON) -DNATIVE -o $@ $<
clean:
	rm -rf $(OUT)
.PHONY: all guest native clean
