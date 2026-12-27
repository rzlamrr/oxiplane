# Oxi features: ghost mode, kept messages, streamer mode

The behavior follows AyuGram Desktop's options (`ayu/ayu_settings.h` in
AyuGramDesktop). That client is GPLv3 and Quill is MIT, so the code here is
Quill's own; nothing was copied.

## Where it lives

- `src/oxi/prefs.rs`: the switches, saved in `oxi_prefs.json`. One
  process-wide set, for every account.
- `src/oxi/ghost.rs`: whose ghost mode it is, saved in `oxi_ghost.json`.
- `src/oxi/kept.rs`: what one account keeps (`Session::oxi`).
- `src/oxi/sending.rs`: sending without sound or later, and the question before
  a story (`src/ui/story_viewer/ghost_ask.rs`).
- `src/ui/oxi.rs`, `src/ui/settings_window/oxi.rs`: the Edit History box, the
  menu of a deleted message and the Oxi page in Settings. Ghost mode is
  also a switch under Night Mode in the main menu and in the tray menu.
  Streamer mode can be shown in both; "Main menu shows" and "Tray menu
  shows" on the Oxi page choose. While Oxiplane is locked the tray changes
  neither.
- `src/oxi/options.rs`: the small options, saved in `oxi_options.json`, with
  their rows in `src/ui/settings_window/oxi_options.rs` and the question before
  sending in `src/ui/send_confirm.rs`.
- `src/oxi/display.rs`, `src/ui/oxi_display.rs`: the display options, saved in
  `oxi_display.json`.
- `src/ui/settings_window/oxi_part.rs`: the Oxi page's four parts, Privacy,
  Messages, Chats and Appearance. Only one shows at a time; a search result
  opens the part that holds its row.

## Adding another Oxi feature

`OxiPrefs` is a set of on/off switches packed in one integer. A feature with a
few switches of its own, or with text and lists, keeps its own struct, so that
features do not share a line:

1. `src/oxi/<feature>.rs`: a `#[serde(default)]` struct with its AyuGram
   defaults, its own process-wide copy, and `load` and `save` over
   `load_json_prefs` and `save_json_prefs` with the file `oxi_<feature>.json`.
2. `QuillApp::install_oxi_prefs` (`src/ui/oxi.rs`) publishes it at startup.
   In tests it stays at "off", so that Quill's own tests see plain Quill.
3. `src/ui/settings_window/oxi_<feature>.rs`: one `group` of rows, added to a
   part of the Oxi page (`oxi_page`) and to that part's list in
   `OxiPart::sections` (`oxi_part.rs`), so that search opens the right part.
   `switch_row` draws a switch and `setting_spot` lets search find it.
4. `src/settings_catalog/entries/oxi.rs`: one `Entry` for each row, with the
   same id as its row. Strings go to `lang/en/oxi_<feature>.strings`.

The feature also joins "Reset Oxi settings" (`oxi_reset.rs`), which stands under
every part of the page and sets each option back to its default after a question.
Filters, hidden senders and messages, and kept messages are the user's own data,
so it leaves them.

## Ghost mode

Off by default. Each status is held back where its request would be sent:

| Hidden | Held back |
| --- | --- |
| Read receipts | `viewMessages` for rows on screen; `openMessageContent` for voice and video messages |
| Story views | `openStory`, `closeStory` |
| Online | the `online` option stays false |
| Typing | `sendChatAction`; watching an animated emoji |

- "Separate for each account" (off by default) gives each account its own ghost
  mode: the switch, the four statuses above and "Read the chat when you reply".
  The page, the main menu, the tray and the question before a story then act on
  the account on screen; an account in the background keeps going by its own.
  - Turning it on changes nothing by itself: an account goes by the shared
    choices until one is changed on it. Turning it off makes the choices of the
    account on screen everyone's, so the page shows the same before and after.
  - "Send without sound", "Send a little later" and the question before a story
    stay one setting, but look at the ghost mode of the account that sends.
  - Code asks `oxi::prefs(&account)` or `oxi::hides(&account, …)`, with the
    account of its `Session`. `shared_prefs()` is for the switches that are
    everyone's, and is wrong for ghost mode.
  - Logging out or removing an account drops its choices, as its key is given
    out again. Signed in anew, it goes by the shared ones.
- Messages that were not read stay due: the open chat is read when ghost mode
  is turned off.
- "Mark as read" in the chat list still reads. It is an explicit request.
- With "Read the chat when you reply", a sent message reads its chat, or its
  topic in a forum. Comment threads and channel direct messages are left
  unread, as reading them would read the whole chat.
- A reaction, a vote or a press of a bot's button reads up to its message, by
  the same switch.
- "Read Up to Here" in the message menu does the same by hand. It shows only
  while read receipts are held back, and also marks a voice or video message as
  played, unless that message has a timer.
