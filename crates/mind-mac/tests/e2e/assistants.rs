//! What: This file is responsible for testing what the app shows of the assistants: the marks on the
//! changed blocks, the question of the mode "ask", and the access in the settings.
//! Why: the user must see each change, and must be able to stop an assistant.
//! How: a second `Database` on the same file is the `mind` command, with the name of an assistant. The
//! clock of the test goes on until the app looks for changes, or until the user looked at a mark.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, VisualTestContext, test::TestWindowExt as _,
};
use mind_core::{
    AccessMode, AssistantsService, Database, Error, PageId, PagesService, PeopleService,
    RequestState, SettingsService, markdown,
};
use mind_editor::{Block, BlockId, Document};
use mind_mac::theme::{Theme, ThemeMode};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The time until the app looks for changes, until the save of a note, and between two looks at a mark.
const LOOK: Duration = Duration::from_millis(250);
const SAVE: Duration = Duration::from_millis(300);
const MARK: Duration = Duration::from_secs(2);

/// More than the time in which an answer to a question does not count.
const READ: Duration = Duration::from_millis(750);

/// Makes the page "Trip" with `blocks`, opens it in the app, and returns the database of the assistant.
fn open_page(
    folder: &TempFolder,
    blocks: Vec<Block>,
    cx: &mut TestAppContext,
) -> (Database, PageId, AnyWindowHandle) {
    let paths = folder.paths();
    let db = Database::open(&paths.database).unwrap();
    let pages = PagesService::new(&db);
    let id = block_on(pages.add("Trip", vec![String::new()])).unwrap();
    let empty = block_on(pages.open(id)).unwrap().1;
    block_on(pages.save_merged(id, empty, Document::new(blocks))).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).is_some()
    });
    (db.by("Claude Code"), id, window)
}

/// The assistant changes the text of the blocks `changed` of the page `id`.
fn change(claude: &Database, id: PageId, changed: &[usize]) {
    let pages = PagesService::new(claude);
    let base = block_on(pages.open(id)).unwrap().1;
    let mut blocks = base.blocks().to_vec();
    for &index in changed {
        let old = &blocks[index];
        let text = format!("{} new", old.text());
        blocks[index] = Block::new(old.id(), text).with_kind(old.kind(), old.depth());
    }
    block_on(pages.save_merged(id, base, Document::new(blocks))).unwrap();
}

/// An assistant changes the second block and the last one, which is below the screen. The second block
/// has a mark until the user looked at it. The last one has its mark until the user scrolls to it, also
/// after some time. A window in the background keeps its marks.
#[gpui_kit::test]
fn a_mark_stays_until_the_user_looks_at_the_block(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let blocks = (0..80).map(|n| Block::new(BlockId::new(), format!("line {n}")));
    let (claude, id, window) = open_page(&folder, blocks.collect(), cx);
    let user = AssistantsService::new(&claude);
    let mark = |window: &gpui_kit::Window, block: u64| label(window, ("change-bar", block));
    let left = || block_on(user.marks(id)).unwrap().len();
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    change(&claude, id, &[1, 79]);
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        mark(window, 1).as_deref() == Some("Changed by Claude Code")
    });
    let shown = cx.update_window(window, |_, window, _| {
        [0, 2].map(|block| mark(window, block).is_some())
    });
    assert_eq!(shown.unwrap(), [false, false]);

    // One tick finds the mark, and the next one removes it.
    cx.executor().advance_clock(MARK);
    wait_until(window, cx, |window| mark(window, 1).is_some());
    cx.executor().advance_clock(MARK);
    wait_until(window, cx, |window| mark(window, 1).is_none());
    for _ in 0..3 {
        cx.executor().advance_clock(MARK);
        cx.run_until_parked();
    }
    assert_eq!(left(), 1, "the user did not see the last block");

    click(("block", 0u32), window, cx);
    keys(&["cmd-down"], window, cx);
    wait_until(window, cx, |window| mark(window, 79).is_some());
    for _ in 0..3 {
        cx.executor().advance_clock(MARK);
        wait_until(window, cx, |_| true);
    }
    wait_until(window, cx, |window| mark(window, 79).is_none());
    wait_until(window, cx, |_| left() == 0);

    VisualTestContext::from_window(window, cx).deactivate_window();
    change(&claude, id, &[79]);
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| mark(window, 79).is_some());
    for _ in 0..3 {
        cx.executor().advance_clock(MARK);
        wait_until(window, cx, |_| true);
    }
    assert_eq!(left(), 1, "nobody looked at the window");
}

