# Pinned native Bitwarden SDK adapter

Upstream sdk-internal revision 42c83915711d555a032d577a8f6b05f1efafde8a, matching SDK 0.2.0-main.1277.

Native-only FFI gating and transport/Noise exports are recorded in source-diff.json.
Encryption, fragmentation and peer method bodies remain upstream. The threading
shim delegates published threading 4 types and retains the pinned native spawn
wrapper. Original source/license and attribution remain in this workspace.
The plaintext test-support feature is not enabled by Harbor Vault.
