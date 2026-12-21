//! What: This file is responsible for the names of the kinds of blocks in the menus. It also tells
//! which kinds the typed text of the slash menu finds.
//! Why: the slash menu and Turn into show the same names, as in Notion. The iPhone app needs the
//! same names and the same search.
//! How: `name` gives the name of each kind, and `short_name` gives a second name that the
//! slash menu also finds, such as "h1". `matches` compares the typed text with both names.

use super::BlockKind;

impl BlockKind {
    /// The name of the kind in the menus, as in Notion.
    pub fn name(self) -> &'static str {
        match self {
            Self::Paragraph => "Text",
            Self::Heading1 => "Heading 1",
            Self::Heading2 => "Heading 2",
            Self::Heading3 => "Heading 3",
            Self::Heading4 => "Heading 4",
            Self::BulletItem => "Bulleted list",
            Self::NumberedItem => "Numbered list",
            Self::Todo { .. } => "To-do list",
            Self::Quote => "Quote",
            Self::Divider => "Divider",
            Self::Code { .. } => "Code",
            Self::Toggle { .. } => "Toggle list",
            Self::ToggleHeading1 { .. } => "Toggle heading 1",
            Self::ToggleHeading2 { .. } => "Toggle heading 2",
            Self::ToggleHeading3 { .. } => "Toggle heading 3",
            Self::ToggleHeading4 { .. } => "Toggle heading 4",
            Self::Callout { .. } => "Callout",
            Self::Tabs { .. } => "Tabs",
            Self::Tab => "Tab",
            Self::Image(_) => "Image",
            Self::Artifact(_) => "HTML artifact",
            Self::Table(_) => "Table",
            Self::TableRow => "Table row",
            Self::TableCell { .. } => "Table cell",
        }
    }

    /// The short name of the kind that the slash menu also finds, as in Notion: "h1" for a
    /// heading 1.
    fn short_name(self) -> &'static str {
        match self {
            Self::Heading1 => "h1",
            Self::Heading2 => "h2",
            Self::Heading3 => "h3",
            Self::Heading4 => "h4",
            Self::Image(_) => "picture",
            Self::Paragraph
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => "",
        }
    }

    /// True when the name of the kind has `query` in it, or `query` is its short name, with no
    /// regard to capitals. The slash menu shows only these kinds while the user types after
    /// "/".
    pub fn matches(self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.name().to_lowercase().contains(&query) || self.short_name() == query
    }
}
