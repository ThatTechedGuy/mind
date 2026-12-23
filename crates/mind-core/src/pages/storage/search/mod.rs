//! What: This file is responsible for the SQL of `PagesService::find`. It gives one batch of the
//! pages that match a query.
//! Why: the search window must answer each key the user types in less than 50 ms with 50,000
//! pages, and the lists must open at once and load more as they scroll.
//! How: with no search text, SQL sorts and filters the pages and returns one batch with
//! `LIMIT` and `OFFSET`; the indexes of the schema give the first rows with no sort. With
//! search text, SQL gives only the ids and the titles that pass the filters. Rust sorts them, which
//! takes less time than in SQL, and `titles` scores each title in memory. The best titles come first
//! in the order of the best match. When they do not fill the batch, `text` finds
//! the pages with the words in their text: first the exact words, and then the words with one
//! typing error. Only the rows of the batch are read in full.

mod text;
mod titles;

use std::{
    cmp::{Ordering, Reverse},
    result, thread,
};

use rusqlite::{Connection, ToSql, types::Value};

use crate::{
    DateField, Direction, PageBatch, PageCursor, PageId, PageOrder, PageQuery, PageRow,
    PagesService, Result,
    database::reading,
    pages::{
        model::milliseconds,
        storage::page_row::{self, COLUMNS},
    },
};
use text::TextSearch;
use titles::TitleSearch;

/// The number of rows in one batch. A search window shows about 12 rows, thus a batch fills
/// several screens, and the next batch loads long before the list gets to its end.
const BATCH: usize = 50;

/// The time of the last open or change: the order of `BestMatch` with no text. It must be the
/// same text as the expression of the `page_recent` index, or SQLite does not use the index.
const RECENT: &str = "max(edited_at, coalesce(opened_at, 0))";

/// The words of the search text `text`. A search uses 64 words at most, one for each bit of the
/// words that a title has.
fn typed_words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace().take(u64::BITS as usize)
}

/// A page that a search examines.
struct Candidate {
    id: PageId,
    title: String,
    /// The time that the order of the query uses, if any.
    time: Option<i64>,
}

impl PagesService {
    /// Returns one batch of the pages that match `query`, from the start or from `after`. Give
    /// the `next` cursor of a batch back, with the same query, to get the batch after it.
    pub fn find(
        &self,
        query: PageQuery,
        after: Option<PageCursor>,
    ) -> impl Future<Output = Result<PageBatch>> + use<> {
        let start = after.map_or(0, |cursor| cursor.0);
        self.db.call(move |db: &mut Connection| {
            // A search reads thousands of rows with small statements. In one transaction, they do
            // not each lock the file, which takes half of the time.
            let db = db.transaction()?;
            // One more row than the batch tells if a next batch has rows.
            let mut rows = match query.text.trim() {
                "" => select(&db, &query, (start, BATCH + 1))?,
                // shortcut: each batch of a search matches all the titles again, about 15 ms for
                // 50,000 pages; keep the matches on the database thread if a list gets slow.
                text => matched(&db, &query, text, start, start + BATCH + 1)?,
            };
            let next = (rows.len() > BATCH).then(|| PageCursor(start + BATCH));
            rows.truncate(BATCH);
            Ok(PageBatch { rows, next })
        })
    }
}

/// The conditions of `query` for the pages, and their values.
fn filters(query: &PageQuery) -> (String, Vec<Value>) {
    let mut sql = "trashed_at IS NULL".to_owned();
    let mut values: Vec<Value> = Vec::new();
    if let Some(range) = query.date {
        let column = match range.field {
            DateField::Created => "uuid7_ms(id)",
            DateField::Edited => "edited_at",
        };
        values.push(Value::Integer(milliseconds(range.from)));
        sql += &format!(" AND {column} >= ?{}", values.len());
        if let Some(to) = range.to {
            values.push(Value::Integer(milliseconds(to)));
            sql += &format!(" AND {column} < ?{}", values.len());
        }
    }
    if query.favourites_only {
        sql += " AND favourite_at IS NOT NULL";
    }
    if query.order == PageOrder::RecentlyOpened {
        sql += " AND opened_at IS NOT NULL";
    }
    (sql, values)
}

