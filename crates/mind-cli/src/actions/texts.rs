//! What: This file is responsible for the actions on the text of a page: read, write, and edit one part.
//! Why: an assistant changes a text while the user writes in it. No action can lose the words of the user.
//! How: `open` gives the text of now. The action makes the new text from it, and `save` gives the page only
//! the difference, thus a change that came between them stays. Between a read and a write of an assistant
//! more time goes by: `version` finds a change in that time.

use std::time::UNIX_EPOCH;

use futures_executor::block_on;
use mind_core::{AssetsService, Page, PageId, PagesService, markdown};
use mind_editor::Document;
use serde_json::{Value, json};

use super::{
    args::{Args, quoted},
    pages::{id, page_with_text},
    text::MARKDOWN,
};
use crate::mind::{Failure, Mind, Result, title};

/// Opens the text of the page `id`.
pub fn open(mind: &Mind, id: PageId) -> Result<(Page, Document)> {
    let page = page_with_text(mind, id)?;
    let (_, text) = block_on(mind.pages().open(id))?;
    Ok((page, text))
}

/// Gives the page `page` the changes from `old` to `new`.
pub fn save(
    mind: &Mind,
    page: PageId,
    summary: &str,
    old: Document,
    new: Document,
) -> Result<Value> {
    let new = block_on(AssetsService::new(mind.db()).fill_sizes(new))?;
    if new != old {
        mind.change(summary, |db| {
            PagesService::new(db).save_merged(page, old.clone(), new.clone())
        })?;
    }
    Ok(json!({ "id": id(page), "version": version(mind, page)? }))
}

/// `old` after its Markdown became `new`.
pub fn edited(old: &Document, new: &str) -> Result<Document> {
    markdown::edit(old, new).ok_or_else(|| {
        Failure::new("the structure of this text is damaged, thus only the user can change it")
    })
}

/// A text that is new after each change of the page: the time of the change, in milliseconds.
fn version(mind: &Mind, id: PageId) -> Result<String> {
    let edited = block_on(mind.pages().edited(id))?;
    let since = edited.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(since.as_millis().to_string())
}

pub fn read(mind: &Mind, args: &Args) -> Result<Value> {
    let page = page_with_text(mind, args.need_page("page")?)?;
    // The version comes before the text. A change between them makes the version old, and not the text.
    let version = version(mind, page.id())?;
    let (page, text) = block_on(mind.pages().open(page.id()))?;
    Ok(json!({
        "id": id(page.id()),
        "title": page.title(),
        "version": version,
        MARKDOWN: markdown::write(text.blocks()),
    }))
}

pub fn write(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    // The check comes after the read. A change after it stays, because `save` merges.
    if let Some(known) = args.text("version")
        && known != version(mind, page.id())?
    {
        return Err(Failure::new(
            "the page changed since you read it. Read it again, and then write",
        ));
    }
    let new = edited(&old, args.need("text"))?;
    let summary = format!("Write a new text in {}", quoted(title(&page)));
    save(mind, page.id(), &summary, old, new)
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, text) = open(mind, args.need_page("page")?)?;
    let markdown = markdown::write(text.blocks());
    let (old, new) = (args.need("old"), args.need("new"));
    let wrong = match markdown.matches(old).count() {
        _ if old.is_empty() => "“old” is empty".to_owned(),
        0 => "“old” is not in the page. Read the page again".to_owned(),
        1 => {
            let edited = edited(&text, &markdown.replacen(old, new, 1))?;
            let name = quoted(title(&page));
            let summary = format!("Change {} to {} in {name}", quoted(old), quoted(new));
            return save(mind, page.id(), &summary, text, edited);
        }
        count => format!("“old” is in the page {count} times. Give more of the text around it"),
    };
    Err(Failure::new(wrong))
}
