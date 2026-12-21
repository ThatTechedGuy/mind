//! What: This file is responsible for the bytes of the values of a kind, such as the open state
//! of a toggle. They are in the `data` column of a block.
//! Why: the `kind` column holds one code for each kind. The kinds of Slice 4 have values that do
//! not fit in a code, such as the width of a picture. The kinds of today must cost no bytes.
//! How: `encode` gives the bytes of a kind, and `decode` gives the kind back from its code and
//! its bytes. A toggle and each toggle heading have one byte: 1 when it is open, 0 when it is
//! closed. A callout has one byte: the code of its colour. A tabs block has one byte: the index
//! of its active tab. A picture has 10 bytes: its width (2), and the width (4) and the height (4)
//! of its file, little-endian. An artifact has 3 bytes: its flags, then the height of its page
//! (2), little-endian. Flag 1 is on when it shows its page, and flag 2 is on when it has the
//! internet. An artifact of step 4.6 has flag 2 off, thus it opens with no internet. A table has
//! 25 bytes: its flags, then the 24 widths of its columns. Flag 1 is on for a header row, and
//! flag 2 for a header column. A cell has one byte: the code of its fill. A cell of steps 5.1 to
//! 5.4 has no byte, and it has no fill. The id of the file of a picture is in the `asset` column,
//! which `asset` gives, thus the database can find the files that the blocks use. The other
//! kinds, also a tab and a table row, have no bytes, because their codes hold their values. Each
//! `match` has no `_` arm, thus a new kind must say its bytes. `decode` refuses bytes or a file
//! that do not fit the kind, because they are damage.

use mind_editor::{Artifact, AssetId, BlockKind, Colour, Picture, Table};
use uuid::Uuid;

/// The bytes of the values of `kind` that its code does not hold. Empty for most kinds.
pub(super) fn encode(kind: BlockKind) -> Vec<u8> {
    match kind {
        BlockKind::Toggle { open }
        | BlockKind::ToggleHeading1 { open }
        | BlockKind::ToggleHeading2 { open }
        | BlockKind::ToggleHeading3 { open }
        | BlockKind::ToggleHeading4 { open } => vec![u8::from(open)],
        BlockKind::Callout { colour } => vec![colour.code()],
        BlockKind::Tabs { active } => vec![active],
        BlockKind::Image(picture) => {
            let mut bytes = Vec::with_capacity(10);
            bytes.extend_from_slice(&picture.width.to_le_bytes());
            bytes.extend_from_slice(&picture.size.0.to_le_bytes());
            bytes.extend_from_slice(&picture.size.1.to_le_bytes());
            bytes
        }
        BlockKind::Artifact(artifact) => {
            let [h0, h1] = artifact.height.to_le_bytes();
            let flags = u8::from(artifact.page) | (u8::from(artifact.internet) << 1);
            vec![flags, h0, h1]
        }
        BlockKind::Table(table) => {
            let flags = u8::from(table.header_row) | (u8::from(table.header_column) << 1);
            [flags].into_iter().chain(table.widths).collect()
        }
        BlockKind::TableCell { fill } => vec![fill.code()],
        BlockKind::Paragraph
        | BlockKind::Heading1
        | BlockKind::Heading2
        | BlockKind::Heading3
        | BlockKind::Heading4
        | BlockKind::BulletItem
        | BlockKind::NumberedItem
        | BlockKind::Todo { .. }
        | BlockKind::Quote
        | BlockKind::Divider
        | BlockKind::Code { .. }
        | BlockKind::Tab
        | BlockKind::TableRow => Vec::new(),
    }
}

/// The id of the file of `kind`, for the `asset` column. `None` for a kind with no file.
pub(super) fn asset(kind: BlockKind) -> Option<Uuid> {
    Some(kind.picture()?.asset?.uuid())
}

