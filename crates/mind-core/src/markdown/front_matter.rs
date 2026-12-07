//! The place of the page properties at the top of a page text.

use std::ops::Range;

/// The byte order mark that some editors put at the start of a file.
const BYTE_ORDER_MARK: &str = "\u{feff}";

/// The line that opens and closes the page properties.
const DELIMITER: &str = "---";

/// The parts at the top of a page text, before the first block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageTop {
    /// The bytes of the YAML text between the two `---` lines, with the line ending of its last line.
    pub(crate) properties_yaml: Option<Range<usize>>,
    /// The first byte after the byte order mark and after the closing `---`.
    ///
    /// The line ending after the closing `---` is not in the top. Thus it is in the first gap.
    pub(crate) body_start: usize,
}

/// Finds the byte order mark and the page properties at the top of `text`.
///
/// The rule is the rule of `comrak` 1.3 (`split_off_front_matter`). The first line is `---`.
/// The YAML text ends at the next line that is `---` and is followed by a line ending or the end
/// of the text. Thus `---\n---` is not a page with properties: `comrak` reads two dividers.
pub(crate) fn find_page_top(text: &str) -> PageTop {
    let start = if text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK.len()
    } else {
        0
    };
    let no_properties = PageTop {
        properties_yaml: None,
        body_start: start,
    };
    let Some(after_opener) = text[start..].strip_prefix(DELIMITER) else {
        return no_properties;
    };
    let opener_line_ending = if after_opener.starts_with('\n') {
        1
    } else if after_opener.starts_with("\r\n") {
        2
    } else {
        return no_properties;
    };
    let yaml_start = start + DELIMITER.len() + opener_line_ending;
    let closer = "\n---";
    for (position, _) in text[yaml_start..].match_indices(closer) {
        let closer_end = yaml_start + position + closer.len();
        let after_closer = &text[closer_end..];
        if after_closer.is_empty() || after_closer.starts_with('\n') || after_closer.starts_with("\r\n") {
            return PageTop {
                properties_yaml: Some(yaml_start..yaml_start + position + 1),
                body_start: closer_end,
            };
        }
    }
    no_properties
}

/// Returns the byte order mark at the start of `text`, or an empty text.
pub(crate) fn byte_order_mark(text: &str) -> &str {
    if text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_top_gives_the_yaml_with_the_line_ending_of_its_last_line() {
        let text = "\u{feff}---\r\nStatus: Done\r\n---\r\n\r\nText";
        let top = find_page_top(text);
        let yaml = top.properties_yaml.unwrap();
        assert_eq!(&text[yaml], "Status: Done\r\n");
        assert_eq!(&text[top.body_start..], "\r\n\r\nText");
    }

    #[test]
    fn two_delimiter_lines_with_nothing_between_them_are_not_properties() {
        assert_eq!(find_page_top("---\n---\n").properties_yaml, None);
        assert_eq!(find_page_top("---\n\n---").properties_yaml, Some(4..5));
        assert_eq!(find_page_top("---\na\n----\n").properties_yaml, None);
    }
}
