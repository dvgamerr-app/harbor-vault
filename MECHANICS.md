# Source-backed mechanics

## Evidence boundary

The supplied target is E:/bitwarden-clients/apps/desktop/installer.nsh, an 858-byte NSIS text script, not executable machine code (triage ev_2bb6f57250e091ef43e04f4f035a82985bdcd3532f294b9b9ed8de42a8096e5f). No native function address exists for its desktop behavior. The public Rust/TypeScript/Swift source was inspected; this is source analysis, not native decompilation. The first capture maps an Electron source application, not a running original. Styling is independent and runtime parity is unverified.

## Deep-mode attempt — 2026-12-05

- `core_session_show` confirmed Deep mode (`analysis_mode=deep`, `clean_room=false`).
- Awaited `core_target_open` on the supplied original, `E:/bitwarden-clients/apps/desktop/installer.nsh`: target `t_b7e3a1e211e9`, kind `text`, 858 bytes, SHA-256 `b7e3a1e211e99354406c5644b3f7c778860b2a402f7a7897b6057c4bd86c3280`.
- Awaited `native_strings_find`, regex `ssh|passkey|authenticator|timeout|password|counter`: rejected with `target/not_supported`, “A text file (notes, source code or settings) is not native machine code.”
- Awaited `native_function_pseudocode` for `main`: rejected with the same error. `main` was a probe, not a discovered function. No pseudocode or function address was returned, so there are no references to follow.
- A non-hidden file search under `E:/bitwarden-clients` found no `.exe`, `.dll`, `.node`, or `.app` paths. This bounded search does not establish that no installed original exists elsewhere.

| Requested evidence | Status |
|---|---|
| Original main executable | Not supplied; selected target is installer source |
| Native strings and references | Unavailable for this target |
| Decompiled functions and addresses | Unavailable; no addresses inferred from source line numbers |
| New values/formulas recovered by decompilation | None |
| Build changes using newly recovered native rules | Blocked until an original executable/native module is supplied |

Next input: the absolute path to the original desktop executable or packaged app, including its application resources and native modules. For an Electron original, the Electron host executable alone may not contain the SSH/passkey logic. Existing source-backed rules below remain distinguished from independent choices; rebuilding does not establish decompilation or parity.

## Rules read before implementation

| Mechanic | Original source symbol/location | Implementation and differences |
|---|---|---|
| SSH length prefix | desktop_native/ssh_agent/src/server/protocol.rs::frame/read_ssh_string | 4-byte big-endian lengths; malformed/truncated frames rejected |
| SSH messages | protocol.rs constants | failure=5, success=6, request identities=11, answer=12, sign request=13, sign response=14, extension=27 |
| SSH Windows endpoint | server/listener/windows.rs::PIPE_NAME/new | \\.\pipe\openssh-ssh-agent; first instance refuses conflicts; remote pipe clients rejected |
| SSH Unix endpoint | server/listener/unix.rs::get_socket_path | Original uses a home socket and optional override; this implementation uses a private per-UID temporary directory, socket mode 0600, directory 0700, ownership checks, cleanup on normal disable |
| Approvals | src/autofill/services/ssh-agent.service.ts::SSH_VAULT_UNLOCK_REQUEST_TIMEOUT | Original unlock wait=60,000 ms. This build also limits each sign approval to 60 s, always prompts once, expires on any vault state change |
| Approval cache | ssh-agent-setting.ts::SshAgentPromptType | Original always/never/rememberUntilLock. Only always is implemented |
| Locked state | ssh_agent/README.md::Vault lock state behavior | Original retains encrypted keys after first unlock and can list while locked. This build removes all agent keys on lock and rejects signing: deliberate stricter difference |
| Session bind | server/session_bind.rs::SessionBindState::try_update | Verify host signature over session ID; original forwarding bit is sticky, all nonzero values mean forwarded. This build rejects all forwarded binds, verifies Ed25519/RSA-SHA2/P-256/P-384 local binds, checks signing session matches bind, and closes malformed/unsupported binds |
| Key algorithms | ssh_agent/README.md | Original Ed25519, RSA-SHA2, ECDSA. This increment supports only Ed25519 user keys; RSA and ECDSA are supported as host verification algorithms, not user signing keys |
| Passkey Windows registration | windows_plugin_authenticator/src/lib.rs::register/authenticator_state | Requires packaged plugin configuration, COM identity, registration. Backend adapter and package are pending, status must remain unavailable |
| Passkey macOS registration | napi/src/passkey_authenticator_internal/macos.rs::register/get_state | Requires credential-provider entitlement, extension and OS enabled status. Adapter/extension/signing are pending |
| Credential algorithm | Windows register() and libs/common/src/platform/services/fido2/fido2-authenticator.service.ts::generateAuthData/generateSignature | COSE alg -7; P-256 coordinates 32 bytes each; ECDSA SHA-256; output DER signature over authenticatorData || clientDataHash |
| Credential data | fido2-authenticator.service.ts::generateAuthData | SHA-256(RP ID), flags, 4-byte big-endian counter, optional AAGUID and 2-byte credential ID length and canonical COSE public key |
| Counter | fido2-authenticator.service.ts lines 339-340, generateCredential counter=0 | Zero remains zero; positive values increment before assertion. Same in core |
| Attestation identity | Original AAGUID d548826e-79b4-db40-a3d8-11116f7e8349 | Original identity deliberately not copied. Independent core uses anonymous all-zero AAGUID and none attestation |
| Flags | generateAuthData; backup flags in source always set for synced credentials | Local unsynced core sets UP, AT for registration, no UV/backup claim. OS user verification and synced state are not fabricated |