/// The kind with the database code `code`, the values in `bytes`, and the file `asset`. `None`
/// for a code that this version does not know, or bytes or a file that do not fit the kind.
pub(super) fn decode(code: u8, bytes: &[u8], asset: Option<Uuid>) -> Option<BlockKind> {
    let kind = BlockKind::from_code(code)?;
    // Only a picture has a file.
    if kind.picture().is_none() && asset.is_some() {
        return None;
    }
    match (kind, bytes) {
        (
            BlockKind::Toggle { .. }
            | BlockKind::ToggleHeading1 { .. }
            | BlockKind::ToggleHeading2 { .. }
            | BlockKind::ToggleHeading3 { .. }
            | BlockKind::ToggleHeading4 { .. },
            bytes,
        ) => match bytes {
            [open @ (0 | 1)] => Some(kind.with_open(*open == 1)),
            _ => None,
        },
        (BlockKind::Callout { .. }, bytes) => match bytes {
            [code] => Colour::from_code(*code).map(|colour| BlockKind::Callout { colour }),
            _ => None,
        },
        (BlockKind::Tabs { .. }, bytes) => match bytes {
            [active] => Some(BlockKind::Tabs { active: *active }),
            _ => None,
        },
        (BlockKind::Image(_), bytes) => {
            let bytes: &[u8; 10] = bytes.try_into().ok()?;
            let [w0, w1, x0, x1, x2, x3, y0, y1, y2, y3] = *bytes;
            Some(BlockKind::Image(Picture {
                asset: asset.map(AssetId::from_uuid),
                width: u16::from_le_bytes([w0, w1]),
                size: (
                    u32::from_le_bytes([x0, x1, x2, x3]),
                    u32::from_le_bytes([y0, y1, y2, y3]),
                ),
            }))
        }
        (BlockKind::Artifact(_), bytes) => match bytes {
            [flags @ 0..=3, h0, h1] => Some(BlockKind::Artifact(Artifact {
                page: flags & 1 != 0,
                internet: flags & 2 != 0,
                height: u16::from_le_bytes([*h0, *h1]),
            })),
            _ => None,
        },
        (BlockKind::Table(_), bytes) => match bytes.split_first() {
            Some((flags @ 0..=3, widths)) => Some(BlockKind::Table(Table {
                header_row: flags & 1 != 0,
                header_column: flags & 2 != 0,
                widths: widths.try_into().ok()?,
            })),
            _ => None,
        },
        // A cell of steps 5.1 to 5.4 has no byte, thus no fill.
        (BlockKind::TableCell { .. }, bytes) => match bytes {
            [] => Some(BlockKind::CELL),
            [code] => Colour::from_code(*code).map(|fill| BlockKind::TableCell { fill }),
            _ => None,
        },
        (
            BlockKind::Paragraph
            | BlockKind::Heading1
            | BlockKind::Heading2
            | BlockKind::Heading3
            | BlockKind::Heading4
            | BlockKind::BulletItem
            | BlockKind::NumberedItem
            | BlockKind::Todo { .. }
            | BlockKind::Quote
            | BlockKind::Divider
            | BlockKind::Code { .. }
            | BlockKind::Tab
            | BlockKind::TableRow,
            bytes,
        ) => bytes.is_empty().then_some(kind),
    }
}

#[cfg(test)]
mod tests {
    use mind_editor::code::Language;

    use super::*;

