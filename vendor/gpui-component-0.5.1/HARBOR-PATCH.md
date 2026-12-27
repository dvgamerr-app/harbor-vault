# Harbor private copy patch

Source: crates.io gpui-component 0.5.1, Apache-2.0; original license retained.

`TextView` gains `on_copy`, which receives the selected text instead of the
clipboard. Upstream writes the selection to the clipboard itself, so text copied
from a secure note could reach clipboard history before Harbor replaced it.
Views without `on_copy` behave as before.

Text inputs gain the global `input::CopyHook`, which takes what they copy or cut
for the same reason. Without the global they behave as before.

Only `src/text/text_view.rs` and `src/input/state.rs` differ from the original
package, besides one `allow(warnings)` in `src/lib.rs` for warnings that Cargo
hides in registry packages.
