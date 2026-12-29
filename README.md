<p align="center"><img src="docs/branding/readme-banner.svg" alt="Oxiplane — Make Telegram yours. Native performance. Thoughtful controls. Built with Rust." width="100%"/></p>

<h1 align="center">Oxiplane</h1>
<p align="center"><strong>Make Telegram yours.</strong><br/>A native Telegram desktop client built with Rust for speed, personalization, and more control.</p>

<p align="center">
  <a href="https://github.com/rzlamrr/oxiplane/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/rzlamrr/oxiplane/actions/workflows/ci.yml/badge.svg?branch=main"/></a>
  <a href="https://github.com/rzlamrr/oxiplane/releases"><img alt="Release including prereleases" src="https://img.shields.io/github/v/release/rzlamrr/oxiplane?include_prereleases&amp;label=release&amp;color=f57647"/></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/rzlamrr/oxiplane"/></a>
  <a href="rust-toolchain.toml"><img alt="Rust" src="https://img.shields.io/badge/Rust-1.100.1-E4572D?logo=rust"/></a>
  <a href="https://github.com/rzlamrr/oxiplane/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/rzlamrr/oxiplane?style=flat"/></a>
</p>

<p align="center"><a href="https://oxi.rzlamrr.my.id/"><strong>Website</strong></a> · <a href="https://github.com/rzlamrr/oxiplane/releases"><strong>Downloads</strong></a> · <a href="#build-from-source">Build from source</a> · <a href="https://github.com/rzlamrr/oxiplane/issues">Report an issue</a></p>

