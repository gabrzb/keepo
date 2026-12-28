# Security

How Keepo protects a vault, and what it cannot protect against. It has had no external audit.

## How the vault is protected

1. Argon2id (256 MiB of memory, 3 passes) turns the vault password into a key. If the vault uses a key file, it goes into this step too.
2. That key unlocks a second, randomly generated key, which encrypts the entries.
3. Each entry is encrypted separately with XChaCha20-Poly1305. Keepo refuses to open the vault if an entry was altered or swapped with another.
4. An authenticated manifest covers the whole set of entries, so Keepo also refuses a vault where another program removed, added or rolled back an entry.

Changing the vault password also replaces the second key and encrypts everything again. Older backups still open with the password they were made with.

Vaults from before the manifest are upgraded the first time they open, and older versions of the program cannot open them afterwards.

## While the program is open

- The vault locks after 5 minutes without use, when the computer sleeps and when the screen is locked. Locking on minimize, or on leaving the app on Android, is optional.
- A copied password leaves the clipboard after 30 seconds, and a revealed password is hidden again after the same time. You can change these delays, and the one for locking, in the **Segurança** (Security) tab of **Preferências** (Preferences).
- From the third wrong password in a row, you have to wait before trying again, for up to 30 seconds.
- On Android, the app is hidden from screenshots and from the recent apps preview.
- On Linux and macOS, the program limits core dumps so that a crash does not write the open vault to disk.

## What it does not protect against

- **A compromised computer:** malware can read what you type, copy or show on the screen.
- **An old copy of the whole file:** if someone replaces the vault with an earlier copy of itself, Keepo cannot tell.
- **Unencrypted details:** the vault file reveals how many items it has and the approximate size of each. The preferences file stores the paths of vaults, backups and key files in plain text.
- **Shared folders on Windows:** anyone who can read the folder can copy the encrypted vault. On Linux and macOS, the file is created for your user only.

## Checking that it stays offline

```sh
./check-offline.sh --crates-only  # looks for network libraries in the dependencies
./check-offline.sh                # also opens the program and counts connection attempts
```

CI runs the first form. The second only works on Linux, in a graphical session.