- "Send without sound" (Never, In ghost mode, Always) stands in for the chat's
  own default. A choice made for one chat from the Send menu wins.
- "Send a little later" (off by default) schedules what is sent in ghost mode
  12 seconds ahead by Telegram's clock, plus a second for each 512 KB of files.
  Telegram then sends it, and the account doesn't show as online. It is applied
  in `ConnectDriver::as_chosen`, which every send passes. Secret chats, paid
  messages, channel direct messages, live locations and messages with a timer
  can't be scheduled and go out at once.
- With ghost mode off, opening someone's story suggests it, unless Telegram's
  stealth mode is on. Turned on from there
  it lasts until the viewer closes, and is not saved.
- A message with a self-destruct timer still reports that it was opened.
  Holding that back would keep media its sender meant to disappear.
- Telegram shows an account online when it sends a message. TDLib gives no way
  to undo that at once, so the page says so.
- Telegram's API terms forbid hiding these statuses. The page says so too.

## Kept messages

On by default, as in AyuGram. TDLib removes a message from its database before
it sends `updateDeleteMessages`, so Quill keeps its own copy: the loaded row,
or, for a chat that is not open, one of the last 2,000 new messages over all
chats.

- A kept row stays in place with "deleted" in its footer, and returns when its
  part of the history loads again. Its menu has only what works without
  Telegram: copy, edit history, and removing the copy.
- Never kept: your own deletions, secret chats, and messages with a
  self-destruct or auto-delete timer. A message an agent tool deletes for you
  counts as your own deletion.
- In a chat with a bot, deleted messages go unless "Keep deleted messages from
  bots" is on. It is off, as in AyuGram: many bots delete their own menus and
  prompts. Edit history is kept there either way.
- Clearing or deleting a chat drops its kept copies too.
- At most 5,000 messages, and 50 earlier texts each for 2,000 messages, per
  account.
- "Keep them after a restart" (on, as in AyuGram) saves them in
  `accounts/<id>/kept-messages.bin` (`src/oxi/kept_store.rs`), encrypted with a
  key derived from the account's database key (`src/sealed.rs`), so a local
  passcode locks it with the database. The driver reads it on a worker once the
  account folder's owner is checked, and writes it two seconds after the first
  change and when it closes (`src/connect/kept_store.rs`), the newest 8 MB. A
  damaged file, or one sealed with another key, counts as none; a file that is
  there but can't be read is left alone for that run.
- A saved message comes back as its words. TDLib numbers files anew at each
  start and no longer knows the message, so a photo, a voice note or a sticker
  comes back as what it was and its caption; reactions, buttons and link
  previews don't. AyuGram also keeps the media files. That is left out: it would
  copy other people's photos to a place Telegram's own cache limits don't reach.
- Turning the switch off deletes every account's file at once. "Delete
  everything kept" (shown while there is something) empties the account on
  screen, in memory and on disk. Logging out or removing an account drops its
  file too (`account_data::forget`).
- Media that was not downloaded before the deletion may no longer load.
- "Deleted messages" in the chat's menu lists what is kept from it, or from the
  open topic, newest first: a click goes to the message, "Remove all" asks and
  then drops every copy. The box draws 200 rows.
- A deleted message takes no reply: Telegram has nothing left to reply to.
- Kept rows return in chats, forum topics and comment threads. A thread opened
  inside a forum topic does not get them back.

## The chat's menu

`src/ui/oxi_chat_menu.rs`. Each entry shows only where it can work.

- Go to first message: the way a date before the whole chat already went
  (`FIRST_MESSAGE_ID`), in a chat or a forum topic.
- Open channel: in a group that is a channel's discussion.
- Delete my messages: in groups you are in. `src/oxi/own_messages.rs` searches
  for your messages and deletes them, 100 at a time from the newest. Telegram's
  single request for it is for administrators only, so everyone takes the same
  path. TDLib refuses a whole request over one message, so a refused page is
  halved until that message is alone. The same entry stops it; an error, a rate
  limit or quitting stops it too, and what is left stays.

## Streamer mode

Uses the capture block that secret chats already have (`capture_block.rs`), for
the main window, chat windows, calls, picture in picture, the screen chooser
and Quill's own notifications. Notifications drawn by the system are not
covered. Linux has no such setting; the page says that it has no effect there.

## Look

`src/oxi/look.rs`, drawn by `src/ui/oxi_look.rs`, all off by default: corners
of bubbles and profile pictures, the font of code, own text or icons for the
"edited" and "deleted" marks, and which buttons the main menu, the message box
and the message menu show. AyuGram's icons, logos and theme are left out: this
client has its own branding.

- Hiding a button hides only the button. Files still drop and paste, and `/`
  still lists commands. Without the microphone the button is Send, also over
  an empty field.
- Settings can't be hidden from the main menu, so everything can be brought
  back.
