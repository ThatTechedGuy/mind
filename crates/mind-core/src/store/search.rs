//! What: the SQL and the matching of `notes::find`: one batch of the pages that match a query.
//! Why: the search window must answer each key the user types in a few milliseconds, also
//! with thousands of pages, and the lists must open at once and load more as they scroll.
//! How: with no search text, SQL sorts and filters the pages and returns one batch with
//! `LIMIT` and `OFFSET`; the indexes of the schema give the first rows with no sort. With
//! search text, SQL gives the titles that pass the filters, and a fuzzy matcher scores each
//! title in memory. The full-text index finds the pages whose text has the words. The two
//! sets join, and the best title matches come first.

use std::{cmp::Ordering, collections::HashSet, ops::Range};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};
use rusqlite::{Connection, ToSql, types::Value};

use super::Store;
use crate::{
    DateField, Direction, Page, PageBatch, PageCursor, PageId, PageOrder, PageQuery, PageRow,
    Result,
    search::{milliseconds, time},
};

/// The number of rows in one batch. A search window shows about 12 rows, thus a batch fills
/// several screens, and the next batch loads long before the list gets to its end.
const BATCH: usize = 50;

/// The time of the last open or change: the order of `BestMatch` with no text. It must be the
/// same text as the expression of the `page_recent` index, or SQLite does not use the index.
const RECENT: &str = "max(edited_at, coalesce(opened_at, 0))";

impl Store {
    /// Returns the batch of rows that starts at `after`.
    pub(crate) fn find_pages(
        &self,
        query: PageQuery,
        after: Option<PageCursor>,
    ) -> impl Future<Output = Result<PageBatch>> + use<> {
        let start = after.map_or(0, |cursor| cursor.0);
        self.call(move |db: &mut Connection| {
            let text = query.text.trim();
            let mut rows = if text.is_empty() {
                // One more row than the batch tells if a next batch has rows.
                select(db, &query, Some((start, BATCH + 1)))?
            } else {
                // shortcut: each batch of a search matches all the titles again, about 1 ms
                // for 10,000 pages; keep the matches on the store thread if a list gets slow.
                let mut matches = matched(db, &query, text)?;
                let end = matches.len().min(start + BATCH + 1);
                matches.drain(start.min(end)..end).collect()
            };
            let next = (rows.len() > BATCH).then(|| PageCursor(start + BATCH));
            rows.truncate(BATCH);
            Ok(PageBatch { rows, next })
        })
    }
}

