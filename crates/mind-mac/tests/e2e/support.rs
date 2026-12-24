//! What: This file is responsible for the shared setup of the end-to-end tests.
//! Why: each test must open the app as the user does, with files that no other test uses.
//! How: a temporary folder for the files, a function that opens the main window, and small
//! steps that the tests share: click, read a label, and wait for the database. The headless
//! tests cannot run WebKit, thus `FakeWebViews` takes its place: it keeps each page that the
//! app gives a web view, and the place where the row painted the web view. Its `click_link`
//! refuses an address as WebKit does, and gives it to the app.

use std::{
    cell::{Cell, RefCell},
    env, fs,
    path::PathBuf,
    process,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use futures_executor::block_on;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, IntoElement as _,
    Pixels, Styled as _, TestAppContext, Window, canvas, test::TestWindowExt as _,
};
use mind_core::{Page, PageId, PagesService};
use mind_mac::{
    app::{self, Paths},
    containers::main_window::MainWindow,
    services::{
        keychain::{MemorySecrets, Secrets},
        web_views::{self, MakeWebView, WebView},
    },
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

/// A web view of the tests in the place of WebKit. It keeps what the app asks of it.
pub struct FakeWebView {
    /// Each page that the app gave the web view, the first one first.
    pub pages: RefCell<Vec<web_views::Page>>,
    /// The place where the row painted the web view in the last frame that painted it.
    pub bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Gets each address that the web view refused.
    on_link: web_views::OnLink,
}

impl FakeWebView {
    /// Clicks a link to `url` in the page, as WebKit does: the web view refuses an address that
    /// the last page may not go to, and gives it to the app.
    pub fn click_link(&self, url: &str, cx: &mut App) {
        let may_go = self.pages.borrow().last().expect("a page").may_go;
        if !may_go(url) {
            (self.on_link)(url.to_owned(), cx);
        }
    }
}

impl WebView for FakeWebView {
    fn load(&self, page: web_views::Page) {
        self.pages.borrow_mut().push(page);
    }

    fn element(&self) -> AnyElement {
        let bounds = self.bounds.clone();
        canvas(
            move |place, window, _| {
                // As a native view of GPUI, it tells the window that it placed a view, thus a
                // scroll lays out its row again.
                window.note_native_view_placement();
                bounds.set(Some(place));
            },
            |_, (), _, _| {},
        )
        .size_full()
        .into_any_element()
    }
}

/// The fake web views of one app. The app owns each web view, thus the fake keeps a weak handle.
#[derive(Default)]
pub struct FakeWebViews(RefCell<Vec<Weak<FakeWebView>>>);

impl FakeWebViews {
    /// The maker of the web views that the app gets.
    pub fn maker(self: &Rc<Self>) -> MakeWebView {
        let made = self.clone();
        Rc::new(move |page, on_link, _, _| {
            let view = Rc::new(FakeWebView {
                pages: RefCell::new(vec![page]),
                bounds: Rc::default(),
                on_link,
            });
            made.0.borrow_mut().push(Rc::downgrade(&view));
            Ok(view)
        })
    }

    /// The web views that the app keeps now.
    pub fn alive(&self) -> Vec<Rc<FakeWebView>> {
        self.0.borrow().iter().filter_map(Weak::upgrade).collect()
    }

    /// The number of web views that the app made.
    pub fn made(&self) -> usize {
        self.0.borrow().len()
    }
}

/// Starts the app and opens its main window, as the app does when the user opens it.
pub fn open_app(paths: Paths, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<MainWindow>) {
    open_app_with(paths, &Rc::default(), cx)
}

/// Starts the app with the fake web views `web_views`, and opens its main window.
pub fn open_app_with(
    paths: Paths,
    web_views: &Rc<FakeWebViews>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<MainWindow>) {
    let secrets = Arc::new(MemorySecrets::default());
    open_app_fully(paths, web_views.maker(), secrets, cx)
}

/// Starts the app with the setup code of sync in `secrets`, in place of the Keychain, and opens its main
/// window.
pub fn open_app_with_secrets(
    paths: Paths,
    secrets: Arc<dyn Secrets>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<MainWindow>) {
    open_app_fully(paths, Rc::<FakeWebViews>::default().maker(), secrets, cx)
}

fn open_app_fully(
    paths: Paths,
    maker: MakeWebView,
    secrets: Arc<dyn Secrets>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<MainWindow>) {
    let window = cx.update(|cx| {
        app::init(cx);
        app::open_main_window(paths, maker, secrets, cx)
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

/// Waits until the app shows an alert or a question, up to 10 seconds, as `wait_until` does.
pub fn wait_for_prompt(cx: &mut TestAppContext) {
    for _ in 0..1000 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("no alert came in 10 seconds");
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
