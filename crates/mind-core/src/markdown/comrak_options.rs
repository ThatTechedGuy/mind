//! The `comrak` options that read the text of a page file.

use comrak::Options;

/// Returns the options of tech plan section 1 for the read of a page text.
///
/// The front matter option is off, because the reader finds the page properties and gives only the
/// body to `comrak`. The footnotes option is on, because the contract keeps a footnote that no
/// text uses out of each block range. The callouts option is on, because only it reads
/// `> [!toggle]`.
pub(crate) fn page_text_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.tasklist = true;
    options.extension.strikethrough = true;
    options.extension.footnotes = true;
    options.extension.highlight = true;
    options.extension.ofm_block_ids = true;
    options.extension.ofm_callouts = true;
    options.extension.wikilinks_title_after_pipe = true;
    options
}
