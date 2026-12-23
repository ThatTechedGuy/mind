//! What: This file is responsible for the board view of a database. The board has a column for each choice of
//! a field, and a card for each row. A drag of a card to a column gives the row that choice.
//! Why: the user sees the work in its steps, and moves it on with the mouse or the keys.
//! How: `refresh` gives the groups, and each group is one column. A column has its own GPUI `list`, which
//! draws only the cards on the screen, because a column can have 10,000 cards of different heights. The
//! cards use the selection of the table: a selected card is the title cell of its row. The arrows move
//! the selection, and ⇧ with ← or → moves the card itself. Enter or a click opens the row next to the
//! board. Near the left or the right edge, a drag scrolls the columns.
//!
//! shortcut: a drag gives a card a column and not a place in it. The cards are in the order of the sort,
//! or of the pages. Add the place when the owner wants an order by hand.

use gpui_kit::{DragMoveEvent, EntityId, MouseButton, component::scroll::Scrollbar, list, point};
use mind_core::{Change, ChoiceId};

use super::*;
use crate::{
    components::{
        database_board::{CardImage, board_card, board_column, board_header, card_title},
        database_cell::cell_content,
        database_table::{add_line, group_add},
        shown_title,
    },
    containers::{
        drag_scroll::drag_scroll_step,
        value_content::{cell_of, group_of},
        value_editor::ValueOf,
    },
    theme::{BOARD_COLUMN_GAP, BOARD_COLUMN_WIDTH, DATABASE_ROWS_MIN_HEIGHT, SPACE, SPACE_XS},
};

/// The height above and below the screen that a column also lays out, thus a card is ready before it
/// scrolls on.
const OVERDRAW: Pixels = px(200.);

/// The value that a drag of a card carries. Two views of one database get the same drag, thus each view
/// follows only its own.
#[derive(Debug, Clone, Copy)]
struct DraggedCard {
    /// The view of the card.
    view: EntityId,
    /// The row of the card.
    row: PageId,
}

/// The choice of the column of `group`, or `None` for the rows with no choice.
pub(super) fn choice_of(group: &RowGroup) -> Option<ChoiceId> {
    match &group.value {
        Some(Value::Choices(ids)) => ids.first().copied(),
        _ => None,
    }
}

impl DatabaseView {
    /// Gives each group its column, after the groups changed. A column that was there keeps its scroll
    /// position.
    pub(super) fn refresh_columns(&mut self) {
        let mut old = std::mem::take(&mut self.board);
        for group in &self.groups {
            let choice = choice_of(group);
            let column = match old.remove(&choice) {
                Some(column) => {
                    let top = column.logical_scroll_top();
                    column.reset(group.rows.len());
                    column.scroll_to(top);
                    column
                }
                None => ListState::new(group.rows.len(), ListAlignment::Top, OVERDRAW),
            };
            self.board.insert(choice, column);
        }
    }

