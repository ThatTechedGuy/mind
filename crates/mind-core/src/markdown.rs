//! The Markdown form of a page: read a page text into blocks and write changes back (PRD S3).

mod block_reader;
mod block_writer;
mod comrak_options;
mod front_matter;
mod inline_reader;
mod inline_writer;
mod layout;
mod page_reader;
mod page_writer;

/// The Markdown form of tech plan section 2.
///
/// It reads a page text with [`crate::contract::page_markdown::PageTextParser`] and writes the
/// changes of a page with [`crate::contract::page_markdown::PageTextWriter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PageMarkdownFormat;
