//! What: This file is responsible for the table of the actions. It lists each thing that the user can do
//! with the notes, and the function that does it for an assistant.
//! Why: one table gives the commands of Terminal and the tools of MCP, thus an action cannot be in only one
//! of them.
//! How: `reads` and `writes` make one line of the table. These actions of the user are not here on purpose:
//! to delete a page for ever, to answer a question of the mode "ask", and to change the access. Only the
//! user does them, and the core refuses them for an assistant.

use super::{
    Action, Args, Kind, Kind::*, Param, blocks, databases, fields, history, pages, pictures,
    places, rows, settings, texts, views,
};
use crate::mind::{Mind, Result};
use serde_json::Value;

type Run = fn(&Mind, &Args) -> Result<Value>;

/// An action that changes nothing.
const fn reads(
    name: &'static str,
    help: &'static str,
    params: &'static [Param],
    run: Run,
) -> Action {
    Action {
        name,
        help,
        params,
        reads: true,
        run,
    }
}

/// An action that changes the notes, or writes a file.
const fn writes(
    name: &'static str,
    help: &'static str,
    params: &'static [Param],
    run: Run,
) -> Action {
    Action {
        reads: false,
        ..reads(name, help, params, run)
    }
}

/// A parameter that the action needs.
const fn need(name: &'static str, kind: Kind, help: &'static str) -> Param {
    Param {
        name,
        help,
        kind,
        needed: true,
    }
}

/// A parameter that can be absent.
const fn may(name: &'static str, kind: Kind, help: &'static str) -> Param {
    Param {
        needed: false,
        ..need(name, kind, help)
    }
}

const PAGE: Param = need("page", Text, "The id of the page.");
const PAGES: Param = need("pages", Texts, "The ids of the pages.");
const PARENT: Param = may(
    "inside",
    Text,
    "The id of the page that it goes into. Absent: the top level.",
);
const LIMIT: Param = may("limit", Count, "The most items to give. Absent: 200.");
const SKIP: Param = may("skip", Count, "The number of items to skip.");
const MARKDOWN: Param = need("text", Markdown, "The text, as Mind Markdown.");
const BLOCK: Param = need("block", Text, "The id of the block.");
const BEFORE: Param = may("before", Text, "The id of the one that comes after it.");
const AFTER: Param = may("after", Text, "The id of the one that comes before it.");
const INSIDE: Param = may(
    "inside",
    Text,
    "The id of its new parent. It goes last there.",
);
const VERSION: Param = need("version", Text, "The id of the version.");
const DATABASE: Param = need("database", Text, "The id of the database.");
const FIELD: Param = need("field", Text, "The name or the id of the field.");
const CHOICE: Param = need("choice", Text, "The name or the id of the choice.");
const VIEW: Param = need("view", Text, "The name or the id of the view.");
const FILTERS: Param = may(
    "filters",
    Texts,
    "A row must pass all of them. Each is a field, a test, and a value, as “Status is Done”, “Price is \
     more than 5”, “Due is before 2026-05-01”, “Packed is not Yes”, “Name contains tax”, or “Due is empty”.",
);
const SORTS: Param = may(
    "sorts",
    Texts,
    "The strongest first, as “Price” or “Price descending”.",
);
const HIDDEN: Param = may("hidden", Texts, "The fields that the view does not show.");
const GROUP: Param = may(
    "group",
    Text,
    "The field that gives the groups, or the columns of a board. Empty: no groups.",
);
const LAYOUT: Param = may("layout", OneOf(views::LAYOUTS), "How the view shows rows.");
const VALUES: Param = may(
    "values",
    Values,
    "A text for the name of each field. Many choices have commas between them. A date is as 2026-05-01, \
     and a checkbox is Yes or No. A new choice is made. An empty text clears the value. When two things have \
     one name, use the id.",
);
const TARGET: Param = may(
    "to",
    Text,
    "The id of the database that a field “link to pages” links to.",
);
const NEW_CHOICES: Param = may("choices", Texts, "The names of the choices to add.");

