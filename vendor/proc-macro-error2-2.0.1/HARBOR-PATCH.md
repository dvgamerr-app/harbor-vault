# Rust compatibility patch

Source: crates.io proc-macro-error2 2.0.1, MIT OR Apache-2.0.
Original sources, tests, manifests and licenses are retained.

Only `src/lib.rs` changes: `extern crate proc_macro` becomes public because
the existing `__export` module publicly re-exports it. This fixes Rust E0365
without suppressing the future-incompatibility lint or changing macro behavior.
The dependency is pulled through GPUI 0.2.2 → stacksafe 0.1.4 → stacksafe-macro.

Upstream: https://docs.rs/crate/proc-macro-error2/2.0.1/source/src/lib.rs
Compiler issue: https://github.com/rust-lang/rust/issues/127909
