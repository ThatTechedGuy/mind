//! The operations module: an open page that applies operations, with its undo and redo (PRD E6).

mod block_positions;
mod inline_mark_ranges;
mod operation_edits;
mod page_edits;

use crate::contract::operations::{Operation, OperationError, PageChange, UndoGrouping};
use crate::contract::page_editing::OpenPageEditor;
use crate::contract::pages::Page;

use block_positions::BlockPositions;
use page_edits::{AppliedEdits, PageEdit};

/// One open page with its undo history.
///
/// The history keeps reverse edits, not copies of the page. Thus the work for one key does not
/// grow with the page.
#[derive(Debug, Clone, Default)]
pub struct OpenPage {
    page: Page,
    block_positions: BlockPositions,
    /// The reverse edits of each step, in the order of the edits. Undo applies them in reverse.
    undo_steps: Vec<Vec<PageEdit>>,
    /// The reverse edits of each undo, in the order of the edits. Redo applies them in reverse.
    redo_steps: Vec<Vec<PageEdit>>,
}

impl OpenPage {
    /// Opens a page with an empty undo history.
    ///
    /// Each block key must be one time in the page. A [`BlockKeySource`] gives such keys.
    ///
    /// [`BlockKeySource`]: crate::contract::blocks::BlockKeySource
    pub fn new(page: Page) -> Self {
        Self {
            block_positions: BlockPositions::from_page(&page),
            page,
            undo_steps: Vec::new(),
            redo_steps: Vec::new(),
        }
    }

    /// Applies the edits of one step in reverse order and returns their reverse edits.
    fn apply_step_in_reverse(&mut self, step: Vec<PageEdit>) -> AppliedEdits {
        let mut applied = AppliedEdits::default();
        for edit in step.into_iter().rev() {
            edit.apply(&mut self.page, &mut self.block_positions, &mut applied);
        }
        applied
    }

    /// Adds the reverse edits of new operations to the undo history, and clears redo.
    ///
    /// The edits join the last step only when the last change was not an undo.
    fn add_undo_step(&mut self, reverse_edits: Vec<PageEdit>, undo_grouping: UndoGrouping) {
        let joins_last_step =
            undo_grouping == UndoGrouping::JoinLastStep && self.redo_steps.is_empty();
        match self.undo_steps.last_mut() {
            Some(last_step) if joins_last_step => last_step.extend(reverse_edits),
            _ => self.undo_steps.push(reverse_edits),
        }
        self.redo_steps.clear();
    }
}

impl OpenPageEditor for OpenPage {
    fn page(&self) -> &Page {
        &self.page
    }

    /// Applies the operations in their order and adds them to the undo history.
    ///
    /// Operations that change nothing do not make an undo step.
    fn apply_operations(
        &mut self,
        operations: Vec<Operation>,
        undo_grouping: UndoGrouping,
    ) -> Result<Vec<PageChange>, OperationError> {
        let mut applied = AppliedEdits::default();
        for operation in operations {
            let result = operation_edits::apply_operation(
                operation,
                &mut self.page,
                &mut self.block_positions,
                &mut applied,
            );
            if let Err(error) = result {
                // Remove the edits of the operations before the error.
                self.apply_step_in_reverse(applied.reverse_edits);
                return Err(error);
            }
        }
        if !applied.reverse_edits.is_empty() {
            self.add_undo_step(applied.reverse_edits, undo_grouping);
        }
        applied.changes.dedup();
        Ok(applied.changes)
    }

    fn undo_last_step(&mut self) -> Vec<PageChange> {
        let Some(step) = self.undo_steps.pop() else {
            return Vec::new();
        };
        let mut applied = self.apply_step_in_reverse(step);
        self.redo_steps.push(applied.reverse_edits);
        applied.changes.dedup();
        applied.changes
    }

