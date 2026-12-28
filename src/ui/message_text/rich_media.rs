//! Photo and video blocks inside rich messages share history media geometry,
//! the bounded preview cache, and the full-screen viewer.
use super::rich_block_element::RichRenderContext;
use super::*;
use crate::ui::message_media::{MediaDisc, download_fraction, media_disc, video_badge};
use oxi::album::{ALBUM_MAX_ITEMS, ALBUM_SPACING, layout_bounds, layout_media_group};
use oxi::telegram::envelope::{MiniThumbnail, PhotoContent, VideoContent};

enum Visual<'a> {
    Photo(&'a PhotoContent),
    Video(&'a VideoContent),
}

impl<'a> Visual<'a> {
    fn from_block(block: &'a RichBlock) -> Option<Self> {
        match block {
            RichBlock::Photo {
                media: Some(media), ..
            } => Some(Self::Photo(&media.content)),
            RichBlock::Video {
                media: Some(media), ..
            } => Some(Self::Video(&media.content)),
            _ => None,
        }
    }

    fn dimensions(&self) -> (i32, i32) {
        let (w, h) = match self {
            Self::Photo(photo) => photo
                .largest_size()
                .map(|s| (s.width, s.height))
                .unwrap_or((1, 1)),
            Self::Video(video) => (video.width, video.height),
        };
        (w.max(1), h.max(1))
    }

    fn file(&self) -> Option<FileId> {
        match self {
            Self::Photo(photo) => photo.open_file_id(),
            Self::Video(video) => video.play_file_id(),
        }
    }

    fn covered(&self) -> bool {
        match self {
            Self::Photo(photo) => photo.has_spoiler || photo.is_secret,
            Self::Video(video) => video.has_spoiler || video.is_secret,
        }
    }

    fn mini(&self) -> Option<&MiniThumbnail> {
        match self {
            Self::Photo(photo) => photo.minithumbnail.as_ref(),
            Self::Video(video) => video.minithumbnail.as_ref(),
        }
    }

    fn path(&self, history: &RichRenderContext<'_>) -> Option<PathBuf> {
        if self.covered() {
            return None;
        }
        match self {
            Self::Photo(photo) => photo_display_path(photo, history.files, history.roots),
            Self::Video(video) => video
                .still_thumb()
                .and_then(|id| history.files.get(&id.0))
                .and_then(|f| f.usable_path())
                .and_then(|path| sandboxed_display_path(path, history.roots)),
        }
    }
}

fn tile(
    visual: &Visual<'_>,
    id: String,
    chat: ChatId,
    message: MessageId,
    size: (Pixels, Pixels),
    history: &RichRenderContext<'_>,
    cx: &mut Context<OxiApp>,
) -> AnyElement {
    let (w, h) = size;
    let path = visual.path(history);
    let covered = visual.covered();
    let picture = path.as_ref().map(|path| {
        img(super::super::image_budget::sized_media(
            path,
            size,
            Some(visual.dimensions()),
            super::super::image_budget::Fit::Cover,
        ))
        .absolute()
        .inset_0()
        .size_full()
        .object_fit(ObjectFit::Cover)
    });
    // Leave the low-resolution image underneath the real image while its
    // decode is pending as well as while the download is pending.
    let mini = visual
        .mini()
        .filter(|mini| !covered && !mini.data.is_empty())
        .map(|mini| {
            img(super::super::mini_image::mini_image(mini))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
        });
    let file = visual.file().filter(|id| id.0 != 0);
    let disc = file.and_then(|file| {
        if covered {
            return None;
        }
        if file_is_downloading(file, history.files, history.downloading) {
            return Some(MediaDisc::Progress(download_fraction(file, history.files)));
        }
        match visual {
            Visual::Video(_) => Some(MediaDisc::Play),
            Visual::Photo(_) if path.is_none() => Some(MediaDisc::Download),
            _ => None,
        }
    });
    let duration = match visual {
        Visual::Video(video) => Some(video_badge(
            oxi::voice::format_voice_duration(video.duration),
            false,
        )),
        _ => None,
    };
    let mut frame = div()
        .id(id.clone())
        .relative()
        .w(w)
        .h(h)
        .flex_none()
        .overflow_hidden()
        .bg(fill_muted())
        .children(mini)
        .children(picture)
        .children(duration)
        .children(disc.map(|disc| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(media_disc(format!("{id}-disc"), disc))
        }));
    if let Some(file) = file.filter(|_| !covered) {
        frame = frame
            .role(Role::Button)
            .aria_label(tr(keys::Q_MEDIA_OPEN_ALBUM_MEDIA))
            .tab_index(0)
            .cursor_pointer()
            .on_click(cx.listener(move |this, event, _, cx| {
                if !super::super::selectable_text::was_drag(event) {
                    this.open_rich_media(chat, message, file, cx);
                }
            }));
    }
    frame.into_any_element()
}

