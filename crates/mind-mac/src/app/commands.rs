//! What: This file is responsible for the commands of the app, their keyboard shortcuts, and the
//! menu bar.
//! Why: one list of commands lets a shortcut, a menu item, a click, and a test do the same thing.
//! How: each command is an action type. A view that handles it registers a listener. The
//! commands of the whole app, such as the zoom, have a global listener here. `shortcuts` is the one list
//! of the shortcuts: `init` makes the key bindings from it, and Help → Keyboard Shortcuts shows it.

use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, Menu, MenuItem, OsAction,
    base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
};
use mind_core::{PageId, VersionId};
use mind_editor::{BlockId, Mark};

use crate::{services::preferences::Preferences, theme::Theme};

// This macro makes one empty type for each name. GPUI sends a value of the type to the
// focused view, then up to its parents, until one of them handles it.
gpui_kit::actions!(
    mind,
    [
        /// Quits the app.
        Quit,
        /// Hides the app.
        Hide,
        /// Hides the other apps.
        HideOthers,
        /// Shows the other apps again.
        ShowAll,
        /// Opens the settings.
        OpenSettings,
        /// Opens the Sync tab of the settings, after a click on the sync icon.
        OpenSync,
        /// Closes the panel over the window, such as the settings or the Trash.
        ClosePanel,
        /// Opens the pages in the Trash.
        OpenTrash,
        /// Opens the list of the keyboard shortcuts.
        ShowShortcuts,
        /// Opens one more window.
        NewWindow,
        /// Renames the note of the active tab, in its row in the sidebar.
        RenameNote,
        /// Closes the side peek.
        CloseSidePeek,
        /// Adds a tab and opens the search for it, as the `+` of the tab bar does.
        NewTab,
        /// Opens the tab that closed last again.
        ReopenClosedTab,
        /// Closes the window.
        CloseWindow,
        /// Hides the sidebar, or shows it again.
        ToggleSidebar,
        /// Makes all of the app bigger.
        ZoomIn,
        /// Makes all of the app smaller.
        ZoomOut,
        /// Sets the zoom back to 100%.
        ActualSize,
        /// Minimizes the window to the Dock.
        Minimize,
        /// Fills the screen with the window, or gives it its size again.
        ZoomWindow,
        /// Moves the selected blocks up past the block above them.
        MoveBlocksUp,
        /// Moves the selected blocks down past the block below them.
        MoveBlocksDown,
        /// Makes the selected text bold, or plain again when all of it is bold.
        ToggleBold,
        /// Makes the selected text italic, or not.
        ToggleItalic,
        /// Underlines the selected text, or not.
        ToggleUnderline,
        /// Strikes through the selected text, or not.
        ToggleStrikethrough,
        /// Makes the selected text inline code, or not.
        ToggleCode,
        /// Opens the link field, which gives the selected text a link or removes it.
        EditLink,
        /// Closes the full view of an HTML artifact.
        CloseFullView,
        /// Opens the search window, which finds a page by its title or its text.
        FindPage,
        /// Opens the find bar, which finds text in the open page.
        FindInPage,
    ]
);

/// Opens the old versions of a page, with the version selected, or the page as it is now for `None`.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = mind, no_json)]
pub struct OpenPageHistory(pub PageId, pub Option<VersionId>);

/// Shows a page in the active tab, and its line when there is one, such as after a click on an item of the
/// changes that met.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = mind, no_json)]
pub struct OpenPageAt(pub PageId, pub Option<BlockId>);

/// The key context of the editor while it has a block selection. The shortcuts that move the
/// selected blocks work only in it.
pub const BLOCK_SELECTION_CONTEXT: &str = "BlockSelection";

/// The key context of the editor while an HTML artifact fills the window. Esc closes the full
/// view only in it.
pub const FULL_VIEW_CONTEXT: &str = "ArtifactFullView";

/// The key context of the window while a panel is open over it, such as the settings. Esc closes the
/// panel only in it.
pub const PANEL_CONTEXT: &str = "Panel";

