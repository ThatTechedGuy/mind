//! What: This file is responsible for the marks of the open notes. A mark tells that an assistant changed
//! the block, and that the user did not see the change yet.
//! Why: an assistant can change a block in the middle of a long note. The user must find it.
//! How: the library loads the marks of a note when the note opens and after each change from outside.
//! The editors read them here, and tell which blocks the user saw. The database then forgets the marks of
//! these blocks.

use std::collections::HashMap;

use gpui_kit::Context;
use mind_core::PageId;
use mind_editor::BlockId;

use super::Library;

impl Library {
    /// The marked blocks of the open note `page`, each with the name of the assistant.
    pub fn marks(&self, page: PageId) -> Option<&HashMap<BlockId, String>> {
        self.marks.get(&page).filter(|marks| !marks.is_empty())
    }

    /// Loads the marks of the note `page` again.
    pub(super) fn load_marks(&self, page: PageId, cx: &mut Context<Self>) {
        let marks = self.assistants_service.marks(page);
        cx.spawn(async move |this, cx| match marks.await {
            Ok(marks) => {
                let _ = this.update(cx, |library, cx| {
                    if library.marks.get(&page) != Some(&marks) {
                        library.marks.insert(page, marks);
                        cx.notify();
                    }
                });
            }
            // The text is correct without its marks, thus no alert.
            Err(error) => eprintln!("mind: the marks of a note did not load: {error}"),
        })
        .detach();
    }

    /// Removes the marks of `blocks` in the note `page`, because the user saw them.
    pub fn saw(&mut self, page: PageId, blocks: Vec<BlockId>, cx: &mut Context<Self>) {
        let Some(marks) = self.marks.get_mut(&page).filter(|_| !blocks.is_empty()) else {
            return;
        };
        for block in &blocks {
            marks.remove(block);
        }
        cx.notify();
        let seen = self.assistants_service.seen(blocks);
        cx.spawn(async move |_, _| {
            if let Err(error) = seen.await {
                eprintln!("mind: the marks of a note were not removed: {error}");
            }
        })
        .detach();
    }
}