pub(super) fn single(
    block: &RichBlock,
    index: usize,
    chat: ChatId,
    message: MessageId,
    history: &RichRenderContext<'_>,
    cx: &mut Context<OxiApp>,
) -> Option<AnyElement> {
    let visual = Visual::from_block(block)?;
    let (width, height) = visual.dimensions();
    let ratio = width as f32 / height as f32;
    let w = (history.width as f32).min(320. * ratio).max(1.);
    let caption = match block {
        RichBlock::Photo { caption, .. } | RichBlock::Video { caption, .. } => caption,
        _ => return None,
    };
    Some(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().rounded_md().overflow_hidden().w(px(w)).child(tile(
                &visual,
                format!("rich-media-{}-{index}", message.0),
                chat,
                message,
                (px(w), px((w / ratio).max(1.))),
                history,
                cx,
            )))
            .when(!caption.is_empty(), |this| {
                this.child(div().text_sm().child(caption.clone()))
            })
            .into_any_element(),
    )
}

/// Preserve the positional layout of a collage. Chunk unusually large
/// groups to bound the album solver, which is designed for up to 10 items.
pub(super) fn collage(
    blocks: &[RichBlock],
    caption: &str,
    index: usize,
    chat: ChatId,
    message: MessageId,
    history: &RichRenderContext<'_>,
    cx: &mut Context<OxiApp>,
) -> Option<AnyElement> {
    let visuals: Vec<_> = blocks
        .iter()
        .map(Visual::from_block)
        .collect::<Option<_>>()?;
    if visuals.is_empty() {
        return None;
    }
    let width = history.width.max(1);
    let mut column = div().flex().flex_col().gap_1();
    for (chunk_no, group) in visuals.chunks(ALBUM_MAX_ITEMS).enumerate() {
        let sizes: Vec<_> = group.iter().map(Visual::dimensions).collect();
        let layout = layout_media_group(
            &sizes,
            oxi::album::ALBUM_MAX_WIDTH,
            oxi::album::ALBUM_MIN_WIDTH,
            ALBUM_SPACING,
        );
        let layout = oxi::album::scale_layout(&layout, width, ALBUM_SPACING);
        let (w, h) = layout_bounds(&layout);
        let mut mosaic = div()
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .rounded_md()
            .overflow_hidden();
        for (tile_no, (visual, part)) in group.iter().zip(&layout).enumerate() {
            mosaic = mosaic.child(
                div()
                    .absolute()
                    .left(px(part.x as f32))
                    .top(px(part.y as f32))
                    .child(tile(
                        visual,
                        format!("rich-collage-{}-{index}-{chunk_no}-{tile_no}", message.0),
                        chat,
                        message,
                        (px(part.width as f32), px(part.height as f32)),
                        history,
                        cx,
                    )),
            );
        }
        column = column.child(mosaic);
    }
    Some(
        column
            .when(!caption.is_empty(), |this| {
                this.child(div().text_sm().child(caption.to_owned()))
            })
            .into_any_element(),
    )
}
