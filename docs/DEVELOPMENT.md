# Development

To build Keepo from source, see [Installing Keepo](INSTALL.md#building-from-source).

Keepo is written in Rust, with its interface built on [Rune](https://github.com/anomalyco/rune) and its storage on SQLite.

```text
src/core/            encryption, vault, backups, import and generator, with no interface
src/ui/              state, shortcuts and dialogs
src/ui/screens/      one file per screen
src/ui/components/   parts shared by several screens
src/ui/tests/        interface tests, one file per subject
```

```sh
cargo test --locked
cargo fmt --all --check
cargo clippy --locked --all-targets
```

CI runs all three, and checks the dependencies for known vulnerabilities with `cargo audit`.

The `inspect` feature adds ready-made scenes with a fictional vault. The screenshots in the README come from them:

```sh
cargo run --features inspect -- --scene one-time-code --snap assets/screenshots/passwords.png
```

The scenes are in [`src/ui/demo.rs`](../src/ui/demo.rs). Do not enable `inspect` in builds you use with real data, because it opens an inspection socket.
