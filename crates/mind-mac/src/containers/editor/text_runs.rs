//! What: the text of a block with its styles, the selection or the marked text over them, and a
//! description of the styles for VoiceOver and the tests.
//! Why: the item of a block draws its text in one GPUI `StyledText`, which takes one list of
//! ranges with no overlap. The spans, the selection, and the marked text each give ranges.
//! How: the start and the end of each span and of the selection or the marked text cut the
//! text into pieces. Each piece gets the look of its span, and the selection or the marked text
//! goes over it. Code also gets the code font. The text takes the size, the font, and the colour
//! of its block from the element around it, thus a span changes only what it styles. A block
//! with no styles keeps the path of plain text.

use std::ops::Range;

use gpui_kit::{
    FontStyle, HighlightStyle, Pixels, SharedString, StrikethroughStyle, StyledText, UnderlineStyle,
};
use mind_editor::{Colour, InlineStyle, Mark, Spans};

use crate::theme::{
    CODE_FONT, CODE_TEXT, LINK_TEXT, WEIGHT_BOLD, code_fill, highlight_fill, text_colour,
};

/// The text of a block with the look of `spans`, and `over` on top of them: the selection or
/// the marked text. `dark` gives the fills of a dark theme, and `border` is the thickness of
/// the lines.
pub(super) fn styled_text(
    text: SharedString,
    spans: &Spans,
    over: Option<(Range<usize>, HighlightStyle)>,
    dark: bool,
    border: Pixels,
) -> StyledText {
    let styled = StyledText::new(text);
    if spans.is_empty() {
        return styled.with_highlights(over);
    }
    let mut cuts: Vec<usize> = spans
        .iter()
        .flat_map(|span| [span.range.start, span.range.end])
        .chain(over.iter().flat_map(|(range, _)| [range.start, range.end]))
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let (mut highlights, mut code) = (Vec::new(), Vec::new());
    for pair in cuts.windows(2) {
        let range = pair[0]..pair[1];
        // A piece is inside one span or between two, thus its last character gives its style.
        let style = spans.style_before(range.end);
        let mut highlight = look(&style, dark, border);
        if let Some((over, top)) = &over
            && over.start <= range.start
            && range.end <= over.end
        {
            highlight = highlight.highlight(*top);
        }
        if style.marks.contains(Mark::Code) {
            code.push((range.clone(), SharedString::from(CODE_FONT)));
        }
        if highlight != HighlightStyle::default() {
            highlights.push((range, highlight));
        }
    }
    let styled = styled.with_highlights(highlights);
    match code.is_empty() {
        true => styled,
        false => styled.with_font_family_overrides(code),
    }
}

/// The look of text with `style`. A text colour comes before the colour of a link, and that
/// comes before the colour of code. A highlight comes before the fill of code.
fn look(style: &InlineStyle, dark: bool, border: Pixels) -> HighlightStyle {
    let has = |mark| style.marks.contains(mark);
    let link = style.link.is_some();
    HighlightStyle {
        color: text_colour(style.colour)
            .or(link.then_some(LINK_TEXT))
            .or(has(Mark::Code).then_some(CODE_TEXT))
            .map(Into::into),
        font_weight: has(Mark::Bold).then_some(WEIGHT_BOLD),
        font_style: has(Mark::Italic).then_some(FontStyle::Italic),
        background_color: highlight_fill(style.highlight, dark)
            .or(has(Mark::Code).then(|| code_fill(dark)))
            .map(Into::into),
        underline: (has(Mark::Underline) || link).then_some(UnderlineStyle {
            thickness: border,
            ..UnderlineStyle::default()
        }),
        strikethrough: has(Mark::Strikethrough).then_some(StrikethroughStyle {
            thickness: border,
            ..StrikethroughStyle::default()
        }),
        fade_out: None,
    }
}

/// The styles of `text` in words, such as "Bold: bold; Note: red text, yellow highlight", or
/// `None` for plain text. VoiceOver reads it, and the tests check it.
pub(super) fn describe(text: &str, spans: &Spans) -> Option<SharedString> {
    if spans.is_empty() {
        return None;
    }
    let parts: Vec<String> = spans
        .iter()
        .map(|span| {
            let style = &span.style;
            let mut names: Vec<String> = style.marks.iter().map(|m| m.name().into()).collect();
            if style.colour != Colour::Default {
                names.push(format!("{} text", style.colour.name()));
            }
            if style.highlight != Colour::Default {
                names.push(format!("{} highlight", style.highlight.name()));
            }
            if let Some(link) = &style.link {
                names.push(format!("link {link}"));
            }
            format!("{}: {}", &text[span.range.clone()], names.join(", "))
        })
        .collect();
    Some(parts.join("; ").into())
}
