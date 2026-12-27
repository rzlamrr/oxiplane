# Oxiplane brand and repository presentation

Official tagline: **Make Telegram yours.**

Supporting copy: A native Telegram desktop client built with Rust for speed, personalization, and more control.

Use the existing O-and-plane logo ([source](../assets/icons/oxiplane.svg)); no redraw or alternate logo. Colors match the website: carbon #111112, Oxi orange #F57647, burnt orange #E4572D and off-white #FAFAFA. Use Sora headings and Inter body text where those fonts are available; standalone SVGs use system font fallbacks for portability. Do not claim benchmark results from upstream Quill as Oxiplane measurements.

## Assets

- [README banner](branding/readme-banner.svg) — 1200 × 460, scalable SVG.
- [Social preview](branding/social-preview.svg) — 1200 × 630, scalable source. Export as PNG and upload in GitHub Settings → General → Social preview. The source file alone does not set the repository preview.

## About settings (manual)

Description: A native Telegram desktop client built with Rust for speed, personalization, and more control. Make Telegram yours.

Website: https://oxi.rzlamrr.my.id/

Topics: telegram, telegram-client, telegram-desktop, rust, gpui, tdlib, desktop-app, native-app, windows, linux, open-source, customization, messaging, ayugram, quill

## Screenshots

The README, Flatpak listing and website show the real app, captured offline with the synthetic showcase account. Do not use fabricated UI or personal chats, and keep the framing the same.

| Capture | Shows | Used in |
| --- | --- | --- |
| `chat-dark` | Group chat, dark theme | README, website hero |
| `channel-light` | Photo channel, light theme | README, Flatpak |
| `oxi-dark` | Oxi settings, Appearance tab | README, website |
| `look-dark` | Square bubbles and avatars, own marks, a kept deleted message | README, website |
| `reactions-light` | Reaction picker and message menu | README |
| `viewer-dark` | Media viewer | README |
| `chat-light`, `poll-dark`, `appearance-dark` | Group chat, polls, themes and accent colors | Flatpak |
| `filters-dark` | Message filter settings | Website |

Take them again when the interface changes, with `scripts/readme-shots.sh OUT_DIR`. The current set was taken on 2026-12-27 on Ubuntu 24.04 (x86_64, X11, Noto Sans) from `main` at 469e513. Write alt text that says what is on screen.
