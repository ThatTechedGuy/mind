//! What: This file is responsible for the match of a search text with the text of the pages. It
//! tells if a page has the words, and gives the line that has them.
//! Why: a common word is in most of the blocks, and a search must still answer in a few
//! milliseconds. Thus it must not read the page of each block that matches.
//! How: the full-text index gives the rowids of the blocks with each word, in their order. When few
//! blocks have a word, one join gives their pages. The search examines the pages in the order of the
//! answer. For a common word, a binary search finds the blocks of a page in its rowids. When even
//! the rarest word is common, the pages with it come soon, thus the search stops early. The words
//! with one typing error come from the table `search_word`: an error is in one half of the word,
//! thus the other half finds the word.

use std::{collections::HashMap, iter, ops::Range, result};

use rusqlite::Connection;

use super::{titles::join, typed_words};
use crate::{
    FoundLine, PageId, Result,
    pages::rules::words::{is_near, letters, words},
};

/// The most blocks of the rarest word for the join with their pages, which takes about 10 ms. Each
/// other word can have a quarter of them, because the rarest word already removes most of the pages.
const FEW_BLOCKS: usize = 20_000;

/// The characters that a line shows before its first match, and its most characters. A row of the
/// search window has room for about 25 characters, and the match must be in them.
const BEFORE_MATCH: usize = 12;
const LINE_LENGTH: usize = 200;

/// The match of one search text with the text of the pages.
pub(super) struct TextSearch<'a> {
    db: &'a Connection,
    /// The words of the search text, as the user typed them.
    words: Vec<&'a str>,
    /// The rowids of the blocks that have each word, in their order.
    blocks: Vec<Vec<i64>>,
    /// The index of the word that the fewest blocks have.
    rarest: usize,
    /// For each word, the first block of each page that has it, when there are few blocks.
    pages: Vec<Option<HashMap<PageId, i64>>>,
}

impl<'a> TextSearch<'a> {
    /// Finds the blocks in `db` that have the words of `text`. With `near`, a word with one typing
    /// error also counts.
    pub fn new(db: &'a Connection, text: &'a str, near: bool) -> Result<Self> {
        let words: Vec<&str> = typed_words(text).collect();
        let blocks: Vec<_> = words
            .iter()
            .map(|word| blocks_with(db, word, near))
            .collect::<Result<_>>()?;
        let rarest = (0..blocks.len()).min_by_key(|&index| blocks[index].len());
        let rarest = rarest.unwrap_or(0);
        let mut page = db.prepare_cached("SELECT page_id FROM block WHERE rowid = ?1")?;
        let mut pages = Vec::new();
        for (index, blocks) in blocks.iter().enumerate() {
            let most = if index == rarest {
                FEW_BLOCKS
            } else {
                FEW_BLOCKS / 4
            };
            if blocks.len() > most {
                pages.push(None);
                continue;
            }
            let mut first = HashMap::new();
            for &rowid in blocks {
                let id = page.query_row([rowid], |row| row.get(0).map(PageId))?;
                first.entry(id).or_insert(rowid);
            }
            pages.push(Some(first));
        }
        Ok(Self {
            db,
            words,
            blocks,
            rarest,
            pages,
        })
    }

