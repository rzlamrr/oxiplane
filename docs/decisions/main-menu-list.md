# Main menu as a solid, filterable list

Owner ask (2026-12-25): the menu read as cluttered. It was an icon grid over a
see-through surface (owner ask of 2026-11-07, when the menu had grown to 20
rows): three columns of two-line tiles, with the chat list's own text showing
between them. It is now what Telegram Desktop has: one column of icon and
label rows on an opaque surface, in groups with a line between them. The
filter field of the grid stays.

## What is in it

| Group | Rows |
| --- | --- |
| You | My Profile, My Stories, Emoji Status, Accounts |
| Lists | Contacts, Calls, Archived chats, Move archive to the list |
| Create | New Group, New Channel, My Groups, My Channels, Communities |
| App | Downloads, Mark all chats as read, Settings |
| Switches | Night Mode, Ghost Mode |

- Contacts and Calls came back: the chat list no longer has tabs for them
  ([calm-chat-list](calm-chat-list.md)).
- Archived chats is here whenever there are any, as the folders no longer end
  in an Archived tab. The row that moves the archive back to the list is here
  only while the archive lives in the menu.

Still left out, with where each one lives:

| Entry | Reachable from |
| --- | --- |
| Saved Messages | Pinned in the chat list, chat search, the shortcut and deep link |
| New story | The "+" at the start of the stories strip |
| New supergroup | Gone: tdesktop has only New Group, and a group upgrades as it grows |
| New secret chat | A contact's profile menu |
| New Community | A "New Community" button in the Communities box |

## Shape

- `quill::main_menu` owns the rows, their groups, the filter (each query word
  starts a label word) and the arrow-key moves; `src/ui/main_menu_list.rs`
  draws them from `MainMenuUi` (stage, filter field, scroll position).
- The surface is the kit `Popover`, controlled by `MainMenuUi::stage`. Its
  content is `occlude()`d, so a click on the panel never reaches the chat list
  under it; a click outside closes it; Escape closes it and returns focus.
- It is filled with the theme's popover color in every look, glass effects
  included: rows over rows need a surface between them.
- The rows scroll when the window is too short for them, and the highlighted
  row is kept in view.
- Night Mode and Ghost Mode are switches under the list: they change a state
  the window shows at once, so the menu stays open.
- The filter field has focus on open. Up and Down move the highlight, around
  the ends; Left and Right move the caret in the filter; Enter opens the
  highlighted row. Typing highlights the first match.
