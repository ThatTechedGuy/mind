//! What: This file is responsible for the start of the app. It does the setup, opens the database,
//! and opens the main windows.
//! Why: the app and the tests must open the window in the same way.
//! How: `run` starts the app; `init` and `open_main_window` do the work, and the tests call them.
//! `commands` holds the commands and the menu bar, `assets` the icons, and `paths` the files.

pub mod assets;
pub mod commands;
mod paths;

pub use paths::Paths;

use std::{env, path::Path, process, process::Command, sync::Arc, thread};

use gpui_kit::{AnyWindowHandle, App, AppContext as _, Entity, Result, Task};
use mind_core::{Database, PeopleService};

use crate::{
    containers::main_window::MainWindow,
    services::{
        keychain::Secrets,
        library::Library,
        preferences::Preferences,
        sync::Syncing,
        web_views::{self, MakeWebView},
    },
    theme::Theme,
};

/// Starts the app and opens the main window. It returns when the user quits.
pub fn run() {
    // `Assets` holds the icons, inside the program file.
    let application = gpui_kit::application().with_assets(assets::Assets);
    // `|cx| { ... }` is a closure: a function with no name. GPUI calls it when the app starts.
    application.run(|cx| {
        init(cx);
        start_updater();
        // The window opens after this closure returns, thus the rest waits for the task.
        let paths = Paths::for_user();
        let secrets = keychain(&paths);
        let main = open_main_window(paths, web_views::webkit(), secrets, cx);
        cx.spawn(async move |cx| match main.await {
            Ok((_, main)) => cx.update(|cx| {
                let people = main.read(cx).people_service(cx).clone();
                name_me(people, cx);
            }),
            Err(error) => {
                eprintln!("mind: the window did not open: {error:#}");
                startup_alert(&format!(
                    "{error:#}\n\nYour notes are in {}.",
                    Paths::for_user().database.display()
                ));
                process::exit(1);
            }
        })
        .detach();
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

/// Shows a native alert with `detail` before the app quits, such as when the database does not
/// open. The app has no window then, thus AppleScript shows the alert. The text goes as an
/// argument, thus no character in it can change the script.
fn startup_alert(detail: &str) {
    let _ = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display alert (item 1 of argv) message (item 2 of argv) as critical",
            "-e",
            "end run",
            "Mind could not open your notes",
            detail,
        ])
        .status();
}

/// Starts Sparkle, the updater in Mind.app. Sparkle looks for a new version at most one time
/// each day. When it finds one, it downloads it, checks its signature, and installs it after
/// the user quits Mind, thus the next start opens the new version. A build from `cargo run`
/// has no Sparkle, thus this does nothing there and in the tests.
// shortcut: Mind checks only when it starts; add a timer if users keep it open for days.
fn start_updater() {
    let Ok(program) = env::current_exe() else {
        return;
    };
    // The program is Mind.app/Contents/MacOS/Mind, thus Mind.app is 3 folders up.
    let Some(app) = program.ancestors().nth(3).map(Path::to_owned) else {
        return;
    };
    let sparkle = app.join("Contents/Helpers/sparkle.app/Contents/MacOS/sparkle");
    if !sparkle.exists() {
        return;
    }
    // `status` waits for Sparkle to stop, thus it runs on its own thread. Sparkle keeps a
    // process to install the update after Mind quits.
    thread::spawn(move || {
        let _ = Command::new(sparkle)
            .arg(app)
            .args(["--defer-install", "--user-agent-name", "Mind"])
            .status();
    });
}

/// Sets up GPUI Kit, the key bindings, and the menus. Call it one time, before
/// `open_main_window`.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    commands::init(cx);
}

/// The Keychain item of the setup code of the notes at `paths`. `MIND_KEYCHAIN` can name an unlocked keychain
/// file in its place, for a trial of sync with temporary folders that must not write to the Keychain of the
/// user.
#[cfg(target_os = "macos")]
fn keychain(paths: &Paths) -> Arc<dyn Secrets> {
    let account = paths.database.display().to_string();
    // shortcut: only for trials, and it has no test. Remove it when trials no longer need their own keychain.
    let file = env::var_os("MIND_KEYCHAIN").map(Into::into);
    Arc::new(crate::services::keychain::Keychain::new(account, file))
}

/// The app runs only on macOS. Elsewhere, such as in the tests on Linux, the code stays in memory.
#[cfg(not(target_os = "macos"))]
fn keychain(_: &Paths) -> Arc<dyn Secrets> {
    Arc::new(crate::services::keychain::MemorySecrets::default())
}

/// Applies the saved theme, and opens the notes database and the main window: the sidebar and
/// the tabs. The editors make the web views of the artifacts with `web_views`: WebKit in the app,
/// and a fake in the tests. The setup code of sync is in `secrets`: the Keychain in the app, and memory in
/// the tests. The task ends when the window is open.
pub fn open_main_window(
    paths: Paths,
    web_views: MakeWebView,
    secrets: Arc<dyn Secrets>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<MainWindow>)>> {
    let mut settings = Preferences::load(paths.preferences.clone(), cx);
    // A random theme changes at each start, and the file keeps the themes of this start.
    if settings.random {
        settings = settings.shuffled();
    }
    Theme::apply(settings, cx.window_appearance(), cx);
    if settings.random {
        Preferences::save(cx);
    }
    // This waits only for SQLite to open the file. The notes load later, on the database thread.
    let db = match Database::open(&paths.database) {
        Ok(db) => db,
        Err(error) => return Task::ready(Err(error.into())),
    };
    let library = cx.new(|cx| Library::new(&db, web_views, cx));
    let sync = cx.new(|cx| Syncing::new(&db, paths.database.clone(), secrets, cx));
    MainWindow::open(paths, library, sync, None, cx)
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
