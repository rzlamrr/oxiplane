//! The bots domain: bots: inline queries, callback buttons, commands, games and login URLs.
mod account;
mod apply;
mod callback_press;
mod commands;
mod error;
mod owned;
mod purpose;
mod state;
mod widgets;

pub use purpose::*;

pub(crate) use account::{
    BotAccount, BotSeen, forget_bot_chats, has_bot_chats, load_bot_chats, save_bot_chats,
};
pub use callback_press::{CallbackButtonKey, CallbackPress};
pub use owned::*;
pub use state::*;
