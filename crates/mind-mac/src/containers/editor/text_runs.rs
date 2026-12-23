//! What: This file is responsible for the text of a block with its styles. It puts the selection or
//! the marked text over the styles. It also gives a description of the styles for VoiceOver and the
//! tests.
//! Why: the item of a block draws its text in one GPUI `StyledText`, which takes one list of
//! ranges with no overlap. The spans, the selection, and the marked text each give ranges.
//! How: the start and the end of each span cut the text into pieces, and each piece gets the look
//! of its span. The matches of ⌘F, the links to pages in the Trash, and the selection or the marked
//! text go over the pieces. Code also gets the code font, and the colours of the language that its text
//! looks like: its tokens cut it into more pieces. Code with no clear language keeps the red of
//! code. The text takes the size, the font, and the colour
//! of its block from the element around it, thus a span changes only what it styles. A block
//! with no styles keeps the path of plain text. `over_highlights` gives the look
//! of all that goes over the styles, which code also gets.

use std::ops::Range;

use gpui_kit::{
    FontStyle, HighlightStyle, Pixels, Rgba, SharedString, StrikethroughStyle, StyledText,
    UnderlineStyle,
};
use mind_editor::{
    Colour, InlineStyle, Mark, Spans,
    code::{Token, detect, highlight},
    format::Paint,
};

use crate::theme::{
    CODE_FONT, CODE_TEXT, LINK_TEXT, Palette, WEIGHT_BOLD, code_fill, found_fill, highlight_fill,
    text_colour, token_colour,
};

/// The text over the styles of a block: the marked text of macOS, or the selected text.
#[derive(Clone, PartialEq)]
pub(super) enum Over {
    /// The byte range that the input method of macOS still composes. It gets an underline.
    Marked(Range<usize>),
    /// The selected byte range. It gets the colour of the selection.
    Selected(Range<usize>),
}

/// The parts of the text of a block that the state of the app marks, below the selection.
#[derive(Default, PartialEq)]
pub(super) struct TextMarks {
    /// The byte ranges that ⌘F found.
    pub found: Vec<Range<usize>>,
    /// The byte ranges of the links to pages that are in the Trash or were deleted.
    pub gone: Vec<Range<usize>>,
}

impl TextMarks {
    /// `said`, the styles of the text in words, with the links that do not work.
    pub fn describe(&self, said: Option<SharedString>) -> Option<SharedString> {
        match said {
            Some(said) if !self.gone.is_empty() => {
                Some(format!("{said}; linked page in the Trash").into())
            }
            said => said,
        }
    }
}

/// The highlights over the styles of a block, in order with no overlap: `marks`, and `over` on top
/// of them.
pub(super) fn over_highlights(
    over: &Option<Over>,
    marks: &TextMarks,
    palette: &Palette,
    dark: bool,
    border: Pixels,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let found = HighlightStyle {
        background_color: Some(found_fill(dark).into()),
        ..HighlightStyle::default()
    };
    let gone = HighlightStyle {
        color: Some(palette.content_tertiary.into()),
        strikethrough: Some(StrikethroughStyle {
            thickness: border,
            ..StrikethroughStyle::default()
        }),
        ..HighlightStyle::default()
    };
    let with = |ranges: &[Range<usize>], style| -> Vec<_> {
        ranges.iter().map(|range| (range.clone(), style)).collect()
    };
    let marks = overlay(&with(&marks.gone, gone), &with(&marks.found, found));
    let over = over_highlight(over, palette.text_selection, border);
    overlay(&marks, over.as_slice())
}