Evidence: SSH protocol ev_b0cb8b1981d6c656f4af9b20e97c2f046774551abdfa01cb65d15661fb11e81d; host verification ev_1fa335585e0373f2dd049b93a747538b44a39b3003dc0142f068a06ca5d18dd0; Windows ev_0c58aa2e6b4f63fad6a837cbf161cea8b6a6d6bda40ba83be60d5d1e2fd00b3a; macOS ev_6f95e359ddb70aca71d3fdf8644fe8bd72134519f998c5334a5bee27af59b784; passkey auth data ev_bfb0059ead3071ed1c767ec8d12dfa688d79203fafff65c5475532ebbf2f2e30; counter ev_b426ca371827299c8205f85e4633420cc772e46cbd99e5852fab2c17c6fef8ac.

## Independent implementation choices (estimated, not source parity)

- Local file format v1: PBKDF2-HMAC-SHA256 600,000 iterations, random 16-byte salt, AES-256-GCM with random 12-byte nonce, fixed authenticated version context. This is not Bitwarden cipher-string or server data compatibility.
- 12-character minimum for new local master password; 32 MiB vault limit.
- 300 s inactivity lock; command-L manual lock. OS lock/suspend integration is pending.
- SSH frame cap 262,144 bytes, 120 s idle timeout, 10 s frame-body timeout; bounded eight-request approval queue.
- Password generator defaults to 24 characters, selectable 16–64; unbiased selection from its displayed implementation alphabet with OS randomness.
- 120 painted frames before screenshot request; capture mode disables the agent and saves no credentials.

## Coverage limits

The self-check proves selected cryptographic and protocol behavior of this implementation. It does not prove OS passkey integration, server compatibility, macOS execution or original UI equivalence. The core's passkey functions currently have only a diagnostic caller. No browser or OS is connected to them.

## Native server account path — 2026-12-05

server.rs implements legacy-compatible accounts/prelogin, identity/connect/token and sync protocol in Rust. Derivation follows libs/legacy-crypto/src/services/default-key-generation.service.ts and legacy-compat-key.service.ts (normalized email salt, account KDF, one-iteration authentication hash and HKDF expand enc/mac). Type-2 fields authenticate IV+ciphertext with HMAC-SHA256 before AES-256-CBC unpadding. Personal per-cipher keys and server revision dates are retained. Independent Bun/Node crypto vectors and native diagnostics verify primitives and sync decode; they do not establish live-server or original-runtime parity. See README.md for current unsupported paths.
