//! What: the shared setup of the end-to-end tests.
//! Why: each test must open the app as the user does, with files that no other test uses.
//! How: a temporary folder for the files, and a function that opens the main window.

use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use mind_mac::app::{self, MainWindow, Paths};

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
            #[cfg(feature = "frame-meter")]
            frame_log: self.0.join("frames.log"),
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
    cx.update(|cx| {
        app::init(cx);
        app::open_main_window(paths, cx).expect("open the main window")
    })
}
