# Native messaging source

The native-messaging framing, proxy announcement and connection behavior are
ported from Bitwarden Desktop, Copyright Bitwarden Inc., GPL-3.0. The original
license and repository notice are retained in bitwarden-clients-GPL3.txt and
bitwarden-clients-notice.txt in this directory.

Source paths in the user-supplied E:/bitwarden-clients checkout:

- apps/desktop/desktop_native/core/src/ipc/announcement.rs
- apps/desktop/desktop_native/core/src/ipc/server.rs
- apps/desktop/desktop_native/core/src/ipc/client.rs
- apps/desktop/desktop_native/core/src/ipc/mod.rs
- apps/desktop/desktop_native/proxy/src/main.rs
- apps/desktop/src/platform/services/ipc.main.service.ts

The Windows protected DACL, Harbor-specific pipe scope, registration cleanup and
runtime shutdown are native adaptations. checks/native-pipe-result.json records
source hashes used by the compatibility probes. The separate pinned SDK adapter
retains its own upstream license in checks/shared-native-20261208/LICENSE.
