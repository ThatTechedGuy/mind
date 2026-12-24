//! What: This file is responsible for the words of a change that met. It tells what happened, on which page,
//! and what the other version was, in two sentences for the list of the app.
//! Why: the user did not see the merge. The words must be plain, must tell the truth of now, such as a page
//! that is gone, and must be the same on the Mac and on the iPhone.
//! How: one match on what happened, and for a value, on the column that both devices changed. The value
//! that lost is the older one, which can be of this device or of the other device, thus the words say
//! "older" and not "other". No SQL is here: `facts` finds what the words need.

use super::{Conflict, Facts, Met, Other};

/// What happened, and the other version or where it is.
pub(super) fn words(conflict: &Conflict, facts: &Facts) -> (String, String) {
    let page = page(conflict);
    match conflict.met {
        Met::Merged => merged(conflict, &page),
        Met::Newest => newest(conflict, facts, &page),
        Met::CameBack => came_back(conflict, facts, &page),
        Met::Trashed => (
            format!("{} went to the Trash with the new changes.", capital(&page)),
            match conflict.trashed {
                true => {
                    "One device moved it to the Trash, and the other device changed it. It stays \
                         in the Trash."
                        .to_owned()
                }
                false => {
                    "One device moved it to the Trash, and the other device changed it.".to_owned()
                }
            },
        ),
        Met::MovedBack => (
            format!("{} went back to its old place.", capital(&page)),
            "Each device moved a page into the other page. The move that came first stays."
                .to_owned(),
        ),
        Met::MovedOut => (
            format!("{} moved to the top level.", capital(&page)),
            "The page that it was in was deleted.".to_owned(),
        ),
    }
}

/// The page of the change, as the words name it: "“Trip”", or "a deleted page".
fn page(conflict: &Conflict) -> String {
    match (&conflict.page, conflict.title.as_deref()) {
        (Some(_), Some("")) => "“Untitled”".to_owned(),
        (Some(_), Some(title)) => format!("“{title}”"),
        (Some(_), None) => "a deleted page".to_owned(),
        (None, _) => "a page".to_owned(),
    }
}

/// The row of `facts` as the words name it: "the field “Status”", or "a field".
fn named(facts: &Facts, kind: &str) -> String {
    match facts.name.as_deref() {
        Some(name) => format!("the {kind} “{name}”"),
        None => format!("a {kind}"),
    }
}

/// `text` with a capital first letter.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The words of `Met::Merged`: the same words of a line, or a table that is two tables now.
fn merged(conflict: &Conflict, page: &str) -> (String, String) {
    let history = match conflict.version {
        Some(_) => " The page of the other device is in the page history.",
        None => "",
    };
    match conflict.block {
        Some(_) => (
            format!("Both devices changed the same words in {page}."),
            match conflict.line_here {
                true => format!("Both versions are in the line.{history}"),
                false => format!("The line is gone now.{history}"),
            },
        ),
        None => (
            format!("Both devices changed a table in {page}."),
            format!("It is two tables now.{history}"),
        ),
    }
}

