//! What: This file is responsible for what a cell of a database draws. It turns a value into a
//! `CellContent`, and gives the label of a value for the tests and for VoiceOver.
//! Why: the table, the board, and the fields of a row that is open as a page show the same values. The
//! ids of the choices and of the linked pages must become names in one place.
//! How: `mind-core` gives the value and its text. A choice or a page that is gone has no name, thus it
//! does not show, and Undo brings it back.

use gpui_kit::SharedString;
use mind_core::{Cell, ChoiceId, DatabaseContent, Field, FieldKind, PageId, PageTree, Value};
use mind_editor::Colour;

use crate::components::{database_cell::CellContent, shown_title};

/// What the cell of `field` on the row `row` draws, or `None` for an empty cell. A checkbox always
/// shows its box.
pub(super) fn cell_of(
    content: &DatabaseContent,
    tree: &PageTree,
    row: PageId,
    field: &Field,
) -> Option<CellContent> {
    match content.cell(tree, row, field) {
        Cell::Empty => (field.kind == FieldKind::Checkbox).then_some(CellContent::Check(false)),
        Cell::Text(text) => Some(match field.kind {
            FieldKind::Link => CellContent::Link(text.to_owned().into()),
            FieldKind::Title
            | FieldKind::Text
            | FieldKind::Number
            | FieldKind::Choice
            | FieldKind::Choices
            | FieldKind::Date
            | FieldKind::Checkbox
            | FieldKind::Relation(_) => CellContent::Text(text.to_owned().into()),
        }),
        Cell::Number(_) | Cell::Date(_) => {
            Some(CellContent::Text(content.text(tree, row, field).into()))
        }
        Cell::Choices(ids) => {
            let chips = chips(content, ids);
            (!chips.is_empty()).then_some(CellContent::Chips(chips))
        }
        Cell::Checked => Some(CellContent::Check(true)),
        Cell::Pages(ids) => {
            let titles: Vec<_> = ids
                .iter()
                .filter_map(|&id| tree.page(id))
                .map(|page| shown_title(page.title()).to_owned().into())
                .collect();
            (!titles.is_empty()).then_some(CellContent::Pages(titles))
        }
    }
}

/// The names and the colours of the choices `ids` that are still there.
fn chips(content: &DatabaseContent, ids: &[ChoiceId]) -> Vec<(SharedString, Colour)> {
    ids.iter()
        .filter_map(|&id| content.choice(id))
        .map(|choice| (choice.name.clone().into(), choice.colour))
        .collect()
}

/// What the header of the group with the value `value` draws. `field` gives the groups.
pub(super) fn group_of(
    content: &DatabaseContent,
    tree: &PageTree,
    field: &Field,
    value: Option<&Value>,
) -> CellContent {
    match value {
        None if field.kind == FieldKind::Checkbox => CellContent::Check(false),
        None => CellContent::Text(format!("No {}", field.name).into()),
        Some(Value::Checked) => CellContent::Check(true),
        Some(Value::Choices(ids)) => CellContent::Chips(chips(content, ids)),
        Some(value @ (Value::Text(_) | Value::Number(_) | Value::Date(_) | Value::Pages(_))) => {
            CellContent::Text(content.value_text(tree, value).into())
        }
    }
}