/// The assistant changes a page while the user is in another app. The Undo bar waits for the user, and its
/// time starts when the user comes back.
#[gpui_kit::test]
fn the_undo_bar_waits_for_the_user(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, vec![Block::new(BlockId::new(), "a".into())], cx);
    let activate = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, _| window.activate_window())
            .unwrap();
    };
    activate(cx);
    VisualTestContext::from_window(window, cx).deactivate_window();
    change(&claude, id, &[0]);
    cx.executor().advance_clock(LOOK);
    let bar = |window: &mut gpui_kit::Window| label(window, "undo-toast").is_some();
    wait_until(window, cx, bar);
    for _ in 0..60 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    wait_until(window, cx, bar);
    activate(cx);
    cx.executor().advance_clock(Duration::from_secs(7));
    wait_until(window, cx, bar);
    cx.executor().advance_clock(Duration::from_secs(2));
    wait_until(window, cx, |window| !bar(window));
}

/// A changed cell marks its row.
#[gpui_kit::test]
fn a_changed_cell_marks_its_row(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let blocks = markdown::read("| Item | Price |\n| --- | --- |\n| Tent | 90 |");
    let (claude, id, window) = open_page(&folder, blocks, cx);
    // The table, its two rows, and their cells: 6 is the last cell, and 4 its row.
    change(&claude, id, &[6]);
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        label(window, ("change-bar", 4u64)).is_some()
            && label(window, ("change-bar", 1u64)).is_none()
    });
}

/// The assistant removes a row and writes in a cell of a table, and the user writes in the same cell. During the
/// typing, both tables stay. After it, Undo changes nothing and tells that the page history has the old page.
#[gpui_kit::test]
fn a_table_that_both_changed_loses_no_text(cx: &mut TestAppContext) {
    let table = "| Item | Price |\n| --- | --- |\n| Tent | 90 |\n| Rope | 5 |";
    for is_typing in [true, false] {
        let folder = TempFolder::new();
        let (claude, id, window) = open_page(&folder, markdown::read(table), cx);
        let pages = PagesService::new(&claude);
        let text = || {
            let text = block_on(pages.text(id)).unwrap();
            let blocks = text.blocks().iter().map(|block| block.text().to_owned());
            blocks.filter(|text| !text.is_empty()).collect::<Vec<_>>()
        };
        let base = block_on(pages.open(id)).unwrap().1;
        // The table, and three times a row and its two cells: 6 is the price of the tent.
        let mut blocks = base.blocks()[..7].to_vec();
        let old = &blocks[6];
        blocks[6] = Block::new(old.id(), "95".into()).with_kind(old.kind(), old.depth());
        let new = Document::new(blocks);
        if is_typing {
            click(("cell", 6u32), window, cx);
            keys(&["cmd-right", "' paid"], window, cx);
            block_on(pages.save_merged(id, base, new)).unwrap();
            cx.executor().advance_clock(LOOK);
            let both = [
                "Item", "Price", "Tent", "90 paid", "Rope", "5", "Item", "Price", "Tent", "95",
            ];
            wait_until(window, cx, |window| {
                label(window, ("cell", 16u32)).is_some()
            });
            cx.executor().advance_clock(SAVE);
            wait_until(window, cx, |_| text() == both);
        } else {
            block_on(pages.save_merged(id, base, new)).unwrap();
            cx.executor().advance_clock(LOOK);
            wait_until(window, cx, |window| label(window, "undo-toast").is_some());
            click(("cell", 6u32), window, cx);
            keys(&["cmd-right", "' paid"], window, cx);
            click("undo", window, cx);
            wait_until(window, cx, |_| true);
            for _ in 0..200 {
                if cx.has_pending_prompt() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                wait_until(window, cx, |_| true);
            }
            let (title, detail) = cx.pending_prompt().unwrap();
            assert_eq!(title, "Mind could not undo the change");
            assert!(detail.contains("Nothing was taken back") && detail.contains("click Restore"));
            cx.simulate_prompt_answer("OK");
            wait_until(window, cx, |_| {
                text() == ["Item", "Price", "Tent", "95 paid"]
            });
        }
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
}

/// In the mode "ask", the app shows each question, one after the other. "Allow" lets the change through,
/// and "Don't allow" does not. The settings set this mode.
#[gpui_kit::test]
fn the_user_answers_each_question(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, vec![Block::new(BlockId::new(), "a".into())], cx);
    click("open-settings", window, cx);
    click("tab-assistants", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("assistants-ask").is_some()
    });
    click("assistants-ask", window, cx);
    let service = AssistantsService::new(&claude);
    wait_until(window, cx, |_| {
        block_on(service.access()).unwrap().mode == AccessMode::Ask
    });
    let rename = |db: &Database, title| block_on(PagesService::new(db).rename(id, title));
    assert!(matches!(rename(&claude, "x"), Err(Error::NotAllowedYet)));

    let [yes, no] = ["one", "two"].map(|text| block_on(service.ask(text)).unwrap());
    let state = |id| block_on(service.request_state(id)).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |_| state(no) == RequestState::Seen);
    let question = "Let Claude Code change your notes?".to_owned();
    for (summary, answer) in [("one", "Allow"), ("two", "Don’t allow")] {
        for _ in 0..200 {
            if cx.has_pending_prompt() {
                break;
            }
            wait_until(window, cx, |_| true);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            cx.pending_prompt(),
            Some((question.clone(), summary.to_owned()))
        );
        // The user types while the first question comes. This key is no answer.
        if summary == "one" {
            cx.simulate_prompt_answer(answer);
            wait_until(window, cx, |_| true);
            assert!(cx.has_pending_prompt());
        }
        std::thread::sleep(READ);
        cx.simulate_prompt_answer(answer);
    }
    wait_until(window, cx, |_| state(no) == RequestState::Refused);
    assert_eq!(state(yes), RequestState::Allowed);
    assert!(rename(&claude.with_request(no), "x").is_err());
    rename(&claude.with_request(yes), "Holiday").unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Holiday")
    });
}

