# Message filters

Messages that match a regular expression, or that come from a blocked or
hidden sender, are left out of the views on this device. The behavior and the
backup format follow AyuGram Desktop's message filters; the code is Quill's
own (AyuGram is GPLv3, Quill MIT).

## Where it lives

- `src/oxi/filters/`: the rules and their file (`oxi_filters.json`, one for
  every account), the compiled engine, the text a filter sees, import and
  export.
- `src/state/session_filters.rs`: which messages, previews and senders a
  session hides.
- `src/ui/oxi_filters.rs`, `src/ui/settings_window/oxi_filters.rs`: the box and
  the settings group.

## What hides a message

Everything is off until "Hide messages with filters" is on. Then, for a
message that is not your own:

1. Its sender, the author of a forward, or its inline bot is hidden ("Hide this
   sender"), or is blocked while "Hide messages from blocked users" is on. The
   chat's own voice never counts: a private chat with a blocked person, or a
   channel's posts in the channel, stay.
2. An expression matches. The chat's own filters come first, then the shared
   ones the chat does not exclude. Expressions apply in channels, and in other
   chats only with "Filter private chats and groups too".

An album hides as one. A filter sees the text or caption, each link on a line
of its own, `<button>label data</button>` per button and `<type>N</type>` with
Telegram for Android's message type number.

Hidden messages stay loaded. They have no row, no text in the chat list, no
notification and no quote in replies. They count as seen with the rows around
them, or the chat would stay unread. "Show hidden messages" in the chat's menu
brings them back until Quill quits.

## Choices

- **`fancy-regex`**, already in the tree through syntect: filters written for
  AyuGram's ICU use look-around, which `regex` lacks. A match gives up after
  200,000 steps and then hides nothing, so a bad expression cannot hang the
  window.
- **Paging stops by itself** once 1,000 messages are loaded and fewer than 30
  show. Otherwise a broad filter would load a whole chat.
- **The block list is loaded whole** only while "Hide messages from blocked
  users" is on.
- **A damaged file is copied aside** before the list starts empty.

## What is judged again

A changed rule can touch any chat, so every chat's last message is judged
again. A block judges only the last messages that person sent, wrote or, as an
inline bot, carried. A preview keeps its filter text whole, so judging it
copies nothing. "Show hidden messages" and "Hide Message" are one
chat's, and judge only that chat's last message, in place: the kept text is
never copied. `src/state/session_filters_tests.rs` counts the previews judged
and compares each change with judging all of them;
`tests/filter_preview_work.rs` counts allocations.

An album's last item is judged again when another of its items loads, is
edited or is deleted: together they can hide what one alone does not.

## Not covered

- The shared media pages, search results and the last message of a forum topic
  still show hidden messages.
- Reactions from blocked people still show.
- Unread counts come from Telegram and include hidden messages.
- Import reads the clipboard only, not a web address.
