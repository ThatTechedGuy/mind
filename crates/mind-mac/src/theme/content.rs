//! What: This file is responsible for the content colours of the design standard. It also gives the
//! look of code and of a link in the text of a page.
//! Why: the text colour and the highlight of a piece of text are content colours, not roles of
//! a theme. They are the same in each theme of one appearance, thus they come from one table.
//! How: one `match` with no `_` arm gives the values of each `Colour`: the text colour is the
//! same in light and dark, and the highlight is the translucent value of the appearance. Code
//! is as in Notion: the code font, the red text colour, and the gray translucent fill. A link
//! has the blue of the design standard in each theme, and an underline.

use gpui_kit::Rgba;
use mind_editor::Colour;

use super::{PURPLE, RED, hex, rgba};

/// The font of inline code: `font-mono` of the design standard.
pub const CODE_FONT: &str = "Menlo";

/// The colour of the text of a link: the blue that the design standard gives to links. It is
/// the same in each theme, thus a link looks the same in the Mind themes and the Notion themes.
pub const LINK_TEXT: Rgba = hex(0x2383E2);

/// The colour of the text of inline code.
pub const CODE_TEXT: Rgba = RED;

/// The fill of inline code in a light theme, or a dark theme for `dark`.
pub fn code_fill(dark: bool) -> Rgba {
    highlight_fill(Colour::Gray, dark).expect("gray has a fill")
}

/// The fill behind each text that ⌘F found, in a light theme, or a dark theme for `dark`. It is
/// stronger than the yellow highlight, thus a match in highlighted text also shows.
pub fn found_fill(dark: bool) -> Rgba {
    rgba(255, 200, 0, if dark { 0.4 } else { 0.35 })
}

/// The colour of text with the text colour `colour`, or `None` for the default: then the text
/// keeps the colour of its block.
pub fn text_colour(colour: Colour) -> Option<Rgba> {
    Some(match colour {
        Colour::Default => return None,
        Colour::Gray => hex(0x7D7A75),
        Colour::Brown => hex(0x9F765A),
        Colour::Orange => hex(0xD27B2D),
        Colour::Yellow => hex(0xCB9434),
        Colour::Green => hex(0x50946E),
        Colour::Blue => hex(0x387DC9),
        Colour::Purple => PURPLE,
        Colour::Pink => hex(0xC14C8A),
        Colour::Red => RED,
    })
}

/// The fill behind text with the highlight `colour` in a light theme, or a dark theme for
/// `dark`, or `None` for the default: no fill.
pub fn highlight_fill(colour: Colour, dark: bool) -> Option<Rgba> {
    let (light, dark_fill) = match colour {
        Colour::Default => return None,
        Colour::Gray => (rgba(42, 28, 0, 0.07), rgba(255, 255, 235, 0.1)),
        Colour::Brown => (rgba(139, 46, 0, 0.086), rgba(255, 177, 129, 0.191)),
        Colour::Orange => (rgba(224, 101, 1, 0.129), rgba(255, 147, 75, 0.278)),
        Colour::Yellow => (rgba(211, 168, 0, 0.137), rgba(255, 205, 75, 0.239)),
        Colour::Green => (rgba(0, 100, 45, 0.09), rgba(108, 255, 172, 0.156)),
        Colour::Blue => (rgba(0, 124, 215, 0.094), rgba(67, 155, 255, 0.239)),
        Colour::Purple => (rgba(102, 0, 178, 0.078), rgba(200, 125, 255, 0.2)),
        Colour::Pink => (rgba(197, 0, 93, 0.086), rgba(255, 103, 177, 0.23)),
        Colour::Red => (rgba(223, 22, 0, 0.094), rgba(255, 104, 92, 0.239)),
    };
    Some(if dark { dark_fill } else { light })
}
