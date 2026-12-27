//! Connect driver: the sticker panel's category strip (tdesktop
//! `SearchWithGroups` over `Data::EmojiStatuses::stickerGroupsValue`).
use super::*;
use crate::state::RequestPurpose;
use crate::telegram::EmojiCategorySource;
use crate::telegram::requests::{
    get_added_stickers, get_premium_stickers, get_sticker_categories, search_stickers,
};

/// Stickers asked for when a category is chosen (the TDLib maximum).
const CATEGORY_LIMIT: i32 = 100;
/// Stickers asked for among the added sets, which TDLib finds on its own.
const ADDED_LIMIT: i32 = 200;

fn only_added() -> bool {
    crate::oxi::options::current().search_added_stickers
}

impl<S: JsonSender> ConnectDriver<S> {
    /// Ask for the category strip while nothing was asked yet. A failed
    /// ask (a refused send included) stays `Failed` until the panel opens
    /// again (`set_media_panel_mode` calls `clear_error`), so a render never
    /// re-asks.
    pub fn fetch_sticker_categories(&mut self) -> Result<(), ConnectSendError> {
        if !self.session.stickers.emoji.sticker_categories.is_idle() {
            return Ok(());
        }
        if !self.chats_path_active() {
            self.session
                .stickers
                .emoji
                .sticker_categories
                .fail(crate::lang::tr(
                    crate::lang::keys::Q_MEDIA_COULDNT_UPDATE_STICKERS_TRY_AGAIN,
                ));
            return Err(ConnectSendError::InvalidRequest);
        }
        let sent = self.sticker_request(RequestPurpose::GetStickerCategories, |id| {
            get_sticker_categories(id)
        });
        match sent {
            Ok(Some(request)) => {
                let categories = &mut self.session.stickers.emoji.sticker_categories;
                categories.begin_with(request);
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(err) => {
                // A send that never left is a failed ask, not an idle one:
                // the strip must not ask again from the next render.
                self.session
                    .stickers
                    .emoji
                    .sticker_categories
                    .fail(crate::lang::tr(
                        crate::lang::keys::Q_MEDIA_COULDNT_UPDATE_STICKERS_TRY_AGAIN,
                    ));
                Err(err)
            }
        }
    }

    /// Show the stickers of a category as the panel's found stickers:
    /// `searchStickers` for the category's emoji, `getPremiumStickers` for
    /// the Premium category.
    pub fn search_sticker_category(
        &mut self,
        source: &EmojiCategorySource,
    ) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let emojis = match source {
            EmojiCategorySource::Search(emojis) if !emojis.is_empty() => emojis.join(" "),
            EmojiCategorySource::Premium => String::new(),
            _ => return Err(ConnectSendError::InvalidRequest),
        };
        // A chosen category replaces whatever the typed search found: its
        // fetch is cancelled, so the earlier answer matches nothing.
        self.session
            .stickers
            .stickers
            .lists
            .search_stickers
            .cancel();
        self.session.stickers.stickers.search =
            crate::state::StickerSearchResults::category(source.clone());
        self.sticker_request(RequestPurpose::SearchStickers, |id| {
            if matches!(source, EmojiCategorySource::Premium) {
                get_premium_stickers(id, CATEGORY_LIMIT)
            } else if only_added() {
                get_added_stickers(id, &emojis, ADDED_LIMIT)
            } else {
                search_stickers(id, &emojis, "", 0, CATEGORY_LIMIT)
            }
        })
        .map(|_| ())
    }

    /// The sticker panel's typed search: public stickers, or those of the
    /// added sets alone (Oxi's "Search only stickers you added").
    pub fn search_panel_stickers(&mut self, query: &str) -> Result<(), ConnectSendError> {
        if !only_added() || query.trim().is_empty() {
            return self.search_sticker_picker(query);
        }
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        self.forget_sticker_search();
        let search = crate::state::StickerSearchResults::typed(query);
        let query = search.query.typed().to_string();
        self.session.stickers.stickers.search = search;
        self.sticker_request(RequestPurpose::SearchStickers, |id| {
            get_added_stickers(id, &query, ADDED_LIMIT)
        })
        .map(|_| ())
    }

    /// Drop what the last search found and what it still waits for: the
    /// panel asks again when it shows a search.
    pub fn forget_sticker_search(&mut self) {
        let stickers = &mut self.session.stickers.stickers;
        stickers.lists.reset_search();
        stickers.search = Default::default();
        self.session.revision += 1;
    }
}
