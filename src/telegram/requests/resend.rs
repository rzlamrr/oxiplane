//! Requests of the message tools (`crate::oxi::resend`): a message sent
//! again with content already built, and a copy TDLib makes by itself.
use super::{SendReply, message_send_options, message_topic_value, send_reply_value};
use crate::composer::SendOptions;
use crate::ids::{ChatId, MessageId, RequestId, TopicId};
use serde_json::{Value, json};

/// `sendMessage` with a finished `inputMessage*`.
pub fn send_built_content(
    extra: RequestId,
    chat_id: ChatId,
    topic_id: Option<TopicId>,
    reply_to: Option<&SendReply>,
    options: &SendOptions,
    content: Value,
) -> String {
    json!({
        "@type": "sendMessage",
        "@extra": extra.as_extra(),
        "chat_id": chat_id.0,
        "topic_id": message_topic_value(topic_id),
        "reply_to": send_reply_value(reply_to),
        "options": message_send_options(options),
        "reply_markup": Value::Null,
        "input_message_content": content,
    })
    .to_string()
}

/// `inputMessageForwarded` that drops the sender: a copy of a message
/// Telegram lets the user forward.
pub fn input_message_copy(from_chat_id: ChatId, message_id: MessageId) -> Value {
    json!({
        "@type": "inputMessageForwarded",
        "from_chat_id": from_chat_id.0,
        "message_id": message_id.0,
        "in_game_share": false,
        "replace_video_start_timestamp": false,
        "new_video_start_timestamp": 0,
        "copy_options": {
            "@type": "messageCopyOptions",
            "send_copy": true,
            "replace_caption": false,
            "new_caption": Value::Null,
            "new_show_caption_above_media": false,
        },
    })
}
