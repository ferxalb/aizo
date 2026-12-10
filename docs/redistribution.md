# Redistribution review — AiZO.app (M005)

*Engineering review, not legal advice. Have counsel confirm before a public release.*

## What the DMG contains and under which terms

| Component | Where in the bundle | License | Obligation we meet |
| --- | --- | --- | --- |
| AiZO (runtime, host, guest binaries) | `MacOS/AiZO`, initramfs | GPL-2.0-only | License text in `Resources/legal`, source = repository |
| Linux 6.18.x (unmodified upstream + `kernel/configs`) | `Resources/guest/bzImage` | GPL-2.0 + Linux-syscall-note | Written offer + pinned upstream URL/sha256 + config in repo (`WRITTEN-OFFER.txt`) |
| BusyBox, musl, Buildroot packages | inside initramfs | GPL-2.0 / MIT / per package | Same offer; inventories `docs/licenses/buildroot-target-manifest.csv` |
| QEMU 11.1.4 (unmodified upstream) | `Helpers/AiZO Display.app/.../qemu-system-x86_64` | GPL-2.0-or-later (plus LGPL/BSD/MIT parts) | `COPYING`, `COPYING.LIB` shipped; pinned tarball URL + sha256 in `BUNDLED-SOURCES.txt`; exact build recipe `scripts/qemu-macos.sh` |
| SeaBIOS `bios-256k.bin`, QEMU option ROMs `linuxboot_dma.bin`, `kvmvapic.bin` | `Resources/qemu/share/qemu` | LGPL-3.0-or-later (SeaBIOS), GPL-2.0-or-later (option ROMs) | Sources are inside the pinned QEMU tarball (`roms/seabios`, `pc-bios/optionrom`) |
| glib 2.90.2 (static) | linked into QEMU | LGPL-2.1-or-later | Linked into a GPL-2.0 program that ships complete source/offer; text shipped. See note 1 |
| pixman 0.46.4 (static) | linked into QEMU | MIT | Notice shipped |
| PCRE2 10.49 (static) | linked into QEMU | BSD-3-Clause (+ PCRE2 exemption) | Notice shipped |
| libffi 3.8.3 (static) | linked into QEMU | MIT | Notice shipped |
| Rust std + serde, serde_json, toml, libc | statically in Rust binaries | MIT/Apache-2.0 (+Unicode-3.0) | `docs/licenses/rust-crates.csv` |
| OpenMono, Inter | initramfs `/usr/share/fonts/aizo` | SIL OFL 1.1 | OFL texts shipped next to the fonts and in `Resources/legal` |

Apple system libraries/frameworks (`/usr/lib`, `/System/Library`) are linked dynamically from the OS and not redistributed.

## Notes and open items

1. **LGPL static linking.** LGPL-2.1 §3 lets a library copy be used under GPL terms, and QEMU is GPL-2.0, so the combined
   work is distributed under the GPL with source. The recipe to relink with a modified glib is the shipped script. Counsel
   should confirm this reading; the alternative is shipping glib as a replaceable `.dylib`.
2. **Written offer.** `WRITTEN-OFFER.txt` promises 3-year physical-media delivery; someone must own that mailbox before the
   first public release. All sources are also pinned by URL + sha256.
3. **Mac App Store.** Not a target: GPL conflicts with App Store terms. Distribution is Developer ID + notarization.
4. **Trademarks.** "QEMU" appears in the window title and process; permitted nominative use, not a rebrand. "Apple",
   "macOS", "Hypervisor.framework" are Apple marks.
5. **Encryption/export.** AiZO adds no cryptography (SHA-256 for integrity only); QEMU is built without gnutls/gcrypt/nettle.
6. **Not yet done:** SPDX SBOM, a per-file license scan of the bundle, and a transitive notice audit of the Rust crates
   for binary distribution (carried over from M001).
