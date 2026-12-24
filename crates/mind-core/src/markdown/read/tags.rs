//! What: This file is responsible for the tags of Mind Markdown, such as `<callout>` and `<u>`. It
//! reads one tag, and puts the tags of blocks on lines of their own.
//! Why: for Markdown, a tag starts raw HTML that goes on to the next blank line, and a tag right
//! after a text is a part of the text. An AI assistant often forgets the blank lines.
//! How: `isolate` goes over the lines before the Markdown parser does. It adds the missing blank
//! lines around each tag of a block, with the `>` of the quote that the tag is in. It does not
//! change the lines of a code block. The Markdown that Mind writes stays as it is.

use mind_editor::Colour;

/// The names of the tags that make blocks.
const BLOCKS: [&str; 5] = ["callout", "toggle", "tabs", "tab", "inside"];

/// One tag, such as `</b>` or `<span color="red">`.
pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    /// True for a tag that closes, such as `</b>`.
    pub(super) closes: bool,
    /// The value of `colour` or `color`, when it is a colour of Mind.
    pub(super) colour: Option<Colour>,
}

impl<'a> Tag<'a> {
    /// The tag that is all of `raw`, or `None` when `raw` is not one tag.
    pub(super) fn parse(raw: &'a str) -> Option<Self> {
        let inside = raw.strip_prefix('<')?.strip_suffix('>')?;
        let (closes, inside) = match inside.strip_prefix('/') {
            Some(inside) => (true, inside),
            None => (false, inside.strip_suffix('/').unwrap_or(inside)),
        };
        let end = inside.find(|c: char| !c.is_ascii_alphanumeric());
        let (name, values) = inside.split_at(end.unwrap_or(inside.len()));
        let valid = !name.is_empty()
            && !values.contains(['<', '>', '`'])
            && (values.is_empty() || values.starts_with(char::is_whitespace));
        valid.then(|| Self {
            name,
            closes,
            colour: colour(values),
        })
    }

    /// True when the tag makes or closes a block.
    pub(super) fn is_block(&self) -> bool {
        BLOCKS.contains(&self.name)
    }

    /// True for `<br>`, a line break or an empty paragraph.
    pub(super) fn is_break(&self) -> bool {
        self.name.eq_ignore_ascii_case("br")
    }
}

/// The colour in the values of a tag, such as ` color="red"`.
fn colour(values: &str) -> Option<Colour> {
    let (_, value) = values
        .split_once("colour=")
        .or_else(|| values.split_once("color="))?;
    let name = value
        .trim_start_matches(['"', '\''])
        .split(['"', '\'', ' '])
        .next()?;
    let name = if name == "grey" { "gray" } else { name };
    Colour::ALL
        .into_iter()
        .find(|colour| colour.name().eq_ignore_ascii_case(name))
}

/// The length of the signs of quotes and lists at the start of `line`.
pub(super) fn prefix(line: &str) -> usize {
    let mut at = 0;
    loop {
        let rest = line[at..].trim_start_matches([' ', '\t']);
        at = line.len() - rest.len();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let signs: &[char] = if digits > 0 {
            &['.', ')']
        } else {
            &['-', '*', '+']
        };
        let item = rest[digits..].strip_prefix(signs);
        match item.is_some_and(|after| after.starts_with([' ', '\t'])) {
            _ if rest.starts_with('>') => at += 1,
            true => at += digits + 1,
            false => return at,
        }
    }
}

/// `markdown` with each tag of a block on its own line, and with a blank line before and after it.
pub(super) fn isolate(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len() + 16);
    // The sign and the length of the fence of the code that the line is in.
    let mut fence: Option<(char, usize)> = None;
    // The blank line that must come after the last line, when that line was a tag.
    let mut after_tag: Option<String> = None;
    let mut blank_before = true;
    for line in markdown.split_inclusive('\n') {
        let content = line.trim_end();
        let inside = content.trim_start_matches([' ', '\t', '>']);
        let start = prefix(content);
        let pieces = match fence {
            Some(_) => vec![&content[start..]],
            None => split_tags(&content[start..]),
        };
        let is_tag = |piece: &str| {
            fence.is_none() && Tag::parse(piece).is_some_and(|tag| tag.is_block() || tag.is_break())
        };
        if !pieces.iter().any(|piece| is_tag(piece)) {
            if let (Some(blank), false) = (after_tag.take(), inside.is_empty()) {
                out.push_str(&blank);
            }
            fence = next_fence(fence, inside, &content[start..]);
            out.push_str(line);
            blank_before = inside.is_empty();
            continue;
        }
        let quote = content[..start].rfind('>').map_or(0, |at| at + 1);
        let blank = format!("{}\n", spaces(&content[..quote]));
        for (index, piece) in pieces.iter().enumerate() {
            let tag = is_tag(piece);
            if after_tag.take().is_some() || tag && !blank_before {
                out.push_str(&blank);
            }
            match index {
                0 => out.push_str(&content[..start]),
                _ => out.push_str(&spaces(&content[..start])),
            }
            out.push_str(piece);
            out.push('\n');
            after_tag = tag.then(|| blank.clone());
            blank_before = false;
        }
    }
    out
}

/// `prefix` with spaces in the place of the signs of lists, for the next line of the same block.
fn spaces(prefix: &str) -> String {
    prefix
        .chars()
        .map(|c| if c == '>' || c == '\t' { c } else { ' ' })
        .collect()
}

/// The pieces of a line: the tags of blocks at its start, the text, and the tags at its end that
/// close a block. A tag after a backslash is text.
fn split_tags(mut line: &str) -> Vec<&str> {
    let is_tag = |piece: &str| Tag::parse(piece).is_some_and(|tag| tag.is_block());
    let closes = |piece: &str| is_tag(piece) && piece.starts_with("</");
    let mut first = Vec::new();
    while let Some(end) = line.find('>').filter(|&end| is_tag(&line[..=end])) {
        first.push(&line[..=end]);
        line = line[end + 1..].trim_start();
    }
    let mut last = Vec::new();
    while let Some(start) = line.rfind('<') {
        let text = &line[..start];
        if !closes(&line[start..]) || text.ends_with('\\') {
            break;
        }
        last.push(&line[start..]);
        line = text.trim_end();
    }
    if !line.is_empty() {
        first.push(line);
    }
    first.extend(last.into_iter().rev());
    first
}

/// The fence of the code that the line after this one is in. `inside` is this line without the
/// signs of quotes, and `text` is this line also without the signs of lists.
fn next_fence(fence: Option<(char, usize)>, inside: &str, text: &str) -> Option<(char, usize)> {
    let run = |line: &str, sign: char| line.len() - line.trim_start_matches(sign).len();
    match fence {
        Some((sign, length)) => {
            let closes = run(inside, sign) >= length && inside.trim_start_matches(sign).is_empty();
            if closes { None } else { fence }
        }
        None => ['`', '~'].into_iter().find_map(|sign| {
            let length = run(text, sign);
            let opens = length >= 3 && !(sign == '`' && text[length..].contains('`'));
            opens.then_some((sign, length))
        }),
    }
}
