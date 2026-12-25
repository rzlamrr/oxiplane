# Oxiplane

<p align="center"><img src="assets/icons/hicolor/256x256/apps/quill.png" width="128" alt="The Oxiplane icon: an O with a plane leaving it"/></p>

Oxiplane is a Telegram desktop client written in Rust, drawn on the GPU, with extra features such as ghost mode, kept deleted messages, message filters and a choice of translators.

It is based on [Quill](https://github.com/shinycake/quill) by shinycake, and many of its extra features are modelled on [AyuGram Desktop](https://github.com/AyuGram/AyuGramDesktop). No AyuGram code was copied: these features are written anew for this app.

There are no published releases yet, so build it from source. Oxiplane never installs Quill's updates.

## Build from source

[docs/build.md](docs/build.md) covers each platform and the packaging scripts. The short version:

```bash
cargo test --no-default-features
cargo run --features ui          # live connect with your Telegram credentials + tdjson
cargo run --no-default-features -- --connect-smoke   # headless WaitPhoneNumber gate
```

Without credentials, `cargo run --features ui` opens a synthetic demo chat. To sign in to a real account from your own build, get an API ID and hash from [my.telegram.org](https://my.telegram.org) and build TDLib with `scripts/build-tdlib.sh`. Then set `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` in the environment or in a gitignored `quill.local.env` file, and point `QUILL_TDJSON_PATH` at the library. [docs/credentials.md](docs/credentials.md) has the details. Don't reuse another app's API ID: Telegram's [API terms](https://core.telegram.org/api/terms) require every app to have its own. Release packages already include Oxiplane's own.

On Linux, building the UI also needs the GTK 3 and ALSA development packages (`libgtk-3-dev` and `libasound2-dev` on Debian and Ubuntu).

Toolchain: Rust 1.100.1, pinned in `rust-toolchain.toml` (also the minimum supported version). UI: gpui-kit 1.1.0 on the standalone gpui 0.3.0 crates. TDLib: 1.8.72 (commit `ba53e6ae`), pinned in `src/pins.rs`.

## Name, data and updates

Some internal names are still Quill's: the crate, the built file (`quill`, `quill.exe`), the command line, the packaging scripts and the data folder. The data folder keeps its name on purpose, so nobody is signed out. [docs/decisions/oxiplane-branding.md](docs/decisions/oxiplane-branding.md) has the list and the reasons.

## Disclaimer

Oxiplane is an independent, unofficial client that uses the Telegram API. It is not affiliated with, endorsed by, or sponsored by Telegram, Quill or AyuGram. "Telegram" is a trademark of its owner and is used here only to describe compatibility. This is early, experimental software without warranty of any kind. Keep an official Telegram app installed and back up anything important.

## License

[MIT](LICENSE), with Quill's copyright notice. Bundled and vendored third-party work is listed in [THIRD_PARTY.md](THIRD_PARTY.md).
