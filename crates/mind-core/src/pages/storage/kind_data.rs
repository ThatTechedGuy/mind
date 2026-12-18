//! What: This file is responsible for the bytes of the values of a kind, such as the open state
//! of a toggle. They are in the `data` column of a block.
//! Why: the `kind` column holds one code for each kind. The kinds of Slice 4 have values that do
//! not fit in a code, such as the width of a picture. The kinds of today must cost no bytes.
//! How: `encode` gives the bytes of a kind, and `decode` gives the kind back from its code and
//! its bytes. A toggle and each toggle heading have one byte: 1 when it is open, 0 when it is
//! closed. A callout has one byte: the code of its colour. A tabs block has one byte: the index
//! of its active tab. The other kinds, also a tab, have no bytes,
//! because their codes hold their values. Each `match` has no `_` arm, thus a
//! new kind must say its bytes. `decode` refuses bytes that do not fit the kind, because they
//! are damage.

use mind_editor::{BlockKind, Colour};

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
        | BlockKind::Tab => Vec::new(),
    }
}

/// The kind with the database code `code` and the values in `bytes`. `None` for a code that
/// this version does not know, or bytes that do not fit the kind.
pub(super) fn decode(code: u8, bytes: &[u8]) -> Option<BlockKind> {
    let kind = BlockKind::from_code(code)?;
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
            | BlockKind::Tab,
            bytes,
        ) => bytes.is_empty().then_some(kind),
    }
}

#[cfg(test)]
mod tests {
    use mind_editor::code::Language;

    use super::*;

    /// Random kinds with random values, also a tab and a tabs block, go to a code and bytes, and
    /// back with no change. Bytes
    /// that do not fit the kind are damage.
    #[test]
    fn random_kinds_go_to_bytes_and_back() {
        let mut seed = 11u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        // A tab is not in the menus, thus not in `ALL`.
        let kinds: Vec<_> = BlockKind::ALL.into_iter().chain([BlockKind::Tab]).collect();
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
                // A toggle or a toggle heading gets a random open state.
                kind => kind.with_open(below(2) == 0),
            };
            let bytes = encode(kind);
            assert_eq!(decode(kind.code(), &bytes), Some(kind));
            let mut damaged = bytes.clone();
            damaged.push(below(256) as u8);
            assert_eq!(decode(kind.code(), &damaged), None, "{kind:?}");
        }
        // A toggle or a toggle heading with no byte, or with a byte that is not 0 or 1, is
        // damage.
        for kind in BlockKind::ALL
            .into_iter()
            .filter(|kind| kind.open().is_some())
        {
            assert_eq!(decode(kind.code(), &[]), None, "{kind:?}");
            assert_eq!(decode(kind.code(), &[2]), None, "{kind:?}");
        }
        // A callout with no byte, or with a byte that is not a colour, is damage.
        let callout = BlockKind::Callout {
            colour: Colour::Gray,
        }
        .code();
        assert_eq!(decode(callout, &[]), None);
        assert_eq!(decode(callout, &[Colour::ALL.len() as u8]), None);
        // A tabs block with no byte is damage.
        assert_eq!(decode(BlockKind::Tabs { active: 0 }.code(), &[]), None);
    }
}
