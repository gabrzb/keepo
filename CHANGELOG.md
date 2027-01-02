# Changelog

All notable changes to Keepo are listed here. The format follows Keep a Changelog, and versions follow Semantic Versioning.

## [Unreleased]

### Changed

- **Segurança** (Security) and **Lixeira** (Trash) stay fast with hundreds of entries.
- Moving and importing many entries no longer freezes the window.
- The list of vaults no longer waits for network folders that do not answer.

### Fixed

- Folders imported from KeePassXC no longer carry the name of its root group, such as `Senhas/` (Passwords), and folders from Bitwarden keep names that start with `Root`.
- Preferences that could not be read, for example for lack of permission, are no longer replaced by the defaults.
- On the overview, **Importar CSV** (Import CSV) cannot be pressed again while a file is being read.
- Changing the vault password while the computer locks no longer clears what was typed on the login screen.

## [0.2.0] - 2026-12-27

### Changed

- New vault passwords must take many more guesses: a name with a year and a symbol, like `Joaopedro2015@`, is now refused. Existing vaults open as before.
- The real length of passwords is hidden by default. Whoever already has saved preferences keeps their choice, in **Preferências** (Preferences).
- Keepo answers faster in large vaults and while a vault password is typed.

### Fixed

- A draft is no longer lost when the vault locks after another program, such as a sync client, changed the file. It is added beside those changes or, if the file is out of reach, recovered at the next unlock while Keepo stays open.
- Closing Keepo warns before dropping a draft that could not be saved.
- A new entry with only the username filled in counts as unsaved work.

## [0.1.1] - 2026-12-25

### Fixed

- On Windows, `keepo.exe` shows Keepo's icon.
- On Windows, uninstalling no longer takes a read-only `keepo.exe` for an open Keepo.
- On Linux, the `.deb` installs the icon under its real size.

## [0.1.0] - 2026-12-25

### Added

- Passwords, notes and Wi-Fi networks in one encrypted file, wherever you choose to keep it, with no account and no server.
- An overview that shows entries as lock pins, as many as fit, starting with the passwords that need attention.
- Folders and search.
- Two-factor (TOTP) codes from a site's key or `otpauth://` link.
- A generator for passwords of 8 to 64 characters, or of 4 to 9 Portuguese words.
- Warnings for passwords that are very common, short, repeated, weak or more than a year old, checked on your device.
- The last 10 passwords of each entry, and a trash that keeps deleted entries for 30 days.
- Backups to another folder, on demand or daily. Automatic backups are off by default, and Android has none.
- CSV import from Chrome, Firefox, Safari, Bitwarden and KeePassXC.
- Preferences for theme, text size, reduced motion, list order, the page to open first and, on a computer, starting at log in.
- A vault protected with Argon2id and XChaCha20-Poly1305, with an optional key file and a manifest that detects altered, removed or added entries.
- Automatic locking, clipboard clearing and a wait after repeated wrong passwords.
- Installers for Linux (`.deb` and AppImage), Windows and macOS (Apple Silicon), and an APK for Android 8 or newer (arm64).
- Released under the Apache License 2.0.
