# Message tools: details, repeat, forwarding by copy, message shots

Four tools on messages, after AyuGram Desktop's. That client is GPLv3 and this
one is MIT, so the code here is its own; nothing was copied.

## Where it lives

- `src/oxi/tools.rs`: the switches, saved in `oxi_message_tools.json`.
- `src/oxi/details.rs`, `src/oxi/remote_file_id.rs`: what Details lists.
- `src/oxi/resend/`: which messages are copied, and as what.
  `src/connect/messages/resend.rs` runs a copy and Repeat Message.
- `src/ui/message_tools/`: the menu rows, the Details page, the progress bar
  and the Message Shot box. `src/ui/settings_window/oxi_message_tools.rs`: the
  group in Settings.

Forwarding by copy and message shots are on by default. When Details and Repeat
Message show is a choice of its own (oxi-features.md, "Look").

## Details

A page of the message menu: views and shares, id, dates, and for media its
size, type, name, resolution, bitrate, datacenter and the owner of a sticker
set. A click copies the value.

- The id is Telegram's (what a `t.me` link carries), not TDLib's.
- The datacenter is read from TDLib's remote file id, the pack owner from the
  set id. Neither asks Telegram anything.
- Reading a photo's EXIF data is left out.

## Repeat Message

Sends the message, or its album, to the same place again: as a forward, or with
Shift as the user's own message that answers what the original answered. Offered
in private chats and groups where the user may write.

## Forwarding what Telegram does not forward

Messages of a chat with protected content, and messages kept after their
deletion, are sent again as new messages. A selection that mixes them with
forwardable ones keeps its order: the job waits until every file is ready, then
sends everything at once. The bar over the composer shows the files loading, and
Cancel drops the job before anything is sent.

- TDLib recognizes a path it downloaded and would send the reference of that
  file, which a protected chat's server refuses. The file is hard-linked, or
  copied, into a work folder first, so that it is uploaded anew.
- Never copied: secret chats, and media with a self-destruct timer. Their
  senders meant them to disappear.
- Polls, checklists and rich messages become plain text.
- The app has to stay open until the files are ready. Quitting drops the job.

## Message shots

A button on the selection bar opens a box with the selected messages on the
chat's wallpaper, or on nothing (a transparent picture), and copies or saves
the card as a PNG at the window's scale.

- The card is drawn by the window's own renderer with a paint filter that
  leaves out everything else, and read back a screenful at a time. The frame
  is never presented.
- The wallpaper repeats every 1,600 pixels of a tall card. A picture taller
  than 30,000 device pixels is refused.
- Not offered in secret chats. In a chat with protected content it follows the
  switch that forwards out of it.