    /// The board.
    pub(super) fn board(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.scroll_card_drag(window, cx);
        let columns: Vec<AnyElement> = (0..self.groups.len())
            .filter_map(|index| self.column(index, cx))
            .collect();
        let content = self.database.read(cx).content();
        let no_field = content.group_field(self.view(content)).is_none();
        let board = div()
            .id("database-board")
            .flex_1()
            .min_h(DATABASE_ROWS_MIN_HEIGHT)
            .relative()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.drag(cx).view == cx.entity_id() {
                        this.card_drag = Some(event.event.position.x);
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("database-columns")
                    .size_full()
                    .flex()
                    .gap(BOARD_COLUMN_GAP)
                    // A turn of the wheel up or down goes to the cards.
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.side_scroll)
                    .children(columns)
                    .children(no_field.then(|| self.add_status_line(cx))),
            )
            .child(Scrollbar::horizontal(&self.side_scroll));
        self.listen_keys(board, cx).test_support()
    }

    /// The line of a board with no field for its columns, such as after a change of the type of that
    /// field. A click adds one.
    fn add_status_line(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let label = "Add a field with one choice for the columns of the board";
        add_line("board-add-field", label, Theme::global(cx).palette())
            .on_click(cx.listener(|this, _, _, cx| this.change(cx, DatabaseContent::add_status)))
            .test_support()
    }

    /// Scrolls the columns a little when the pointer of a drag is near the left or the right edge, and
    /// asks for the next frame.
    fn scroll_card_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // GPUI ends the drag at the mouse up, also when no column takes the card.
        if !cx.has_active_drag() {
            self.card_drag = None;
        }
        let bounds = self.side_scroll.bounds();
        let Some(step) = self
            .card_drag
            .and_then(|x| drag_scroll_step(x, (bounds.left(), bounds.right()), window))
        else {
            return;
        };
        let now = self.side_scroll.offset();
        let x = (now.x - step).clamp(-self.side_scroll.max_offset().x, Pixels::ZERO);
        // At the last column, no more frames are necessary.
        if x != now.x {
            self.side_scroll.set_offset(point(x, now.y));
            window.request_animation_frame();
        }
    }

    /// The column of the group at `index`.
    fn column(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let field = content.group_field(self.view(content))?;
        let group = &self.groups[index];
        let cards = self.board.get(&choice_of(group))?;
        let label = (group.value.as_ref())
            .map_or_else(String::new, |value| content.value_text(tree, value));
        let value = cell_content(
            group_of(content, tree, field, group.value.as_ref()),
            palette,
            dark,
        );
        let add = group_add(("database-group-add", index as u64), palette)
            .on_click(cx.listener(move |this, _, window, cx| this.add_row(index, window, cx)))
            .test_support()
            .aria_label("Add a card to the column");
        let (fill, view) = (palette.bg_hover, cx.entity_id());
        Some(
            board_column(("board-column", index as u64))
                .drag_over::<DraggedCard>(move |style, _, _, _| style.bg(fill))
                .on_drop(cx.listener(move |this, card: &DraggedCard, _, cx| {
                    if card.view == view {
                        this.move_card(card.row, index, cx);
                    }
                }))
                .child(board_header(value, group.rows.len(), add, palette))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .child(
                            list(
                                cards.clone(),
                                cx.processor(move |this, card, _, cx| this.card(index, card, cx)),
                            )
                            .size_full(),
                        )
                        .child(Scrollbar::vertical(cards)),
                )
                .test_support()
                .aria_label(label)
                .into_any_element(),
        )
    }

    /// The card at `card` of the column at `column`. The list calls it only for the cards on the screen.
    fn card(&self, column: usize, card: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = self
            .groups
            .get(column)
            .and_then(|group| group.rows.get(card));
        let Some(&row) = row else {
            return div().into_any_element();
        };
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let view = self.view(content);
        // The column shows the choice already, thus the card does not show it.
        let grouped = content.group_field(view).map(|field| field.id);
        let hidden = &view.settings.hidden;
        let values = (content.fields()[1..].iter())
            .filter(|field| Some(field.id) != grouped && !hidden.contains(&field.id))
            .filter(|field| content.value(row, field.id).is_some())
            .filter_map(|field| cell_of(content, tree, row, field))
            .collect();
        let title = tree.page(row).map_or("", |page| page.title()).to_owned();
        let cell = (row, content.fields()[0].id);
        let editor = self.editor_of(ValueOf::Row(row), cell.1);
        let edits = editor.is_some();
        let shown = match editor {
            Some(editor) => editor.into_any_element(),
            None => card_title(&title, palette).into_any_element(),
        };
        let selected = self.selection.is_some_and(|(_, (head, _))| head == row);
        let id = SharedString::from(format!("card-{column}-{card}"));
        let label = shown_title(&title).to_owned();
        let drag = DraggedCard {
            view: cx.entity_id(),
            row,
        };
        let element = board_card(id, shown, values, selected, palette, dark)
            .when(!edits, |this| {
                this.on_click(cx.listener(move |this, _, window, cx| {
                    this.select(cell, false, window, cx);
                    this.open_row(row, cx);
                }))
                .on_drag(drag, move |_, _, _, cx| {
                    cx.new(|_| CardImage(title.clone()))
                })
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        window.prevent_default();
                        this.open_row_menu(cell, window, cx);
                    }),
                )
            })
            .test_support()
            .aria_label(label)
            .aria_selected(selected);
        // The space between two cards is a part of the item, and the shadow has room at the sides.
        div()
            .px(SPACE_XS)
            .pb(SPACE)
            .child(element)
            .into_any_element()
    }

    /// Gives the row `row` the choice of the column at `column`, in one step that Undo takes back.
    fn move_card(&mut self, row: PageId, column: usize, cx: &mut Context<Self>) {
        let Some(value) = self.groups.get(column).map(|group| group.value.clone()) else {
            return;
        };
        let view = self.view(self.database.read(cx).content()).id;
        self.change(cx, |content| {
            let view = content.view(view);
            let field = view.and_then(|view| content.group_field(view));
            let field = field.map(|field| field.id);
            let field = field.filter(|&field| content.value(row, field) != value.as_ref());
            field
                .map(|field| Change::Value(row, field, value))
                .into_iter()
                .collect()
        });
    }

    /// The column and the place in it of the selected card.
    pub(super) fn selected_card(&self) -> Option<(usize, usize)> {
        let (_, (row, _)) = self.selection?;
        self.groups.iter().enumerate().find_map(|(column, group)| {
            let card = group.rows.iter().position(|other| *other == row)?;
            Some((column, card))
        })
    }

    /// Moves the selection by `cards` cards and `columns` columns, past the empty columns. With `move_it`,
    /// a step to the side moves the card itself to the next column.
    pub(super) fn step_card(
        &mut self,
        (cards, columns): (isize, isize),
        move_it: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.database.read(cx).content().fields()[0].id;
        let place = match self.selected_card() {
            None => {
                let first = self.groups.iter().position(|group| !group.rows.is_empty());
                first.map(|column| (column, 0))
            }
            Some((column, card)) if columns == 0 => {
                let last = self.groups[column].rows.len() - 1;
                Some((column, card.saturating_add_signed(cards).min(last)))
            }
            Some((column, card)) if move_it => {
                let row = self.groups[column].rows[card];
                if let Some(next) = column.checked_add_signed(columns)
                    && next < self.groups.len()
                {
                    self.move_card(row, next, cx);
                    // The columns change before the selection scrolls to the card.
                    self.refresh(cx);
                }
                self.selected_card()
            }
            Some((column, card)) => {
                let next = |column: &usize| !self.groups[*column].rows.is_empty();
                let next = match columns > 0 {
                    true => (column + 1..self.groups.len()).find(next),
                    false => (0..column).rev().find(next),
                };
                let column = next.unwrap_or(column);
                Some((column, card.min(self.groups[column].rows.len() - 1)))
            }
        };
        if let Some((column, card)) = place {
            let row = self.groups[column].rows[card];
            self.select((row, title), false, window, cx);
        }
    }

    /// Scrolls the selected card onto the screen.
    pub(super) fn reveal_card(&self, cx: &App) {
        let Some((column, card)) = self.selected_card() else {
            return;
        };
        if let Some(cards) = self.board.get(&choice_of(&self.groups[column])) {
            cards.scroll_to_reveal_item(card);
        }
        let theme = Theme::global(cx);
        let left = theme.to_px(BOARD_COLUMN_WIDTH + BOARD_COLUMN_GAP) * column as f32;
        self.reveal_side(left, left + theme.to_px(BOARD_COLUMN_WIDTH));
    }
}
