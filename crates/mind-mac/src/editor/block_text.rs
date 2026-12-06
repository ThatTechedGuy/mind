//! The text of a block, as the operations of the contract define it.

use mind_core::contract::blocks::BlockContent;

/// Returns the text of a block: its inline text, its code, its caption, or its raw Markdown.
///
/// Returns `None` for a divider and for a table, which have no text.
/// Each byte offset of an operation and of a caret is an offset in this text.
pub fn read_block_text(content: &BlockContent) -> Option<&str> {
    match content {
        BlockContent::Text(text)
        | BlockContent::Heading { text, .. }
        | BlockContent::BulletedListItem(text)
        | BlockContent::NumberedListItem(text)
        | BlockContent::ToDo { text, .. }
        | BlockContent::Quote(text) => Some(text.text()),
        BlockContent::Toggle { title, .. }
        | BlockContent::ToggleHeading { title, .. }
        | BlockContent::Callout { title, .. } => Some(title.text()),
        BlockContent::Code { code, .. } => Some(code),
        BlockContent::Image { caption, .. } => Some(caption),
        BlockContent::RawMarkdown(markdown) => Some(markdown),
        BlockContent::Divider | BlockContent::Table(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use mind_core::contract::blocks::{CalloutType, HeadingLevel, ToDoState, ToggleState};
    use mind_core::contract::inlines::{InlineMark, InlineMarkRange, InlineText};
    use mind_core::contract::tables::{Table, TableColumnAlignment};

    use super::*;

    fn inline(text: &str) -> InlineText {
        InlineText::from_plain_text(text)
    }

    #[test]
    fn each_block_with_inline_text_gives_that_text() {
        let contents = [
            BlockContent::Text(inline("日本 é")),
            BlockContent::Heading {
                level: HeadingLevel::Two,
                text: inline("日本 é"),
            },
            BlockContent::BulletedListItem(inline("日本 é")),
            BlockContent::NumberedListItem(inline("日本 é")),
            BlockContent::ToDo {
                state: ToDoState::Done,
                text: inline("日本 é"),
            },
            BlockContent::Toggle {
                state: ToggleState::Open,
                title: inline("日本 é"),
            },
            BlockContent::ToggleHeading {
                level: HeadingLevel::One,
                state: ToggleState::Closed,
                title: inline("日本 é"),
            },
            BlockContent::Quote(inline("日本 é")),
            BlockContent::Callout {
                callout_type: CalloutType::new("note"),
                fold_state: None,
                title: inline("日本 é"),
            },
        ];
        for content in contents {
            assert_eq!(read_block_text(&content), Some("日本 é"), "{content:?}");
        }
    }

    #[test]
    fn text_with_marks_gives_the_text_without_the_marks() {
        let marked = InlineText::new(
            String::from("bold text"),
            vec![InlineMarkRange::new(0..4, InlineMark::Bold)],
        )
        .unwrap();
        assert_eq!(
            read_block_text(&BlockContent::Text(marked)),
            Some("bold text")
        );
    }

    #[test]
    fn code_image_and_raw_markdown_give_their_plain_text() {
        let code = BlockContent::Code {
            language_name: String::from("rust"),
            code: String::from("fn main() {}\n"),
        };
        assert_eq!(read_block_text(&code), Some("fn main() {}\n"));

        let image = BlockContent::Image {
            caption: String::from("A cat"),
            target: String::from("_assets/cat.png"),
        };
        assert_eq!(read_block_text(&image), Some("A cat"));

        let raw_markdown = BlockContent::RawMarkdown(String::from("##### Five"));
        assert_eq!(read_block_text(&raw_markdown), Some("##### Five"));
    }

    #[test]
    fn empty_text_is_a_text_and_not_none() {
        assert_eq!(read_block_text(&BlockContent::Text(inline(""))), Some(""));
    }

    #[test]
    fn divider_and_table_have_no_text() {
        assert_eq!(read_block_text(&BlockContent::Divider), None);
        let table = Table::new(
            vec![inline("Name")],
            vec![TableColumnAlignment::default()],
            vec![vec![inline("Mind")]],
        )
        .unwrap();
        assert_eq!(read_block_text(&BlockContent::Table(table)), None);
    }
}