/// Registers the global commands, the key bindings, and the menus.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &ZoomIn, cx| zoom(Theme::global(cx).zoom_step(1), cx));
    cx.on_action(|_: &ZoomOut, cx| zoom(Theme::global(cx).zoom_step(-1), cx));
    cx.on_action(|_: &ActualSize, cx| zoom(1., cx));
    let bindings: Vec<_> = shortcuts()
        .iter()
        .flat_map(|shortcut| shortcut.bindings(cx))
        .collect();
    cx.bind_keys(bindings);
    cx.set_menus(menus());
}

/// A command with a keyboard shortcut.
pub struct Shortcut {
    /// The group of the shortcut in the list that the user sees.
    pub group: &'static str,
    /// What the command does, for the user.
    pub label: &'static str,
    /// The keys, such as "cmd-t". When there are more, each does the command. The menu bar and the list
    /// show the last one.
    pub keys: &'static [&'static str],
    /// The command.
    action: Box<dyn Action>,
    /// The key context where the keys work, or `None` for all of the app.
    context: Option<&'static str>,
}

impl Shortcut {
    /// The key bindings of the shortcut, one for each of its keys.
    fn bindings(&self, cx: &App) -> Vec<KeyBinding> {
        let context = self.context.map(|context| {
            KeyBindingContextPredicate::parse(context)
                .expect("a key context is a name")
                .into()
        });
        let binding = |keys: &&str| {
            KeyBinding::load(
                keys,
                self.action.boxed_clone(),
                context.clone(),
                false,
                None,
                cx,
            )
            .expect("the keys of a shortcut are correct")
        };
        self.keys.iter().map(binding).collect()
    }
}

/// All the keyboard shortcuts of the commands, in the order that the user sees them. For two shortcuts
/// with the same keys, the last one wins. Add a shortcut only when the owner approves it.
pub fn shortcuts() -> Vec<Shortcut> {
    let shortcut = |group, label, keys, action| Shortcut {
        group,
        label,
        keys,
        action,
        context: None,
    };
    let in_context = |context, shortcut| Shortcut {
        context: Some(context),
        ..shortcut
    };
    const PAGES: &str = "Pages and tabs";
    const TEXT: &str = "Text";
    const BLOCKS: &str = "Selected blocks";
    const WINDOW: &str = "Window";
    vec![
        // The build sequence of the owner names ⌘P and ⌘F. The list comes after the bindings of the text
        // inputs, thus ⌘F wins over the search of a text input.
        shortcut(PAGES, "Find a page", &["cmd-p"], Box::new(FindPage)),
        shortcut(PAGES, "Find in the page", &["cmd-f"], Box::new(FindInPage)),
        shortcut(
            PAGES,
            "Rename the page",
            &["cmd-shift-r"],
            Box::new(RenameNote),
        ),
        shortcut(PAGES, "New tab", &["cmd-t"], Box::new(NewTab)),
        shortcut(
            PAGES,
            "Open the last closed tab again",
            &["cmd-shift-t"],
            Box::new(ReopenClosedTab),
        ),
        // The style keys of Notion. The editor uses them only while its text has the focus.
        shortcut(TEXT, "Bold", &["cmd-b"], Box::new(ToggleBold)),
        shortcut(TEXT, "Italic", &["cmd-i"], Box::new(ToggleItalic)),
        shortcut(TEXT, "Underline", &["cmd-u"], Box::new(ToggleUnderline)),
        shortcut(
            TEXT,
            "Strikethrough",
            &["cmd-shift-s"],
            Box::new(ToggleStrikethrough),
        ),
        shortcut(TEXT, "Code", &["cmd-e"], Box::new(ToggleCode)),
        shortcut(TEXT, "Link", &["cmd-k"], Box::new(EditLink)),
        // The editor uses Esc first: it selects the block of the caret. While blocks are
        // selected, ⇧↑ and ⇧↓ select more blocks, and Tab, ⇧Tab, and Backspace change all of
        // them. These keys send the actions of the text inputs. These bindings come after the
        // bindings of the text inputs, thus they win over ⇧⌘↑ and ⇧⌘↓, which select text.
        in_context(
            BLOCK_SELECTION_CONTEXT,
            shortcut(BLOCKS, "Move up", &["cmd-shift-up"], Box::new(MoveBlocksUp)),
        ),
        in_context(
            BLOCK_SELECTION_CONTEXT,
            shortcut(
                BLOCKS,
                "Move down",
                &["cmd-shift-down"],
                Box::new(MoveBlocksDown),
            ),
        ),
        // ⌘+ is ⌘= on most keyboards, because + is on the = key.
        shortcut(WINDOW, "Zoom in", &["cmd-=", "cmd-+"], Box::new(ZoomIn)),
        shortcut(WINDOW, "Zoom out", &["cmd--"], Box::new(ZoomOut)),
        // A text input and a menu use Esc first. They send it on only when they do nothing
        // with it.
        shortcut(
            WINDOW,
            "Close the side peek",
            &["escape"],
            Box::new(CloseSidePeek),
        ),
        // A menu or an input in the panel has a deeper context, thus it uses Esc first.
        in_context(
            PANEL_CONTEXT,
            shortcut(
                WINDOW,
                "Close the panel over the window",
                &["escape"],
                Box::new(ClosePanel),
            ),
        ),
        // In the full view of an artifact, Esc closes the full view. The owner approved this key
        // on 2026-12-18. It comes after the bindings of the text inputs, thus it wins over the
        // Esc of the editor, which selects the block of the caret.
        in_context(
            FULL_VIEW_CONTEXT,
            shortcut(
                WINDOW,
                "Close the full view of an HTML page",
                &["escape"],
                Box::new(CloseFullView),
            ),
        ),
        shortcut(WINDOW, "Quit Mind", &["cmd-q"], Box::new(Quit)),
    ]
}

