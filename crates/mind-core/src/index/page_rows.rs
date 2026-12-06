//! The rows of one page for `index.db`: the search text, the links, and the property values.

use std::collections::HashSet;

use crate::contract::blocks::{Block, BlockContent, BlockKeySource};
use crate::contract::inlines::{InlineMark, InlineText};
use crate::contract::page_markdown::PageTextParser;
use crate::contract::page_properties::{PageProperty, PropertiesYamlEditor, PropertyValue};
use crate::contract::pages::Page;

/// One `[[...]]` link of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PageLinkRow {
    /// The target without the `#heading` part.
    pub(super) target: String,
    /// The text of the block that has the link.
    pub(super) context: String,
}

/// One value of one page property, as the `page_properties` table keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PropertyValueRow {
    pub(super) name: String,
    /// A single value has the position 0. Each text of a list has its own position.
    pub(super) position: usize,
    pub(super) text_value: Option<String>,
    pub(super) number_value: Option<f64>,
}

/// The rows of one page, in the form of the tables of `index.db`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PageRows {
    /// The text of the blocks without Markdown syntax. A line break comes after each text.
    pub(super) search_body: String,
    pub(super) links: Vec<PageLinkRow>,
    pub(super) property_values: Vec<PropertyValueRow>,
}

/// Reads the text of a page file into its rows, with the Markdown module and the page
/// properties module.
pub(super) struct PageRowsReader {
    page_parser: Box<dyn PageTextParser + Send>,
    properties_editor: Box<dyn PropertiesYamlEditor + Send>,
    /// The index does not keep the keys, but the parser needs a source.
    block_keys: BlockKeySource,
}

impl PageRowsReader {
    /// Makes a reader that uses the two modules.
    pub(super) fn new(
        page_parser: Box<dyn PageTextParser + Send>,
        properties_editor: Box<dyn PropertiesYamlEditor + Send>,
    ) -> Self {
        Self {
            page_parser,
            properties_editor,
            block_keys: BlockKeySource::new(),
        }
    }

    /// Returns the rows of a page text.
    ///
    /// Properties that are not a YAML mapping give no property rows. The page keeps its search
    /// text and its links, because the user can still read them.
    pub(super) fn read_page_rows(&self, page_text: String) -> PageRows {
        let parsed_page = self
            .page_parser
            .parse_page_text(page_text, &self.block_keys);
        let page = parsed_page.page();
        let properties = page
            .properties_yaml()
            .and_then(|yaml| self.properties_editor.read_page_properties(yaml).ok())
            .unwrap_or_default();
        PageRows {
            search_body: make_search_body(page),
            links: list_page_links(page),
            property_values: make_property_value_rows(&properties),
        }
    }
}

/// One text of a block that the index keeps.
enum BlockText<'a> {
    /// A text that can have links.
    Inline(&'a InlineText),
    /// A text with no links: code, an image caption, or raw Markdown.
    Plain(&'a str),
}

/// Returns each text of one block, without its child blocks, in the order of the block.
fn list_block_texts(content: &BlockContent) -> Vec<BlockText<'_>> {
    match content {
        BlockContent::Text(text)
        | BlockContent::Heading { text, .. }
        | BlockContent::BulletedListItem(text)
        | BlockContent::NumberedListItem(text)
        | BlockContent::ToDo { text, .. }
        | BlockContent::Quote(text)
        | BlockContent::Toggle { title: text, .. }
        | BlockContent::ToggleHeading { title: text, .. }
        | BlockContent::Callout { title: text, .. } => vec![BlockText::Inline(text)],
        BlockContent::Table(table) => table
            .header_cells()
            .iter()
            .chain(table.rows().iter().flatten())
            .map(BlockText::Inline)
            .collect(),
        BlockContent::Code { code, .. } => vec![BlockText::Plain(code)],
        BlockContent::Image { caption, .. } => vec![BlockText::Plain(caption)],
        BlockContent::RawMarkdown(markdown) => vec![BlockText::Plain(markdown)],
        BlockContent::Divider => Vec::new(),
    }
}

/// Calls `visit` for each text of each block, at each depth, in the order of the page.
fn visit_block_texts<'a>(blocks: &'a [Block], visit: &mut impl FnMut(&BlockText<'a>)) {
    for block in blocks {
        for block_text in list_block_texts(block.content()) {
            visit(&block_text);
        }
        visit_block_texts(block.child_blocks(), visit);
    }
}

fn make_search_body(page: &Page) -> String {
    let mut search_body = String::new();
    visit_block_texts(page.blocks(), &mut |block_text| {
        let text = match block_text {
            BlockText::Inline(inline_text) => inline_text.text(),
            BlockText::Plain(text) => text,
        };
        if !text.is_empty() {
            search_body.push_str(text);
            search_body.push('\n');
        }
    });
    search_body
}

fn list_page_links(page: &Page) -> Vec<PageLinkRow> {
    let mut links = Vec::new();
    visit_block_texts(page.blocks(), &mut |block_text| {
        let BlockText::Inline(inline_text) = block_text else {
            return;
        };
        for mark_range in inline_text.mark_ranges() {
            let InlineMark::PageLink { target } = mark_range.mark() else {
                continue;
            };
            let target = remove_heading_part(target.as_str());
            // `[[#Heading]]` points to the same page. It is not a link to a page.
            if !target.is_empty() {
                links.push(PageLinkRow {
                    target: target.to_owned(),
                    context: inline_text.text().to_owned(),
                });
            }
        }
    });
    links
}

/// Returns the target without its `#heading` part or its `#^block` part.
fn remove_heading_part(target: &str) -> &str {
    target
        .split_once('#')
        .map_or(target, |(page_part, _heading_part)| page_part)
        .trim()
}

