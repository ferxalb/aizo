# AiZO OS build entry point. Every target does real work or fails (AGENTS.md #2).
SHELL := /bin/bash
CARGO := cargo
RT    := runtime
BENCHMARK ?= runtime
PROFILE ?= virtualization/profiles/tcg-min-128.toml
AIZO  := $(RT)/target/release/aizo

.PHONY: doctor fetch configure kernel kernel-debug kernel-baseline kernel-gfx guest-rust rust rootfs initramfs build boot \
        test test-rust test-boot test-isolation test-negative test-gfx test-kernel benchmark report repro-check manifest clean

doctor: rust
	$(AIZO) doctor
fetch:
	scripts/fetch.sh
configure:
	for p in min debug baseline; do scripts/kernel.sh $$p configure; done
kernel:
	scripts/kernel.sh min build
kernel-debug:
	scripts/kernel.sh debug build
kernel-baseline:
	scripts/kernel.sh baseline build
kernel-gfx:
	scripts/kernel.sh gfx build
guest-rust:
	cd $(RT) && $(CARGO) build --release --target x86_64-unknown-linux-musl -p aizo-init -p aizo-guest-agent
rust:
	cd $(RT) && $(CARGO) build --release -p aizo-cli
rootfs: guest-rust
	scripts/rootfs.sh
initramfs:
	scripts/initramfs.sh
manifest:
	scripts/manifest.sh
build: fetch kernel rust rootfs initramfs manifest
boot: rust
	$(AIZO) boot $(PROFILE)
test-rust:
	cd $(RT) && $(CARGO) fmt --check && $(CARGO) clippy --workspace --all-targets -- -D warnings && $(CARGO) test --workspace
test-boot:
	python3 -I -m unittest discover -v -s tests/boot
test-isolation:
	python3 -I -m unittest discover -v -s tests/isolation
test-negative test-gfx:
	python3 -I -m unittest discover -v -s tests/integration
test-kernel:
	python3 -I tests/kernel/test_kernel.py
test: test-rust test-boot test-isolation test-negative test-kernel
ifeq ($(BENCHMARK),gfx)
benchmark:
	python3 benchmarks/scripts/gfx_bench.py
else
benchmark: rust
	python3 benchmarks/scripts/run_benchmarks.py
endif
report:
	python3 benchmarks/scripts/report.py
repro-check:
	scripts/repro-check.sh
clean:
	rm -rf build runtime/target