Oxiplane is an independent, free and open-source Telegram client for Windows and Linux. Built on [Quill](https://github.com/shinycake/quill) and inspired by [AyuGram Desktop](https://github.com/AyuGram/AyuGramDesktop), it combines a native Rust foundation with additional controls for everyday messaging.

> [!IMPORTANT]
> Oxiplane is experimental and unofficial. Keep an official Telegram app installed. Some optional controls conflict with Telegram's API terms; see the [disclaimer](#disclaimer) and [questions](#questions).

## Built natively, designed for you

| Native performance | Personalization | More control |
| --- | --- | --- |
| Rust and GPU-rendered [GPUI](https://www.gpui.rs); no browser engine in the main window. | Tune bubbles, avatars, typography, themes and chat controls. | Local filters, message tools and optional presence controls with documented limits. |

Oxiplane uses Telegram's [TDLib](https://core.telegram.org/tdlib) for real chats and accounts. Bot mini apps use a separate web view helper. Performance is a design goal, not a claim of measured superiority over other clients.

## Install

See the [website](https://oxi.rzlamrr.my.id/) for the recommended download: the newest verified Stable release, or the newest Canary until there is one. The [GitHub releases page](https://github.com/rzlamrr/oxiplane/releases) lists both channels.

| Platform | Packages |
| --- | --- |
| Windows 10+ (x64) | Installer or ZIP archive |
| Linux (x86_64 / arm64, glibc 2.35+) | Tarball bundle |

Canary builds are made automatically from the newest changes and update themselves to newer Canaries. They are prereleases intended for testing. `0.1.0-beta.1` is not offered Canaries: install a Canary yourself, or wait for Stable `0.1.0`. Read the release notes and checksums before installing; keep backups and an official client. For source builds, see [Build from source](#build-from-source). Do not use Quill packages to install Oxiplane.

## What Oxiplane adds

- **Ghost mode:** holds back read receipts, story views, online status and typing. Off by default. Telegram's [API terms](https://core.telegram.org/api/terms) forbid hiding these statuses.
- **Kept messages:** messages that others delete stay visible, with their edit history, also after a restart (saved encrypted on this device). On by default.
- **Streamer mode:** blocks screen capture of the app's windows on Windows.
- **Message filters:** hide messages that match a regular expression, or that come from blocked or hidden senders.
- **Message tools:** message details, Repeat Message, sending protected or deleted messages again as new ones, and message shots saved as PNG.
- **Translation providers:** Google, Yandex or Microsoft instead of Telegram.
- **Look and small options:** bubble and avatar corners, code font, which buttons show, peer IDs, seconds, ask before sending, hide stories and ads, and a local Premium that only changes what the app shows.
- **Bot sign-in:** log in with a bot token from @BotFather.

Details and limits are in [ghost mode, kept messages and look](docs/decisions/oxi-features.md), [message tools](docs/decisions/oxi-message-tools.md), [message filters](docs/decisions/oxi-message-filters.md), [translation](docs/decisions/translate-providers.md) and [bot sign-in](docs/decisions/bot-token-sign-in.md).

## Screenshots

<table>
  <tr>
    <td><img src="docs/screenshots/readme/shot-chat-dark.webp" alt="Oxiplane showing a group chat in the dark theme, with the chat list, a photo link preview and replies"/></td>
    <td><img src="docs/screenshots/readme/shot-channel-light.webp" alt="Oxiplane showing a photography channel in the light theme, with photo posts, reactions and view counts"/></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/readme/shot-oxi-dark.webp" alt="The Appearance tab of the Oxi settings page, with sliders for message and profile picture corners"/></td>
    <td><img src="docs/screenshots/readme/shot-look-dark.webp" alt="The same group chat with square bubbles and avatars, a custom mark on an edited message and a deleted message kept in the chat"/></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/readme/shot-reactions-light.webp" alt="The reaction picker above a message's context menu in the light theme"/></td>
    <td><img src="docs/screenshots/readme/shot-viewer-dark.webp" alt="The fullscreen media viewer with zoom, forward and download actions"/></td>
  </tr>
</table>

These are captures of Oxiplane itself, taken on Linux with invented chats and generated pictures. [`scripts/readme-shots.sh`](scripts/readme-shots.sh) takes them again.

## Everyday Telegram features

Quill, the base of Oxiplane, is written from scratch in Rust. You sign in with your normal Telegram account and get your real chats, groups, channels and calls. It talks to Telegram through [TDLib](https://core.telegram.org/tdlib), Telegram's own client library, and draws its interface on the GPU with [GPUI](https://www.gpui.rs), the UI framework from the Zed editor. The main window has no browser engine or web view; bot mini apps open in a separate web view helper.

- **Messages:** bold, italic, code, spoilers, quotes and links. Replies and quote-replies, forwarding, scheduled and silent messages, cloud drafts, search inside a chat, a full-pane pinned messages view, reactions and polls.
- **Media:** photos, videos, albums, GIFs and stickers. Voice and video messages recorded in the app, with transcription. A fullscreen media viewer, an audio player bar, link previews and a downloads list.
- **HDR photos:** a photo sent as a file is shown in high dynamic range, with an HDR tag in the chat and the viewer. On Windows with HDR turned on, it covers Ultra HDR and gain-map JPEG from Android phones, and HDR JPEG XL.
- **Calls:** one-to-one audio and video calls with screen sharing, and group voice and video chats. Group calls use Opus 1.6.1 with DRED, which rebuilds short gaps left by lost packets from redundancy that later packets carry.
- **Newsfeed:** Telegram's channel feed, with For You and Channels tabs and interest categories. A Navigator sidebar takes the chat list's place, with post search, your folders as feeds and the channels in the feed. Posts show Collapsed or Expanded, and the app remembers which.
- **Groups, channels and communities:** admin tools, invite links, join requests, forum topics, comments, and statistics with growth charts. Communities, with their administrators and banned members.
- **Bots:** keyboards, inline results, games and mini apps. Message widgets and bot profile widgets stay off until you turn them on in Privacy and Security, because a widget is a program the bot sends.
- **Privacy and accounts:** secret chats, a local passcode lock, active-session management, two-step verification and a spam bar for chats from strangers. Sign in with a phone code, a QR code or a password, and switch between several accounts.
- **Your setup:** the Classic layout or the Floating one, with rounded cards over the chat wallpaper; Compact mode; and Glass effects (experimental). Light and dark themes with automatic night mode, accent colors, chat wallpapers, text size, and bubble or plain message layouts. `tg://` and `t.me` links, a tray menu and unread badges.

[STATUS.md](STATUS.md) lists Quill's features one by one.

## Privacy

Oxiplane runs on your computer and keeps its data there. The local database is encrypted with a key held in Windows DPAPI or a private file on Linux. Oxiplane has no server of its own and no analytics. Besides Telegram, it contacts GitHub to check for updates, which you can turn off in Settings. If you choose Google, Yandex or Microsoft for translation, the text you translate is sent to that provider.

## Use Oxiplane with an AI agent

Agent access lets an AI agent on your computer, such as Claude Code, Codex, Claude Desktop or Cursor, use your Telegram account through the Oxiplane that is already running, and it's off until you turn it on in Settings > Advanced > Agent access. [Use Oxiplane with an AI agent](docs/agent-access.md) has the setup commands for each system, what an agent can do and the limits that always hold.

## Build from source

```bash
git clone https://github.com/rzlamrr/oxiplane.git
cd oxiplane
```

[docs/build.md](docs/build.md) covers each platform and the packaging scripts. The short version:

```bash
cargo test --no-default-features
cargo run --features ui          # live connect with your Telegram credentials + tdjson
cargo run --no-default-features -- --connect-smoke   # headless WaitPhoneNumber gate
```

Without credentials, `cargo run --features ui` opens a synthetic demo chat. To sign in to a real account from your own build, get an API ID and hash from [my.telegram.org](https://my.telegram.org) and build TDLib with `scripts/build-tdlib.sh`. Then set `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` in the environment or in a gitignored `oxi.local.env` file, and point `OXI_TDJSON_PATH` at the library. [docs/credentials.md](docs/credentials.md) has the details. Don't reuse another app's API ID: Telegram's [API terms](https://core.telegram.org/api/terms) require every app to have its own. Use your own for Oxiplane too.

On Linux, building the UI also needs the GTK 3 and ALSA development packages (`libgtk-3-dev` and `libasound2-dev` on Debian and Ubuntu).

Toolchain: Rust 1.101.0, pinned in `rust-toolchain.toml`. UI: gpui-kit 1.2.0 on the standalone gpui 0.3.0 crates. TDLib: 1.8.73 (commit `61f2c63e`), pinned in `src/pins.rs`.

## Name and data

The app and command-line helper are named `oxi` and `oxi-cli`. Oxiplane uses its own profile. Sign in again when switching from Quill. Your previous profile stays in place. See [branding and storage](docs/decisions/oxiplane-branding.md).

## Questions

**Is Oxiplane an official Telegram app?** No. It's an independent open-source client that uses the public Telegram API.

**Can my account get banned for using it?** It can. Telegram decides what it allows, and some options here, such as ghost mode, go against its [API Terms of Service](https://core.telegram.org/api/terms). Leave them off if that risk matters to you.

**Is it free?** Yes. Oxiplane is free software under the MIT license.

**Which systems does it run on?** Oxiplane supports Windows 10 or later on x64, and Linux on x86_64 or arm64 with glibc, a Vulkan driver and GTK 3.

## Disclaimer

Oxiplane is an independent project. It isn't affiliated with, endorsed by, or sponsored by Telegram (Telegram FZ-LLC or Telegram Messenger Inc.), Quill or AyuGram. "Telegram" is a trademark of its owner, and the name is used only to say which service Oxiplane works with.

Oxiplane is early, experimental software. Use it at your own risk. It comes with no warranty, as the [MIT license](LICENSE) states, and the maintainers are not responsible for lost data, account restrictions or bans, missed messages, or any other damage. Keep an official Telegram app installed.

## Credits

Oxiplane is built on [Quill](https://github.com/shinycake/quill) by shinycake and its contributors. The added options follow the behavior of [AyuGram Desktop](https://github.com/AyuGram/AyuGramDesktop); the code is written for this project, not copied from it.

## License

Oxiplane is released under the [MIT License](LICENSE), with Quill's copyright notice. The packages also contain third-party components under their own licenses, among them TDLib (BSL-1.0), OpenSSL (Apache-2.0), FFmpeg (LGPL-2.1 or later), Telegram's tgcalls call engine (LGPL-3.0) and the ThorVG sticker renderer (MIT). [THIRD_PARTY.md](THIRD_PARTY.md) lists every component. The license texts are in [licenses/](licenses), and the licenses of the Rust crates are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). In the app, Settings → Appearance → About Oxiplane → Open-source licenses opens the same list.

## Contributing

Pull requests are welcome. Before you open one, run the checks from the Linux CI job:

```bash
cargo fmt --all -- --check
cargo clippy --no-default-features --all-targets -- -D warnings
cargo test --no-default-features
```

Feature PRs don't edit `STATUS.md` or `DECISIONS.md`. List the checklist items you finished in `parity-fragments/<slice-id>.txt` and write your notes in `docs/decisions/<slice-id>.md`; the merge pipeline updates [STATUS.md](STATUS.md) after the merge. Older decisions, pins and blockers are archived in [DECISIONS.md](DECISIONS.md). Never commit API credentials.
