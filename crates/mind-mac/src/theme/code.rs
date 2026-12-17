//! What: This file is responsible for the colour of each kind of token in a code block, in light
//! and in dark.
//! Why: the design standard gives the font and the fill of code (in `content`), but no colours
//! for the tokens. One place keeps them, thus each view colours code in the same way.
//! How: `token_colour` gives the colour of a `TokenKind` with one `match` with no `_` arm, thus
//! a new kind of token is one new arm. The colours are those of the GitHub themes, which are
//! easy to read on a white and on a dark page.

use gpui_kit::Rgba;
use mind_editor::code::TokenKind;

use super::palette::hex;

/// The colour of a token of `kind` on a light page, or on a dark page when `dark` is true.
pub fn token_colour(kind: TokenKind, dark: bool) -> Rgba {
    let (light, night) = match kind {
        TokenKind::Keyword => (0xCF222E, 0xFF7B72),
        TokenKind::Type => (0x953800, 0xFFA657),
        TokenKind::Constant | TokenKind::Number | TokenKind::Property | TokenKind::Attribute => {
            (0x0550AE, 0x79C0FF)
        }
        TokenKind::String => (0x0A3069, 0xA5D6FF),
        TokenKind::Comment => (0x6E7781, 0x8B949E),
        TokenKind::Function => (0x8250DF, 0xD2A8FF),
        TokenKind::Tag => (0x116329, 0x7EE787),
    };
    hex(if dark { night } else { light })
}
