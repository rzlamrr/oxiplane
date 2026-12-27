//! Who made a set, and its id (AyuGram's "Pack owner" and "Copy ID"), in
//! the set box's ⋯ menu. Telegram builds a set's id from its creator's, so
//! nothing is asked. AyuGram looks an account it does not know up through
//! someone else's bot; Oxiplane copies that account's id instead.
use super::*;
use gpui_kit::component::menu::PopupMenu;
use oxi::oxi::details::pack_owner;

/// What the menu knows about the set's maker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SetOwner {
    /// Someone Telegram has shown here: their chat opens.
    Known(i64),
    /// Only the id is known.
    IdOnly(i64),
}

impl OxiApp {
    /// The maker of `set_id`; `None` for the user's own set and for one
    /// whose id names nobody.
    pub(super) fn sticker_set_owner(&self, set_id: i64) -> Option<SetOwner> {
        let session = self.session()?;
        let owner = pack_owner(set_id).filter(|owner| session.my_user_id != Some(*owner))?;
        let known = session.user(owner).is_some() || self.listed_private_chat(owner).is_some();
        Some(if known {
            SetOwner::Known(owner)
        } else {
            SetOwner::IdOnly(owner)
        })
    }

    /// "Pack Owner": the box closes over the owner's chat, or the owner's
    /// id is copied when Telegram never showed the account here.
    pub(super) fn open_sticker_set_owner(
        &mut self,
        owner: SetOwner,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match owner {
            SetOwner::Known(user_id) => {
                self.close_sticker_set_dialog(cx);
                self.close_kit_dialog_if_done(DialogKind::StickerSet, window, cx);
                self.open_user_chat(user_id, window, cx);
            }
            SetOwner::IdOnly(user_id) => {
                self.copy_profile_text(
                    &user_id.to_string(),
                    tr(keys::Q_OXI_PACK_OWNER_ID_COPIED),
                    cx,
                );
            }
        }
    }
}

/// The two items, under a line of their own. Ids hidden in the settings
/// leave "Copy ID" out, as in a profile.
pub(super) fn owner_items(
    menu: PopupMenu,
    set_id: i64,
    owner: Option<SetOwner>,
    app: &WeakEntity<OxiApp>,
) -> PopupMenu {
    // Ids of sets are unsigned; TDLib gives the same bits signed.
    let id = oxi::oxi::options::user_id_text(set_id).map(|_| (set_id as u64).to_string());
    if owner.is_none() && id.is_none() {
        return menu;
    }
    let mut menu = menu.separator();
    if let Some(owner) = owner {
        let app = app.clone();
        menu = menu.item(
            PopupMenuItem::new(tr(keys::Q_OXI_DETAILS_PACK_OWNER)).on_click(
                move |_, window, cx| {
                    let _ = app.update(cx, |this, cx| {
                        this.open_sticker_set_owner(owner, window, cx);
                    });
                },
            ),
        );
    }
    if let Some(id) = id {
        let app = app.clone();
        menu = menu.item(PopupMenuItem::new(tr(keys::Q_OXI_COPY_PEER_ID)).on_click(
            move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.copy_profile_text(&id, tr(keys::Q_OXI_PEER_ID_COPIED), cx);
                });
            },
        ));
    }
    menu
}
