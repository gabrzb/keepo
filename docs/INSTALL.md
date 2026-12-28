# Installing Keepo

Download the file for your system from the [releases page](https://github.com/gabrzb/keepo/releases).

| System | File | Needs |
| --- | --- | --- |
| Linux | `Keepo-X.Y.Z-linux-amd64.deb` or `Keepo-X.Y.Z-linux-x86_64.AppImage` | x86_64 and glibc 2.39 (Ubuntu 24.04 or newer) |
| Windows | `Keepo-X.Y.Z-setup.exe` | Windows 10 or newer, 64-bit |
| macOS | `Keepo-X.Y.Z-macos-arm64.dmg` | Apple Silicon, macOS 13 or newer. There is no Intel package |
| Android | `Keepo-X.Y.Z-android-arm64.apk` | Android 8 or newer, arm64 |
| iOS | None | CI checks that the code compiles, but there is no app yet |

- **Linux:** install the `.deb` with `sudo apt install ./Keepo-X.Y.Z-linux-amd64.deb`, which also installs the libraries it needs. The AppImage runs after `chmod +x`, but uses the system's own libraries. Their names on Ubuntu are `libfontconfig1`, `libvulkan1`, `libwayland-client0`, `libx11-6`, `libxcb1`, `libxkbcommon0` and `libxkbcommon-x11-0`.
- **Windows:** the package has no paid certificate, so Windows shows "Windows protected your PC". Click **More info**, then **Run anyway**. To uninstall, close Keepo first. Uninstalling keeps your vaults, backups and preferences.
- **macOS:** open the file and copy Keepo to Applications. The package has no paid certificate, so macOS blocks the app until you allow it in **System Settings > Privacy & Security**.
- **Android:** open the APK and allow installs from that source when asked.

> [!CAUTION]
> To update on Android, install the new APK over the old one. **Never uninstall first:** uninstalling deletes the vault. If you must uninstall, save a copy of the vault before.

On Android the vault lives inside the app. On the **Backup** page, **Salvar uma cópia** (Save a copy) writes one wherever you choose; there are no automatic backups there. A vault that requires a key file opens on Android, but you can only turn that requirement on from a computer.

## Checking a download

Each release has a `SHA256SUMS` file. Download it to the same folder as the package, then run:

```sh
sha256sum -c --ignore-missing SHA256SUMS       # Linux
shasum -a 256 -c --ignore-missing SHA256SUMS   # macOS
```

On Windows, run `Get-FileHash Keepo-X.Y.Z-setup.exe` in PowerShell and compare the result with that file's line in `SHA256SUMS`. Upper or lower case makes no difference.

## Building from source

You need stable [Rust](https://rustup.rs) and a C compiler, which builds the bundled SQLite. An internet connection is only needed to download the dependencies.

```sh
git clone https://github.com/gabrzb/keepo.git
cd keepo
cargo build --release --locked
./target/release/keepo
```

On Windows, the program is at `target\release\keepo.exe`. On Linux with X11, also install the `libxkbcommon-x11` library (`libxkbcommon-x11-0` on Ubuntu).

To build and run it on an Android device, install the [Rune](https://github.com/anomalyco/rune) command line and the tools listed in its `ANDROID.md`, then run:

```sh
rune android run --manifest-path android/Cargo.toml --abi arm64-v8a
```

A build you made has another key, so the official APK does not install over it: save a copy of the vault before switching, because you have to uninstall first.
