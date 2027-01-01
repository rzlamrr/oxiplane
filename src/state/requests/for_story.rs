//! The in-flight requests about one story or story album.

use super::*;

impl RequestRegistry {
    /// Phase 9.1: an in-flight request for a purpose/chat/story triple
    /// (`GetStory` prefetch of a chat's stories).
    pub fn has_purpose_for_story(
        &self,
        purpose: RequestPurpose,
        chat_id: ChatId,
        story_id: i32,
    ) -> bool {
        self.request_for_story_in_flight(purpose, chat_id, story_id)
            .is_some()
    }

    /// The in-flight request for a purpose/chat/story triple.
    pub fn request_for_story_in_flight(
        &self,
        purpose: RequestPurpose,
        chat_id: ChatId,
        story_id: i32,
    ) -> Option<RequestId> {
        self.chat_pending(chat_id)
            .find(|p| p.purpose == purpose && p.story_id() == Some(story_id))
            .map(|p| p.id)
    }

    /// Phase 9.7: an in-flight request for a purpose/chat/album triple
    /// (`GetStoryAlbumStories` per album).
    pub fn has_purpose_for_story_album(
        &self,
        purpose: RequestPurpose,
        chat_id: ChatId,
        story_album_id: i32,
    ) -> bool {
        self.chat_pending(chat_id)
            .any(|p| p.purpose == purpose && p.story_album_id() == Some(story_album_id))
    }
}