/// The `ORDER BY` of `order`.
fn order_by(order: PageOrder) -> String {
    let direction = |direction| match direction {
        Direction::Ascending => "ASC",
        Direction::Descending => "DESC",
    };
    // The id comes last in each order, thus two pages with the same time or title keep one
    // order from one batch to the next.
    match order {
        PageOrder::BestMatch => format!(" ORDER BY {RECENT} DESC, id DESC"),
        PageOrder::Title(order) => {
            let order = direction(order);
            // `title = ''` puts the pages with no title, which show "Untitled", last in both
            // directions.
            format!(" ORDER BY title = '', title COLLATE reading {order}, id {order}")
        }
        PageOrder::Edited(order) => {
            let order = direction(order);
            format!(" ORDER BY edited_at {order}, id {order}")
        }
        PageOrder::Created(order) => format!(" ORDER BY id {}", direction(order)),
        // SQLite puts NULL first in ascending order, thus a page that no tab showed is the
        // oldest. The `page_opened` index gives the rows in this order.
        PageOrder::Visited(order) => {
            let order = direction(order);
            format!(" ORDER BY opened_at {order}, id {order}")
        }
        PageOrder::RecentlyOpened => " ORDER BY opened_at DESC, id DESC".to_owned(),
    }
}

/// Runs `sql` with `values`, and reads each row with `read`.
fn rows<T>(
    db: &Connection,
    sql: &str,
    values: &[Value],
    read: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let values: Vec<&dyn ToSql> = values.iter().map(|value| value as &dyn ToSql).collect();
    let rows = db
        .prepare_cached(sql)?
        .query_map(values.as_slice(), read)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Reads a row of `COLUMNS`, `edited_at`, and `opened_at`.
fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PageRow> {
    Ok(PageRow {
        page: page_row::read(row)?,
        edited_ms: row.get(page_row::COUNT)?,
        opened_ms: row.get(page_row::COUNT + 1)?,
        highlights: Vec::new(),
        line: None,
    })
}

/// Returns `count` of the pages that pass the filters of `query`, from row `offset`, in its order.
fn select(
    db: &Connection,
    query: &PageQuery,
    (offset, count): (usize, usize),
) -> Result<Vec<PageRow>> {
    let (filters, values) = filters(query);
    let order = order_by(query.order);
    let sql = format!(
        "SELECT {COLUMNS}, edited_at, opened_at FROM page \
         WHERE {filters}{order} LIMIT {count} OFFSET {offset}"
    );
    rows(db, &sql, &values, read_row)
}

/// Compares two pages for the order `order`, as `order_by` does in SQL.
fn compare(order: PageOrder, a: &Candidate, b: &Candidate) -> Ordering {
    let time = || (a.time, a.id).cmp(&(b.time, b.id));
    let (direction, compared) = match order {
        PageOrder::BestMatch | PageOrder::RecentlyOpened => (Direction::Descending, time()),
        PageOrder::Edited(direction)
        | PageOrder::Created(direction)
        | PageOrder::Visited(direction) => (direction, time()),
        PageOrder::Title(direction) => {
            let empty = a.title.is_empty().cmp(&b.title.is_empty());
            if empty.is_ne() {
                return empty;
            }
            let title = reading(&a.title, &b.title);
            (direction, title.then_with(|| a.id.cmp(&b.id)))
        }
    };
    match direction {
        Direction::Ascending => compared,
        Direction::Descending => compared.reverse(),
    }
}

/// Sorts `pages` in the order `order`, and gives the score of the title of each for `text`, as
/// `TitleSearch::score` gives it. Four threads share the work, because the titles of 50,000 pages and
/// a text of five words take 30 ms on one thread.
fn sort_and_score(
    pages: &mut [Candidate],
    order: PageOrder,
    text: &str,
) -> Vec<result::Result<u32, u64>> {
    let part = pages.len() / 4 + 1;
    thread::scope(|scope| {
        for pages in pages.chunks_mut(part) {
            scope.spawn(move || pages.sort_unstable_by(|a, b| compare(order, a, b)));
        }
    });
    // The stable sort finds the four sorted parts, and only merges them.
    pages.sort_by(|a, b| compare(order, a, b));
    let score = |pages: &[Candidate]| -> Vec<_> {
        let mut titles = TitleSearch::new(text);
        pages.iter().map(|page| titles.score(&page.title)).collect()
    };
    thread::scope(|scope| {
        let parts = pages.chunks(part);
        let parts: Vec<_> = parts.map(|part| scope.spawn(move || score(part))).collect();
        let scores = parts.into_iter().map(|part| part.join());
        scores
            .flat_map(|scores| scores.expect("a score does not panic"))
            .collect()
    })
}

/// Returns the pages that pass the filters and match `text`, in the order of `query`, from match
/// `start` to match `end`.
fn matched(
    db: &Connection,
    query: &PageQuery,
    text: &str,
    start: usize,
    end: usize,
) -> Result<Vec<PageRow>> {
    let best_first = query.order == PageOrder::BestMatch;
    let (filters, values) = filters(query);
    let time = match query.order {
        PageOrder::BestMatch => RECENT,
        PageOrder::Edited(_) => "edited_at",
        PageOrder::Visited(_) | PageOrder::RecentlyOpened => "opened_at",
        PageOrder::Created(_) | PageOrder::Title(_) => "NULL",
    };
    let sql = format!("SELECT id, title, {time} FROM page WHERE {filters}");
    let mut pages = rows(db, &sql, &values, |row| {
        Ok(Candidate {
            id: PageId(row.get(0)?),
            title: row.get(1)?,
            time: row.get(2)?,
        })
    })?;
    // The other orders always need the text also, thus it loads during the sort.
    let (scores, mut texts) = thread::scope(|scope| {
        let scores = scope.spawn(|| sort_and_score(&mut pages, query.order, text));
        let texts = match best_first || query.titles_only {
            true => None,
            false => Some(TextSearch::new(db, text, true)?),
        };
        Ok::<_, crate::Error>((scores.join().expect("a sort does not panic"), texts))
    })?;
    // The indexes of the matches in `pages`. A match in the title has its score.
    let mut found: Vec<(usize, Option<u32>)> = Vec::new();
    if best_first {
        let mut rest = Vec::new();
        for (index, score) in scores.into_iter().enumerate() {
            match score {
                Ok(score) => found.push((index, Some(score))),
                Err(words) => rest.push((index, words)),
            }
        }
        // The sort is stable, thus equal matches show the most recent first.
        found.sort_by_key(|&(_, score)| Reverse(score));
        // Each match in a title comes above each match in the text, and each exact word above a
        // near word. Thus each step runs only when the steps before it do not fill the batch.
        for near in [false, true] {
            if query.titles_only || found.len() >= end {
                break;
            }
            let texts = texts.insert(TextSearch::new(db, text, near)?);
            let mut left = Vec::new();
            for (index, words) in rest {
                if found.len() < end && texts.matches(pages[index].id, words)? {
                    found.push((index, None));
                } else {
                    left.push((index, words));
                }
            }
            rest = left;
        }
    } else {
        for (index, (page, score)) in pages.iter().zip(scores).enumerate() {
            let matches = match (score, &texts) {
                (Err(words), Some(texts)) => texts.matches(page.id, words)?,
                (score, _) => score.is_ok(),
            };
            if matches {
                found.push((index, score.ok()));
                if found.len() == end {
                    break;
                }
            }
        }
    }
    let sql = format!("SELECT {COLUMNS}, edited_at, opened_at FROM page WHERE id = ?1");
    let mut full = db.prepare_cached(&sql)?;
    let mut titles = TitleSearch::new(text);
    found
        .into_iter()
        .take(end)
        .skip(start)
        .map(|(index, score)| {
            let page = &pages[index];
            let mut row = full.query_row([page.id.0], read_row)?;
            match score {
                Some(_) => row.highlights = titles.highlights(&page.title),
                None => {
                    // The last step finds the text of the steps before it also.
                    if let Some(texts) = &texts {
                        row.line = texts.line(page.id)?;
                    }
                }
            }
            Ok(row)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use rusqlite::Connection;
    use uuid::Uuid;

    use crate::{Database, Direction, PageOrder, PageQuery, PagesService};

    /// SQL sorts the pages with no search text, and Rust sorts them with a text.
    #[test]
    fn a_search_gives_the_pages_in_the_order_of_the_list() {
        let folder = env::temp_dir().join(format!("mind-order-{}", Uuid::now_v7()));
        let pages = PagesService::new(&Database::open(folder.join("mind.db").as_path()).unwrap());
        for title in ["Note 10", "", "note 2", "Note 2", "Apple", ""] {
            block_on(pages.add(title, vec!["word".into()])).unwrap();
        }
        // Pages with the same time, and pages that no tab showed.
        let times = "UPDATE page SET edited_at = rowid % 3, opened_at = nullif(rowid * 2 % 5, 1)";
        let other = Connection::open(folder.join("mind.db")).unwrap();
        other.execute(times, []).unwrap();
        let find = |text: &str, order| {
            let query = PageQuery {
                text: text.into(),
                order,
                ..PageQuery::default()
            };
            block_on(pages.find(query, None)).unwrap().rows
        };
        let ids = |text: &str, order| -> Vec<_> {
            let rows = find(text, order);
            rows.iter().map(|row| row.page().id()).collect()
        };
        for direction in [Direction::Ascending, Direction::Descending] {
            for order in [
                PageOrder::BestMatch,
                PageOrder::Title(direction),
                PageOrder::Edited(direction),
                PageOrder::Created(direction),
                PageOrder::Visited(direction),
                PageOrder::RecentlyOpened,
            ] {
                assert_eq!(ids("word", order), ids("", order), "{order:?}");
            }
        }
        let last = |direction| {
            find("word", PageOrder::Title(direction))[3]
                .page
                .title()
                .to_owned()
        };
        assert_eq!(last(Direction::Ascending), "Note 10");
        assert_eq!(last(Direction::Descending), "Apple");
        drop(other);
        fs::remove_dir_all(folder).unwrap();
    }

    /// Each search gives the titles in this order, and the line of each text match. The words that
    /// match are in brackets.
    #[test]
    fn a_word_with_one_typing_error_finds_titles_and_text() {
        let folder = env::temp_dir().join(format!("mind-near-{}", Uuid::now_v7()));
        let pages = PagesService::new(&Database::open(folder.join("mind.db").as_path()).unwrap());
        for (title, lines) in [
            ("The mil", vec!["Quiet place"]),
            ("The mail", vec!["Quiet place"]),
            ("Then and now", vec!["Résumé of the year", "x"]),
            ("Meeting notes", vec!["Budget review with Ana"]),
            ("Trips", vec!["København in May", "Čapek"]),
            (
                "Garden",
                vec!["", "First\nWe plant tomatoes, then budget for soil"],
            ),
        ] {
            let lines = lines.into_iter().map(str::to_owned).collect();
            block_on(pages.add(title, lines)).unwrap();
        }
        let find = |text: &str, titles_only| -> Vec<String> {
            let query = PageQuery {
                text: text.into(),
                titles_only,
                ..PageQuery::default()
            };
            let rows = block_on(pages.find(query, None)).unwrap().rows;
            let marked = |text: &str, ranges: &[std::ops::Range<usize>]| {
                let mut text = text.to_owned();
                for range in ranges.iter().rev() {
                    text.insert(range.end, ']');
                    text.insert(range.start, '[');
                }
                text
            };
            rows.iter()
                .map(|row| match row.line() {
                    Some(line) => {
                        let title = row.page().title();
                        format!("{title}: {}", marked(&line.text, &line.highlights))
                    }
                    None => marked(row.page().title(), row.highlights()),
                })
                .collect()
        };
        // Two letters that changed places, a missing letter, one too many, and a wrong one.
        for typed in ["meetnig", "meting", "meeeting", "meeling"] {
            assert_eq!(find(typed, false)[0], "[Meeting] notes", "{typed}");
        }
        let soil = "Garden: …then [budget] for soil";
        let ana = "Meeting notes: [Budget] review with Ana";
        assert_eq!(find("budegt", false), [soil, ana]);
        assert_eq!(find("resme", false), ["Then and now: [Résumé] of the year"]);
        // A word in the title, and a near word in the text.
        assert_eq!(
            find("garden tomatos", false),
            ["Garden: We plant [tomatoes], then budget for soil"]
        );
        // The exact word comes before a longer near word, also when that page is newer.
        assert_eq!(find("mil", true), ["The [mil]", "The [m]a[il]"]);
        assert_eq!(find("budget", true), Vec::<String>::new());
        // Capital letters find small ones, and a letter that the full-text index keeps.
        assert_eq!(find("Meeting Notes", true), ["[Meeting] [notes]"]);
        assert_eq!(find("GARDEN", true), ["[Garden]"]);
        for typed in ["københanv", "kobenhavn", "København"] {
            assert_eq!(find(typed, false), ["Trips: [København] in May"], "{typed}");
        }
        assert_eq!(find("čapke", false), ["Trips: [Čapek]"]);
        // Three letters are too few for an error.
        assert_eq!(find("yaer", false).len(), 1);
        assert_eq!(find("mxt", false), Vec::<String>::new());
        fs::remove_dir_all(folder).unwrap();
    }
}
