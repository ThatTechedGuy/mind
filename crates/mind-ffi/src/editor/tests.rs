//! What: This file is responsible for the tests of the editor of the iPhone app, through the calls
//! that Swift makes.
//! Why: Swift keeps its own copy of the text of each view and of the list of the rows. A `Change`
//! that is wrong by one row stops the app, and a wrong offset puts the text in a wrong place.
//! How: a random test does what the views do with each `Change` and then compares the copy with the
//! editor. The other tests type as the text view of iOS does, with UTF-16 offsets.

use std::{
    env, fs,
    path::PathBuf,
    pin::pin,
    task::{Context, Waker},
};

use futures_executor::block_on;
use uuid::Uuid;

use crate::{
    Change, Editor, KindChoice, Picture, Row, RowKind, Store, TextColour, TextMark, kind_choices,
    kind_name,
};

/// A new database, and the editor of a new note in it.
struct Notes {
    folder: PathBuf,
    store: Store,
    note: Uuid,
    editor: Editor,
}

impl Notes {
    fn new() -> Self {
        let folder = env::temp_dir().join(format!("mind-ffi-{}", Uuid::now_v7()));
        let store = Store::open(folder.join("mind.db").to_str().unwrap()).unwrap();
        let note = block_on(store.create(None)).unwrap().id;
        let editor = block_on(store.open_note(note)).unwrap();
        Self {
            folder,
            store,
            note,
            editor,
        }
    }

    /// The rows of the note after a save, from the database.
    fn saved(&self) -> Vec<Row> {
        block_on(self.editor.save()).unwrap();
        rows(&block_on(self.store.open_note(self.note)).unwrap())
    }
}

impl Drop for Notes {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn rows(editor: &Editor) -> Vec<Row> {
    (0..editor.row_count())
        .map(|row| editor.row(row).unwrap())
        .collect()
}

/// The kind and the text of each row.
fn page(editor: &Editor) -> Vec<(RowKind, String)> {
    let rows = rows(editor).into_iter();
    rows.map(|row| (row.kind, row.text.text)).collect()
}

/// The text of block `block`, which can be a cell of a table.
fn text_of(editor: &Editor, block: Uuid) -> String {
    let texts = rows(editor).into_iter().flat_map(|row| match row.kind {
        RowKind::TableRow { cells, .. } => {
            cells.into_iter().map(|cell| (cell.id, cell.text)).collect()
        }
        _ => vec![(row.id, row.text)],
    });
    let text = texts.into_iter().find(|(id, _)| *id == block);
    text.unwrap().1.text
}

/// Types `text` one letter at a time at `at` in block `block`, as the text view does.
fn type_at(editor: &Editor, block: Uuid, mut at: usize, text: &str) -> Change {
    let mut change = Change::default();
    for letter in text.chars() {
        let mut units: Vec<u16> = text_of(editor, block).encode_utf16().collect();
        let new: Vec<u16> = letter.to_string().encode_utf16().collect();
        at += new.len();
        units.splice(at - new.len()..at - new.len(), new);
        let text = String::from_utf16(&units).unwrap();
        change = editor.typed(block, text.clone(), at as u32);
        // The view keeps its text, but not after a shortcut.
        if change.caret.is_none() {
            assert_eq!(text_of(editor, block), text);
        }
    }
    change
}

/// A typed shortcut makes a heading. The first Undo gives the typed text back.
#[test]
fn a_typed_shortcut_is_its_own_undo_group() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    let caret = type_at(editor, block, 0, "## ").caret.unwrap();
    assert_eq!((caret.row, caret.offset), (0, 0));
    type_at(editor, block, 0, "Plans");
    let heading = |level| RowKind::Heading { level, open: None };
    assert_eq!(page(editor), [(heading(2), "Plans".to_owned())]);
    editor.undo(false);
    editor.undo(false);
    assert_eq!(page(editor), [(RowKind::Paragraph, "## ".to_owned())]);
}

/// A letter typed between two equal letters gets the style of its place, also after letters that
/// have two units in UTF-16.
#[test]
fn a_letter_next_to_the_same_letter_gets_the_style_of_its_place() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    type_at(editor, block, 0, "🙂aa");
    // The first "a" is bold.
    editor.toggle_mark(block, 2, 3, TextMark::Bold);
    type_at(editor, block, 4, "a");
    type_at(editor, block, 3, "a");
    let text = editor.row(0).unwrap().text;
    assert_eq!(text.text, "🙂aaaa");
    let runs: Vec<_> = text.styles.iter().map(|run| (run.start, run.end)).collect();
    assert_eq!(runs, [(2, 4)]);
    assert_eq!(text.styles[0].style.marks, [TextMark::Bold]);
}

