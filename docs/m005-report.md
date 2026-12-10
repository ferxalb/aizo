# Milestone 005 — Native macOS Host Application (`AiZO.app`) Status & Handoff

**Status:** In progress (paused at user request to finish in another environment).  
**Host observed so far:** `Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz`, macOS 26.7.1 (`Darwin 25.6.0`, `x86_64`), `kern.hv_support = 1`.

## 1. What is implemented

- **Host binary (`runtime/crates/aizo-host`, binary `aizo-app` → `AiZO.app/Contents/MacOS/AiZO`):**
  - Reuses `aizo-runtime` for config validation, accelerator resolution, readiness protocol, QMP, and graceful shutdown.
  - Adds bundle layout discovery (`bundle.rs`), outside-bundle state/log paths (`~/Library/Application Support/AiZO`, `~/Library/Logs/AiZO`, or `AIZO_STATE_DIR`), self-contained SHA-256 + `manifest.json` verification (`sha256.rs`, `manifest.rs`), native CoreFoundation alerts and single-instance `flock` (`sys.rs`), `--reaper` watchdog + stale run-dir cleanup (`launch.rs`), explicit `Accelerated` (HVF) vs `CompatTcg` mode (`app.rs`), and headless `--smoke` acceptance mode with `ps` resource sampling (`smoke.rs`, `metrics.rs`).
- **Runtime additions (`runtime/crates/aizo-runtime`):**
  - Additive, default-off `DisplayBackend` (`none` | `cocoa`), `[display]` (`backend`, `width`, `height`, `input`), and `vm.firmware_dir` (`-L <dir>`). Headless CLI behavior is unchanged.
- **Packaging, build & CI:**
  - Pinned upstream QEMU `11.1.4` and static dependencies (`glib 2.90.2`, `pixman 0.46.4`, `pcre2 10.49`, `libffi 3.8.3`, `proxy-libintl 0.5`) in `versions.env`.
  - Scripts: `scripts/qemu-macos.sh`, `scripts/app-assemble.sh`, `scripts/app-sign.sh`, `scripts/app-verify.sh`, `scripts/app-dmg.sh`, `scripts/app-notarize.sh`, `scripts/app-smoke.sh`, `scripts/guest-manifest.sh`.
  - Bundle metadata & tools: `packaging/macos/{Info.plist.in,Display-Info.plist.in,AiZO.entitlements,Display.entitlements,make_manifest.py,make_icon.py}`.
  - CI workflow: `.github/workflows/app.yml` (Linux guest build + `macos-15-intel` app assembly, verify, TCG smoke, DMG).
  - Docs: `docs/adr/0017-native-macos-host-app.md`, `docs/redistribution.md`, `docs/build.md`.

## 2. What was verified before stopping

- `make test-rust`: `cargo fmt --check`, `cargo clippy ... -- -D warnings`, and **61 Rust unit tests passed** (0 failed).
- `make test-app`: **4 passed** (`ManifestIntegrity`), **3 skipped** (`AssembledBundle`, no `build/macos/AiZO.app` yet).
- `packaging/macos/make_icon.py`: `.icns` generation succeeded.
- `scripts/guest-manifest.sh`: `artifacts/GUEST.sha256` generated for `bzImage-min` and `initramfs-gfx.cpio.zst`.

## 3. Remaining steps in the target environment

1. Build QEMU & static dependencies:

   ```sh
   make app-qemu
   ```

   *(If `build/macos/deps` has partial state from the interrupted run, `rm -rf build/macos` for a clean build.)*
2. Assemble, verify, smoke-test (HVF), and package DMG:

   ```sh
   make app
   make app-verify
   make app-smoke
   make app-dmg
   make test-app
   ```

3. Interactive check on the Intel Mac:
   - Open `build/macos/AiZO.app` (or install from `build/macos/AiZO-0.1.0.dmg`), verify the graphical desktop renders, keyboard/pointer input works, and closing/quitting leaves no `qemu-system-x86_64` or `AiZO` processes behind.
4. Optional distribution signing & notarization (requires Apple Developer ID & notary credentials):

   ```sh
   export AIZO_SIGN_IDENTITY="Developer ID Application: ..."
   make app app-verify app-dmg app-notarize
   ```

5. Update this report and `HISTORY_TRACKER.md` with the measured HVF boot/desktop/resource numbers from `benchmarks/results/m005-app-smoke.jsonl`.
