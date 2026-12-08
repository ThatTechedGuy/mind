//! What: the start of the app: the setup, the database, and the main windows.
//! Why: the app and the tests must open the window in the same way.
//! How: `run` starts the app; `init` and `open_main_window` do the work, and the tests call them.
//! `commands` holds the commands and the menu bar, `assets` the icons, and `paths` the files.

pub mod assets;
pub mod commands;
mod paths;

pub use paths::Paths;

use std::{process, process::Command};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Pixels, Point, Result, Size,
    TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use mind_core::{Database, Page, PeopleService};

use crate::{
    containers::main_window::MainWindow, services::library::Library, theme::TOP_BAR_HEIGHT,
};

/// The size of a new window.
const WINDOW_SIZE: Size<Pixels> = size(px(1280.), px(800.));

/// The smallest size of a window. As in Notion, below it the sidebar and the page do not both
/// fit.
const WINDOW_MIN_SIZE: Size<Pixels> = size(px(720.), px(480.));

/// The place of the window buttons of macOS, from the top left corner of the window. With it,
/// the 14 px high buttons are in the middle of the tab bar, and line up with the tabs.
const TRAFFIC_LIGHTS: Point<Pixels> = point(px(14.), px(11.));

/// Starts the app and opens the main window. It returns when the user quits.
pub fn run() {
    // `Assets` holds the icons, inside the program file.
    let application = gpui_kit::application().with_assets(assets::Assets);
    // `|cx| { ... }` is a closure: a function with no name. GPUI calls it when the app starts.
    application.run(|cx| {
        init(cx);
        // `if let Err(error) = ...` runs the block only when the call failed.
        match open_main_window(Paths::for_user(), cx) {
            Ok((_, main)) => {
                let people = main.read(cx).people_service(cx).clone();
                name_me(people, cx);
            }
            Err(error) => {
                eprintln!("mind: the window did not open: {error:#}");
                process::exit(1);
            }
        }
        // With no window, the user has no way to open one, thus the app quits.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        // `detach` keeps the listener for the life of the app.
        .detach();
        cx.activate(true);
    });
}

/// Sets up GPUI Kit, the key bindings, and the menus. Call it one time, before
/// `open_main_window`.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    commands::init(cx);
}

/// Opens the notes database and the main window: the sidebar and the tabs.
pub fn open_main_window(
    paths: Paths,
    cx: &mut App,
) -> Result<(AnyWindowHandle, Entity<MainWindow>)> {
    // This waits only for SQLite to open the file. The notes load later, on the database thread.
    let db = Database::open(&paths.database)?;
    let library = cx.new(|cx| Library::new(&db, cx));
    new_window(paths, library, None, cx)
}

/// Gives the user the full name of the Mac account, the first time that Mind starts with a
/// database that has no name. The user can change it in Settings → Profile.
fn name_me(people: PeopleService, cx: &App) {
    let me = people.me();
    // The name comes from a command, thus it runs off the UI thread.
    cx.background_spawn(async move {
        let Ok(me) = me.await else { return };
        if !me.name().is_empty() {
            return;
        }
        // `id -F` prints the full name of the account, such as "Vish Gupta".
        let name = Command::new("id")
            .arg("-F")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        if let Some(name) = name {
            let _ = people.set_my_name(&name).await;
        }
    })
    .detach();
}

/// Opens one more main window on the notes in `library`. All the windows share the library,
/// thus they share one database and show the same notes. When `page` is given, its tab shows it.
pub(crate) fn new_window(
    paths: Paths,
    library: Entity<Library>,
    page: Option<Page>,
    cx: &mut App,
) -> Result<(AnyWindowHandle, Entity<MainWindow>)> {
    let mut bounds = Bounds::centered(None, WINDOW_SIZE, cx);
    // As on macOS, each new window is a little lower and to the right, thus it does not hide
    // the window under it exactly.
    bounds.origin += point(TOP_BAR_HEIGHT, TOP_BAR_HEIGHT) * cx.windows().len() as f32;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(WINDOW_MIN_SIZE),
        // As in Notion, the sidebar goes up to the top edge and the window buttons sit on it.
        titlebar: Some(TitlebarOptions {
            title: Some("Mind".into()),
            appears_transparent: true,
            traffic_light_position: Some(TRAFFIC_LIGHTS),
        }),
        // `..` takes all the other fields from the default options.
        ..WindowOptions::default()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| MainWindow::new(paths, library, page, window, cx))
    })
}