/// Returns the rows of the properties.
///
/// A name that occurs two times keeps only its first value, as the table has one row for each
/// name and position.
fn make_property_value_rows(properties: &[PageProperty]) -> Vec<PropertyValueRow> {
    let mut names = HashSet::new();
    let mut rows = Vec::new();
    for property in properties {
        let name = property.name().as_str();
        if !names.insert(name) {
            continue;
        }
        let row = |position, text_value, number_value| PropertyValueRow {
            name: name.to_owned(),
            position,
            text_value,
            number_value,
        };
        match property.value() {
            PropertyValue::Empty => rows.push(row(0, None, None)),
            PropertyValue::Text(text) | PropertyValue::OtherYaml(text) => {
                rows.push(row(0, Some(text.clone()), None));
            }
            PropertyValue::Number(number) => rows.push(row(0, None, Some(*number))),
            PropertyValue::Checkbox(checked) => {
                rows.push(row(0, None, Some(f64::from(u8::from(*checked)))));
            }
            // An empty list is an empty value.
            PropertyValue::TextList(texts) if texts.is_empty() => rows.push(row(0, None, None)),
            PropertyValue::TextList(texts) => {
                for (position, text) in texts.iter().enumerate() {
                    rows.push(row(position, Some(text.clone()), None));
                }
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::blocks::{CalloutType, HeadingLevel};
    use crate::contract::inlines::{InlineMarkRange, PageLinkTarget};
    use crate::contract::page_properties::PropertyName;
    use crate::contract::tables::{Table, TableColumnAlignment};

    fn linked_text(text: &str, links: &[(std::ops::Range<usize>, &str)]) -> InlineText {
        let mark_ranges = links
            .iter()
            .map(|(byte_range, target)| {
                InlineMarkRange::new(
                    byte_range.clone(),
                    InlineMark::PageLink {
                        target: PageLinkTarget::new(target),
                    },
                )
            })
            .collect();
        InlineText::new(text.to_owned(), mark_ranges).unwrap()
    }

    /// A page with a nested callout, a table, code, a divider, and links in three blocks.
    fn make_page_with_each_kind_of_text() -> Page {
        let block_keys = BlockKeySource::new();
        let block = |content| Block::new(block_keys.make_block_key(), content);
        let table = Table::new(
            vec![InlineText::from_plain_text("Name")],
            vec![TableColumnAlignment::NotSet],
            vec![vec![linked_text("See Budget", &[(4..10, "Budget#Totals")])]],
        )
        .unwrap();
        let callout = block(BlockContent::Callout {
            callout_type: CalloutType::new("note"),
            fold_state: None,
            title: InlineText::from_plain_text("Remember"),
        })
        .with_child_blocks(vec![block(BlockContent::BulletedListItem(linked_text(
            "Ask Ana and Ben",
            &[(4..7, "People/Ana"), (12..15, "Ben")],
        )))]);
        Page::new(
            None,
            vec![
                block(BlockContent::Heading {
                    level: HeadingLevel::One,
                    text: InlineText::from_plain_text("Plan"),
                }),
                callout,
                block(BlockContent::Divider),
                block(BlockContent::Code {
                    language_name: String::from("rust"),
                    code: String::from("fn main() {}"),
                }),
                block(BlockContent::Table(table)),
                block(BlockContent::Text(linked_text(
                    "Top of page",
                    &[(0..3, "#Top")],
                ))),
            ],
        )
    }

    #[test]
    fn search_body_has_the_text_of_each_block_at_each_depth() {
        let page = make_page_with_each_kind_of_text();
        assert_eq!(
            make_search_body(&page),
            "Plan\nRemember\nAsk Ana and Ben\nfn main() {}\nName\nSee Budget\nTop of page\n"
        );
    }

    #[test]
    fn links_have_no_heading_part_and_keep_the_text_of_their_block() {
        let page = make_page_with_each_kind_of_text();
        let link = |target: &str, context: &str| PageLinkRow {
            target: target.to_owned(),
            context: context.to_owned(),
        };
        // The link `[[#Top]]` points to the same page, thus it has no row.
        assert_eq!(
            list_page_links(&page),
            [
                link("People/Ana", "Ask Ana and Ben"),
                link("Ben", "Ask Ana and Ben"),
                link("Budget", "See Budget"),
            ]
        );
    }

    #[test]
    fn each_property_value_gets_the_columns_of_its_kind() {
        let property = |name: &str, value| PageProperty::new(PropertyName::new(name), value);
        let rows = make_property_value_rows(&[
            property("Status", PropertyValue::Text(String::from("Done"))),
            property("Price", PropertyValue::Number(2.5)),
            property("Paid", PropertyValue::Checkbox(true)),
            property("Due", PropertyValue::Empty),
            property(
                "Tags",
                PropertyValue::TextList(vec![String::from("home"), String::from("shop")]),
            ),
            property("Owners", PropertyValue::TextList(Vec::new())),
            property("Status", PropertyValue::Text(String::from("Second value"))),
        ]);
        let row = |name: &str, position, text: Option<&str>, number| PropertyValueRow {
            name: name.to_owned(),
            position,
            text_value: text.map(str::to_owned),
            number_value: number,
        };
        assert_eq!(
            rows,
            [
                row("Status", 0, Some("Done"), None),
                row("Price", 0, None, Some(2.5)),
                row("Paid", 0, None, Some(1.0)),
                row("Due", 0, None, None),
                row("Tags", 0, Some("home"), None),
                row("Tags", 1, Some("shop"), None),
                row("Owners", 0, None, None),
            ]
        );
    }
}