/// Returns the pages that pass the filters of `query`, in its order. `window` is the offset
/// and the count of the rows to return; `None` returns all of them.
fn select(
    db: &Connection,
    query: &PageQuery,
    window: Option<(usize, usize)>,
) -> Result<Vec<PageRow>> {
    let mut sql = String::from(
        "SELECT id, title, edited_at, opened_at, favourite_at, icon FROM page \
         WHERE trashed_at IS NULL",
    );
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
    if let Some(person) = query.created_by {
        values.push(Value::Blob(person.0.as_bytes().to_vec()));
        sql += &format!(" AND created_by = ?{}", values.len());
    }
    if query.favourites_only {
        sql += " AND favourite_at IS NOT NULL";
    }
    let direction = |direction| match direction {
        Direction::Ascending => "ASC",
        Direction::Descending => "DESC",
    };
    // The id comes last in each order, thus two pages with the same time or title keep one
    // order from one batch to the next.
    sql += &match query.order {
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
        PageOrder::RecentlyOpened => {
            " AND opened_at IS NOT NULL ORDER BY opened_at DESC, id DESC".to_owned()
        }
    };
    if let Some((offset, count)) = window {
        sql += &format!(" LIMIT {count} OFFSET {offset}");
    }
    let parameters: Vec<&dyn ToSql> = values.iter().map(|value| value as &dyn ToSql).collect();
    let rows = db
        .prepare_cached(&sql)?
        .query_map(parameters.as_slice(), |row| {
            let favourite: Option<i64> = row.get(4)?;
            Ok(PageRow {
                page: Page {
                    id: PageId(row.get(0)?),
                    title: row.get(1)?,
                    favourite: favourite.map(time),
                    icon: row.get(5)?,
                },
                edited_ms: row.get(2)?,
                opened_ms: row.get(3)?,
                highlights: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Returns all the pages that pass the filters and match `text`, in the order of `query`.
fn matched(db: &Connection, query: &PageQuery, text: &str) -> Result<Vec<PageRow>> {
    // Smart case: small letters match both cases, a capital letter matches only itself.
    // Smart normalization: "e" matches "é". `prefer_prefix` ranks a title that starts with
    // the text above one that has it in the middle.
    let fuzzy = |text: &str| {
        Pattern::new(
            text,
            CaseMatching::Smart,
            Normalization::Smart,
            AtomKind::Fuzzy,
        )
    };
    let pattern = fuzzy(text);
    // For a page that does not match in its title, each word must match in the title or in
    // the text, thus "meeting agenda" finds the page "Meeting" with "agenda" in its text.
    let words: Vec<(Pattern, HashSet<PageId>)> = text
        .split_whitespace()
        .map(|word| Ok((fuzzy(word), pages_with_word(db, word)?)))
        .collect::<Result<_>>()?;
    let mut config = Config::DEFAULT;
    config.prefer_prefix = true;
    let mut matcher = Matcher::new(config);
    let (mut buffer, mut indices) = (Vec::new(), Vec::new());
    let mut scored: Vec<(u32, PageRow)> = select(db, query, None)?
        .into_iter()
        .filter_map(|mut row| {
            indices.clear();
            let title = Utf32Str::new(&row.page.title, &mut buffer);
            if let Some(score) = pattern.indices(title, &mut matcher, &mut indices) {
                row.highlights = byte_ranges(&row.page.title, &mut indices);
                // A title match ranks above each match in the text only.
                return Some((score + 1, row));
            }
            let found = words.iter().all(|(word, pages)| {
                pages.contains(&row.page.id) || word.score(title, &mut matcher).is_some()
            });
            found.then_some((0, row))
        })
        .collect();
    // SQL gave the rows in the order of the query. A stable sort keeps that order between the
    // rows of the same score, thus equal matches show the most recent first.
    if query.order == PageOrder::BestMatch {
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    }
    Ok(scored.into_iter().map(|(_, row)| row).collect())
}

/// Returns the pages whose text has a word that starts with `word`, from the full-text index.
/// A word of one letter gives no pages: nearly each page has one, and the search would be
/// slow. Such a word can still match in a title.
fn pages_with_word(db: &Connection, word: &str) -> Result<HashSet<PageId>> {
    if word.chars().count() < 2 {
        return Ok(HashSet::new());
    }
    // The word in quotes, thus the full-text index reads no word as a command such as `OR`,
    // and `*` matches each word that starts with it. A quote in the word is written twice.
    let word = format!("\"{}\"*", word.replace('"', "\"\""));
    let ids = db
        .prepare_cached(
            "SELECT DISTINCT block.page_id FROM block_search \
             JOIN block ON block.rowid = block_search.rowid \
             WHERE block_search MATCH ?1",
        )?
        .query_map([word], |row| Ok(PageId(row.get(0)?)))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(ids)
}

/// Turns the character indices of a match into byte ranges of `title`. Next indices join into
/// one range.
fn byte_ranges(title: &str, indices: &mut Vec<u32>) -> Vec<Range<usize>> {
    // Each word of the text gives its own indices, thus they can repeat and be out of order.
    indices.sort_unstable();
    indices.dedup();
    let mut wanted = indices.iter().copied().peekable();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (index, (start, character)) in title.char_indices().enumerate() {
        if wanted.peek() != Some(&(index as u32)) {
            continue;
        }
        wanted.next();
        let end = start + character.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// Compares two titles as a person reads them: with no difference between capital and small
/// letters, and each run of digits as one number, thus "Note 2" comes before "Note 10".
pub(super) fn reading(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (x, y) = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            // The longer number, without its leading zeros, is the larger one. Numbers of the
            // same length compare as text.
            let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                let mut digits = String::new();
                while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                    digits.push(digit);
                }
                digits.trim_start_matches('0').to_owned()
            };
            let (x, y) = (number(&mut a), number(&mut b));
            x.len().cmp(&y.len()).then(x.cmp(&y))
        } else {
            a.next();
            b.next();
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{byte_ranges, reading};

    #[test]
    fn reading_order_reads_numbers_as_numbers_and_ignores_case() {
        assert_eq!(reading("Note 2", "Note 10"), Ordering::Less);
        assert_eq!(reading("Note 10", "Note 9b"), Ordering::Greater);
        assert_eq!(reading("beta", "Alpha"), Ordering::Greater);
        assert_eq!(reading("Note 007", "note 7"), Ordering::Equal);
        assert_eq!(reading("Note", "Note 1"), Ordering::Less);
    }

    #[test]
    fn byte_ranges_join_next_letters_and_count_bytes_of_wide_letters() {
        // "é" is 2 bytes, thus the last "f", character 5, is at byte 6.
        assert_eq!(byte_ranges("café f", &mut vec![5, 0, 1, 0]), [0..2, 6..7]);
        assert_eq!(byte_ranges("éa", &mut vec![0, 1]), vec![0..3]);
    }
}
