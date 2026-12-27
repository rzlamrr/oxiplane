//! Since when a group or channel is there, as its profile shows it. Telegram
//! sends one date (`supergroup.date`): the day the user joined, or for
//! anyone else the day the chat was created. AyuGram shows it from a button
//! beside the ID, and for a person asks someone else's bot when they signed
//! up. Oxiplane does not, as that tells the bot whom the user looks at.

use crate::ids::ChatId;
use crate::state::Session;
use crate::telegram::envelope::{ChannelMemberStatus, ChatKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSince {
    Joined(i32),
    Created(i32),
}

impl ChatSince {
    fn of(date: i32, status: ChannelMemberStatus) -> Option<Self> {
        if date <= 0 {
            return None;
        }
        match status {
            // The creator was there from the first day.
            ChannelMemberStatus::Creator
            | ChannelMemberStatus::Left
            | ChannelMemberStatus::Banned => Some(Self::Created(date)),
            ChannelMemberStatus::Administrator
            | ChannelMemberStatus::Member
            | ChannelMemberStatus::Restricted => Some(Self::Joined(date)),
            // Which of the two the date is, is not known.
            ChannelMemberStatus::Unknown => None,
        }
    }
}

impl Session {
    /// `None` for people, for basic groups (Telegram sends no date) and
    /// until the chat's record arrived.
    pub fn chat_since(&self, chat_id: ChatId) -> Option<ChatSince> {
        let chat = self.chats.get(&chat_id.0)?;
        let ChatKind::Supergroup { supergroup_id, .. } = &chat.kind else {
            return None;
        };
        let date = *self.groups.supergroup_dates.get(supergroup_id)?;
        ChatSince::of(date, chat.member_status()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_is_when_a_member_joined_and_when_the_chat_began_for_others() {
        use ChannelMemberStatus::*;
        for (status, since) in [
            (Member, Some(ChatSince::Joined(7))),
            (Administrator, Some(ChatSince::Joined(7))),
            (Restricted, Some(ChatSince::Joined(7))),
            (Creator, Some(ChatSince::Created(7))),
            (Left, Some(ChatSince::Created(7))),
            (Banned, Some(ChatSince::Created(7))),
            (Unknown, None),
        ] {
            assert_eq!(ChatSince::of(7, status), since, "{status:?}");
            assert_eq!(ChatSince::of(0, status), None);
        }
    }

    #[test]
    fn a_profile_reads_the_date_from_the_groups_record() {
        let sink: std::sync::Arc<dyn crate::diagnostics::DiagnosticSink> =
            std::sync::Arc::new(crate::diagnostics::MemorySink::default());
        let seq = std::sync::atomic::AtomicU64::new(0);
        let mut session = Session::new(crate::ids::AccountKey::primary(), sink.clone());
        for json in [
            r#"{"@type":"updateNewChat","chat":{"id":-1000000000005,"title":"News","type":{"@type":"chatTypeSupergroup","supergroup_id":5,"is_channel":true},"unread_count":0}}"#,
            r#"{"@type":"updateNewChat","chat":{"id":7,"title":"Someone","type":{"@type":"chatTypePrivate","user_id":7},"unread_count":0}}"#,
            r#"{"@type":"updateSupergroup","supergroup":{"@type":"supergroup","id":5,"date":1735689600,"is_channel":true,"status":{"@type":"chatMemberStatusMember"}}}"#,
        ] {
            let owned = crate::telegram::client::copy_and_parse(json, &seq, &sink).expect(json);
            session.apply(owned);
        }
        assert_eq!(
            session.chat_since(ChatId(-1000000000005)),
            Some(ChatSince::Joined(1_735_689_600))
        );
        assert_eq!(session.chat_since(ChatId(7)), None);
    }
}