/// The words of `Met::Newest`: both devices changed one value, and the newest stays.
fn newest(conflict: &Conflict, facts: &Facts, page: &str) -> (String, String) {
    let other = &facts.other;
    let thing = |kind: &str| named(facts, kind);
    let older = |what: &str| match other {
        Other::Text(text) if text.is_empty() => {
            format!("The newest {what} stays. The older one was “Untitled”.")
        }
        Other::Text(text) => format!("The newest {what} stays. The older one was “{text}”."),
        Other::Empty => format!("The newest {what} stays. The older one was empty."),
        Other::Gone => format!("The newest {what} stays."),
    };
    let stays = || "The newest change stays.".to_owned();
    let column = conflict.column.as_deref().unwrap_or("");
    match (conflict.table.as_str(), column) {
        ("page", "title") => (format!("Both devices renamed {page}."), older("title")),
        ("page", "icon") => (
            format!("Both devices changed the icon of {page}."),
            match other {
                Other::Text(icon) => format!("The newest icon stays. The older one was {icon}."),
                Other::Empty | Other::Gone => {
                    "The newest icon stays. The older version had no icon.".to_owned()
                }
            },
        ),
        ("page", "parent_id") => (
            format!("Both devices moved {page}."),
            match other {
                Other::Text(title) => format!(
                    "The newest place stays. The older one was in “{}”.",
                    if title.is_empty() { "Untitled" } else { title }
                ),
                Other::Empty => {
                    "The newest place stays. The older one was the top level.".to_owned()
                }
                Other::Gone => {
                    "The newest place stays. The older one was in a deleted page.".to_owned()
                }
            },
        ),
        ("page", "trashed_at") => (
            format!("Both devices moved {page} to the Trash or out of it."),
            match other {
                Other::Empty => {
                    "The newest change stays. In the older one, it was not in the Trash."
                }
                Other::Text(_) | Other::Gone => {
                    "The newest change stays. In the older one, it was in the Trash."
                }
            }
            .to_owned(),
        ),
        // The time and the place of a favourite change together, thus a value can also be a new place.
        ("page", "favourite_at") => match other {
            Other::Empty => (
                format!("Both devices changed whether {page} is a favourite."),
                "The newest change stays. In the older one, it was not a favourite.".to_owned(),
            ),
            Other::Text(_) | Other::Gone => (
                format!("Both devices changed {page} in the favourites."),
                stays(),
            ),
        },
        ("page", _) => (format!("Both devices changed {page}."), stays()),
        ("field_value", _) => (
            format!("Both devices changed {} of {page}.", thing("field")),
            older("value"),
        ),
        ("database_field" | "database_choice" | "database_view", "order_key") => {
            let kind = kind(&conflict.table);
            (
                format!("Both devices moved {} in {page}.", thing(kind)),
                stays(),
            )
        }
        ("database_field" | "database_choice" | "database_view", "name") => {
            let kind = kind(&conflict.table);
            (
                format!("Both devices renamed {} in {page}.", thing(kind)),
                older("name"),
            )
        }
        ("database_field", "kind") => (
            format!(
                "Both devices changed the type of {} in {page}.",
                thing("field")
            ),
            older("type"),
        ),
        ("database_choice", "colour") => (
            format!(
                "Both devices changed the colour of {} in {page}.",
                thing("choice")
            ),
            stays(),
        ),
        ("person", "name") => (
            "Both devices changed the name of a person.".to_owned(),
            older("name"),
        ),
        (table, _) => (
            format!("Both devices changed {} in {page}.", thing(kind(table))),
            stays(),
        ),
    }
}

/// The words of `Met::CameBack`: one device removed what the other changed.
fn came_back(conflict: &Conflict, facts: &Facts, page: &str) -> (String, String) {
    let why = |what: &str| format!("One device deleted {what}, and the other device changed it.");
    let named = |kind: &str| named(facts, kind);
    match conflict.table.as_str() {
        "page" => (format!("{} came back.", capital(page)), why("it")),
        "block" => (
            format!("A line came back in {page}."),
            match conflict.line_here {
                true => why("the line"),
                false => format!("{} The line is gone now.", why("the line")),
            },
        ),
        "field_value" => (
            format!("The value of {} came back in {page}.", named("field")),
            why("the value"),
        ),
        "person" => ("A person came back.".to_owned(), why("the person")),
        table => {
            let thing = named(kind(table));
            (
                format!("{} came back in {page}.", capital(&thing)),
                why("it"),
            )
        }
    }
}

/// The word for a row of `table`.
fn kind(table: &str) -> &'static str {
    match table {
        "database_field" => "field",
        "database_choice" => "choice",
        "database_view" => "view",
        "block" => "line",
        _ => "part",
    }
}

#[cfg(test)]
mod tests {
    use mind_editor::BlockId;
    use uuid::Uuid;

    use super::{Facts, Met, Other, words};
    use crate::{PageId, VersionId, sync::Conflict};

    /// A change of `met` on the row of `table`, in the page "Trip" with its line and its other version.
    fn conflict(met: Met, table: &str, column: Option<&str>) -> Conflict {
        Conflict {
            id: Uuid::now_v7(),
            met,
            at: 0,
            page: Some(PageId(Uuid::now_v7())),
            block: (table == "block").then(BlockId::new),
            table: table.to_owned(),
            column: column.map(str::to_owned),
            other: None,
            version: Some(VersionId(Uuid::now_v7())),
            title: Some("Trip".to_owned()),
            trashed: false,
            line_here: true,
            summary: String::new(),
            detail: String::new(),
        }
    }

