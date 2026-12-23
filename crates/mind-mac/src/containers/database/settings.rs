//! What: This file is responsible for the filters, the sort, the group, and the hidden fields of a view. The
//! bar has the names of the views and the buttons that add these settings. A line under it shows the
//! settings that the view has.
//! Why: each view keeps its own settings. The user must see why a row does not show, and change it there.
//! How: each setting is a small box with its parts. A click on the test of a filter opens the menu of the
//! tests, and a click on its value opens the `ValueEditor` of a cell in its place. The rules are in
//! `mind-core`: this view only changes `ViewSettings`, thus each change has Undo.

use std::rc::Rc;

use gpui_kit::{assets::IconName, component::menu::PopupMenuItem};
use mind_core::{Direction, FieldKind, Filter, FilterTest};

use super::{editing::AskFor, *};
use crate::{
    components::{
        controls::icon_button,
        database_cell::cell_content,
        database_settings::{setting_box, setting_part, setting_value},
        database_table::kind_icon,
        tab_strip::TabStrip,
    },
    containers::{value_content::group_of, value_editor::ValueOf},
    theme::{BORDER, CONTROL_HEIGHT, SPACE, SPACE_2XS, VIEW_NAMES_MIN_WIDTH},
};

impl DatabaseView {
    /// The names of the views, and the buttons of the settings.
    pub(super) fn views_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let (views, shown) = (content.views(), self.view(content).id);
        let ids: Rc<[ViewId]> = views.iter().map(|view| view.id).collect();
        let place = |id: ViewId| views.iter().position(|view| view.id == id);
        let rename = self.ask.as_ref().and_then(|ask| match ask.what {
            AskFor::ViewName(id) => Some((place(id)?, ask.input.clone())),
            AskFor::FieldName(_) => None,
        });
        if let Some((_, input)) = &rename {
            input.update(cx, |input, _| input.set_editor_style(palette.input_style()));
        }
        let (picks, renames, menus) = (ids.clone(), ids.clone(), ids);
        let content = self.database.read(cx).content();
        let strip = TabStrip {
            block: 0,
            names: (content.views().iter())
                .map(|view| view.name.clone().into())
                .collect(),
            active: (content.views().iter())
                .position(|view| view.id == shown)
                .unwrap_or(0),
            rename,
            on_pick: Self::on_view(cx, move |this, index, _, cx| {
                this.pick_view(picks[index], cx)
            }),
            on_rename: Self::on_view(cx, move |this, index, window, cx| {
                this.ask(AskFor::ViewName(renames[index]), window, cx);
            }),
            on_menu: Self::on_view(cx, move |this, index, window, cx| {
                this.open_view_menu(menus[index], window, cx);
            }),
            on_escape: {
                let view = cx.weak_entity();
                Rc::new(move |window, cx| {
                    let _ = view.update(cx, |this, cx| this.end_ask(false, window, cx));
                })
            },
            on_add: {
                let add = Self::on_view(cx, |this, _, window, cx| {
                    this.open_new_view_menu(window, cx)
                });
                Rc::new(move |window, cx| add(0, window, cx))
            },
        };
        let button = |id: &'static str,
                      icon,
                      name: &'static str,
                      open: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            icon_button(id, icon, CONTROL_HEIGHT, palette)
                .on_click(cx.listener(move |this, _, window, cx| open(this, window, cx)))
                .tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(name).build(window, cx)
                })
                .test_support()
                .aria_label(name)
        };
        div()
            .flex_none()
            .flex()
            // In a narrow window, the buttons go under the names.
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(VIEW_NAMES_MIN_WIDTH)
                    .flex()
                    .child(strip),
            )
            // The line under the names goes on under the buttons.
            .child(
                div()
                    .flex_none()
                    .pl(SPACE)
                    .border_b(BORDER)
                    .border_color(palette.divider)
                    .flex()
                    .items_center()
                    .gap(SPACE_2XS)
                    .child(button(
                        "database-filter",
                        IconName::ListFilter,
                        "Filter",
                        Self::open_filter_menu,
                    ))
                    .child(button(
                        "database-sort",
                        IconName::ArrowUpDown,
                        "Sort",
                        Self::open_sort_menu,
                    ))
                    .child(button(
                        "database-group-by",
                        IconName::Layers,
                        "Group",
                        Self::open_group_menu,
                    ))
                    .child(button(
                        "database-fields",
                        IconName::Eye,
                        "Fields",
                        Self::open_fields_menu,
                    )),
            )
    }

    /// A callback with an index that runs `run` on this view, after an open name saves.
    fn on_view(
        cx: &Context<Self>,
        run: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) -> crate::components::OnPick<usize> {
        let view = cx.weak_entity();
        Rc::new(move |index, window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.end_ask(true, window, cx);
                run(this, index, window, cx);
            });
        })
    }

    /// The line with the filters, the sorts, and the group of the view, or `None` when it has none.
    pub(super) fn settings_line(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let content = self.database.read(cx).content();
        let view = self.view(content).clone();
        let group = content.group_field(&view).cloned();
        let settings = &view.settings;
        let fields: Vec<Field> = content.fields().to_vec();
        let field = |id| fields.iter().find(|field| field.id == id);
        let filters: Vec<AnyElement> = (settings.filters.iter().enumerate())
            .filter_map(|(index, filter)| {
                Some(self.filter_view(view.id, index, filter, field(filter.field)?, cx))
            })
            .collect();
        let sorts: Vec<AnyElement> = (settings.sorts.iter().enumerate())
            .filter_map(|(index, sort)| Some(Self::sort_view(index, *sort, field(sort.field)?, cx)))
            .collect();
        let group = group.map(|field| Self::group_view(&field, view.layout, cx));
        if filters.is_empty() && sorts.is_empty() && group.is_none() {
            return None;
        }
        Some(
            div()
                .id("database-settings")
                .flex_none()
                .py(SPACE)
                .flex()
                .flex_wrap()
                .gap(SPACE)
                .children(group)
                .children(sorts)
                .children(filters)
                .test_support(),
        )
    }

    /// The box of `filter`, which is filter `index` of the view `view`: its field, its test, and its
    /// value.
    fn filter_view(
        &self,
        view: ViewId,
        index: usize,
        filter: &Filter,
        field: &Field,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let (id, at) = (field.id, index as u64);
        let of = ValueOf::Filter(view, index);
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let text = (filter.value.as_ref())
            .map_or_else(String::new, |value| content.value_text(tree, value));
        let test = setting_part(("filter-test", at), palette)
            .child(filter.test.name(field.kind))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_test_menu(index, window, cx);
            }))
            .test_support()
            .aria_label(filter.test.name(field.kind));
        let value = filter.test.needs_value().then(|| {
            let shown = match (self.editor_of(of, id), &filter.value) {
                (Some(editor), _) => editor.into_any_element(),
                (None, None) => div()
                    .text_color(palette.content_tertiary)
                    .child("Value")
                    .into_any_element(),
                (None, value) => cell_content(
                    group_of(content, tree, field, value.as_ref()),
                    palette,
                    dark,
                ),
            };
            let edits = self.editor_of(of, id).is_some();
            setting_value(("filter-value", at), palette)
                .child(shown)
                .when(!edits && field.kind != FieldKind::Checkbox, |this| {
                    this.on_click(cx.listener(move |this, _, window, cx| {
                        this.open_editor(of, id, None, window, cx);
                    }))
                })
                .test_support()
                .aria_label(text)
        });
        let drawn = filter.clone();
        setting_box(("filter", at), palette)
            .child(setting_part(("filter-field", at), palette).child(field.name.clone()))
            .child(test)
            .children(value)
            .child(Self::remove_button(
                ("filter-remove", at),
                "Remove the filter",
                cx,
                move |this, cx| {
                    this.editor = None;
                    // A second click can come before the next frame. The filter is gone then.
                    this.change_view(cx, |view| {
                        if view.settings.filters.get(index) == Some(&drawn) {
                            view.settings.filters.remove(index);
                        }
                    });
                },
            ))
            .test_support()
            .into_any_element()
    }

    /// The box of the sort `sort`. A click changes its direction.
    fn sort_view(
        index: usize,
        sort: mind_core::Sort,
        field: &Field,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Theme::global(cx).palette();
        let (icon, name, other) = match sort.direction {
            Direction::Ascending => (IconName::ArrowUp, "ascending", Direction::Descending),
            Direction::Descending => (IconName::ArrowDown, "descending", Direction::Ascending),
        };
        setting_box(("sort", index as u64), palette)
            .child(
                setting_part(("sort-direction", index as u64), palette)
                    .child(icon)
                    .child(field.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change_view(cx, |view| {
                            view.settings.sort_by(sort.field, Some(other));
                        });
                    }))
                    .test_support()
                    .aria_label(format!("Sort by {}, {name}", field.name)),
            )
            .child(Self::remove_button(
                ("sort-remove", index as u64),
                "Remove the sort",
                cx,
                move |this, cx| {
                    this.change_view(cx, |view| view.settings.sort_by(sort.field, None));
                },
            ))
            .into_any_element()
    }

    /// The box of the group by `field`. A click opens the menu of the fields. The columns of a board need
    /// a group, thus only a table can remove it.
    fn group_view(field: &Field, layout: Layout, cx: &Context<Self>) -> AnyElement {
        let palette = Theme::global(cx).palette();
        let remove = (layout == Layout::Table).then(|| {
            Self::remove_button("group-remove", "Remove the group", cx, |this, cx| {
                this.group_by(None, cx);
            })
        });
        setting_box("group", palette)
            .child(
                setting_part("group-field", palette)
                    .child(IconName::Layers)
                    .child(field.name.clone())
                    .on_click(cx.listener(|this, _, window, cx| this.open_group_menu(window, cx)))
                    .test_support()
                    .aria_label(format!("Group by {}", field.name)),
            )
            .children(remove)
            .into_any_element()
    }

    /// The × of a setting, which runs `run`.
    fn remove_button(
        id: impl Into<gpui_kit::ElementId>,
        label: &'static str,
        cx: &Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        icon_button(
            id,
            IconName::X,
            crate::theme::ICON_BUTTON,
            Theme::global(cx).palette(),
        )
        .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
        .test_support()
        .aria_label(label)
        .into_any_element()
    }

    /// Adds a filter of the field `id`, and opens its value.
    pub(super) fn add_filter(&mut self, id: FieldId, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let Some(filter) = content.field(id).map(Filter::new) else {
            return;
        };
        let view = self.view(content);
        let (view, index) = (view.id, view.settings.filters.len());
        let asks = filter.value.is_none();
        self.change_view(cx, |view| view.settings.filters.push(filter));
        if asks {
            self.open_editor(ValueOf::Filter(view, index), id, None, window, cx);
        }
    }

    /// Groups the rows of the view by `field`, or not for `None`.
    pub(super) fn group_by(&mut self, field: Option<FieldId>, cx: &mut Context<Self>) {
        self.change_view(cx, |view| view.settings.group = field);
    }

    /// Opens a menu with an item for each of `fields`, with the name `title` at its top. A pick gives
    /// the field to `run`. A field that `checked` accepts has a check mark.
    fn open_menu_of_fields(
        &mut self,
        title: &'static str,
        fields: Vec<Field>,
        checked: impl Fn(FieldId) -> bool,
        run: fn(&mut Self, FieldId, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items: Vec<PopupMenuItem> = fields
            .into_iter()
            .map(|field| {
                let id = field.id;
                Self::item(
                    field.name,
                    kind_icon(field.kind),
                    move |this, window, cx| run(this, id, window, cx),
                    cx,
                )
                .checked(checked(id))
            })
            .collect();
        self.open_items(Some(title), vec![items], window, cx);
    }

    /// Opens the menu that adds a filter.
    fn open_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.database.read(cx).content().fields().to_vec();
        self.open_menu_of_fields("Filter by", fields, |_| false, Self::add_filter, window, cx);
    }

    /// Opens the menu that sorts the rows by a field. A new sort takes the place of the old one.
    fn open_sort_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let fields = content.fields().to_vec();
        let sorts = self.view(content).settings.sorts.clone();
        self.open_menu_of_fields(
            "Sort by",
            fields,
            move |id| sorts.iter().any(|sort| sort.field == id),
            |this, id, _, cx| {
                this.change_view(cx, |view| {
                    view.settings.sort_by(id, Some(Direction::Ascending));
                });
            },
            window,
            cx,
        );
    }

    /// Opens the menu that groups the rows by a field.
    fn open_group_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let view = self.view(content);
        let fields = content.group_fields(view.layout).cloned().collect();
        let now = content.group_field(view).map(|field| field.id);
        self.open_menu_of_fields(
            "Group by",
            fields,
            move |id| now == Some(id),
            |this, id, _, cx| this.group_by(Some(id), cx),
            window,
            cx,
        );
    }

    /// Opens the menu that hides fields and shows them again. The title always shows.
    fn open_fields_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let hidden = self.view(content).settings.hidden.clone();
        let fields = content.fields()[1..].to_vec();
        self.open_menu_of_fields(
            "Show in this view",
            fields,
            move |id| !hidden.contains(&id),
            |this, id, _, cx| this.change_view(cx, |view| view.settings.toggle_hidden(id)),
            window,
            cx,
        );
    }

    /// Opens the menu of the tests of the filter `index`.
    fn open_test_menu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let filter = self.view(content).settings.filters.get(index);
        let Some((now, field)) =
            filter.and_then(|filter| Some((filter.test, content.field(filter.field)?)))
        else {
            return;
        };
        let items: Vec<PopupMenuItem> = FilterTest::of(field.kind)
            .iter()
            .map(|&test| {
                let view = cx.weak_entity();
                PopupMenuItem::new(test.name(field.kind))
                    .checked(test == now)
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.change_view(cx, |view| {
                                if let Some(filter) = view.settings.filters.get_mut(index) {
                                    filter.test = test;
                                }
                            });
                        });
                    })
            })
            .collect();
        self.open_items(None, vec![items], window, cx);
    }
}
