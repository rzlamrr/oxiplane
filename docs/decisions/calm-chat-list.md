# A calmer chat list

Owner ask (2026-12-25), after comparing the window with AyuGram's (Telegram
Desktop's layout): too many things on the screen, content that felt small, and
too little that looked the same twice. The first chat's name stood about
160 px from the top of the window, against about 95 px there, under a menu bar,
a row of tabs and a search field.

## One top bar

- The in-window menu bar (File, Edit, ...) is off by default. A choice already
  saved is kept, and Settings > System still has the switch. While it is off
  Alt and F10 do not reveal it.
- The Chats / Contacts / Calls tabs are gone. Contacts and Calls open from the
  main menu ([main-menu-list](main-menu-list.md)); there, and in the archive,
  the list has a title row with the way back.
- The search field is the first thing in the list. With the folders on the
  left the main menu button heads their column, on the search field's line,
  and the proxy and lock buttons are at its foot. With the folders on top
  these buttons are on the search field's line, before and after it.

## Folders

- The folders are on the left by default, as a column 72 px wide (tdesktop
  `windowFiltersWidth`), with 24 px icons and 11 px names.
- The column holds folders only. The Unread and Archived filters are not
  folders of yours: Unread opens from the All tab's menu and the archive from
  the main menu, and each has a tab, last, only while it shows.

## Rows

- A chat's name, its preview, the sender's name and the topics are all 13 px;
  the name stands out by weight and color. Only the date is smaller (12 px).
  Archive, community, topic and search rows are the same.
- Photos start at the same height in every row, whatever is under the text
  (a third line, folder tags).
- No bell on a muted chat: its badge is gray already. No "Topics" label on a
  group with topics: its photo is a rounded square (tdesktop
  `ForumUserpicRadiusMultiplier`, 0.3), in the list, in search and in its
  profile. In a story ring the photo stays round, as the ring is a circle.

## Colors

Quill Dark's surfaces were neutral grays from the kit beside GitHub's blue
ones. They are now one family, a step apart: the chat pane `0e1621`, the chat
list and panels `17212b`, hovered `232e3c`. `kit_colors::apply_quill` gives
the kit the same palette.

- Your own bubbles are a muted accent (`2b5278`, light `3d78b8`) through
  `bg_bubble_outgoing`, no longer the accent itself: buttons, links and unread
  badges keep that one to themselves.
- Contrast (WCAG AA is 4.5:1): white on `2b5278` 8.1 and on `3d78b8` 4.6;
  secondary text `7f91a4` on the list 5.0, on the pane 5.6, on an incoming
  bubble 4.8.
- High contrast, the tdesktop themes and custom themes are unchanged.

## Search fields

`chrome::list_parts::search_field` is the one shape in both layouts: a filled
pill with no border until it has the focus, 36 px high at the standard
density. The chat list, the main menu, Contacts, the newsfeed, Settings, the
in-chat search, the forward box and the emoji, sticker and GIF panels use it.
