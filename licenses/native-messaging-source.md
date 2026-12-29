# Native messaging source

The native-messaging framing, proxy announcement and connection behavior are
ported from Bitwarden Desktop, Copyright Bitwarden Inc., GPL-3.0. The original
license and repository notice are retained in bitwarden-clients-GPL3.txt and
bitwarden-clients-notice.txt in this directory.

Source paths in the bitwarden/clients repository:

- apps/desktop/desktop_native/core/src/ipc/announcement.rs
- apps/desktop/desktop_native/core/src/ipc/server.rs
- apps/desktop/desktop_native/core/src/ipc/client.rs
- apps/desktop/desktop_native/core/src/ipc/mod.rs
- apps/desktop/desktop_native/proxy/src/main.rs
- apps/desktop/src/platform/services/ipc.main.service.ts

The Windows protected DACL, Harbor-specific pipe scope, registration cleanup and
runtime shutdown are native adaptations. The separate pinned SDK adapter
retains its own upstream license in vendor/bitwarden-native-42c8391/LICENSE.

# Translations

The files in assets/locales come from apps/desktop/src/locales in the
bitwarden/clients repository (tag desktop-v2026.11.2), Copyright Bitwarden Inc.
and its translators, GPL-3.0. Harbor Vault keys them by the English text and adds
its own Thai texts.

# Import from other password managers

src/program_import, including the sign-in to 1Password, LastPass and Keeper, is a
Rust adaptation of libs/importer in the bitwarden/clients repository (tag
desktop-v2026.11.2) and of bitwarden/sdk-internal (commit
1de9a6a8fa3a2839601cf5b0789cde2611406f2b), Copyright Bitwarden Inc., GPL-3.0.
