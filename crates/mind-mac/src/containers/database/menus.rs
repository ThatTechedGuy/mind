//! What: This file is responsible for the menus of a database. They are the menu of a field, the menu of
//! the types of field, and the menu of a view.
//! Why: the user adds, renames, hides, moves, and removes fields and views, and changes the type of a
//! field, from the part of the screen that shows it.
//! How: `open_menu` opens a GPUI Kit menu at the pointer, and the view keeps it while it is open. A pick
//! that needs one more choice, such as a new type, opens the next menu in the same place. `mind-core`
//! gives the changes of each command, thus each command has Undo and the iPhone app gets the same
//! rules. When a new type removes values, Mind tells how many.

use gpui_kit::{
    DismissEvent, Focusable as _, Pixels, Point, anchored,
    assets::IconName,
    base::POPUP_PRIORITY,
    component::menu::{PopupMenu, PopupMenuItem},
    deferred,
};
use mind_core::{Direction, FieldKind};

use super::{editing::AskFor, grid::tell, *};
use crate::{
    components::{
        controls::menu_icon,
        database_table::kind_icon,
        popup_side::{Align, PopupSide},
        shown_title,
    },
    theme::{MENU_WIDTH, SPACE},
};

/// The menu that is open.
pub(super) struct OpenMenu {
    /// The menu.
    menu: Entity<PopupMenu>,
    /// The pointer when the menu opened, in the window.
    at: Point<Pixels>,
    /// The side of the pointer where the menu is.
    side: PopupSide,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

/// What a pick in the menu of the types does.
#[derive(Debug, Clone, Copy)]
pub(super) enum KindFor {
    /// Add a field of the type.
    NewField,
    /// Give this field the type.
    Field(FieldId),
}

impl DatabaseView {
    /// Opens the menu that `items` fills at the pointer. The menu gets the keyboard, and gives it back to
    /// the cells when it closes.
    pub(super) fn open_menu(
        &mut self,
        items: impl FnOnce(PopupMenu, &mut Context<PopupMenu>) -> PopupMenu + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let side = PopupSide::at_pointer(Align::Left, window);
        let menu = PopupMenu::build(window, cx, move |menu, _, cx| {
            let width = Theme::global(cx).to_px(MENU_WIDTH);
            side.fit(items(menu.min_w(width), cx))
        });
        let dismiss = cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
            // A pick can open the next menu before this event of the old one comes.
            if this.menu.as_ref().is_some_and(|open| open.menu == *menu) {
                this.menu = None;
                // A pick can also have given the keyboard to an input.
                if this.ask.is_none() && this.editor.is_none() {
                    window.focus(&this.focus, cx);
                }
                cx.notify();
            }
        });
        menu.focus_handle(cx).focus(window, cx);
        self.menu = Some(OpenMenu {
            menu,
            at: window.mouse_position(),
            side,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// Opens a menu with the items of `groups`, with a line between two groups.
    pub(super) fn open_items(
        &mut self,
        groups: Vec<Vec<PopupMenuItem>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu(
            move |mut menu, _| {
                for (index, items) in groups.into_iter().enumerate() {
                    if index > 0 {
                        menu = menu.separator();
                    }
                    menu = items.into_iter().fold(menu, PopupMenu::item);
                }
                menu
            },
            window,
            cx,
        );
    }

    /// The open menu, over the other parts of the window.
    pub(super) fn menu_view(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let open = self.menu.as_ref()?;
        Some(
            deferred(
                anchored()
                    .position(open.at)
                    .anchor(open.side.anchor)
                    .snap_to_window_with_margin(Theme::global(cx).to_px(SPACE))
                    .child(open.menu.clone()),
            )
            .with_priority(POPUP_PRIORITY),
        )
    }

    /// An item of a menu that runs `run` on this view.
    pub(super) fn item(
        label: impl Into<SharedString>,
        icon: IconName,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> PopupMenuItem {
        let view = cx.weak_entity();
        PopupMenuItem::new(label)
            .icon(menu_icon(icon, Theme::global(cx).palette()))
            .on_click(move |_, window, cx| {
                let _ = view.update(cx, |this, cx| run(this, window, cx));
            })
    }

    /// Opens the menu of the field `id`. The title has no type to change, and it always shows first.
    pub(super) fn open_field_menu(
        &mut self,
        id: FieldId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = self.database.read(cx).content();
        let Some(field) = content.field(id) else {
            return;
        };
        let (is_title, kind) = (field.kind == FieldKind::Title, field.kind);
        let settings = &self.view(content).settings;
        let sorted = |direction| {
            settings
                .sorts
                .iter()
                .any(|sort| sort.field == id && sort.direction == direction)
        };
        let sort = |label, icon, direction: Direction| {
            let on = sorted(direction);
            Self::item(
                label,
                icon,
                move |this, _, cx| {
                    this.change_view(cx, |view| {
                        view.settings.sort_by(id, (!on).then_some(direction));
                    });
                },
                cx,
            )
            .checked(on)
        };
        let mut first = vec![Self::item(
            "Rename",
            IconName::PenLine,
            move |this, window, cx| this.ask(AskFor::FieldName(id), window, cx),
            cx,
        )];
        if !is_title {
            first.push(Self::item(
                "Change type…",
                kind_icon(kind),
                move |this, window, cx| this.open_kind_menu(KindFor::Field(id), window, cx),
                cx,
            ));
        }
        let mut second = vec![
            sort("Sort ascending", IconName::ArrowUp, Direction::Ascending),
            sort(
                "Sort descending",
                IconName::ArrowDown,
                Direction::Descending,
            ),
            Self::item(
                "Filter",
                IconName::ListFilter,
                move |this, window, cx| this.add_filter(id, window, cx),
                cx,
            ),
        ];
        if kind.groups() {
            second.push(Self::item(
                "Group by this field",
                IconName::Layers,
                move |this, _, cx| this.group_by(Some(id), cx),
                cx,
            ));
        }
        let third = match is_title {
            true => Vec::new(),
            false => vec![
                Self::item(
                    "Move left",
                    IconName::ArrowLeft,
                    move |this, _, cx| this.move_field(id, false, cx),
                    cx,
                ),
                Self::item(
                    "Move right",
                    IconName::ArrowRight,
                    move |this, _, cx| this.move_field(id, true, cx),
                    cx,
                ),
                Self::item(
                    "Hide in this view",
                    IconName::EyeOff,
                    move |this, _, cx| {
                        this.change_view(cx, |view| view.settings.toggle_hidden(id));
                    },
                    cx,
                ),
                Self::item(
                    "Delete field",
                    IconName::Trash,
                    move |this, _, cx| this.change(cx, |content| content.remove_field(id)),
                    cx,
                )
                .danger(),
            ],
        };
        let mut groups = vec![first, second];
        if !third.is_empty() {
            groups.push(third);
        }
        self.open_items(groups, window, cx);
    }

    /// Moves the field `id` one place to the side in the view, past the next field that shows.
    fn move_field(&mut self, id: FieldId, right: bool, cx: &mut Context<Self>) {
        let shown = self.fields(cx);
        let Some(index) = shown.iter().position(|field| field.id == id) else {
            return;
        };
        self.change(cx, |content| {
            let before = match right {
                false => index.checked_sub(1).map(|index| shown[index].id),
                true => {
                    let Some(next) = shown.get(index + 1) else {
                        return Vec::new();
                    };
                    let mut after = content
                        .fields()
                        .iter()
                        .skip_while(|field| field.id != next.id);
                    after.nth(1).map(|field| field.id)
                }
            };
            match (right, before) {
                (false, None) => Vec::new(),
                _ => content.move_field(id, before),
            }
        });
    }

    /// Opens the menu of the types, for a new field or for a new type of a field.
    pub(super) fn open_kind_menu(
        &mut self,
        what: KindFor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = self.database.read(cx).content();
        let now = match what {
            KindFor::NewField => None,
            KindFor::Field(id) => content.field(id).map(|field| field.kind),
        };
        let items: Vec<PopupMenuItem> = FieldKind::SIMPLE
            .into_iter()
            .map(|kind| {
                Self::item(
                    kind.name(),
                    kind_icon(kind),
                    move |this, window, cx| this.pick_kind(what, kind, window, cx),
                    cx,
                )
                .checked(now == Some(kind))
            })
            .collect();
        let relation = Self::item(
            "Link to pages…",
            IconName::ArrowUpRight,
            move |this, window, cx| this.open_target_menu(what, window, cx),
            cx,
        )
        .checked(now.is_some_and(|kind| kind.target().is_some()));
        self.open_menu(
            move |menu, _| {
                items
                    .into_iter()
                    .fold(menu.label("Type"), PopupMenu::item)
                    .item(relation)
            },
            window,
            cx,
        );
    }

    /// Opens the menu of the databases, for a field that links to the rows of one of them.
    fn open_target_menu(&mut self, what: KindFor, window: &mut Window, cx: &mut Context<Self>) {
        let databases: Vec<(PageId, String)> = self
            .library
            .read(cx)
            .tree()
            .pages()
            .iter()
            .filter(|page| page.is_database())
            .map(|page| (page.id(), shown_title(page.title()).to_owned()))
            .collect();
        let items: Vec<PopupMenuItem> = databases
            .into_iter()
            .map(|(id, title)| {
                Self::item(
                    title,
                    IconName::Database,
                    move |this, window, cx| {
                        this.pick_kind(what, FieldKind::Relation(id), window, cx);
                    },
                    cx,
                )
            })
            .collect();
        self.open_menu(
            move |menu, _| {
                items
                    .into_iter()
                    .fold(menu.label("Link to the rows of"), PopupMenu::item)
            },
            window,
            cx,
        );
    }

    /// Adds a field of the type `kind`, or gives a field that type. Tells the user when values went,
    /// because the new type can not hold them.
    fn pick_kind(
        &mut self,
        what: KindFor,
        kind: FieldKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match what {
            KindFor::NewField => {
                let mut added = None;
                self.change(cx, |content| {
                    let (id, changes) = content.add_field(kind);
                    added = Some(id);
                    changes
                });
                // The name of the type is the first name, and the user can type a better one now.
                if let Some(id) = added {
                    self.ask(AskFor::FieldName(id), window, cx);
                }
            }
            KindFor::Field(id) => {
                let edit = {
                    let tree = self.library.read(cx).tree();
                    self.database.read(cx).content().change_kind(tree, id, kind)
                };
                self.database.update(cx, |database, cx| {
                    database.change(edit.changes, Vec::new(), cx);
                });
                if edit.lost > 0 {
                    let message = match edit.lost {
                        1 => "1 value did not fit the new type".to_owned(),
                        count => format!("{count} values did not fit the new type"),
                    };
                    let detail = format!(
                        "A field of the type “{}” can not hold them. ⌘Z brings them back.",
                        kind.name()
                    );
                    tell(&message, &detail, window, cx);
                }
            }
        }
    }

    /// Opens the menu of the view `id` of the database. The last view stays.
    pub(super) fn open_view_menu(
        &mut self,
        id: ViewId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last = self.database.read(cx).content().views().len() == 1;
        let rename = Self::item(
            "Rename",
            IconName::PenLine,
            move |this, window, cx| this.ask(AskFor::ViewName(id), window, cx),
            cx,
        );
        let delete = Self::item(
            "Delete view",
            IconName::Trash,
            move |this, _, cx| this.change(cx, |content| content.remove_view(id)),
            cx,
        )
        .danger();
        let items = match last {
            true => vec![rename],
            false => vec![rename, delete],
        };
        self.open_items(vec![items], window, cx);
    }

    /// Opens the menu of the layouts, which adds a view and shows it.
    pub(super) fn open_new_view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = Layout::ALL.map(|layout| {
            let icon = match layout {
                Layout::Table => IconName::Table,
                Layout::Board => IconName::Kanban,
            };
            Self::item(
                layout.name(),
                icon,
                move |this, _, cx| {
                    let mut added = None;
                    this.change(cx, |content| {
                        let (id, changes) = content.add_view(layout);
                        added = Some(id);
                        changes
                    });
                    if let Some(id) = added {
                        this.pick_view(id, cx);
                    }
                },
                cx,
            )
        });
        self.open_menu(
            move |menu, _| {
                items
                    .into_iter()
                    .fold(menu.label("New view"), PopupMenu::item)
            },
            window,
            cx,
        );
    }
}