- "With Ctrl or Shift" is decided as the message menu opens.
- Oxi's own message menu entries have the same choice (`src/oxi/tools.rs`), with
  AyuGram's defaults: Details and User Messages with the key, Repeat Message and
  Hide Message never, the filter entries always. A switch saved before there was
  a choice keeps its answer.
- Hide Message leaves a message or its album out on this computer, until the app
  quits. It uses the filters' path (`FilterState::by_hand`) and works while they
  are off. Unlike in AyuGram, "Show hidden messages" in the chat's menu brings
  it back. Not in Saved Messages.
- Avatars drawn by the system (notifications, the tray) stay as they are.
- Pictures of groups with topics keep corners of at most 30% of their width.
  "Same corners for groups with topics" gives them the shape every other
  picture has (`PhotoShape::radius`). Communities keep their own stacked shape.

## Small options

A new install has AyuGram's defaults: profiles show the Bot API id, ads are
hidden and the similar channels strip starts folded. The rest is off.

- IDs: the Telegram API form is the bare id. Users have the same id in both.
- Seconds show wherever a message's time does. Last-seen times stay short.
- Asking before sending: a sticker or GIF waits in the chat it was picked for.
  A voice message is paused while it is asked about, and Cancel keeps it. A
  round video cannot be paused, so it records on until the answer.
- Hidden stories are not asked for either. Showing them again loads them.
- Hiding ads covers sponsored messages and chats listed only as a promotion (a
  proxy's sponsor, an announcement).
- Local Premium changes what Quill shows (`Session::my_is_premium`): the star,
  the Premium marks, the custom emoji panel and folder tags. What Telegram
  would refuse without a subscription follows the real status
  (`Session::has_paid_premium`) and opens the Premium page, as before.
- A story opened from a link or a message still opens while stories are hidden.
- The chat list and search keep short times, as the bubble has the seconds.
- "Search only stickers you added" is for the sticker panel, typed or by
  category. It asks TDLib for the added sets (`getStickers`), as these are few
  among public results. Where a pack is looked for, public ones still show. The
  emoji panel's search never lists public packs.
- "Show all recent stickers" lists everything `getRecentStickers` answers with,
  where the panel otherwise stops at four rows. Favorites keep their four rows.

## Search by id

An id typed into the chat list's search puts its chat first, in either form a
profile shows. Loaded chats are matched here; any other id is asked of TDLib
once. AyuGram asks someone else's bot about ids it does not know. Oxiplane does
not, so an account that Telegram never showed on this device is not found.

## The order of files to send

Files in the send box change places by dragging (`send_card/reorder.rs`): a
photo or video onto another, or a file row onto another. The dragged one takes
that place and the ones between move up, so the album or the messages go out as
the box shows them. AyuGram swaps two file rows; here an album is reordered in
its preview too. A photo is never dropped among the file rows, since the box
shows the two apart.

## Who made a sticker set

The set box's ⋯ menu has "Pack Owner" and "Copy ID" (`sticker_set_box/owner.rs`).
Telegram builds a set's id from its maker's, so nothing is asked. "Pack Owner"
opens the maker's chat. When Telegram has never shown the account here, it copies
the maker's id instead, where AyuGram asks someone else's bot. The user's own
sets leave it out, and ids hidden in the settings leave "Copy ID" out.

## Since when

A group's or channel's profile shows under its id the day the user joined it,
or the day it was created for its creator and for anyone who is not in it
(`oxi/chat_since.rs`). Telegram sends that one date with the chat. AyuGram also
asks someone else's bot when a person signed up; Oxiplane leaves that out, as it
tells the bot whom the user looks at.

## Display options

These start at Oxiplane's usual look, except the admin buttons and the button
under channels, which start as in AyuGram.

- Reactions can be hidden in channels, groups or private chats. Where they are
  hidden, the chips, the buttons that add one and their notifications go too.
  Reactions in Saved Messages are tags, and stay.
- "Plain replies" drops the sender's color and emoji from a quote.
- "Ask before opening hidden links" covers text that leads to an address it
  does not show. An address with look-alike letters always asks.
- "Button under channels" is Discuss, which opens the discussion group and leaves
  Mute as a bell beside it, or Mute with Discuss beside it. A channel without a
  group shows Mute. "No button" takes the bar away; Join always shows.
- "Admin buttons above the chat" (on, as in AyuGram) puts Recent actions and
  Administrators in the header of a channel or supergroup you run. AyuGram shows
  Administrators to every member of a group too; here that stays in the group's
  profile. The buttons go while the chat is narrower than 640 points, so the
  title keeps its room, and in comment threads.
- Without the All Chats tab the app opens the first folder. The tab stays while
  there are no folders, and keeps its place in Telegram's order when the shown
  folders are moved.
- "Unread count on the app's icon" hides the number and leaves notifications
  alone.