    fn redo_last_undone_step(&mut self) -> Vec<PageChange> {
        let Some(step) = self.redo_steps.pop() else {
            return Vec::new();
        };
        let mut applied = self.apply_step_in_reverse(step);
        self.undo_steps.push(applied.reverse_edits);
        applied.changes.dedup();
        applied.changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::blocks::{
        Block, BlockContent, BlockKey, BlockKeySource, HeadingLevel, ToggleState,
    };
    use crate::contract::inlines::{InlineMark, InlineMarkKind, InlineMarkRange, InlineText};
    use crate::contract::operations::BlockPosition;
    use std::ops::Range;

    /// The keys of the test page, by the name of their block.
    struct TestPage {
        open_page: OpenPage,
        block_keys: BlockKeySource,
        hello: BlockKey,
        list: BlockKey,
        child_one: BlockKey,
        child_two: BlockKey,
        deep: BlockKey,
        code: BlockKey,
        divider: BlockKey,
        toggle: BlockKey,
        inside: BlockKey,
        last: BlockKey,
    }

    fn text_block(key: BlockKey, text: &str) -> Block {
        Block::new(key, BlockContent::Text(InlineText::from_plain_text(text)))
    }

    fn bullet_block(key: BlockKey, text: &str) -> Block {
        Block::new(
            key,
            BlockContent::BulletedListItem(InlineText::from_plain_text(text)),
        )
    }

    /// Makes this page:
    ///
    /// ```text
    /// Hello world        ("Hello" is bold, "world" is a link)
    /// - List
    ///   Child one
    ///   - Child two
    ///     Deep
    /// Code block
    /// Divider
    /// Toggle
    ///   Inside
    /// Last
    /// ```
    fn make_test_page() -> TestPage {
        let block_keys = BlockKeySource::new();
        let make_key = || block_keys.make_block_key();
        let [
            hello,
            list,
            child_one,
            child_two,
            deep,
            code,
            divider,
            toggle,
            inside,
            last,
        ] = std::array::from_fn(|_| make_key());
        let hello_text = InlineText::new(
            String::from("Hello world"),
            vec![
                InlineMarkRange::new(0..5, InlineMark::Bold),
                InlineMarkRange::new(
                    6..11,
                    InlineMark::Link {
                        url: String::from("https://example.com"),
                    },
                ),
            ],
        )
        .unwrap();
        let blocks = vec![
            Block::new(hello, BlockContent::Text(hello_text)),
            bullet_block(list, "List").with_child_blocks(vec![
                text_block(child_one, "Child one"),
                bullet_block(child_two, "Child two")
                    .with_child_blocks(vec![text_block(deep, "Deep")]),
            ]),
            Block::new(
                code,
                BlockContent::Code {
                    language_name: String::from("rust"),
                    code: String::from("let x = 1;"),
                },
            ),
            Block::new(divider, BlockContent::Divider),
            Block::new(
                toggle,
                BlockContent::Toggle {
                    state: ToggleState::Closed,
                    title: InlineText::from_plain_text("Toggle"),
                },
            )
            .with_child_blocks(vec![text_block(inside, "Inside")]),
            text_block(last, "Last"),
        ];
        let page = Page::new(Some(String::from("tags: [a]\n")), blocks);
        TestPage {
            open_page: OpenPage::new(page),
            block_keys,
            hello,
            list,
            child_one,
            child_two,
            deep,
            code,
            divider,
            toggle,
            inside,
            last,
        }
    }

    /// Makes sure that the index gives the true position of each block of the page.
    fn assert_positions_are_true(open_page: &OpenPage) {
        let mut block_positions = open_page.block_positions.clone();
        let mut expected = Vec::new();
        collect_true_positions(None, open_page.page.blocks(), &mut expected);
        for (key, position) in expected {
            assert_eq!(
                block_positions.find_position(&open_page.page, key),
                Some(position),
                "position of block {}",
                key.as_number()
            );
        }
    }

    fn collect_true_positions(
        parent_block: Option<BlockKey>,
        blocks: &[Block],
        positions: &mut Vec<(BlockKey, BlockPosition)>,
    ) {
        for (index, block) in blocks.iter().enumerate() {
            positions.push((
                block.key(),
                block_positions::position_in_list(parent_block, index),
            ));
            collect_true_positions(Some(block.key()), block.child_blocks(), positions);
        }
    }

    /// Returns the keys of the top-level blocks, or of the child blocks of `parent_block`.
    fn keys_in_list(page: &Page, parent_block: Option<BlockKey>) -> Vec<BlockKey> {
        let blocks = match parent_block {
            Some(parent) => page.find_block(parent).unwrap().child_blocks(),
            None => page.blocks(),
        };
        blocks.iter().map(Block::key).collect()
    }

    fn inline_text_of(page: &Page, block: BlockKey) -> InlineText {
        match page.find_block(block).unwrap().content() {
            BlockContent::Text(text) | BlockContent::BulletedListItem(text) => text.clone(),
            other => panic!("block has no inline text: {other:?}"),
        }
    }

    /// Returns a list of named operation lists. Each list changes the test page.
    fn make_each_operation(test_page: &TestPage) -> Vec<(&'static str, Vec<Operation>)> {
        let TestPage {
            block_keys,
            hello,
            list,
            child_one,
            child_two,
            deep,
            code,
            divider,
            toggle,
            inside,
            last,
            ..
        } = test_page;
        let (hello, list, child_one, child_two, deep) =
            (*hello, *list, *child_one, *child_two, *deep);
        let (code, divider, toggle, inside, last) = (*code, *divider, *toggle, *inside, *last);
        let new_key = || block_keys.make_block_key();
        let top = BlockPosition::at_top_level;
        let in_parent = BlockPosition::in_parent_block;
        vec![
            (
                "insert text in a mark",
                vec![Operation::InsertText {
                    block: hello,
                    byte_offset: 2,
                    text: String::from("é!"),
                }],
            ),
            (
                "insert text at the end of a link",
                vec![Operation::InsertText {
                    block: hello,
                    byte_offset: 11,
                    text: String::from(" again"),
                }],
            ),
            (
                "insert text in a code block",
                vec![Operation::InsertText {
                    block: code,
                    byte_offset: 0,
                    text: String::from("// note\n"),
                }],
            ),
            (
                "insert text in a deep block",
                vec![Operation::InsertText {
                    block: deep,
                    byte_offset: 4,
                    text: String::from("er"),
                }],
            ),
            (
                "delete text across two marks",
                vec![Operation::DeleteText {
                    block: hello,
                    byte_range: 3..8,
                }],
            ),
            (
                "delete a full mark",
                vec![Operation::DeleteText {
                    block: hello,
                    byte_range: 0..5,
                }],
            ),
            (
                "add a mark",
                vec![Operation::AddMark {
                    block: hello,
                    byte_range: 4..8,
                    mark: InlineMark::Italic,
                }],
            ),
            (
                "add a mark that joins an equal mark",
                vec![Operation::AddMark {
                    block: hello,
                    byte_range: 5..6,
                    mark: InlineMark::Bold,
                }],
            ),
            (
                "remove a mark kind",
                vec![Operation::RemoveMark {
                    block: hello,
                    byte_range: 2..9,
                    mark_kind: InlineMarkKind::Link,
                }],
            ),
            (
                "turn a text block into a heading",
                vec![Operation::ReplaceBlockContent {
                    block: last,
                    content: BlockContent::Heading {
                        level: HeadingLevel::Two,
                        text: InlineText::from_plain_text("Last"),
                    },
                }],
            ),
            (
                "open a toggle",
                vec![Operation::ReplaceBlockContent {
                    block: toggle,
                    content: BlockContent::Toggle {
                        state: ToggleState::Open,
                        title: InlineText::from_plain_text("Toggle"),
                    },
                }],
            ),
            (
                "insert blocks at the top",
                vec![Operation::InsertBlocks {
                    position: top(0),
                    blocks: vec![text_block(new_key(), "New first")],
                }],
            ),
            (
                "insert a block with a child block in a nested list",
                vec![Operation::InsertBlocks {
                    position: in_parent(child_two, 1),
                    blocks: vec![
                        bullet_block(new_key(), "New")
                            .with_child_blocks(vec![text_block(new_key(), "New child")]),
                    ],
                }],
            ),
            (
                "insert blocks at the end",
                vec![Operation::InsertBlocks {
                    position: top(6),
                    blocks: vec![text_block(new_key(), "A"), text_block(new_key(), "B")],
                }],
            ),
            (
                "insert a first child block",
                vec![Operation::InsertBlocks {
                    position: in_parent(list, 0),
                    blocks: vec![text_block(new_key(), "First child")],
                }],
            ),
            (
                "remove one block",
                vec![Operation::RemoveBlocks {
                    blocks: vec![divider],
                }],
            ),
            (
                "remove a block with its child blocks, and a child block",
                vec![Operation::RemoveBlocks {
                    blocks: vec![deep, list, child_one],
                }],
            ),
            (
                "remove blocks that are not adjacent",
                vec![Operation::RemoveBlocks {
                    blocks: vec![last, hello, inside],
                }],
            ),
            (
                "move a block down",
                vec![Operation::MoveBlocks {
                    blocks: vec![hello],
                    position: top(3),
                }],
            ),
            (
                "move a block up",
                vec![Operation::MoveBlocks {
                    blocks: vec![last],
                    position: top(0),
                }],
            ),
            (
                "move a block into a toggle",
                vec![Operation::MoveBlocks {
                    blocks: vec![code],
                    position: in_parent(toggle, 1),
                }],
            ),
            (
                "move a nested block to the top level",
                vec![Operation::MoveBlocks {
                    blocks: vec![child_two],
                    position: top(5),
                }],
            ),
            (
                "move blocks that are not adjacent, from two lists",
                vec![Operation::MoveBlocks {
                    blocks: vec![last, deep, hello],
                    position: in_parent(toggle, 0),
                }],
            ),
            (
                "move a block with one of its child blocks",
                vec![Operation::MoveBlocks {
                    blocks: vec![deep, list],
                    position: top(4),
                }],
            ),
            (
                "replace the properties",
                vec![Operation::ReplacePropertiesYaml {
                    properties_yaml: None,
                }],
            ),
            (
                "replace the page",
                vec![Operation::ReplacePage {
                    page: Page::new(None, vec![text_block(hello, "Only block")]),
                }],
            ),
            (
                "Enter key: split a block",
                vec![
                    Operation::DeleteText {
                        block: hello,
                        byte_range: 5..11,
                    },
                    Operation::InsertBlocks {
                        position: top(1),
                        blocks: vec![text_block(new_key(), " world")],
                    },
                ],
            ),
            (
                "type, move, and remove in one list",
                vec![
                    Operation::InsertText {
                        block: inside,
                        byte_offset: 6,
                        text: String::from("!"),
                    },
                    Operation::MoveBlocks {
                        blocks: vec![inside],
                        position: top(0),
                    },
                    Operation::RemoveBlocks {
                        blocks: vec![toggle],
                    },
                ],
            ),
        ]
    }

    #[test]
    fn undo_of_each_operation_gives_the_page_before_it_and_redo_gives_the_page_after_it() {
        let names_and_operations = make_each_operation(&make_test_page());
        for (name, operations) in names_and_operations {
            let mut open_page = make_test_page().open_page;
            let before = open_page.page().clone();

            let changes = open_page
                .apply_operations(operations, UndoGrouping::StartNewStep)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            let after = open_page.page().clone();
            assert_ne!(after, before, "{name}: the page did not change");
            assert!(!changes.is_empty(), "{name}: no changes");
            assert_positions_are_true(&open_page);

            assert!(!open_page.undo_last_step().is_empty(), "{name}");
            assert_eq!(open_page.page(), &before, "{name}: undo");
            assert_positions_are_true(&open_page);

            assert!(!open_page.redo_last_undone_step().is_empty(), "{name}");
            assert_eq!(open_page.page(), &after, "{name}: redo");
            assert_positions_are_true(&open_page);

            open_page.undo_last_step();
            assert_eq!(open_page.page(), &before, "{name}: second undo");
            assert!(open_page.undo_last_step().is_empty(), "{name}");
        }
    }

    #[test]
    fn all_operations_in_one_history_undo_to_the_first_page() {
        let test_page = make_test_page();
        let names_and_operations = make_each_operation(&test_page);
        let mut open_page = test_page.open_page;
        let first_page = open_page.page().clone();
        let mut pages = vec![first_page.clone()];
        for (_, operations) in names_and_operations {
            // An operation can name a block that an earlier operation removed.
            if open_page
                .apply_operations(operations, UndoGrouping::StartNewStep)
                .is_ok()
            {
                pages.push(open_page.page().clone());
            }
            assert_positions_are_true(&open_page);
        }
        assert!(pages.len() > 10);
        while let Some(expected) = pages.pop() {
            assert_eq!(open_page.page(), &expected);
            open_page.undo_last_step();
            assert_positions_are_true(&open_page);
        }
        assert_eq!(open_page.page(), &first_page);
    }

    #[test]
    fn moved_blocks_keep_their_page_order_at_the_position() {
        let TestPage {
            mut open_page,
            hello,
            list,
            code,
            divider,
            toggle,
            last,
            ..
        } = make_test_page();
        // The page without the code block and the toggle is [hello, list, divider, last].
        open_page
            .apply_operations(
                vec![Operation::MoveBlocks {
                    blocks: vec![toggle, code],
                    position: BlockPosition::at_top_level(1),
                }],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert_eq!(
            keys_in_list(open_page.page(), None),
            [hello, code, toggle, list, divider, last]
        );

        open_page
            .apply_operations(
                vec![Operation::MoveBlocks {
                    blocks: vec![hello],
                    position: BlockPosition::at_top_level(2),
                }],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert_eq!(
            keys_in_list(open_page.page(), None),
            [code, toggle, hello, list, divider, last]
        );
    }

    #[test]
    fn typed_text_moves_and_lengthens_the_marks() {
        let TestPage {
            mut open_page,
            hello,
            ..
        } = make_test_page();
        let changes = open_page
            .apply_operations(
                vec![Operation::InsertText {
                    block: hello,
                    byte_offset: 5,
                    text: String::from("!!"),
                }],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert_eq!(changes, [PageChange::BlockContentChanged(hello)]);
        let text = inline_text_of(open_page.page(), hello);
        assert_eq!(text.text(), "Hello!! world");
        let ranges: Vec<_> = text
            .mark_ranges()
            .iter()
            .map(InlineMarkRange::byte_range)
            .collect();
        assert_eq!(ranges, [0..7, 8..13]);
    }

    #[test]
    fn changes_name_each_block_with_its_child_blocks() {
        let TestPage {
            mut open_page,
            block_keys,
            list,
            child_one,
            child_two,
            deep,
            ..
        } = make_test_page();
        let changes = open_page
            .apply_operations(
                vec![Operation::RemoveBlocks { blocks: vec![list] }],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert_eq!(
            changes,
            [list, child_one, child_two, deep].map(PageChange::BlockRemoved)
        );
        assert_eq!(
            open_page.undo_last_step(),
            [list, child_one, child_two, deep].map(PageChange::BlockInserted)
        );
        let new_block = block_keys.make_block_key();
        let changes = open_page
            .apply_operations(
                vec![Operation::InsertBlocks {
                    position: BlockPosition::at_top_level(0),
                    blocks: vec![text_block(new_block, "New")],
                }],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert_eq!(changes, [PageChange::BlockInserted(new_block)]);
    }

    #[test]
    fn joined_operations_undo_together_and_a_new_step_clears_redo() {
        let TestPage {
            mut open_page,
            last,
            ..
        } = make_test_page();
        let first_page = open_page.page().clone();
        let type_letter = |open_page: &mut OpenPage, letter: &str, undo_grouping| {
            let byte_offset = inline_text_of(open_page.page(), last).text().len();
            let operation = Operation::InsertText {
                block: last,
                byte_offset,
                text: String::from(letter),
            };
            open_page
                .apply_operations(vec![operation], undo_grouping)
                .unwrap();
        };
        type_letter(&mut open_page, "!", UndoGrouping::StartNewStep);
        let after_first_step = open_page.page().clone();
        type_letter(&mut open_page, "a", UndoGrouping::StartNewStep);
        type_letter(&mut open_page, "b", UndoGrouping::JoinLastStep);
        type_letter(&mut open_page, "c", UndoGrouping::JoinLastStep);
        assert_eq!(inline_text_of(open_page.page(), last).text(), "Last!abc");

        open_page.undo_last_step();
        assert_eq!(open_page.page(), &after_first_step);

        // After an undo, a joined operation starts a new step and clears redo.
        type_letter(&mut open_page, "x", UndoGrouping::JoinLastStep);
        assert!(open_page.redo_last_undone_step().is_empty());
        open_page.undo_last_step();
        assert_eq!(open_page.page(), &after_first_step);
        open_page.undo_last_step();
        assert_eq!(open_page.page(), &first_page);
        assert!(open_page.undo_last_step().is_empty());
    }

    #[test]
    fn operations_that_change_nothing_make_no_undo_step() {
        let TestPage {
            mut open_page,
            hello,
            last,
            ..
        } = make_test_page();
        let changes = open_page
            .apply_operations(
                vec![
                    Operation::InsertText {
                        block: hello,
                        byte_offset: 3,
                        text: String::new(),
                    },
                    Operation::AddMark {
                        block: hello,
                        byte_range: 1..3,
                        mark: InlineMark::Bold,
                    },
                    Operation::MoveBlocks {
                        blocks: vec![last],
                        position: BlockPosition::at_top_level(5),
                    },
                ],
                UndoGrouping::StartNewStep,
            )
            .unwrap();
        assert!(changes.is_empty());
        assert!(open_page.undo_last_step().is_empty());
    }

    #[test]
    fn each_error_leaves_the_page_and_the_history_the_same() {
        let test_page = make_test_page();
        let TestPage {
            block_keys,
            hello,
            list,
            child_two,
            deep,
            code,
            divider,
            inside,
            last,
            ..
        } = &test_page;
        let (hello, list, child_two, deep) = (*hello, *list, *child_two, *deep);
        let (code, divider, inside, last) = (*code, *divider, *inside, *last);
        let missing = block_keys.make_block_key();
        let fresh = block_keys.make_block_key();
        let top = BlockPosition::at_top_level;
        // A range with its end before its start is not a range of characters.
        let reversed_range = Range { start: 4, end: 2 };
        let cases = [
            (
                Operation::InsertText {
                    block: missing,
                    byte_offset: 0,
                    text: String::from("a"),
                },
                OperationError::BlockNotFound(missing),
            ),
            (
                Operation::InsertText {
                    block: divider,
                    byte_offset: 0,
                    text: String::from("a"),
                },
                OperationError::BlockHasNoText(divider),
            ),
            (
                Operation::InsertText {
                    block: hello,
                    byte_offset: 12,
                    text: String::from("a"),
                },
                OperationError::TextRangeNotInBlock {
                    block: hello,
                    byte_range: 12..12,
                },
            ),
            (
                Operation::DeleteText {
                    block: hello,
                    byte_range: reversed_range.clone(),
                },
                OperationError::TextRangeNotInBlock {
                    block: hello,
                    byte_range: reversed_range.clone(),
                },
            ),
            (
                Operation::AddMark {
                    block: code,
                    byte_range: 0..2,
                    mark: InlineMark::Bold,
                },
                OperationError::BlockHasNoInlineText(code),
            ),
            (
                Operation::ReplaceBlockContent {
                    block: list,
                    content: BlockContent::Divider,
                },
                OperationError::ChildBlocksNotAllowed(list),
            ),
            (
                Operation::InsertBlocks {
                    position: top(0),
                    blocks: vec![text_block(deep, "Again")],
                },
                OperationError::BlockKeyInUse(deep),
            ),
            (
                Operation::InsertBlocks {
                    position: top(0),
                    blocks: vec![text_block(fresh, "A"), text_block(fresh, "B")],
                },
                OperationError::BlockKeyInUse(fresh),
            ),
            (
                Operation::InsertBlocks {
                    position: BlockPosition::in_parent_block(last, 0),
                    blocks: vec![text_block(fresh, "A")],
                },
                OperationError::ChildBlocksNotAllowed(last),
            ),
            (
                Operation::InsertBlocks {
                    position: top(7),
                    blocks: vec![text_block(fresh, "A")],
                },
                OperationError::PositionNotInPage(top(7)),
            ),
            (
                Operation::RemoveBlocks {
                    blocks: vec![hello, missing],
                },
                OperationError::BlockNotFound(missing),
            ),
            (
                Operation::MoveBlocks {
                    blocks: vec![list],
                    position: BlockPosition::in_parent_block(child_two, 0),
                },
                OperationError::BlockMovedIntoItself(list),
            ),
            (
                Operation::MoveBlocks {
                    blocks: vec![hello, last],
                    position: top(5),
                },
                OperationError::PositionNotInPage(top(5)),
            ),
        ];
        let mut open_page = test_page.open_page;
        let first_page = open_page.page().clone();
        let first_step = Operation::InsertText {
            block: last,
            byte_offset: 0,
            text: String::from("The "),
        };
        open_page
            .apply_operations(vec![first_step], UndoGrouping::StartNewStep)
            .unwrap();
        let page_before_errors = open_page.page().clone();

        for (operation, expected_error) in cases {
            // A valid operation before the error must not stay in the page.
            let valid_operation = Operation::RemoveBlocks {
                blocks: vec![inside],
            };
            let result = open_page
                .apply_operations(vec![valid_operation, operation], UndoGrouping::JoinLastStep);
            assert_eq!(result, Err(expected_error));
            assert_eq!(open_page.page(), &page_before_errors);
            assert_positions_are_true(&open_page);
        }
        assert!(open_page.redo_last_undone_step().is_empty());
        open_page.undo_last_step();
        assert_eq!(open_page.page(), &first_page);
        assert!(open_page.undo_last_step().is_empty());
    }
}