/// The command that gives the selected text `mark`, or removes it. The format toolbar shows
/// its shortcut.
pub fn toggle_mark(mark: Mark) -> Box<dyn Action> {
    match mark {
        Mark::Bold => Box::new(ToggleBold),
        Mark::Italic => Box::new(ToggleItalic),
        Mark::Underline => Box::new(ToggleUnderline),
        Mark::Strikethrough => Box::new(ToggleStrikethrough),
        Mark::Code => Box::new(ToggleCode),
    }
}

/// Sets the zoom of all the windows, and saves it.
fn zoom(zoom: f32, cx: &mut App) {
    if Theme::set_zoom(zoom, cx) {
        Preferences::save(cx);
    }
}

/// The menu bar of macOS. A menu item shows the shortcut of its command, when it has one.
fn menus() -> Vec<Menu> {
    let menu = |name: &'static str, items| Menu {
        name: name.into(),
        items,
        disabled: false,
    };
    vec![
        menu(
            "Mind",
            vec![
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Hide Mind", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::action("Show All", ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit Mind", Quit),
            ],
        ),
        menu(
            "File",
            vec![
                MenuItem::action("New Tab", NewTab),
                MenuItem::action("New Window", NewWindow),
                MenuItem::action("Reopen Closed Tab", ReopenClosedTab),
                MenuItem::separator(),
                MenuItem::action("Close Window", CloseWindow),
            ],
        ),
        // The text inputs handle these commands. The OS action lets macOS send them also.
        menu(
            "Edit",
            vec![
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Find Page…", FindPage),
                MenuItem::action("Find in Page…", FindInPage),
            ],
        ),
        menu(
            "Format",
            vec![
                MenuItem::action("Bold", ToggleBold),
                MenuItem::action("Italic", ToggleItalic),
                MenuItem::action("Underline", ToggleUnderline),
                MenuItem::action("Strikethrough", ToggleStrikethrough),
                MenuItem::action("Code", ToggleCode),
                MenuItem::action("Link…", EditLink),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Toggle Sidebar", ToggleSidebar),
                MenuItem::separator(),
                MenuItem::action("Zoom In", ZoomIn),
                MenuItem::action("Zoom Out", ZoomOut),
                MenuItem::action("Actual Size", ActualSize),
            ],
        ),
        menu(
            "Window",
            vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", ZoomWindow),
            ],
        ),
        menu(
            "Help",
            vec![MenuItem::action("Keyboard Shortcuts", ShowShortcuts)],
        ),
    ]
}