    /// True when page `id` has each word in its text or in its title. `title` is the match of the
    /// title, as `TitleSearch::score` gives it.
    pub fn matches(&self, id: PageId, title: result::Result<u32, u64>) -> Result<bool> {
        let Err(in_title) = title else {
            return Ok(true);
        };
        let others = (0..self.words.len()).filter(|&index| index != self.rarest);
        for index in iter::once(self.rarest).chain(others) {
            if in_title & (1 << index) == 0 && self.block(index, id)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The rowid of a block of page `id` that has word `index`.
    fn block(&self, index: usize, id: PageId) -> Result<Option<i64>> {
        if let Some(pages) = &self.pages[index] {
            return Ok(pages.get(&id).copied());
        }
        // The index of the order keys has the rowids, thus this does not read the blocks.
        let mut query = self
            .db
            .prepare_cached("SELECT rowid FROM block WHERE page_id = ?1 ORDER BY order_key")?;
        let mut rows = query.query([id.0])?;
        while let Some(row) = rows.next()? {
            let rowid = row.get(0)?;
            if self.blocks[index].binary_search(&rowid).is_ok() {
                return Ok(Some(rowid));
            }
        }
        Ok(None)
    }

    /// The line of page `id`, which matched, with a word of the search text.
    pub fn line(&self, id: PageId) -> Result<Option<FoundLine>> {
        for index in 0..self.words.len() {
            if let Some(rowid) = self.block(index, id)? {
                let text: String = self
                    .db
                    .prepare_cached("SELECT text FROM block WHERE rowid = ?1")?
                    .query_row([rowid], |row| row.get(0))?;
                let typed: Vec<Vec<char>> = self
                    .words
                    .iter()
                    .flat_map(|typed| words(typed).map(|word| letters(&typed[word]).collect()))
                    .collect();
                return Ok(Some(found_line(&text, &typed)));
            }
        }
        Ok(None)
    }
}

/// The rowids of the blocks that have a word that starts with `word`, and with `near`, also of the
/// blocks that have a word that is one typing error away from it. A word of one letter gives no
/// blocks: nearly each block has one.
fn blocks_with(db: &Connection, word: &str, near: bool) -> Result<Vec<i64>> {
    if word.chars().nth(1).is_none() {
        return Ok(Vec::new());
    }
    // Each word is in quotes, thus the full-text index reads no word as a command such as `OR`.
    // A quote in the word is written twice. `*` matches each word that starts with it.
    let mut query = format!("\"{}\"*", word.replace('"', "\"\""));
    if near {
        for word in near_words(db, word)? {
            query += &format!(" OR \"{word}\"");
        }
    }
    let rowids = db
        .prepare_cached(
            "SELECT rowid FROM block_search WHERE block_search MATCH ?1 ORDER BY rowid",
        )?
        .query_map([query], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rowids)
}

/// The words of the database that are one typing error away from `word`, or that differ from it only
/// by accents, as the full-text index knows them.
fn near_words(db: &Connection, word: &str) -> Result<Vec<String>> {
    let typed: Vec<char> = letters(word).collect();
    // A word of four letters with one letter missing has three.
    if typed.len() < 3 {
        return Ok(Vec::new());
    }
    // An error after the middle leaves the start of the word as it is. An error before the middle,
    // or two letters that changed places at the middle, leaves the end.
    let (start, end) = (typed.len() / 2, typed.len() - typed.len() / 2 - 1);
    let halves: [(&str, String); 2] = [
        ("word", typed[..start].iter().collect()),
        ("reversed", typed.iter().rev().take(end).collect()),
    ];
    let mut near = Vec::new();
    let mut letters = Vec::new();
    for (column, half) in halves {
        let sql =
            format!("SELECT word, shown FROM search_word WHERE {column} >= ?1 AND {column} < ?2");
        let mut query = db.prepare_cached(&sql)?;
        let mut rows = query.query([&half, &format!("{half}{}", char::MAX)])?;
        while let Some(row) = rows.next()? {
            let word = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
            letters.clear();
            letters.extend(word.chars());
            if letters == typed || is_near(&typed, &letters) {
                near.push(row.get(1)?);
            }
        }
    }
    near.sort_unstable();
    near.dedup();
    Ok(near)
}

/// The line of `text` with the most words of `typed`, cut around the first of them.
fn found_line(text: &str, typed: &[Vec<char>]) -> FoundLine {
    let mut best: (usize, &str, Vec<Range<usize>>) = (0, text.lines().next().unwrap_or(""), vec![]);
    let mut word = Vec::new();
    for line in text.lines() {
        let mut found = vec![false; typed.len()];
        let ranges: Vec<_> = words(line)
            .filter(|range| {
                word.clear();
                word.extend(letters(&line[range.clone()]));
                let mut hit = false;
                for (typed, found) in typed.iter().zip(&mut found) {
                    if word.starts_with(typed) || is_near(typed, &word) {
                        (hit, *found) = (true, true);
                    }
                }
                hit
            })
            .collect();
        let count = found.iter().filter(|&&found| found).count();
        if count > best.0 {
            best = (count, line, ranges);
        }
    }
    let (_, line, ranges) = best;
    let first = ranges.first().map_or(0, |range| range.start);
    // The cut is at the start of a word.
    let start = match line[..first].char_indices().rev().nth(BEFORE_MATCH) {
        Some((at, _)) => line[at..first]
            .find(' ')
            .map_or(first, |space| at + space + 1),
        None => 0,
    };
    let end = line[start..].char_indices().nth(LINE_LENGTH);
    let end = end.map_or(line.len(), |(at, _)| start + at);
    let cut = if start > 0 { "…" } else { "" };
    let ranges = ranges
        .into_iter()
        .filter(|range| range.end <= end)
        .map(|range| range.start - start + cut.len()..range.end - start + cut.len());
    FoundLine {
        text: format!("{cut}{}", &line[start..end]),
        highlights: join(ranges.collect()),
    }
}
