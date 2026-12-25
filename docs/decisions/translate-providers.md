# Translation providers

Settings → Language → Translate Messages has a Translation Provider:
Telegram (the default), Google, Yandex or Microsoft. The choice and the
provider list follow AyuGram Desktop (`ayu/features/translator`, GPL-3.0),
whose source was read for the endpoints, request formats and retry rules;
the Rust here was written for Quill's own translation state.

- **Where it plugs in.** `connect/translate.rs` asks TDLib or, with another
  provider chosen, `connect/translate_external.rs`. Both register the same
  pending `Translation` and end in `Session::finish_translation`, so the
  box, the bar and the translated chat are unchanged. The queue and the
  providers are in `src/translate/external/`.
- **The setting** is `TranslatePrefs::provider` in `translate_prefs.json`,
  next to the other translation settings, not a store of its own.
- **Entire chats** need no Premium with another provider: nothing is asked
  of Telegram. Without Premium `chat.is_translatable` is not consulted and
  Hide is kept on this device.
- **What is sent.** The text of a message only when it is translated (a
  click on Translate, or the bar turned on). Secret chats are refused, as
  for Telegram. A text is dropped if its message is edited, its box
  closes or the provider changes before it is sent, also between tries and
  between the parts of a long message.
- **Formatting is lost**, as in AyuGram: providers take plain text. Links,
  mentions, hashtags and commands are found again in the translation. Rich
  messages keep their blocks; one TDLib gave only a part of is loaded whole
  first.
- **Still Telegram's:** the rich editor's draft (composer markup, tones) and
  AI summaries.
- **Endpoints** are the ones the providers' own web widget and apps use, with
  the keys those ship. They are not contracted APIs and can stop working.
  Three tries, one and two seconds apart; a refusal such as 403 is final.
- **Not done:** the operating system's translator (AyuGram's "Native"), and
  hiding languages a provider lacks in the language list (the box says
  "Translate failed.").

Live check: `QUILL_LIVE_TRANSLATE=google cargo test --features ui --lib
live_provider -- --ignored --nocapture` (also `yandex`, `microsoft`).
