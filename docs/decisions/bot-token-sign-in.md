# Signing in as a bot

The sign-in screen has a "Log in as a bot" link that takes a token from
@BotFather. After it, the account works as a chat client for the bot: it
lists the chats people wrote to it from, opens them, and answers.

## Signing in

- TDLib's `checkAuthenticationBotToken` (`td_api.tl:12985`) is valid only in
  `authorizationStateWaitPhoneNumber`. On the QR step it is refused, so the
  link is on the phone step only.
- A token is a password. The field is masked, the token rides the request
  JSON only, and the copy that is sent is zeroized. It is never stored on the
  session or written to diagnostics.
- A text that cannot be a token (`<digits>:<letters, digits, _ and ->`) is
  answered in the form, without a request. Error 400 or 401 reads "this bot
  token is invalid or was revoked"; a flood wait counts down like the others.
- After an error TDLib is back on the phone step, so another token, a phone
  number and the QR code all still work.

## What TDLib refuses a bot

`loadChats`, `getChats`, `getChatHistory`, `openChat`, `viewMessages`,
`searchChatMessages`, `getForumTopics`, `loadActiveStories` and more answer
400 "The method is not available to bots". A bot also gets no
`updateChatLastMessage`, `updateChatPosition` or unread counts. Without more
work a signed-in bot is an empty chat list that asks for `loadChats` forever.

What it does get is `updateNewChat`, `updateNewMessage`, `getMessages`, and
everything needed to send, edit and delete.

## What Quill does

`BotSeen` (`src/state/domains/bots/account.rs`) remembers, for each chat, the
ids of the messages the bot saw, the date of the newest, and how far the chat
was read. `src/state/session_bot_account.rs` builds the rest from it:

- **Chat list.** A new message puts its chat on the main list, ordered by date
  as TDLib does it, with the message as its preview. `ListPaging::end` marks
  the lists loaded, so nothing asks for `loadChats`.
- **History.** Every place that sends `getChatHistory` goes through
  `ConnectDriver::chat_history_request`, which for a bot sends `getMessages`
  for the ids that page would hold. The answer is the same `messages` object
  under the same purpose, so paging, jumps and the unread divider are
  untouched. Ids the answer leaves out are deleted messages and are forgotten.
- **Supergroups and channels** number their messages one by one and let a bot
  read them by id, so their pages count down from the newest known id and
  reach messages from before the bot was watching. Private chats and basic
  groups share one numbering over all chats, so only remembered ids are
  known to be theirs.
- **Unread counts** are local: what arrived after the last message that was on
  screen here. The server keeps no read position for a bot.
- **Forums** read as one chat, since their topics cannot be listed.

The memory is `bot_chats.json` in the account's folder, written at most every
five seconds and when the account closes. It holds ids and dates, no text. It
keeps 500 chats and 200 messages in each. It is wiped with the account's other
files on a log-out.

The file names the bot it belongs to. On a restart TDLib reports the
account's id before it says Ready but may never send the bot's own
`updateUser`, so the file is how the start knows it is a bot. If the file is
lost, the first refused `loadChats` sends one `getMe`, which settles it.

## Limits

- Messages from before the first sign-in do not appear in private chats and
  basic groups until something new arrives there.
- A supergroup page is 50 consecutive ids. If all of them were deleted,
  the history ends there.
- Screens for things bots do not have (contacts, folders, privacy, active
  sessions, search) are still there and show TDLib's refusal.
