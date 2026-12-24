//! What: This file is responsible for the actions on the text of a page: read, write, and edit one part.
//! Why: an assistant changes a text while the user writes in it. No action can lose the words of the user.
//! How: `open` gives the text of now. The action makes the new text from it, and `save` gives the page only
//! the difference, thus a change that came between them stays. Between a read and a write of an assistant
//! more time goes by: a write needs the version of the text that the assistant read, and only `read` gives it.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use futures_executor::block_on;
use mind_core::{AssetsService, Page, PageId, PagesService, markdown};
use mind_editor::Document;
use serde_json::{Value, json};

use super::{
    args::Args,
    pages::{id, page_with_text, range},
    question::{quoted, text_change},
    text::MARKDOWN,
};
use crate::mind::{Failure, Mind, Result, title};

/// Opens the text of the page `id`.
pub fn open(mind: &Mind, id: PageId) -> Result<(Page, Document)> {
    let page = page_with_text(mind, id)?;
    let (_, text) = block_on(mind.pages().open(id))?;
    Ok((page, text))
}

/// Gives the page `page` the changes from `old` to `new`. See `Mind::change` for `lost`.
pub fn save(
    mind: &Mind,
    page: PageId,
    summary: &str,
    lost: &str,
    old: Document,
    new: Document,
) -> Result<Value> {
    let new = block_on(AssetsService::new(mind.db()).fill_sizes(new))?;
    if new != old {
        mind.change(summary, lost, |db| {
            PagesService::new(db).save_merged(page, old, new)
        })?;
    }
    Ok(json!({ "id": id(page) }))
}

/// `old` after its Markdown became `new`.
pub fn edited(old: &Document, new: &str) -> Result<Document> {
    markdown::edit(old, new).ok_or_else(|| {
        Failure::new("the structure of this text is damaged, thus only the user can change it")
    })
}

/// The version of the text `markdown`. Two builds of `mind` can give two versions of one text. Then the
/// assistant only reads the page again. The letter keeps an assistant from a number with other digits.
fn version(markdown: &str) -> String {
    let mut hasher = DefaultHasher::new();
    markdown.hash(&mut hasher);
    format!("v{:016x}", hasher.finish())
}

pub fn read(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, text) = open(mind, args.need_page("page")?)?;
    let blocks = text.blocks();
    let is_top = |at: &usize| *at == 0 || blocks[*at].depth() == 0;
    let mut tops: Vec<usize> = (0..blocks.len()).filter(is_top).collect();
    let count = tops.len();
    let shown = range(args, count, count);
    let is_all = shown == (0..count);
    tops.push(blocks.len());
    // The part as it is in the whole text, where a list can start before it. Thus `edit` finds it.
    let before = markdown::write(&blocks[..tops[shown.start]]);
    let markdown = markdown::write(&blocks[..tops[shown.end]]);
    let markdown = markdown[before.len()..].trim_start_matches('\n');
    let mut answer = json!({ "id": id(page.id()), "title": page.title() });
    // A write with the version of a part would remove the other parts.
    match is_all {
        true => answer["version"] = version(markdown).into(),
        false => answer["total"] = count.into(),
    }
    answer[MARKDOWN] = markdown.into();
    Ok(answer)
}

pub fn write(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    let was = markdown::write(old.blocks());
    // A change after this check stays, because `save` merges.
    if args.need("version") != version(&was) {
        return Err(Failure::new(
            "this is not the version of the text now. Read the page again, and then write",
        ));
    }
    let new = edited(&old, args.need("text"))?;
    let change = text_change(&was, &markdown::write(new.blocks()));
    let summary = format!("{change} in {}", quoted(title(&page)));
    // The version is that of all the old text.
    save(mind, page.id(), &summary, "", old, new)
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, text) = open(mind, args.need_page("page")?)?;
    let markdown = markdown::write(text.blocks());
    let (old, new) = (args.need("old"), args.need("new"));
    // `matches` does not find the second "aa" in "aaa".
    let starts = markdown.char_indices().map(|(at, _)| &markdown[at..]);
    let wrong = match starts.filter(|rest| rest.starts_with(old)).count() {
        _ if old.is_empty() => "“old” is empty".to_owned(),
        0 => "“old” is not in the page. Read the page again".to_owned(),
        1 => {
            let edited = edited(&text, &markdown.replacen(old, new, 1))?;
            // An open code fence or tag in `new` also changes the text after it.
            let change = text_change(&markdown, &markdown::write(edited.blocks()));
            let summary = format!("{change} in {}", quoted(title(&page)));
            // The page still has `old`, which the assistant gave.
            return save(mind, page.id(), &summary, "", text, edited);
        }
        count => format!("“old” is in the page {count} times. Give more of the text around it"),
    };
    Err(Failure::new(wrong))
}
