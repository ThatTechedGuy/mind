//! What: This file is responsible for testing a click on a note in the sidebar. The click shows the
//! title and the text of the note.
//! Why: the user opens each note this way, also a note of 10,000 paragraphs, which must open
//! and scroll to its end.
//! How: it puts a short note and a long note in a temporary database, clicks each row, and
//! reads the title and the paragraphs on the page. Then it scrolls the long note to its end.
//! A last test zooms to 150% in the smallest window, and checks that a long title wraps.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ScrollDelta, TestAppContext, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_mac::theme::{LINE_TITLE, WINDOW_MIN_SIZE};

use crate::support::{TempFolder, click, label, open_app, text_key, wait_until};

/// The number of paragraphs in the long note.
const LONG: usize = 10_000;

#[gpui_kit::test]
fn a_click_on_a_note_shows_its_title_and_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let short = ["Milk", "", "Café 🎉"].map(str::to_owned).to_vec();
    block_on(service.add("Groceries", short)).unwrap();
    let long = (1..=LONG)
        .map(|number| format!("Paragraph {number}."))
        .collect();
    block_on(service.add("Long note", long)).unwrap();
    drop(service);

    // The database answers from its own thread. The test scheduler stops a test that gets a
    // wake from another thread, unless the test lets it wait for real threads.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });

    // The short note: its title and each paragraph, also the empty one.
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Groceries")
    });
    let texts = cx
        .update_window(window, |_, window, _| {
            (0u32..4)
                .map_while(|index| window.try_find(("block", index)))
                .map(|block| block.label().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(texts, ["Milk", "", "Café 🎉"]);

    // The long note replaces the short note. Only the paragraphs on the screen are drawn.
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Long note")
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(
            label(window, ("block", 0u32)).as_deref(),
            Some("Paragraph 1.")
        );
        let drawn = (0..LONG as u32)
            .filter(|&index| window.try_find(("block", index)).is_some())
            .count();
        assert!((10..200).contains(&drawn), "{drawn} paragraphs were drawn");
    })
    .unwrap();

    // Scroll past the title, then in small steps, as a trackpad does. At each step, the text
    // must reach the top edge of the page: a block must not go away while part of it shows.
    scroll(-200., window, cx);
    for step in 0..30 {
        scroll(-17., window, cx);
        let covered = cx
            .update_window(window, |_, window, _| {
                let top = window.find("editor").bounds().top();
                let mut items = window
                    .try_find("page-title")
                    .into_iter()
                    .chain((0..200u32).filter_map(|index| window.try_find(("block", index))));
                // A block has a gap of 2 px under it, thus the edge can be in a gap.
                items.any(|item| {
                    let bounds = item.bounds();
                    bounds.top() <= top + px(3.) && bounds.bottom() > top
                })
            })
            .unwrap();
        assert!(covered, "no text at the top edge after step {step}");
    }

    // Scroll down, as with a trackpad, until the last paragraph shows.
    let last = format!("Paragraph {LONG}.");
    let mut found = false;
    for _ in 0..100 {
        scroll(-50_000., window, cx);
        found = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                label(window, ("block", LONG as u32 - 1)).as_deref() == Some(last.as_str())
            })
            .unwrap();
        if found {
            break;
        }
    }
    assert!(found, "the last paragraph did not show");
    // The title scrolled away with the text.
    assert_eq!(
        cx.update_window(window, |_, window, _| label(window, "page-title"))
            .unwrap(),
        None
    );
}

#[gpui_kit::test]
fn a_long_title_wraps_and_is_not_cut_off(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Trip to Japan", vec!["Text.".to_owned()])).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Trip to Japan")
    });

    // At 150% in the smallest window, the page is 360 px wide and the title is 60 px high.
    // "Trip to Japan" is wider than the page, thus it must go on a second line.
    cx.update_window(window, |_, window, cx| {
        for _ in 0..10 {
            window.press("cmd-=", cx);
        }
    })
    .unwrap();
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    let lines = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let line = LINE_TITLE.to_pixels(window.rem_size());
            (window.find("page-title").bounds().size.height / line).floor()
        })
        .unwrap()
    };
    assert!(
        lines(cx) >= 2.,
        "the title has one line, thus it is cut off"
    );

    // The wrapped title still edits as one line of text: typing adds to it, and Enter does
    // not put a line break in it.
    cx.update_window(window, |_, window, cx| {
        window.click("page-title", cx);
        window.press(text_key("cmd-down"), cx);
        window.input("!", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            label(window, "page-title").as_deref(),
            Some("Trip to Japan!")
        );
    })
    .unwrap();
}

/// Scrolls the page by `y` pixels, as a trackpad does. A negative `y` scrolls down.
fn scroll(y: f32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let delta = ScrollDelta::Pixels(point(px(0.), px(y)));
    cx.update_window(window, |_, window, cx| window.scroll("editor", delta, cx))
        .unwrap();
}