    /// Random kinds with random values, also a tab, a tabs block, a picture, an artifact with
    /// each state of its internet switch, and the parts of a table, go to a code, bytes, and a
    /// file, and back with no change. Bytes or a file that do not fit the kind are damage.
    #[test]
    fn random_kinds_go_to_bytes_and_back() {
        let mut seed = 11u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        // A tab, a table row, and a cell are not in the menus, thus not in `ALL`.
        let parts = [BlockKind::Tab, BlockKind::TableRow, BlockKind::CELL];
        let kinds: Vec<_> = BlockKind::ALL.into_iter().chain(parts).collect();
        for _ in 0..500 {
            let kind = match kinds[below(kinds.len())] {
                BlockKind::Todo { .. } => BlockKind::Todo {
                    checked: below(2) == 0,
                },
                BlockKind::Code { .. } => BlockKind::Code {
                    language: [None, Some(Language::ALL[below(Language::ALL.len())])][below(2)],
                },
                BlockKind::Callout { .. } => BlockKind::Callout {
                    colour: Colour::ALL[below(Colour::ALL.len())],
                },
                BlockKind::Tabs { .. } => BlockKind::Tabs {
                    active: below(256) as u8,
                },
                BlockKind::Image(_) => BlockKind::Image(Picture {
                    asset: [None, Some(AssetId::new())][below(2)],
                    width: below(65_536) as u16,
                    size: (below(1 << 20) as u32, below(1 << 20) as u32),
                }),
                BlockKind::Artifact(_) => BlockKind::Artifact(Artifact {
                    page: below(2) == 0,
                    internet: below(2) == 0,
                    height: below(65_536) as u16,
                }),
                BlockKind::TableCell { .. } => BlockKind::TableCell {
                    fill: Colour::ALL[below(Colour::ALL.len())],
                },
                BlockKind::Table(_) => BlockKind::Table(Table {
                    header_row: below(2) == 0,
                    header_column: below(2) == 0,
                    widths: std::array::from_fn(|_| below(256) as u8),
                }),
                // A toggle or a toggle heading gets a random open state.
                kind => kind.with_open(below(2) == 0),
            };
            let (bytes, file) = (encode(kind), asset(kind));
            assert_eq!(decode(kind.code(), &bytes, file), Some(kind));
            let mut damaged = bytes.clone();
            damaged.push(below(256) as u8);
            assert_eq!(decode(kind.code(), &damaged, file), None, "{kind:?}");
            // A file on a kind that is not a picture is damage.
            if kind.picture().is_none() {
                assert_eq!(decode(kind.code(), &bytes, Some(Uuid::now_v7())), None);
            }
        }
        // A toggle or a toggle heading with no byte, or with a byte that is not 0 or 1, is
        // damage.
        for kind in BlockKind::ALL
            .into_iter()
            .filter(|kind| kind.open().is_some())
        {
            assert_eq!(decode(kind.code(), &[], None), None, "{kind:?}");
            assert_eq!(decode(kind.code(), &[2], None), None, "{kind:?}");
        }
        // A callout with no byte, or with a byte that is not a colour, is damage.
        let callout = BlockKind::Callout {
            colour: Colour::Gray,
        }
        .code();
        assert_eq!(decode(callout, &[], None), None);
        assert_eq!(decode(callout, &[Colour::ALL.len() as u8], None), None);
        // A tabs block with no byte is damage.
        assert_eq!(
            decode(BlockKind::Tabs { active: 0 }.code(), &[], None),
            None
        );
        // A picture with no bytes is damage.
        assert_eq!(
            decode(BlockKind::Image(Picture::EMPTY).code(), &[], None),
            None
        );
        // An artifact with no bytes, or with a flag that is not known, is damage. An artifact
        // of step 4.6, with only the flag of the page, has no internet.
        let artifact = BlockKind::Artifact(Artifact::NEW).code();
        assert_eq!(decode(artifact, &[], None), None);
        assert_eq!(decode(artifact, &[4, 0, 1], None), None);
        let old = BlockKind::Artifact(Artifact {
            page: true,
            internet: false,
            height: 400,
        });
        assert_eq!(decode(artifact, &[1, 0x90, 0x01], None), Some(old));
        // A table with a flag that is not known, or with too few widths, is damage.
        let table = BlockKind::Table(Table::NEW);
        let mut bytes = encode(table);
        assert_eq!(decode(table.code(), &bytes, None), Some(table));
        bytes[0] = 4;
        assert_eq!(decode(table.code(), &bytes, None), None);
        assert_eq!(decode(table.code(), &[0; 24], None), None);
    }
}
