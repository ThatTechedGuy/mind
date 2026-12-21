//! What: This file is responsible for how each kind of block looks in the editor. It gives the text
//! size, line height, weight, font, and the space around the block. It also gives the line of a
//! divider.
//! Why: the item of the list draws all the kinds. One `match` with no `_` arm keeps the look
//! of each kind in one place, thus a new kind is one new arm, and the compiler finds it.
//! How: `KindStyle` holds the tokens of a kind from the theme. A toggle heading has the look of
//! its heading, and an HTML artifact the look of a code block. `divider` draws the line of a
//! divider block, which has no text.

use gpui_kit::{AnyElement, Div, FontWeight, Rems, div, prelude::*};
use mind_editor::BlockKind;

use crate::theme::{
    BORDER, CODE_FONT, HEADING_1_BOTTOM, HEADING_1_TOP, HEADING_2_TOP, HEADING_3_TOP,
    HEADING_BOTTOM, LINE_BODY, LINE_CODE, LINE_HEADING_1, LINE_HEADING_2, LINE_HEADING_3,
    LINE_HEADING_4, Palette, SPACE_NONE, SPACE_XS, TABLE_BAR_HEIGHT, TEXT_BODY, TEXT_CODE,
    TEXT_HEADING_1, TEXT_HEADING_2, TEXT_HEADING_3, TEXT_HEADING_4, WEIGHT_REGULAR,
    WEIGHT_SEMIBOLD,
};

/// The look of the text of a kind of block.
pub(super) struct KindStyle {
    /// The size of the text.
    pub size: Rems,
    /// The height of one line, also of an empty block.
    pub line: Rems,
    /// The weight of the text.
    pub weight: FontWeight,
    /// True for a heading, which uses the heading font of the theme.
    pub heading: bool,
    /// True for code, which uses the mono font.
    pub code: bool,
    /// The space above the block.
    pub top: Rems,
    /// The space below the block.
    pub bottom: Rems,
}

impl KindStyle {
    /// The look of a block of `kind`, from the design standard.
    pub fn of(kind: BlockKind) -> Self {
        let heading = |size, line, top, bottom| Self {
            size,
            line,
            weight: WEIGHT_SEMIBOLD,
            heading: true,
            code: false,
            top,
            bottom,
        };
        match kind {
            BlockKind::Heading1 | BlockKind::ToggleHeading1 { .. } => heading(
                TEXT_HEADING_1,
                LINE_HEADING_1,
                HEADING_1_TOP,
                HEADING_1_BOTTOM,
            ),
            BlockKind::Heading2 | BlockKind::ToggleHeading2 { .. } => heading(
                TEXT_HEADING_2,
                LINE_HEADING_2,
                HEADING_2_TOP,
                HEADING_BOTTOM,
            ),
            BlockKind::Heading3 | BlockKind::ToggleHeading3 { .. } => heading(
                TEXT_HEADING_3,
                LINE_HEADING_3,
                HEADING_3_TOP,
                HEADING_BOTTOM,
            ),
            BlockKind::Heading4 | BlockKind::ToggleHeading4 { .. } => heading(
                TEXT_HEADING_4,
                LINE_HEADING_4,
                HEADING_3_TOP,
                HEADING_BOTTOM,
            ),
            BlockKind::Paragraph
            | BlockKind::BulletItem
            | BlockKind::NumberedItem
            | BlockKind::Todo { .. }
            | BlockKind::Toggle { .. }
            | BlockKind::Quote
            | BlockKind::Divider
            | BlockKind::Tabs { .. }
            | BlockKind::Tab
            | BlockKind::TableRow
            | BlockKind::TableCell { .. } => Self {
                size: TEXT_BODY,
                line: LINE_BODY,
                weight: WEIGHT_REGULAR,
                heading: false,
                code: false,
                top: SPACE_NONE,
                bottom: SPACE_NONE,
            },
            // The bar of a table is thin: it holds only the block handle.
            BlockKind::Table(_) => Self {
                size: TEXT_BODY,
                line: TABLE_BAR_HEIGHT,
                weight: WEIGHT_REGULAR,
                heading: false,
                code: false,
                top: SPACE_NONE,
                bottom: SPACE_NONE,
            },
            // A callout has body text in a box, with the space of a code block around the box. A
            // picture has the same space around it.
            BlockKind::Callout { .. } | BlockKind::Image(_) => Self {
                size: TEXT_BODY,
                line: LINE_BODY,
                weight: WEIGHT_REGULAR,
                heading: false,
                code: false,
                top: SPACE_XS,
                bottom: SPACE_XS,
            },
            // An artifact has the look of code, also around the frame of its page.
            BlockKind::Code { .. } | BlockKind::Artifact(_) => Self {
                size: TEXT_CODE,
                line: LINE_CODE,
                weight: WEIGHT_REGULAR,
                heading: false,
                code: true,
                top: SPACE_XS,
                bottom: SPACE_XS,
            },
        }
    }

    /// Gives `element` the text style of the kind.
    pub fn apply(&self, element: Div, heading_font: &'static str) -> Div {
        element
            .when(self.heading, |this| this.font_family(heading_font))
            .when(self.code, |this| this.font_family(CODE_FONT))
            .text_size(self.size)
            .line_height(self.line)
            .font_weight(self.weight)
            .min_h(self.line)
    }
}

/// The line of a divider: a thin line in the middle of one line of body text, as wide as the
/// text column.
pub(super) fn divider(palette: &Palette) -> AnyElement {
    div()
        .flex_1()
        .h(LINE_BODY)
        .flex()
        .items_center()
        .child(div().w_full().h(BORDER).bg(palette.divider))
        .into_any_element()
}
