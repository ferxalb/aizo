# AiZO OS build entry point. Every target does real work or fails (AGENTS.md #2).
SHELL := /bin/bash
CARGO := cargo
RT    := runtime
BENCHMARK ?= runtime
SMOKE_ARGS ?=
PROFILE ?= virtualization/profiles/tcg-min-128.toml
AIZO  := $(RT)/target/release/aizo
AIZO_DEV := $(RT)/target/debug/aizo
HOST_OS := $(shell uname -s)
HOST_RUST_PKGS := -p aizo-host -p aizo-cli -p aizo-runtime -p aizo-protocol -p aizo-telemetry -p aizo-resource -p aizo-ui

.PHONY: doctor fetch configure kernel kernel-debug kernel-baseline kernel-gfx guest-rust rust rust-dev rootfs initramfs build boot desktop \
        guest-gfx-rust initramfs-gfx app-qemu app app-verify app-smoke app-dmg app-notarize app-all guest-manifest test-app \
        test test-rust test-boot test-isolation test-negative test-gfx test-kernel benchmark report repro-check manifest clean

doctor: rust-dev
	$(AIZO_DEV) doctor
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
	@if command -v rustup >/dev/null 2>&1 && ! rustup target list --installed | grep -qx x86_64-unknown-linux-musl; then \
		echo "missing Rust target x86_64-unknown-linux-musl; run: rustup target add x86_64-unknown-linux-musl" >&2; \
		exit 1; \
	fi
	cd $(RT) && $(CARGO) build --release --target x86_64-unknown-linux-musl -p aizo-init -p aizo-guest-agent
rust-dev:
	cd $(RT) && $(CARGO) build -p aizo-cli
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
desktop:
	scripts/desktop.sh
test-rust:
ifeq ($(HOST_OS),Linux)
	cd $(RT) && $(CARGO) fmt --check && $(CARGO) clippy --workspace --all-targets -- -D warnings && $(CARGO) test --workspace
else
	cd $(RT) && $(CARGO) fmt --check && $(CARGO) clippy $(HOST_RUST_PKGS) --all-targets -- -D warnings && $(CARGO) test $(HOST_RUST_PKGS)
	@if command -v rustup >/dev/null 2>&1 && rustup target list --installed | grep -qx x86_64-unknown-linux-musl; then \
		cd $(RT) && $(CARGO) clippy --target x86_64-unknown-linux-musl --workspace --all-targets -- -D warnings; \
	fi
endif
test-boot:
	python3 -I -m unittest discover -v -s tests/boot
test-isolation:
	python3 -I -m unittest discover -v -s tests/isolation
test-negative test-gfx:
	python3 -I -m unittest discover -v -s tests/integration
test-kernel:
	python3 -I tests/kernel/test_kernel.py
# ---- macOS application (M005): guest is built on Linux (make build + scripts/initramfs-gfx.sh), the app on macOS ----
guest-gfx-rust: guest-rust
	cd $(RT) && $(CARGO) build --release --target x86_64-unknown-linux-musl -p aizo-shell -p aizo-pulse
initramfs-gfx: guest-gfx-rust
	scripts/initramfs-gfx.sh
guest-manifest:
	scripts/guest-manifest.sh
app-qemu:
	scripts/qemu-macos.sh
app:
	scripts/app-assemble.sh
app-verify:
	scripts/app-verify.sh
app-smoke:
	scripts/app-smoke.sh $(SMOKE_ARGS)
app-dmg:
	scripts/app-dmg.sh
app-notarize:
	scripts/app-notarize.sh $$(ls -t build/macos/AiZO-*.dmg | head -1)
app-all: guest-gfx-rust initramfs-gfx app-qemu app app-verify app-smoke app-dmg
test-app:
	python3 -I -m unittest discover -v -s tests/app
test: test-rust test-boot test-isolation test-negative test-kernel test-app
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
