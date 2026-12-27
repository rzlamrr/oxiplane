//! A typed id in the global search (`oxi::id_search`).
#![deny(clippy::indexing_slicing)]
use super::*;
use crate::telegram::requests::{create_private_chat, get_chat};

impl<S: JsonSender> ConnectDriver<S> {
    /// The query is an id: the loaded chat with it shows at once, and one
    /// that is not loaded is asked of TDLib. The search goes on without the
    /// answer, as it does without the server's supplement.
    pub(super) fn search_by_id(&mut self, query: &str) {
        let Some(id) = self.session.match_loaded_id(query) else {
            return;
        };
        let extra = self.session.request_search(RequestPurpose::SearchChatById);
        let json = if id > 0 {
            create_private_chat(extra, id, false)
        } else {
            get_chat(extra, ChatId(id))
        };
        if self.sender.send_json(&json).is_err() {
            self.session.requests.take(extra);
            self.session.search.search.by_id.cancel();
        }
    }
}
