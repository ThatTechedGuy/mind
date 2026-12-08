//! What: the commands of the app, their keyboard shortcuts, and the menu bar.
//! Why: one list of commands lets a shortcut, a menu item, a click, and a test do the same thing.
//! How: each command is an action type. A view that handles it registers a listener.

use gpui_kit::{App, KeyBinding, Menu, MenuItem};

// This macro makes one empty type for each name. GPUI sends a value of the type to the
// focused view, then up to its parents, until one of them handles it.
gpui_kit::actions!(
    mind,
    [
        /// Quits the app.
        Quit,
        /// Opens the settings.
        OpenSettings,
        /// Closes the settings.
        CloseSettings,
        /// Renames the note of the active tab, in its row in the sidebar.
        RenameNote,
        /// Closes the side peek.
        CloseSidePeek,
        /// Turns the frame meter off, or on again.
        #[cfg(feature = "frame-meter")]
        ToggleFrameMeter,
    ]
);

/// Registers the global commands, the key bindings, and the menus.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    // Add a shortcut only when the owner approves it.
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-shift-r", RenameNote, None),
        // A text input and a menu use Esc first. They send it on only when they do nothing
        // with it.
        KeyBinding::new("escape", CloseSidePeek, None),
    ]);
    let menus = [Menu {
        name: "Mind".into(),
        items: vec![
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Quit Mind", Quit),
        ],
        disabled: false,
    }];
    // `chain` adds the View menu after the Mind menu.
    #[cfg(feature = "frame-meter")]
    let menus = menus.into_iter().chain([Menu {
        name: "View".into(),
        items: vec![MenuItem::action("Frame Meter", ToggleFrameMeter)],
        disabled: false,
    }]);
    cx.set_menus(menus);
}
