<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-dark.svg">
    <img src="assets/logo/logo-light.svg" alt="Keepo" width="400">
  </picture>
</h1>

<p align="center">
  <img src="assets/screenshots/passwords.png" alt="Keepo's password list, grouped by folder, with warnings for repeated and very common passwords, beside an open entry drawn as a key" width="800">
</p>

<p align="center"><strong>Passwords, notes and Wi-Fi networks in one encrypted file.</strong></p>

<p align="center">
  <a href="https://github.com/gabrzb/keepo/actions/workflows/ci.yml"><img src="https://github.com/gabrzb/keepo/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/gabrzb/keepo/releases/latest"><img src="https://img.shields.io/github/v/release/gabrzb/keepo" alt="Latest release"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-2024-orange" alt="Rust 2024 edition"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/gabrzb/keepo" alt="License"></a>
</p>

Keepo is a password manager that works offline, for Linux, Windows, macOS and Android. Your vault is a file that stays wherever you choose to keep it, with no account and no server. The interface is in Brazilian Portuguese only. Keepo has had no external audit.

> [!WARNING]
> There is no password recovery. If you forget the vault password, or lose the key file when the vault requires one, you lose access to everything, including the backups.

## A quick tour

| Unlocking | Generator | Security |
| --- | --- | --- |
| ![Unlock screen, with a key that pushes one more lock pin for each character typed](assets/screenshots/login.png) | ![Generator, with a safe dial that has one mark for each character](assets/screenshots/generator.png) | ![Security screen, where entries with the same password hang from one key](assets/screenshots/security.png) |

## Highlights

- **Everything in one place.** Passwords, notes and Wi-Fi networks, with folders, search and two-factor (TOTP) codes.
- **Warnings that help.** Points out passwords that are very common, short, repeated, weak or more than a year old. The check runs on your device.
- **A generator for both tastes.** Passwords of 8 to 64 characters, or of 4 to 9 Portuguese words.
- **Room for mistakes.** Keeps the last 10 passwords of each entry, deleted entries for 30 days, and backups in another folder if you want them.
- **Easy to move in.** Reads CSV files from Chrome, Firefox, Safari, Bitwarden and KeePassXC.
- **Careful with secrets.** Argon2id and XChaCha20-Poly1305, an optional key file, and a vault that locks by itself.

## Install

Download the file for your system from the [Releases](../../releases) page:

| System | File |
| --- | --- |
| Linux | `.deb` or `.AppImage`, x86_64 |
| Windows 10 or newer | `-setup.exe`, 64-bit |
| macOS 13 or newer | `.dmg`, Apple Silicon |
| Android 8 or newer | `.apk`, arm64 |

The Windows and macOS packages have no paid certificate, so the system asks before opening them. [Installing Keepo](docs/INSTALL.md) explains what to do on each system, how to check a download and how to build from source.

> [!CAUTION]
> On Android, update by installing the new APK over the old one. **Never uninstall first:** uninstalling deletes the vault.

## Getting started

1. Create a vault with a strong password: 12 or more characters of every kind, or four or more unrelated words.
2. To bring your passwords, export a CSV from the other program and click **Importar CSV** (Import CSV) on the **Todos os registros** (All entries) page. Delete the CSV afterwards, because it holds everything unprotected.
3. Under **Backup**, choose a folder, preferably on another disk.

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New entry |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save the entry being edited |
| `Ctrl+L` | Lock the vault |

On macOS, use `Cmd` instead of `Ctrl`.

## Learn more

- **[User guide](docs/GUIDE.md)**: every feature, where files are stored and how backups work.
- **[Installing Keepo](docs/INSTALL.md)**: each system in detail, checking a download and building from source.
- **[Security](docs/SECURITY.md)**: how the vault is protected, and what Keepo cannot protect against.
- **[Development](docs/DEVELOPMENT.md)**: how the code is organized, and the checks it must pass.
- **[Changelog](CHANGELOG.md)**: what changed in each version.

## Credits

- Icons: [Phosphor Icons](https://phosphoricons.com), [MIT license](assets/icons/LICENSE)
- Font: Atkinson Hyperlegible Next, [SIL Open Font License 1.1](assets/fonts/OFL.txt)
- Portuguese words of the generator: BIP 39 list, [MIT license](assets/words/LICENSE)
- Common Portuguese passwords: a [list](assets/words/common-pt.txt) written for Keepo, under its own license

Each release also has a `THIRD-PARTY-LICENSES.txt` with the licenses of the code and assets in the packages, written by [`packaging/licenses.sh`](packaging/licenses.sh).

## License

Copyright 2026 gabrzb. Keepo's code is released under the [Apache License 2.0](LICENSE). The icons, font and word list keep the licenses listed under [Credits](#credits).