/// All the actions.
#[rustfmt::skip]
pub static ACTIONS: &[Action] = &[
    reads("access", "Tells what the user lets assistants do, and in which pages they can write.", &[], settings::access),

    reads("page list", "Lists the pages of the top level, or the pages inside one page.", &[
        may("inside", Text, "The id of the page to look into."),
        may("all", Flag, "Also the pages inside them, each with its depth."),
        LIMIT, SKIP,
    ], pages::list),
    reads("page find", "Finds pages by the words in their titles and texts. A small typing error is no problem.", &[
        need("text", Text, "The words. An empty text gives the pages that the user used last."),
        may("favourites", Flag, "Only the favourites."),
        may("limit", Count, "The most pages to give. Absent: 20."),
    ], pages::find),
    reads("page read", "Reads the text of a page as Mind Markdown, with its version for `page write`. A part of the text has no version.", &[
        PAGE,
        may("limit", Count, "The most blocks of the top level to give, for a long page. Absent: all."),
        may("skip", Count, "The number of blocks of the top level to skip."),
    ], texts::read),
    reads("page info", "Tells the path, the times, and the number of words of a page.", &[PAGE], pages::info),
    writes("page new", "Makes a page, with a text or empty. Inside a database, it is a row.", &[
        need("title", Text, "The title."),
        may("text", Markdown, "The text, as Mind Markdown."),
        PARENT,
    ], pages::new),
    writes("page edit", "Changes one part of the text of a page. This is the best way to change a text.", &[
        PAGE,
        need("old", Markdown, "The Markdown to change, exactly as `page read` gives it. It must be there one time."),
        need("new", Markdown, "The new Markdown for it."),
    ], texts::edit),
    writes("page write", "Gives a page a new text in the place of all its text. The blocks that stay the same keep all that Markdown cannot show.", &[
        PAGE,
        need("version", Text, "The version from `page read`. When the page changed since, nothing is written."),
        MARKDOWN,
    ], texts::write),
    writes("page rename", "Gives a page a new title. The links to it change also.", &[
        PAGE, need("title", Text, "The new title."),
    ], pages::rename),
    writes("page icon", "Gives a page an icon, or removes it.", &[
        PAGE, need("icon", Text, "One emoji. Empty: no icon."),
    ], pages::icon),
    writes("page move", "Moves a page with all the pages inside it. With no place, it goes to the end of the top level.", &[
        PAGE, BEFORE, AFTER, INSIDE,
    ], places::move_to),
    writes("page copy", "Makes a copy of a page next to it.", &[PAGE], pages::copy),
    writes("page trash", "Moves pages to the Trash, with the pages inside them. The user can restore them.", &[PAGES], places::trash),

    reads("trash list", "Lists the pages in the Trash, the last one first.", &[
        may("text", Text, "Only the pages with these words in their titles."), LIMIT, SKIP,
    ], places::trashed),
    writes("trash restore", "Takes pages out of the Trash, with the pages that went with them.", &[PAGES], places::restore),

    reads("block list", "Lists the blocks of a page with their ids.", &[PAGE, LIMIT, SKIP], blocks::list),
    reads("block read", "Reads one block and its children as Mind Markdown. The number of a numbered item starts at 1 there.", &[PAGE, BLOCK], blocks::read),
    writes("block add", "Adds blocks to a page. With no place, they go to the end.", &[PAGE, MARKDOWN, BEFORE, AFTER, INSIDE], blocks::add),
    writes("block edit", "Gives a block and its children a new Markdown.", &[PAGE, BLOCK, MARKDOWN], blocks::edit),
    writes("block move", "Moves a block with its children. With no place, it goes to the end.", &[PAGE, BLOCK, BEFORE, AFTER, INSIDE], blocks::move_to),
    writes("block remove", "Removes a block with its children.", &[PAGE, BLOCK], blocks::remove),

    reads("link list", "Lists the pages that a page links to, and the pages that link to it. To make a link, write [Title](mind://page/<id>) in a text.", &[PAGE], pages::links),

    reads("favourite list", "Lists the favourites, in their order.", &[LIMIT, SKIP], places::favourites),
    writes("favourite add", "Adds pages to the favourites.", &[PAGES], places::add_favourites),
    writes("favourite remove", "Removes pages from the favourites. The pages stay.", &[PAGES], places::remove_favourites),
    writes("favourite move", "Moves a page in the favourites. With no place, it goes to the end.", &[PAGE, BEFORE], places::move_favourite),

    reads("history list", "Lists the versions of a page, the newest first, and who made them.", &[PAGE, LIMIT, SKIP], history::list),
    reads("history read", "Reads an old version of a page as Mind Markdown.", &[PAGE, VERSION], history::read),
    writes("history restore", "Gives a page the title and the text of an old version. The text of now becomes a version.", &[PAGE, VERSION], history::restore),

    writes("database new", "Makes a database with a title field and one table.", &[
        need("title", Text, "The title."), PARENT,
    ], databases::new),
    reads("database read", "Tells the fields, the choices, and the views of a database. `row list` gives its rows.", &[DATABASE], databases::read),
    writes("field new", "Adds a field to a database.", &[
        DATABASE,
        need("name", Text, "The name."),
        need("kind", OneOf(databases::KINDS), "The type of the values."),
        NEW_CHOICES, TARGET,
    ], fields::new),
    writes("field edit", "Changes the name, the type, or the place of a field, or adds choices to it. After a new type, the answer tells how many values did not fit and went.", &[
        DATABASE, FIELD,
        may("name", Text, "The new name."),
        may("kind", OneOf(databases::KINDS), "The new type."),
        NEW_CHOICES, TARGET,
        may("before", Text, "The field that comes after it. Empty: it goes to the end."),
    ], fields::edit),
    writes("field remove", "Removes a field and its values.", &[DATABASE, FIELD], fields::remove),
    writes("choice edit", "Changes the name or the colour of a choice.", &[
        DATABASE, FIELD, CHOICE,
        may("name", Text, "The new name."),
        may("colour", OneOf(fields::COLOURS), "The new colour."),
    ], fields::edit_choice),
    writes("choice remove", "Removes a choice. The rows that have it show no value.", &[DATABASE, FIELD, CHOICE], fields::remove_choice),
    writes("view new", "Adds a view to a database.", &[
        DATABASE, need("name", Text, "The name."), LAYOUT, GROUP, FILTERS, SORTS, HIDDEN,
    ], views::new),
    writes("view edit", "Changes a view. A list takes the place of the old list, and an absent one stays.", &[
        DATABASE, VIEW, may("name", Text, "The new name."), LAYOUT, GROUP, FILTERS, SORTS, HIDDEN,
    ], views::edit),
    writes("view remove", "Removes a view. The rows stay.", &[DATABASE, VIEW], views::remove),
    reads("row list", "Lists the rows of a database with their values. A row is a page: `page read` gives its text.", &[
        DATABASE,
        may("view", Text, "The name or the id of a view, for its filters, sorts, and fields."),
        FILTERS, SORTS, LIMIT, SKIP,
    ], rows::list),
    writes("row new", "Adds a row to a database.", &[
        DATABASE, need("title", Text, "The title."), VALUES,
    ], rows::new),
    writes("row edit", "Changes the title and the values of a row. The other values stay.", &[
        need("row", Text, "The id of the row."),
        may("title", Text, "The new title."),
        VALUES,
    ], rows::edit),

    writes("picture add", "Adds a picture to the end of a page.", &[
        PAGE, need("file", Text, "The full path of a PNG, JPEG, GIF, or WebP file on this Mac."),
    ], pictures::add),
    writes("picture save", "Writes a picture of a page to a new file. It never writes over a file.", &[
        need("picture", Text, "The address in the Markdown, as mind://file/<id>."),
        need("file", Text, "The full path of the new file on this Mac. It ends as the picture, such as with .png."),
    ], pictures::save),

    reads("setting list", "Lists the settings of Mind with their values and choices.", &[], settings::list),
    writes("setting set", "Changes a setting. An open app shows it at once.", &[
        need("name", Text, "The name from `setting list`."),
        need("value", Text, "The new value."),
    ], settings::set),

    reads("change list", "Lists the changes that assistants made, the last one first.", &[LIMIT, SKIP], settings::changes),
    writes("change undo", "Takes one change of an assistant back. What the user changed since stays. When a table changed since in its \
         rows or columns, nothing is taken back, and the user can restore an old version in the page history.", &[
        need("change", Text, "The id from `change list`."),
    ], settings::undo),
];

#[cfg(test)]
mod tests {
    use mind_core::{FieldKind, Layout};
    use mind_editor::Colour;

    use super::{databases, fields, views};

    /// clap and MCP refuse a word that is not in these lists, thus each name of the core must be there.
    #[test]
    fn the_words_are_the_names_of_the_app() {
        let simple = FieldKind::SIMPLE.into_iter().map(databases::kind_name);
        let kinds: Vec<_> = simple.chain(["link to pages".to_owned()]).collect();
        assert_eq!(databases::KINDS, kinds);
        assert_eq!(
            views::LAYOUTS,
            Layout::ALL.map(|layout| layout.name().to_lowercase())
        );
        assert_eq!(fields::COLOURS, Colour::ALL.map(Colour::name));
    }
}
