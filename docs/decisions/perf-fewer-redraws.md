# Fewer redraws and less picture work (P08)

Each change stands alone and can be reverted alone.

## Pictures arriving together share their redraws

An avatar, thumbnail or sticker the app downloaded by itself redrew the whole
window when it finished. A screenful arrives one file at a time, so opening a
busy account drew the window for each one, up to once per 10 ms poll.

`RedrawNeed::Soon` is a full redraw at once when the last one is 50 ms old, and
otherwise 50 ms after it. A single picture still shows at once. A download the
user started, an upload and every other urgent update stay `Now`, and take a
waiting `Soon` along. Behind another app nothing changes (500 ms).

## A fast scroll does not decode what it passed

`BoundedImageCache` queued a decode for every picture that was on screen for a
frame, and kept the queue in order, so the pictures the scroll stopped at waited
behind the ones it passed. At the start of a frame, decodes that no background
thread has picked up are now dropped for pictures that left the screen. One under
way finishes and is kept. A dropped picture is asked for again when it shows.
Only display-size decodes are covered; GPUI's own loader is not.

## Slow pulses draw 30 times a second

The recording dot, the answer button's ring and the kit's loading placeholder
fade over more than half a second, but asked for every frame of the display. At
144 Hz a recording drew the composer 144 times a second. They now use
`with_max_fps(30.)`, as stickers already do. Spinners turn, where fewer frames
do show, so they keep the display's rate.

## Looked at, left alone

- **Reactions and view counts** already redraw only the conversation, and only
  for a row on screen (`state/redraw.rs`).
- **Read receipts of the open chat** redraw everything. They change the ticks and
  the chat's row, so the two slices that cost the most would redraw anyway.
- **Avatar changes** already wait for a shared redraw, at most one a second.
- **Animations out of sight** already stop (`idle-inactive-redraw.md`,
  `codex-idle-redraw.md`), and `idle_frames_tests.rs` holds that.