    fn facts(name: Option<&str>, other: Other) -> Facts {
        Facts {
            name: name.map(str::to_owned),
            other,
        }
    }

    fn text(text: &str) -> Other {
        Other::Text(text.to_owned())
    }

    /// Each row of the conflict table, and each column that a value can have, gives its own words, with the
    /// page and the other version.
    #[test]
    fn each_change_tells_what_happened_where_and_the_other_version() {
        let none = || facts(None, Other::Empty);
        let cases = [
            (
                conflict(Met::Merged, "block", None),
                none(),
                "Both devices changed the same words in “Trip”.",
                "Both versions are in the line. The page of the other device is in the page history.",
            ),
            (
                conflict(Met::Merged, "page", None),
                none(),
                "Both devices changed a table in “Trip”.",
                "It is two tables now. The page of the other device is in the page history.",
            ),
            (
                conflict(Met::Newest, "page", Some("title")),
                facts(None, text("Trip to Goa")),
                "Both devices renamed “Trip”.",
                "The newest title stays. The older one was “Trip to Goa”.",
            ),
            (
                conflict(Met::Newest, "page", Some("icon")),
                facts(None, text("🌊")),
                "Both devices changed the icon of “Trip”.",
                "The newest icon stays. The older one was 🌊.",
            ),
            (
                conflict(Met::Newest, "page", Some("icon")),
                none(),
                "Both devices changed the icon of “Trip”.",
                "The newest icon stays. The older version had no icon.",
            ),
            (
                conflict(Met::Newest, "page", Some("parent_id")),
                facts(None, text("Plans")),
                "Both devices moved “Trip”.",
                "The newest place stays. The older one was in “Plans”.",
            ),
            (
                conflict(Met::Newest, "page", Some("parent_id")),
                none(),
                "Both devices moved “Trip”.",
                "The newest place stays. The older one was the top level.",
            ),
            (
                conflict(Met::Newest, "page", Some("parent_id")),
                facts(None, Other::Gone),
                "Both devices moved “Trip”.",
                "The newest place stays. The older one was in a deleted page.",
            ),
            (
                conflict(Met::Newest, "page", Some("trashed_at")),
                facts(None, text("1700000000000")),
                "Both devices moved “Trip” to the Trash or out of it.",
                "The newest change stays. In the older one, it was in the Trash.",
            ),
            (
                conflict(Met::Newest, "page", Some("favourite_at")),
                none(),
                "Both devices changed whether “Trip” is a favourite.",
                "The newest change stays. In the older one, it was not a favourite.",
            ),
            (
                conflict(Met::Newest, "field_value", Some("value")),
                facts(Some("Status"), text("Done, Later")),
                "Both devices changed the field “Status” of “Trip”.",
                "The newest value stays. The older one was “Done, Later”.",
            ),
            (
                conflict(Met::Newest, "page", Some("favourite_at")),
                facts(None, text("1700000000000")),
                "Both devices changed “Trip” in the favourites.",
                "The newest change stays.",
            ),
            (
                conflict(Met::Newest, "page", Some("title")),
                facts(None, text("")),
                "Both devices renamed “Trip”.",
                "The newest title stays. The older one was “Untitled”.",
            ),
            (
                conflict(Met::Newest, "field_value", Some("value")),
                facts(Some("Status"), Other::Gone),
                "Both devices changed the field “Status” of “Trip”.",
                "The newest value stays.",
            ),
            (
                conflict(Met::Newest, "field_value", Some("value")),
                facts(Some("Status"), Other::Empty),
                "Both devices changed the field “Status” of “Trip”.",
                "The newest value stays. The older one was empty.",
            ),
            (
                conflict(Met::Newest, "database_field", Some("name")),
                facts(Some("Stage"), text("Status")),
                "Both devices renamed the field “Stage” in “Trip”.",
                "The newest name stays. The older one was “Status”.",
            ),
            (
                conflict(Met::Newest, "database_field", Some("kind")),
                facts(Some("Stage"), text("Number")),
                "Both devices changed the type of the field “Stage” in “Trip”.",
                "The newest type stays. The older one was “Number”.",
            ),
            (
                conflict(Met::Newest, "database_view", Some("order_key")),
                facts(Some("Board"), text("a0")),
                "Both devices moved the view “Board” in “Trip”.",
                "The newest change stays.",
            ),
            (
                conflict(Met::Newest, "database_choice", Some("colour")),
                facts(Some("Done"), text("3")),
                "Both devices changed the colour of the choice “Done” in “Trip”.",
                "The newest change stays.",
            ),
            (
                conflict(Met::CameBack, "page", None),
                none(),
                "“Trip” came back.",
                "One device deleted it, and the other device changed it.",
            ),
            (
                conflict(Met::CameBack, "block", None),
                none(),
                "A line came back in “Trip”.",
                "One device deleted the line, and the other device changed it.",
            ),
            (
                conflict(Met::CameBack, "database_field", None),
                facts(Some("Status"), Other::Empty),
                "The field “Status” came back in “Trip”.",
                "One device deleted it, and the other device changed it.",
            ),
            (
                conflict(Met::CameBack, "field_value", None),
                facts(Some("Status"), Other::Empty),
                "The value of the field “Status” came back in “Trip”.",
                "One device deleted the value, and the other device changed it.",
            ),
            (
                conflict(Met::MovedBack, "page", None),
                none(),
                "“Trip” went back to its old place.",
                "Each device moved a page into the other page. The move that came first stays.",
            ),
            (
                conflict(Met::MovedOut, "page", None),
                none(),
                "“Trip” moved to the top level.",
                "The page that it was in was deleted.",
            ),
        ];
        for (conflict, facts, summary, detail) in cases {
            let got = words(&conflict, &facts);
            assert_eq!(
                got,
                (summary.to_owned(), detail.to_owned()),
                "{conflict:?} {facts:?}"
            );
        }
    }