/// The user lets assistants write only in "Trip". The settings find the page by its title. Without the
/// page again, assistants can write nowhere, and with the switch off, everywhere.
#[gpui_kit::test]
fn the_settings_pick_the_pages_for_assistants(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, trip, window) =
        open_page(&folder, vec![Block::new(BlockId::new(), "a".into())], cx);
    let pages = PagesService::new(&claude);
    let other = block_on(pages.add("Diary", Vec::new())).unwrap();
    click("open-settings", window, cx);
    click("tab-assistants", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("assistants-limited").is_some()
    });
    click("assistants-limited", window, cx);
    let service = AssistantsService::new(&claude);
    let allowed = || {
        block_on(service.access())
            .unwrap()
            .pages
            .map(Vec::from_iter)
    };
    wait_until(window, cx, |_| allowed() == Some(Vec::new()));
    let write = |id| block_on(pages.set_icon(id, Some("x"))).is_ok();
    assert_eq!([write(trip), write(other)], [false, false]);

    click("assistants-search", window, cx);
    keys(&["'Trip"], window, cx);
    wait_until(window, cx, |window| {
        label(window, ("assistants-found", 0u32)).as_deref() == Some("Trip")
    });
    click(("assistants-found", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("assistants-page", 0u32)).as_deref() == Some("Trip")
            && window.try_find(("assistants-found", 0u32)).is_none()
    });
    wait_until(window, cx, |_| allowed() == Some(vec![trip]));
    assert_eq!([write(trip), write(other)], [true, false]);
    click(("assistants-page-remove", 0u32), window, cx);
    wait_until(window, cx, |_| allowed() == Some(Vec::new()));
    click("assistants-limited", window, cx);
    wait_until(window, cx, |_| allowed().is_none());
    assert!(write(other));
    let setup = cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        ["Claude Code", "Amp"].map(|name| label(window, name).unwrap())
    });
    let [claude, amp] = setup.unwrap();
    assert!(
        claude.starts_with("claude mcp add --scope user mind -- /"),
        "{claude}"
    );
    assert!(
        amp.starts_with("amp mcp add mind -- /") && amp.ends_with("mind mcp"),
        "{amp}"
    );
}

/// An assistant changes the theme while Mind is open, and it shows at once. Undo gives the old theme back,
/// and the preferences file follows. A change with Mind closed waits for the next start.
#[gpui_kit::test]
fn an_assistant_changes_the_settings(cx: &mut TestAppContext, restart: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, _, window) = open_page(&folder, vec![Block::new(BlockId::new(), "a".into())], cx);
    let settings = SettingsService::new(&claude);
    wait_until(window, cx, |_| {
        !block_on(settings.list()).unwrap().is_empty()
    });
    let theme = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let settings = Theme::global(cx).settings();
            (settings.mode, settings.light.id, settings.zoom)
        })
    };
    let first = theme(cx);
    let set = |name, value| block_on(settings.set(name, value)).unwrap();
    let wait = |cx: &mut TestAppContext, expected| {
        for _ in 0..200 {
            cx.executor().advance_clock(LOOK);
            wait_until(window, cx, |_| true);
            if theme(cx) == expected {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the theme is {:?}", theme(cx));
    };
    set("theme_mode", "dark");
    wait(cx, (ThemeMode::Dark, first.1, first.2));
    wait_until(window, cx, |window| {
        label(window, "undo-toast").as_deref() == Some("Claude Code changed the settings")
    });
    click("undo", window, cx);
    wait(cx, first);
    set("light_theme", "notion-light");
    wait(cx, (first.0, "notion-light", first.2));
    let saved = std::fs::read_to_string(folder.paths().preferences).unwrap();
    assert!(saved.contains("light_theme = notion-light") && saved.contains("theme_mode = system"));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();

    set("zoom", "1.25");
    let (window, _) = open_app(folder.paths(), restart);
    restart.executor().allow_parking();
    for _ in 0..200 {
        wait_until(window, restart, |_| true);
        if theme(restart).2 == 1.25 {
            let people = PeopleService::new(&claude);
            assert_eq!(block_on(people.me()).unwrap().name(), "");
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the zoom is {}", theme(restart).2);
}
