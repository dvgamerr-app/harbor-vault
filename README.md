<div align="center">

<img src="assets/app/icon.svg" width="72" alt="Harbor Vault logo" />

# Harbor Vault

**A native Windows desktop client for your Bitwarden or Vaultwarden account, written in Rust.**

One program for passwords, one-time codes and SSH keys. No Electron, no WebView,
and a separate offline vault if you do not want an account at all.

[![Stars](https://img.shields.io/github/stars/dvgamerr-app/harbor-vault?style=for-the-badge&color=175ddc)](https://github.com/dvgamerr-app/harbor-vault/stargazers)
[![Release](https://img.shields.io/github/v/release/dvgamerr-app/harbor-vault?style=for-the-badge&color=175ddc)](https://github.com/dvgamerr-app/harbor-vault/releases)
[![Licence](https://img.shields.io/badge/licence-GPL--3.0-175ddc?style=for-the-badge)](LICENSE)
[![Platform](https://img.shields.io/badge/windows-x64-175ddc?style=for-the-badge)](docs/install.md)

[Website](https://dvgamerr.app/harbor-vault/) · [Quick start](#quick-start) · [Install guide](docs/install.md) · [ภาษาไทย](README.th.md)

<img src="docs/screenshots/vault.png" width="270" alt="Vault list with an open login showing its password and verification code" />
<img src="docs/screenshots/ssh-approval.png" width="270" alt="Prompt asking to approve an SSH sign-in" />
<img src="docs/screenshots/generator.png" width="270" alt="Password generator with length and character options" />

**⭐ If you want a native client for your vault to exist, star the repo. It helps other people find it.**

</div>

> [!WARNING]
> Harbor Vault is early software and has had no independent security audit. Keep a backup, and keep an
> official Bitwarden client at hand. See [what has been tested](#what-has-been-tested).

## Why

- **Native, not a browser in a window.** The interface is drawn on the GPU with [GPUI](https://www.gpui.rs/).
- **Keep your server.** Sign in to Bitwarden US or EU, or your own Vaultwarden over HTTPS.
- **Or use no server.** The local vault is one encrypted file on your computer.
- **SSH keys stay in the vault.** `ssh` and `git` ask Harbor Vault to sign, and you decide which servers to allow.

## Features

|     | Feature                | What you get                                                                                                              |
| :-: | :--------------------- | :------------------------------------------------------------------------------------------------------------------------ |
| 🔑  | **Every common item**  | Logins, cards, identities, secure notes in Markdown and SSH keys, with custom fields, folders, favourites and an archive. |
| ⏱️  | **One-time codes**     | Verification codes next to the password they belong to, worked out offline. Set up from a picture of the QR code. |
| 🖥️  | **SSH agent**          | Ed25519, RSA and ECDSA keys through the standard Windows OpenSSH pipe. Requests expire after 60 seconds.                    |
| 🎲  | **Generator**          | Passwords of 5–128 characters, passphrases of 3–20 words, usernames and a history.                                        |
| ⌨️  | **Keyboard first**     | Type in the search, then Enter opens the first result and Ctrl+P copies its password. F1 lists every shortcut. Ctrl+Alt+H can open the app from any program (off until you turn it on). |
| 🩺  | **Password health**    | Lists weak and reused passwords, found on your computer. On request, checks Have I Been Pwned without sending the password.  |
| 📦  | **Import and export**  | Import from Bitwarden and more than 60 other formats, such as Chrome, KeePass and 1Password, or sign in to 1Password, LastPass or Keeper and import directly. Export `.json`, `.csv`, password-protected `.json` and `.zip` with attachments. |
| ✉️  | **Send**               | Share text or a file by link from a server account.                                                                       |
| 👥  | **Organizations**      | Collections, permissions and policies from your server.                                                                   |
| 🎨  | **Appearance**         | Light and dark themes, zoom, always on top and 64 languages. Texts without a translation stay in English.                 |
| 📴  | **Offline unlock**     | Open the last synced copy of a server vault without a connection. Changes need a connection.                              |
| 💾  | **Automatic backup**   | A local vault keeps an encrypted copy per day for the last 14 days, in a folder you choose.                                |
| 🔒  | **Careful by default** | Locks after 5 idle minutes, clears copied secrets after 5 minutes and keeps them out of clipboard history.         |

<details>
<summary><b>More screenshots</b></summary>

<br />

![Vault](docs/screenshots/vault.png)
![New login](docs/screenshots/add-login.png)
![Import data](docs/screenshots/settings.png)
![Unlock](docs/screenshots/unlock.png)

Screenshots use made-up data.

</details>

## Quick start

1. Download `harbor-vault-<version>-setup.exe` from the [latest release](https://github.com/dvgamerr-app/harbor-vault/releases/latest).
2. Run it. It installs for your user only and needs no administrator rights. The installer is not code-signed,
   so Windows SmartScreen may warn you: choose **More info**, then **Run anyway**.
3. Choose **Local vault** and set a master password of at least 12 characters, or **Server account** and sign in.

> [!IMPORTANT]
> A master password cannot be recovered. A local vault lives beside the app, at
> `%LOCALAPPDATA%\Programs\Harbor Vault\harbor.vault`. The daily backups are beside it, so choose a folder on another
> drive in **Settings → Security** to be safe when this one fails.

Or build it yourself with Rust 1.95 or newer and the MSVC build tools:

```powershell
git clone https://github.com/dvgamerr-app/harbor-vault.git
cd harbor-vault
cargo run --bin harbor-vault
```

The [install guide](docs/install.md) covers updates, backups, building the installer and common problems.

## Use it with SSH

Add an SSH key to the vault, turn on the SSH agent in **Settings**, then check that Windows can see it:

```powershell
ssh-add -L
```

From then on `ssh` and `git` over SSH ask Harbor Vault, and you choose **Approve** or **Decline**. **Settings** decides
whether it asks every time, never, or once per key and server until the vault locks. Agent forwarding (`ssh -A`) works,
and the request says when it came through a forwarded agent.

## What has been tested

| Area                                                    | State                                                               |
| :------------------------------------------------------ | :------------------------------------------------------------------ |
| Local vault, generator, SSH agent with Windows OpenSSH  | Tested on Windows 11                                                |
| Sign-in, sync, editing and organizations                | Tested against a local Vaultwarden 1.38.0                           |
| Bitwarden cloud, single sign-on, Windows Hello          | Implemented, not yet tested against the real service or hardware    |
| Duo two-step login, log in with passkey (Windows)       | Implemented, not yet tested against a real Duo account or passkey   |
| Import from other password managers                     | Checked with test data, not with exports from the real apps         |
| Import by signing in to 1Password, LastPass or Keeper   | Checked with sample data and pretend servers, not a real account    |
| Website passkeys                                        | Not in the installer; Windows test package only                     |
| macOS and Linux                                         | Not supported yet; the code has not been run there                  |

## How it fits together

```text
 GPUI window ──► vault core ──► harbor.vault          local vault, AES-256-GCM
      │              │
      │              ├───────► harbor.accounts/       encrypted copy of a server vault
      │              └───────► Bitwarden / Vaultwarden over HTTPS
      │
      └─ approve ◄── SSH agent ◄── ssh, git
```

Rust, GPUI and Bitwarden's own cryptography crates. A local vault's key comes from your master password with
PBKDF2-SHA256 at 600,000 rounds.

## Documentation

- [Install, update, back up and release](docs/install.md)
- [Requirements and design](docs/0-index.md) (Thai)
- [Verification notes](VERIFICATION.md) and [development log](docs/development-log.md)

## Develop

```powershell
cargo fmt --check
cargo clippy --locked --all-targets
cargo test --locked
```

## Support the project

- ⭐ [Star the repo](https://github.com/dvgamerr-app/harbor-vault/stargazers)
- 🐛 [Open an issue](https://github.com/dvgamerr-app/harbor-vault/issues). Never paste a real password, key or export.
- 💙 [Sponsor](https://github.com/sponsors/dvgamerr)

## Licence

[GPL-3.0](LICENSE). Parts are ported from Bitwarden's GPL-3.0 clients; see [licenses](licenses). Harbor Vault is an
independent project. It is not affiliated with or endorsed by Bitwarden, Inc. or the Vaultwarden project.
