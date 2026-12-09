# ADR-0006 Rust-for-Linux (CONFIG_RUST) deferred
rustc 1.97.0 ≥ the 6.18 minimum (1.78.0), but `bindgen` and `rust-src` are absent here (`make rustavailable`, see
`docs/research/rustavailable.txt`). Boot does not depend on it. Revisit when the build image provides them; adding it
means a pinned `rust-src` + `bindgen-cli` in `make doctor` and a separate `-rust` profile first, never the default.