/// A style button with no selection changes only text at the caret of that time.
#[test]
fn a_style_button_does_not_change_text_in_another_place() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let first = editor.row(0).unwrap().id;
    type_at(editor, first, 0, "a");
    let second = editor.enter(first, 1, 1).caret.unwrap().block;
    editor.toggle_mark(second, 0, 0, TextMark::Bold);
    assert_eq!(
        editor.style_at(second, 0, 0).unwrap().marks,
        [TextMark::Bold]
    );
    assert_eq!(editor.style_at(first, 1, 1).unwrap().marks, []);
    type_at(editor, first, 1, "b");
    assert_eq!(editor.row(0).unwrap().text.styles, []);
}

/// Autocorrect and an input method put new letters in the place of old ones. The new letters keep
/// the style.
#[test]
fn a_corrected_word_keeps_its_style() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    editor.toggle_mark(block, 0, 0, TextMark::Bold);
    type_at(editor, block, 0, "ni");
    editor.typed(block, "你".to_owned(), 1);
    let styles = editor.row(0).unwrap().text.styles;
    assert_eq!((styles[0].start, styles[0].end), (0, 1));
    assert_eq!(styles[0].style.marks, [TextMark::Bold]);
}

/// A link to a page keeps its address and its text through edits next to it, a save, and Undo. The
/// database knows the link, thus a rename on the Mac finds it.
#[test]
fn a_link_to_a_page_stays() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let target = block_on(notes.store.create(None)).unwrap().id;
    let address = mind_editor::link::page_address(target);
    let block = editor.row(0).unwrap().id;
    type_at(editor, block, 0, "See Alps now");
    editor.set_link(block, 4, 8, address.clone());
    editor.typed(block, "🙂See Alps now".to_owned(), 2);
    editor.typed(block, "🙂See Alps now!".to_owned(), 15);
    let linked = |rows: Vec<Row>| {
        let text = rows.into_iter().next().unwrap().text;
        let styles = text.styles.into_iter();
        let links: Vec<_> = styles
            .filter_map(|run| Some((run.start, run.end, run.style.link?)))
            .collect();
        (text.text, links)
    };
    let link = vec![(6, 10, address)];
    assert_eq!(
        linked(notes.saved()),
        ("🙂See Alps now!".to_owned(), link.clone())
    );
    let from = block_on(notes.store.pages.backlinks(target.into())).unwrap();
    assert_eq!(from.len(), 1);

    editor.toggle_mark(block, 0, 15, TextMark::Bold);
    editor.undo(false);
    assert_eq!(linked(notes.saved()), ("🙂See Alps now!".to_owned(), link));
}

/// A block other than code has no line breaks. The view gets a caret, because its text changes.
#[test]
fn a_dictated_line_break_goes_and_the_caret_stays_after_the_text() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    type_at(editor, block, 0, "[]");
    let change = editor.typed(block, "[Milk\nEggs]".to_owned(), 10);
    assert_eq!(text_of(editor, block), "[MilkEggs]");
    assert_eq!(change.caret.unwrap().offset, 9);
}

/// "/" and a part of a name show the kinds that match, and a pick removes the typed text.
#[test]
fn the_slash_menu_finds_a_kind_and_removes_the_typed_text() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    type_at(editor, block, 0, "Buy /to-");
    assert_eq!(editor.slash_menu(block, 8), [KindChoice::Todo]);
    assert_eq!(editor.slash_menu(block, 2), []);
    editor.pick_slash(block, 8, KindChoice::Todo);
    let todo = RowKind::Todo { checked: false };
    assert_eq!(page(editor), [(todo, "Buy ".to_owned())]);
    assert_eq!(editor.slash_menu(block, 4), []);
    // A menu with no match is closed, also when the caret comes back.
    type_at(editor, block, 4, "1/2 ");
    assert_eq!(editor.slash_menu(block, 8), []);
    assert_eq!(editor.slash_menu(block, 6), []);
}

/// A pick of the kind that the block has only removes text. Undo still takes back the pick alone,
/// not the words typed just before it or after it.
#[test]
fn a_pick_in_the_slash_menu_is_its_own_undo_group() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    type_at(editor, block, 0, "Buy /text");
    editor.pick_slash(block, 9, KindChoice::Paragraph);
    type_at(editor, block, 4, "milk");
    assert_eq!(text_of(editor, block), "Buy milk");
    editor.undo(false);
    assert_eq!(text_of(editor, block), "Buy ");
    editor.undo(false);
    assert_eq!(text_of(editor, block), "Buy /text");
}