/// `base` with `top` over it. Both are in order with no overlap, and so is the result. Where both have
/// a value, such as a fill, `top` wins. `combine_highlights` of GPUI does not promise that: the fill of
/// a match of ⌘F could hide the selection.
pub(super) fn overlay(
    base: &[(Range<usize>, HighlightStyle)],
    top: &[(Range<usize>, HighlightStyle)],
) -> Vec<(Range<usize>, HighlightStyle)> {
    let ranges = base.iter().chain(top).map(|(range, _)| range);
    let mut cuts: Vec<usize> = ranges.flat_map(|range| [range.start, range.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let style = |list: &[(Range<usize>, HighlightStyle)], at: usize| {
        let next = list.partition_point(|(range, _)| range.end <= at);
        let (range, style) = list.get(next)?;
        (range.start <= at).then_some(*style)
    };
    cuts.windows(2)
        .filter_map(|cut| {
            let style = match (style(base, cut[0]), style(top, cut[0])) {
                (Some(base), Some(top)) => base.highlight(top),
                (base, top) => top.or(base)?,
            };
            Some((cut[0]..cut[1], style))
        })
        .collect()
}

/// The highlight of `over`: an underline of `border` for the marked text, or `selection`,
/// the colour of the selection, for the selected text. An empty selection has none.
fn over_highlight(
    over: &Option<Over>,
    selection: Rgba,
    border: Pixels,
) -> Option<(Range<usize>, HighlightStyle)> {
    match over.clone()? {
        Over::Marked(range) => {
            let underline = UnderlineStyle {
                thickness: border,
                ..UnderlineStyle::default()
            };
            let style = HighlightStyle {
                underline: Some(underline),
                ..HighlightStyle::default()
            };
            Some((range, style))
        }
        Over::Selected(range) => (!range.is_empty()).then(|| {
            let style = HighlightStyle {
                background_color: Some(selection.into()),
                ..HighlightStyle::default()
            };
            (range, style)
        }),
    }
}

/// The coloured pieces of the inline code of a block, from the language that each piece of code
/// looks like, and the pieces of code with no language. Both are in the order of the text.
#[derive(Default)]
pub(super) struct InlineCode {
    tokens: Vec<Token>,
    unknown: Vec<Range<usize>>,
}

/// The text of a block with the look of `spans` and `code`, its inline code, and `over` from
/// `over_highlights` on top of them. `dark` gives the fills of a dark theme, and
/// `border` is the thickness of the lines.
pub(super) fn styled_text(
    text: SharedString,
    spans: &Spans,
    code: &InlineCode,
    over: Vec<(Range<usize>, HighlightStyle)>,
    dark: bool,
    border: Pixels,
) -> StyledText {
    let styled = StyledText::new(text.clone());
    if spans.is_empty() {
        return styled.with_highlights(over);
    }
    let InlineCode { tokens, unknown } = code;
    let mut cuts: Vec<usize> = spans
        .iter()
        .flat_map(|span| [span.range.start, span.range.end])
        .chain(
            tokens
                .iter()
                .flat_map(|token| [token.range.start, token.range.end]),
        )
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let (mut highlights, mut fonts) = (Vec::new(), Vec::new());
    for pair in cuts.windows(2) {
        let range = pair[0]..pair[1];
        // A piece is inside one span or between two, thus its last character gives its style.
        let style = spans.style_before(range.end);
        let code = style.marks.contains(Mark::Code).then(|| {
            // The tokens and the code with no language are in order, with no overlap.
            let token = tokens.partition_point(|token| token.range.end <= range.start);
            let token = tokens
                .get(token)
                .filter(|token| token.range.start <= range.start);
            let other = unknown.partition_point(|code| code.end <= range.start);
            let red = unknown
                .get(other)
                .is_some_and(|code| code.start <= range.start);
            token
                .map(|token| token_colour(token.kind, dark))
                .or(red.then_some(CODE_TEXT))
        });
        let highlight = look(&style, code.flatten(), dark, border);
        if code.is_some() {
            fonts.push((range.clone(), SharedString::from(CODE_FONT)));
        }
        if highlight != HighlightStyle::default() {
            highlights.push((range, highlight));
        }
    }
    let styled = styled.with_highlights(overlay(&highlights, &over));
    match fonts.is_empty() {
        true => styled,
        false => styled.with_font_family_overrides(fonts),
    }
}

/// The coloured pieces of the inline code of `text` with `spans`.
pub(super) fn inline_code(text: &str, spans: &Spans) -> InlineCode {
    let (mut tokens, mut unknown) = (Vec::new(), Vec::new());
    for span in spans
        .iter()
        .filter(|span| span.style.marks.contains(Mark::Code))
    {
        let code = &text[span.range.clone()];
        match detect(code) {
            Some(language) => tokens.extend(highlight(code, language).into_iter().map(|token| {
                let start = span.range.start;
                Token {
                    range: start + token.range.start..start + token.range.end,
                    ..token
                }
            })),
            None => unknown.push(span.range.clone()),
        }
    }
    InlineCode { tokens, unknown }
}

/// The look of text with `style`, and `code`, the colour of its code. A text colour comes
/// before the colour of a link, and that comes before the colour of code. A highlight comes
/// before the fill of code.
fn look(style: &InlineStyle, code: Option<Rgba>, dark: bool, border: Pixels) -> HighlightStyle {
    let has = |mark| style.marks.contains(mark);
    let link = style.link.is_some();
    HighlightStyle {
        color: text_colour(style.colour)
            .or(link.then_some(LINK_TEXT))
            .or(code)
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
                names.push(Paint::Text(style.colour).name());
            }
            if style.highlight != Colour::Default {
                names.push(Paint::Highlight(style.highlight).name());
            }
            if let Some(link) = &style.link {
                names.push(format!("link {link}"));
            }
            format!("{}: {}", &text[span.range.clone()], names.join(", "))
        })
        .collect();
    Some(parts.join("; ").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each character has the fill of the selection, or else of a match, or else of its style.
    #[test]
    fn the_selection_is_above_the_matches_and_the_fills() {
        let fill = |colour: Colour| HighlightStyle {
            background_color: highlight_fill(colour, false).map(Into::into),
            ..HighlightStyle::default()
        };
        let (base, top) = (fill(Colour::Gray), fill(Colour::Blue));
        for count in 1..14 {
            let pieces: Vec<_> = (0..count).map(|n| (n * 3..n * 3 + 2, base)).collect();
            for start in 0..count * 3 {
                let selected = [(start..count * 3 + 1, top)];
                let shown = overlay(&pieces, &selected);
                for at in 0..count * 3 + 1 {
                    let want = match at {
                        _ if at >= start => top.background_color,
                        _ if at % 3 < 2 => base.background_color,
                        _ => None,
                    };
                    let mut found = shown.iter().filter(|(range, _)| range.contains(&at));
                    let fill = found.next().and_then(|(_, style)| style.background_color);
                    assert_eq!(fill, want, "{count} pieces, from {start}, at {at}");
                    assert!(found.next().is_none());
                }
            }
        }
    }
}
