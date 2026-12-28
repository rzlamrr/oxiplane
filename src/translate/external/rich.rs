//! The texts of a rich message, taken out for translation and put back.
//! The providers take plain text, so a translated block keeps its shape
//! (heading, list, table) and loses its inline styling.

use crate::rich::RichBlock;
use crate::text::TextEntity;

/// One text of a block, with the entities that style it (a caption or a
/// table cell has none).
type Slot<'a> = (&'a mut String, Option<&'a mut Vec<TextEntity>>);

fn slots(blocks: &mut [RichBlock]) -> Vec<Slot<'_>> {
    let mut slots: Vec<Slot<'_>> = Vec::new();
    for block in blocks {
        match block {
            RichBlock::Paragraph { text, entities, .. }
            | RichBlock::Heading { text, entities, .. } => slots.push((text, Some(entities))),
            RichBlock::List { items, .. } => {
                for item in items {
                    slots.push((&mut item.text, Some(&mut item.entities)));
                }
            }
            RichBlock::Collapsible {
                header,
                header_entities,
                body,
                body_entities,
                body_blocks,
                ..
            } => {
                slots.push((header, Some(header_entities)));
                if body_blocks.is_empty() {
                    slots.push((body, Some(body_entities)));
                } else {
                    slots.extend(self::slots(body_blocks));
                }
            }
            RichBlock::Document { caption, .. }
            | RichBlock::Photo { caption, .. }
            | RichBlock::Video { caption, .. } => slots.push((caption, None)),
            RichBlock::Collage { blocks, caption } => {
                slots.extend(self::slots(blocks));
                slots.push((caption, None));
            }
            RichBlock::Table { rows } => {
                slots.extend(rows.iter_mut().flatten().map(|cell| (cell, None)));
            }
            RichBlock::ButtonRow { .. }
            | RichBlock::Divider
            | RichBlock::Empty
            | RichBlock::Unsupported { .. } => {}
        }
    }
    slots.retain(|(text, _)| text.chars().any(char::is_alphabetic));
    slots
}

/// The texts of `blocks` that have something to translate, in order.
pub fn texts(blocks: &[RichBlock]) -> Vec<String> {
    // The walk is written once, for the mutable side.
    let mut blocks = blocks.to_vec();
    slots(&mut blocks)
        .into_iter()
        .map(|(text, _)| std::mem::take(text))
        .collect()
}

/// Put `translated` (the answers for [`texts`]) in place of the originals.
pub fn replace(
    blocks: &mut [RichBlock],
    translated: Vec<String>,
    entities_of: impl Fn(&str) -> Vec<TextEntity>,
) {
    for ((text, entities), translation) in slots(blocks).into_iter().zip(translated) {
        *text = translation;
        if let Some(entities) = entities {
            *entities = entities_of(text);
        }
    }
}
