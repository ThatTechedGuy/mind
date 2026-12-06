//! The signatures of the write module: the one write path to the vault (tech plan section 3).

use crate::contract::authors::AuthorTag;
use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::vault_file_error::VaultFileError;

/// The result of a write operation on a page file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PageWriteResult {
    /// The page file has the text of the writer.
    Written,
    /// A different writer changed the page file first. The page file has the merge of the two
    /// changes. The writer must show this text.
    Merged {
        /// The text that is in the page file now.
        merged_text: String,
    },
    /// A different writer changed the page file first, and the merge failed. The page file
    /// keeps the text of the different writer. The text of this writer is in a second file.
    ConflictCopyWritten {
        /// The path of the second file, in the folder of the page.
        conflict_copy: PagePath,
    },
}

/// Writes files of the vault. The app, `mind mcp`, the `mind` CLI, and sync all use this path.
///
/// Each implementation must keep this behaviour:
/// - One write operation is one write transaction of `state.db`. The transaction is the lock.
///   Thus two processes do not write at the same time, and no lock stays after a crash.
/// - In the transaction, it reads the file and compares its bytes with the bytes that the
///   writer read. Thus it finds the change of an external editor and of a second process.
/// - It writes a temporary file and gives it the name of the file. Thus the file is complete
///   also when the write operation stops.
/// - It does not examine the agent permissions. The caller does that before the call.
pub trait VaultWriter {
    /// Writes the text of a page file.
    ///
    /// `text_before` is the text that the writer read before its change. It is `None` for a new
    /// page. When the file has a different text, the function merges: `text_before` is the
    /// base, and the file and `text_after` are the two sides.
    ///
    /// For an agent, the function adds one row to the agent changes in the same transaction.
    ///
    /// # Errors
    ///
    /// Returns an error if `text_before` is `None` and the page is in the vault, if
    /// `text_before` is a text and the page is not in the vault, or if the file system or
    /// `state.db` fails. Then the vault has no change.
    fn write_page_text(
        &mut self,
        page: &PagePath,
        text_before: Option<&str>,
        text_after: &str,
        author_tag: &AuthorTag,
    ) -> Result<PageWriteResult, VaultFileError>;

    /// Writes a file that is not a page, for example `_order.yml` or a file in `.mind`.
    ///
    /// `content_before` is the content that the writer read before its change. It is `None`
    /// for a new file. The function does not merge.
    ///
    /// # Errors
    ///
    /// Returns an error with [`VaultFileProblem::ChangedByOtherWriter`] if the file does not
    /// have `content_before`. Then the caller reads the file and makes its change again.
    /// Returns an error if the file system or `state.db` fails. Then the vault has no change.
    ///
    /// [`VaultFileProblem::ChangedByOtherWriter`]: crate::contract::vault_file_error::VaultFileProblem::ChangedByOtherWriter
    fn write_vault_file(
        &mut self,
        file: &VaultPath,
        content_before: Option<&[u8]>,
        content_after: &[u8],
    ) -> Result<(), VaultFileError>;
}
