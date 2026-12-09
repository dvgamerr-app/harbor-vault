# Harbor compatibility patch

Source: crates.io zxcvbn 3.1.1, MIT; original license and dictionaries retained.

`zxcvbn` still scores the first 100 Rust characters, preserving SDK behavior.
`zxcvbn_256` uses a 256-character bound and JavaScript-compatible repeat/date
matching. Repeat matching excludes CR/LF/U+2028/U+2029; date separators
use ECMAScript whitespace, including BOM and excluding NEL. Recursive repeat
analysis keeps that mode. Sequence matching uses JavaScript's distinct unset/zero
delta, whole-token ASCII classification and restored UTF-16 surrogate ordinals.
The original API retains native regex and sequence behavior.

Harbor's registration wrapper maps UTF-16 code units before calling this entry
point. Scoring formulas and dictionaries are unchanged. Only `src/lib.rs` and
`src/matching/mod.rs` differ from the original package; source differential and
original-SDK compatibility results are recorded under `checks`.
