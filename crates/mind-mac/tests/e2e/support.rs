//! What: This file is responsible for the shared setup of the end-to-end tests.
//! Why: each test must open the app as the user does, with files that no other test uses.
//! How: a temporary folder for the files, a function that opens the main window, and small
//! steps that the tests share: click, read a label, and wait for the database.

use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::Duration,
};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, Entity, TestAppContext, Window,
    test::TestWindowExt as _,
};
use mind_core::{Page, PageId, PagesService};
use mind_mac::{
    app::{self, Paths},
    containers::main_window::MainWindow,
};

/// A folder of temporary files for one test. It is deleted when the test ends.
pub struct TempFolder(PathBuf);

impl TempFolder {
    /// Makes an empty folder with a name that no other test uses.
    pub fn new() -> Self {
        // The tests run at the same time, thus the counter is atomic: safe to share.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "mind-e2e-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("make the temporary folder");
        Self(path)
    }

    /// Returns the app paths in this folder.
    pub fn paths(&self) -> Paths {
        Paths {
            database: self.0.join("mind.db"),
            preferences: self.0.join("preferences"),
        }
    }
}

// `Drop` runs when the value goes away, also when the test fails.
impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Starts the app and opens its main window, as the app does when the user opens it.
pub fn open_app(paths: Paths, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<MainWindow>) {
    let window = cx.update(|cx| {
        app::init(cx);
        app::open_main_window(paths, cx)
    });
    cx.foreground_executor()
        .block_test(window)
        .expect("open the main window")
}

/// Clicks an element. A click sends a command, which GPUI runs after the update.
pub fn click(id: impl Into<ElementId>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// Returns the label of an element, or `None` when it is not on the screen.
pub fn label(window: &Window, id: impl Into<ElementId>) -> Option<String> {
    let element = window.try_find(id)?;
    element.label().map(str::to_owned)
}

/// Draws frames until `done` is true. The database answers on its own thread, in real time,
/// thus the test waits in real time, up to 10 seconds: a busy CI machine can take more than
/// 2 seconds. A test that calls this must let the scheduler wait for real threads:
/// `cx.executor().allow_parking()`.
pub fn wait_until(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    done: impl Fn(&mut Window) -> bool,
) {
    for _ in 0..1000 {
        cx.run_until_parked();
        let ready = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                done(window)
            })
            .unwrap();
        if ready {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the window did not get to the expected state in 10 seconds");
}

/// Waits until the database has `texts` as the text of the blocks of note `id`. The caller
/// first closes the window or advances the clock past the save delay.
pub fn wait_for_saved(service: &PagesService, id: PageId, texts: &[&str]) {
    for _ in 0..1000 {
        let (_, document) = block_on(service.open(id)).unwrap();
        let saved: Vec<_> = document.blocks().iter().map(|block| block.text()).collect();
        if saved == texts {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the text {texts:?}");
}

/// Waits until the pages in the database pass `check`. The app writes on its own database
/// thread, thus a read straight after a change, such as a rename, can come before the write.
pub fn wait_for_pages(service: &PagesService, check: impl Fn(&[Page]) -> bool) {
    for _ in 0..1000 {
        if check(&block_on(service.list()).unwrap()) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the expected pages");
}

/// The key of this OS for the macOS text key `key`, such as `home` for ⌘←. GPUI Kit binds
/// the ⌘ and ⌥ text keys only on macOS, thus the tests also run on Linux, where the
/// developers of Mind can run them with no Mac.
pub fn text_key(key: &str) -> &str {
    if cfg!(target_os = "macos") {
        return key;
    }
    match key {
        "cmd-left" => "home",
        "cmd-right" => "end",
        "cmd-up" => "ctrl-home",
        "cmd-down" => "ctrl-end",
        "alt-left" => "ctrl-left",
        "alt-right" => "ctrl-right",
        "shift-cmd-left" => "shift-home",
        "shift-cmd-right" => "shift-end",
        "cmd-a" => "ctrl-a",
        "cmd-c" => "ctrl-c",
        "cmd-x" => "ctrl-x",
        "cmd-v" => "ctrl-v",
        "cmd-z" => "ctrl-z",
        "shift-cmd-z" => "ctrl-y",
        other => other,
    }
}

/// Presses `keys` and types `text`, then returns the text of each block on the page. An empty
/// `text` types nothing, thus a selection stays.
pub fn type_keys(
    keys: &[&str],
    text: &str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        for key in keys {
            window.press(text_key(key), cx);
        }
        if !text.is_empty() {
            window.input(text, cx);
        }
        window.render_frame(cx);
        (0u32..10)
            .map_while(|block| label(window, ("block", block)))
            .collect()
    })
    .unwrap()
}

/// Presses each key of `keys`, a list of key names, such as "enter", or of text that is typed
/// one character at a time. Text starts with a quote mark: `'# One`. Each key is its own
/// event, as on a real keyboard, thus each one is its own user action.
pub fn keys(keys: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    for key in keys {
        let presses: Vec<_> = match key.strip_prefix('\'') {
            Some(text) => text
                .chars()
                .map(|letter| (letter.to_string(), true))
                .collect(),
            None => vec![(text_key(key).to_owned(), false)],
        };
        for (press, typed) in presses {
            cx.update_window(window, |_, window, cx| match typed {
                true => window.input(&press, cx),
                false => window.press(&press, cx),
            })
            .unwrap();
        }
    }
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}