/// Each kind of the menu goes to the core and comes back as itself.
#[test]
fn each_kind_of_the_menu_has_its_own_name() {
    let mut names: Vec<_> = kind_choices().into_iter().map(kind_name).collect();
    assert_eq!(names[0], "Text");
    names.sort();
    names.dedup();
    assert_eq!(names.len(), kind_choices().len());
}

/// The next cell after the last one is in a new row, and a drag moves a row in its table only.
#[test]
fn a_table_gets_a_row_after_its_last_cell_and_its_rows_move() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let first = editor.turn_into(editor.row(0).unwrap().id, KindChoice::Table);
    // The bar, and 3 rows with 2 cells.
    assert_eq!(editor.row_count(), 4);
    let mut cell = first.caret.unwrap().block;
    editor.typed(cell, "a".to_owned(), 1);
    for _ in 0..6 {
        cell = editor.tab(cell).caret.unwrap().block;
    }
    assert_eq!(editor.row_count(), 5);
    editor.typed(cell, "last".to_owned(), 4);
    let texts = |row: u32| -> Vec<String> {
        let RowKind::TableRow { cells, .. } = editor.row(row).unwrap().kind else {
            panic!("row {row} is not a row of a table");
        };
        cells.into_iter().map(|cell| cell.text.text).collect()
    };
    assert_eq!(texts(4), ["last", ""]);
    let row = editor.row(4).unwrap().id;
    assert_eq!(editor.drop_depth(row, 0, 0), None);
    assert_eq!(editor.drop_depth(row, 1, 3), Some(0));
    editor.move_to(row, 1, 0);
    assert_eq!(texts(1), ["last", ""]);
    assert_eq!(texts(2), ["a", ""]);
    // The last row takes the table with it, and the note keeps a block with text.
    for _ in 0..4 {
        editor.remove(editor.row(1).unwrap().id);
    }
    assert_eq!(page(editor), [(RowKind::Paragraph, String::new())]);
}

/// A small random number generator (xorshift), thus a failure gives the same steps each time.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % u64::from(limit)) as u32
    }
}

/// One random action of a user on `row`, which is row `at` of the note.
fn random_action(editor: &Editor, random: &mut Random, at: u32, row: &Row) -> Change {
    let cell = match &row.kind {
        RowKind::TableRow { cells, .. } => cells.first(),
        _ => None,
    };
    let (id, text) = cell.map_or((row.id, &row.text), |cell| (cell.id, &cell.text));
    let length = text.text.encode_utf16().count() as u32;
    // An offset is between two letters, as in the text view.
    let letter_start = |at: u32| {
        let ends = text.text.chars().scan(0, |end, letter| {
            *end += letter.len_utf16() as u32;
            Some(*end)
        });
        ends.take_while(|&end| end <= at).last().unwrap_or(0)
    };
    let end = letter_start(random.below(length + 1));
    let start = letter_start(random.below(end + 1));
    // Typing goes only into a block with text.
    let first = if matches!(row.kind, RowKind::Image { .. } | RowKind::Tabs { .. }) {
        9
    } else {
        0
    };
    match first + random.below(20 - first) {
        0..=3 => type_at(
            editor,
            id,
            end as usize,
            ["a", " ", "# ", "/", "🙂", "é"][random.below(6) as usize],
        ),
        4 => editor.enter(id, start, end),
        5 => editor.backspace(id),
        6 => editor.paste(id, start, end, "one\ntwo\tthree".to_owned()),
        7 => editor.toggle_mark(id, start, end, TextMark::Italic),
        8 => editor.paint(id, start, end, TextColour::Red, true),
        9 | 10 => {
            let kinds = kind_choices();
            editor.turn_into(row.id, kinds[random.below(kinds.len() as u32) as usize])
        }
        11 => editor.duplicate(row.id),
        12 => editor.remove(row.id),
        13 => editor.indent(row.id, random.below(3) == 0),
        14 => editor.move_step(row.id, random.below(2) == 0),
        15 | 16 => editor.move_to(
            row.id,
            random.below(editor.row_count() + 1),
            random.below(4),
        ),
        17 => editor.toggle_open(row.id),
        18 => match cell {
            Some(cell) => editor.table_action(cell.id, random.below(17), 300.),
            None if matches!(row.kind, RowKind::Tabs { .. }) => editor.add_tab(row.id),
            None => editor.toggle_check(row.id),
        },
        _ => {
            editor.select(row.id, false);
            let other = editor.row((at + random.below(3)).min(editor.row_count() - 1));
            editor.select(other.unwrap().id, true);
            Change::default()
        }
    }
}

