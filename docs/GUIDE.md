# Keepo user guide

What Keepo does, section by section. For a quick look, start with the [README](../README.md).

- [First steps](#first-steps)
- [Features](#features)
- [Shortcuts](#shortcuts)
- [Files and backups](#files-and-backups)
- [Vaults from Lacre](#vaults-from-lacre)

## First steps

1. Create a vault with a strong password: 12 or more characters with upper and lower case, a number and a symbol, or four or more unrelated words. A name with a year, like `Joaopedro2015@`, is refused even when it has all of those. Keepo ticks off each rule as you type, and refuses passwords that are easy to guess, in English or Portuguese.
2. To bring passwords from another program, export a CSV and click **Importar CSV** (Import CSV) on the **Todos os registros** (All entries) page. Delete the CSV afterwards, because it holds everything unprotected.
3. Under **Backup**, choose a folder, preferably on another disk.

Where a page needs explaining, the info button at the top right tells you more about it.

## Features

- **Overview:** the first page shows entries as lock pins, as many as fit, starting with the passwords that need attention, which sit out of line. The entries you used last appear below.
- **Entries:** stores passwords, notes and Wi-Fi networks, with folders and search.
- **Two-factor codes:** generates TOTP codes from a site's key or `otpauth://` link.
- **Generator:** creates passwords of 8 to 64 characters, or of 4 to 9 Portuguese words.
- **Warnings:** points out passwords that are very common, short, repeated, weak or more than a year old. You can ignore a warning, or turn off the one about age. The check runs on your device.
- **History and trash:** keeps the last 10 passwords of each entry, and deleted entries for 30 days.
- **Backups:** copies the vault to another folder, on demand or daily. Automatic backups are off by default.
- **Import:** reads CSV files from Chrome, Firefox, Safari, Bitwarden and KeePassXC.
- **Preferences:** has four themes, adjustable text size, reduced motion, list order and the page to open first. On a computer, Keepo can also start when you log in.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New entry |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save the entry being edited |
| `Ctrl+L` | Lock the vault |

On macOS, use `Cmd` instead of `Ctrl`.

## Files and backups

| What | Where |
| --- | --- |
| Vault (`.keepo`) | In the folder you choose |
| Preferences | `~/.config/keepo/settings.json`, or under `$XDG_CONFIG_HOME/keepo` |
| Backups | In the chosen folder, named like `Casa-20261222T120000Z.keepo` |

Each copy is reopened, decrypted and compared with the vault before it counts as a backup. When you restore one, the current vault is kept next to it with `-before-restore` in its name.

Automatic backups run at the chosen hour while the vault is open, and when the vault closes if something changed. Only they delete old copies. With the default retention of 1 year, Keepo keeps every copy from the last 48 hours, plus the newest copy from each of the last 7 days, 4 weeks and 12 months that have one.

## Vaults from Lacre

Keepo was called Lacre before. It still opens `.lacre` vaults and backups, and moves the old preferences to the new folder.