    /// A page in the Trash, a page or a line that is gone, an old version that left the history, and a page
    /// with no title each change the words, thus the list never points to something that is not there.
    #[test]
    fn the_words_tell_what_is_gone_now() {
        let none = || facts(None, Other::Empty);
        let mut trashed = conflict(Met::Trashed, "page", None);
        trashed.trashed = true;
        let restored = conflict(Met::Trashed, "page", None);
        let mut line_gone = conflict(Met::Merged, "block", None);
        line_gone.line_here = false;
        let mut page_gone = conflict(Met::Merged, "block", None);
        (page_gone.title, page_gone.version, page_gone.line_here) = (None, None, false);
        let mut untitled = conflict(Met::MovedOut, "page", None);
        untitled.title = Some(String::new());
        let mut came_back_gone = conflict(Met::CameBack, "block", None);
        came_back_gone.line_here = false;
        let cases = [
            (
                trashed,
                "“Trip” went to the Trash with the new changes.",
                "One device moved it to the Trash, and the other device changed it. It stays in the Trash.",
            ),
            (
                restored,
                "“Trip” went to the Trash with the new changes.",
                "One device moved it to the Trash, and the other device changed it.",
            ),
            (
                line_gone,
                "Both devices changed the same words in “Trip”.",
                "The line is gone now. The page of the other device is in the page history.",
            ),
            (
                page_gone,
                "Both devices changed the same words in a deleted page.",
                "The line is gone now.",
            ),
            (
                untitled,
                "“Untitled” moved to the top level.",
                "The page that it was in was deleted.",
            ),
            (
                came_back_gone,
                "A line came back in “Trip”.",
                "One device deleted the line, and the other device changed it. The line is gone now.",
            ),
        ];
        for (conflict, summary, detail) in cases {
            let got = words(&conflict, &none());
            assert_eq!(got, (summary.to_owned(), detail.to_owned()), "{conflict:?}");
        }
        let mut deleted = conflict(Met::Newest, "page", Some("title"));
        deleted.title = None;
        let (summary, _) = words(&deleted, &facts(None, text("Old")));
        assert_eq!(summary, "Both devices renamed a deleted page.");
    }
}