/// The list of Swift stays the list of the editor after each of many random actions. A save and an
/// open give the same note, and Undo of all the actions gives the first note back.
#[test]
fn the_rows_of_swift_stay_correct_through_random_actions() {
    for seed in 1..=100 {
        let notes = Notes::new();
        let editor = &notes.editor;
        let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ seed);
        let first = rows(editor);
        let mut list: Vec<Uuid> = first.iter().map(|row| row.id).collect();
        let mut show = |change: Change, step: u32| {
            let start = change.start as usize;
            let inserted = start..start + change.inserted as usize;
            let new = inserted.map(|row| editor.row(row as u32).unwrap().id);
            list.splice(start..start + change.removed as usize, new);
            let now: Vec<_> = rows(editor).iter().map(|row| row.id).collect();
            assert_eq!(list, now, "seed {seed}, step {step}");
            if let Some(caret) = change.caret {
                let row = editor.row(caret.row).unwrap();
                let shows = match &row.kind {
                    RowKind::TableRow { cells, .. } => {
                        cells.iter().any(|cell| cell.id == caret.block)
                    }
                    _ => row.id == caret.block,
                };
                assert!(
                    shows,
                    "seed {seed}, step {step}: the caret is in another row"
                );
            }
        };
        for step in 0..120 {
            let at = random.below(editor.row_count());
            let row = editor.row(at).unwrap();
            let change = match row.kind {
                _ if random.below(10) == 0 => editor.undo(random.below(2) == 0),
                RowKind::Table | RowKind::Divider => match random.below(3) {
                    0 => editor.duplicate(row.id),
                    1 => editor.remove(row.id),
                    _ => editor.undo(random.below(2) == 0),
                },
                _ => random_action(editor, &mut random, at, &row),
            };
            show(change, step);
        }
        editor.end_selection();
        assert_eq!(notes.saved(), rows(editor), "seed {seed}");
        let end = rows(editor);
        let mut undone = 0;
        // More undos than actions change nothing.
        while rows(editor) != first && undone < 1_000 {
            show(editor.undo(false), 1_000 + undone);
            undone += 1;
        }
        assert_eq!(rows(editor), first, "seed {seed}");
        for _ in 0..undone {
            show(editor.undo(true), 3_000);
        }
        assert_eq!(rows(editor), end, "seed {seed}");
    }
}

/// A wide picture has a row that is less high than wide.
#[test]
fn a_picture_has_its_height_for_each_point_of_width() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    editor.turn_into(block, KindChoice::Image);
    let (asset, width, height) = (Uuid::now_v7(), 1600, 900);
    editor.place_picture(
        block,
        Picture {
            asset,
            width,
            height,
        },
    );
    let RowKind::Image { ratio, .. } = editor.row(0).unwrap().kind else {
        panic!("the row is not a picture");
    };
    assert_eq!(ratio, 0.5625);
}

/// Until the database answers, the note is not saved, and a second save waits also.
#[test]
fn a_save_that_waits_for_the_disk_is_not_done() {
    let notes = Notes::new();
    let editor = &notes.editor;
    type_at(editor, editor.row(0).unwrap().id, 0, "Safe");
    let disk = rusqlite::Connection::open(notes.folder.join("mind.db")).unwrap();
    disk.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(editor.save());
    assert!(first.as_mut().poll(&mut context).is_pending());
    let mut second = pin!(editor.save());
    assert!(second.as_mut().poll(&mut context).is_pending());
    assert!(editor.is_unsaved());
    disk.execute_batch("ROLLBACK").unwrap();
    block_on(first).unwrap();
    block_on(second).unwrap();
    assert!(!editor.is_unsaved());
}

/// A save that fails, as on a full disk, keeps the changes for the next save.
#[test]
fn a_failed_save_keeps_the_changes() {
    let notes = Notes::new();
    let editor = &notes.editor;
    let block = editor.row(0).unwrap().id;
    let file = notes.folder.join("mind.db");
    let disk = rusqlite::Connection::open(&file).unwrap();
    let full = "CREATE TRIGGER full BEFORE UPDATE ON page \
                BEGIN SELECT RAISE(ABORT, 'disk is full'); END;";
    disk.execute_batch(full).unwrap();
    editor.set_title("Plans".to_owned());
    type_at(editor, block, 0, "Safe");
    assert!(block_on(editor.save()).is_err());
    assert!(editor.is_unsaved());
    disk.execute_batch("DROP TRIGGER full").unwrap();
    assert_eq!(notes.saved()[0].text.text, "Safe");
    assert!(!editor.is_unsaved());
    let saved = block_on(notes.store.open_note(notes.note)).unwrap();
    assert_eq!(saved.title(), "Plans");
}
