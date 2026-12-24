# macOS

> **Never run.** The macOS code was written on Windows. The Rust part was type-checked for `aarch64-apple-darwin`. The
> Swift extension and `installer/macos/build.sh` have not been compiled or run. Expect to fix things first.

## What is there

| Part | File |
| --- | --- |
| The vault window shrinks into the bottom right corner while a request waits, without its three title bar buttons | `src/window_placement_macos.rs` |
| The socket that answers passkey requests, and the list of passkeys macOS offers | `src/passkey_provider/macos.rs` |
| The AutoFill extension that macOS starts for a website | `installer/macos/CredentialProviderViewController.swift` |
| Building and signing the application with the extension | `installer/macos/build.sh` |

There is no menu bar icon, installer, notarization or automatic update for macOS.

## You need

- A Mac with macOS 14 or later, Xcode, and Rust.
- An Apple developer team that can sign the AutoFill Credential Provider capability. Expect to need a paid membership.
- In the Apple developer account:
  - The App IDs `app.dvgamerr.harbor-vault` and `app.dvgamerr.harbor-vault.autofill`, both with **AutoFill Credential
    Provider** and **App Groups**.
  - A macOS development provisioning profile for each App ID that includes this Mac.

## Try the application first

The window and the vault need no signing:

```bash
cargo run --bin harbor-vault
```

Check that a local vault can be created, locked and unlocked. Then enable the SSH agent and ask it to sign something. The
window should move to the bottom right corner without title bar buttons. After Approve or Decline it should return to its
old size and place. Repeat with the window minimized, hidden (<kbd>Cmd</kbd>+<kbd>H</kbd>) and in full screen, where it
keeps its size.

## Build with passkeys

```bash
export HARBOR_VAULT_TEAM_ID=ABCDE12345
export APP_PROFILE=~/Downloads/harbor-vault.provisionprofile
export EXTENSION_PROFILE=~/Downloads/harbor-vault-autofill.provisionprofile
installer/macos/build.sh
cp -R "target/macos/Harbor Vault.app" /Applications/
open "/Applications/Harbor Vault.app"
```

Turn Harbor Vault on in System Settings, under General, AutoFill & Passwords. Then quit and reopen the application, so
that it gives macOS its list of passkeys.

## Test passkeys

Use <https://webauthn.io> in Safari:

1. Register, choose Harbor Vault, approve. The website should report success.
2. Authenticate with the same name.
3. Quit Harbor Vault, then authenticate. The application should open, ask to unlock, and then ask for approval.
4. Decline, and separately close the window of macOS while the application asks. Both should end the request on both sides.
5. Turn on master password reprompt for a server login with a passkey. Signing in should also ask for Touch ID.

## When it fails

- The application prints its errors to the terminal: run
  `"/Applications/Harbor Vault.app/Contents/MacOS/harbor-vault"`.
- `log stream --predicate 'process == "autofill"'` shows the extension.
- `pluginkit -m -p com.apple.authentication-services-credential-provider-ui` lists the extensions macOS knows.
- "Refused a program that is not the extension" means the extension was signed by another team than
  `HARBOR_VAULT_TEAM_ID`.
