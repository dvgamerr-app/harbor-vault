# Install, update and release

## Requirements

- Windows 11 x64. Other versions have not been tested.
- To build: Rust 1.95 or newer with the MSVC build tools.
- To build the installer: the Windows SDK (for `fxc.exe`) and NSIS 3.

## Install

Download `harbor-vault-<version>-setup.exe` from the
[latest release](https://github.com/dvgamerr-app/harbor-vault/releases/latest) and run it. It installs for the current
user in `%LOCALAPPDATA%\Programs\Harbor Vault` and does not need administrator rights.

The installer is not code-signed, so SmartScreen may show a warning the first time.

## Where your data is

| Path                                                   | Contents                                               |
| :----------------------------------------------------- | :----------------------------------------------------- |
| `%LOCALAPPDATA%\Programs\Harbor Vault\harbor.vault`    | The local vault, encrypted                             |
| `%LOCALAPPDATA%\Programs\Harbor Vault\harbor.accounts` | Encrypted copies of the server accounts you signed in to |

A build under `target\` keeps its own files beside that executable, so it does not share a vault with the installed app.

On macOS, which is not supported yet, every build keeps these files in `~/Library/Application Support/Harbor Vault`, so
each user of the Mac has their own vault.

## Back up

Exit the app, including from the tray, and copy `harbor.vault` somewhere safe. You need the same master password to open
the copy. To restore it, exit the app and put the file back. Server accounts sync again after you sign in.

## Update

Installed releases look for a new version when they start. Install it from **Settings → About**. The app accepts an
installer only when its Ed25519 signature matches the key built into the version you are running.

Builds you make yourself do not include the updater.

## Uninstall

Use **Installed apps** in Windows. Vault files are kept; delete the folder yourself if you no longer need them.

## Build the installer

```powershell
powershell -ExecutionPolicy Bypass -File installer/build.ps1
```

The result is `target\release\harbor-vault-<version>-setup.exe`.

## Publish a release

One-time setup: the repository must be public and needs an Actions secret named `UPDATE_SIGNING_KEY`, an Ed25519 private
key in PEM form. Keep a safe copy. If the key changes, installed copies cannot update themselves any more.

1. Change `version` in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock`, and commit.
2. Push a tag with the same version, such as `v0.1.0`.

[release.yml](../.github/workflows/release.yml) then tests, builds, signs and publishes the installer.

To write the release notes first, save a draft release for that tag. The workflow adds the installer to the draft and
publishes it. Do not publish the draft yourself: the release would have no installer. If that happens, turn it back into
a draft and run the workflow again.

## Problems

| What you see                                           | What to do                                                                                       |
| :----------------------------------------------------- | :----------------------------------------------------------------------------------------------- |
| The SSH agent does not start                           | Another agent owns the Windows pipe. Stop and disable the **OpenSSH Authentication Agent** service. |
| `ssh` does not list a key while the vault is locked    | Unlock the vault once after installing, so the app can remember its public keys.                 |
| `Harbor Vault is still running` during setup           | Exit the app from the tray and close browsers connected to it, then try again.                   |
| `Updates are off in this copy`                         | You are running your own build. Install a published release.                                     |
| `CSV column … is not part of the Bitwarden format`     | Export the file from Bitwarden, or rename or remove that column. Nothing was imported.           |
| `A secure HTTPS server address is required`            | Use the full `https://` address of your server, with a certificate Windows trusts.               |
