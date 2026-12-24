//! What: This file is responsible for the actions on the old versions of a page: list, read, and restore.
//! Why: an assistant can find what a page had before, and take a wrong change of a page back.
//! How: the history service has the versions. The first one of the list is the page as it is now, thus it
//! has no id and nothing to restore.

use futures_executor::block_on;
use mind_core::{HistoryService, PageId, VersionId, date_time, markdown};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::{Args, id},
    pages::{page, page_with_text, part},
    question::quoted,
    text::MARKDOWN,
};
use crate::mind::{Failure, Mind, Result, title};

pub fn list(mind: &Mind, args: &Args) -> Result<Value> {
    let page = page_with_text(mind, args.need_page("page")?)?;
    let versions = block_on(HistoryService::new(mind.db()).list(page.id()))?;
    Ok(part(args, "versions", &versions, |version| {
        json!({
            "id": version.id().map(|id| Uuid::from(id).to_string()),
            "edited": date_time(version.edited()),
            "by": version.author().unwrap_or("the user"),
        })
    }))
}

/// The version of the arguments, which must be one of the page `page`, and its time and author.
fn version(mind: &Mind, page: PageId, args: &Args) -> Result<(VersionId, String)> {
    let version = VersionId::from(id(args.need("version"))?);
    let versions = block_on(HistoryService::new(mind.db()).list(page))?;
    match versions.iter().find(|known| known.id() == Some(version)) {
        Some(known) => {
            let by = known.author().unwrap_or("the user");
            Ok((version, format!("{} by {by}", date_time(known.edited()))))
        }
        None => Err(Failure::new("the page has no old version with this id")),
    }
}

pub fn read(mind: &Mind, args: &Args) -> Result<Value> {
    let page = page_with_text(mind, args.need_page("page")?)?.id();
    let (version, _) = version(mind, page, args)?;
    let (title, text) = block_on(HistoryService::new(mind.db()).open(page, Some(version)))?;
    Ok(json!({ "title": title, MARKDOWN: markdown::write(text.blocks()) }))
}

pub fn restore(mind: &Mind, args: &Args) -> Result<Value> {
    let mut restored = page_with_text(mind, args.need_page("page")?)?;
    let (version, made) = version(mind, restored.id(), args)?;
    let name = quoted(title(&restored));
    let (old, _) = block_on(HistoryService::new(mind.db()).open(restored.id(), Some(version)))?;
    let mut summary = format!("Restore the version of {name} of {made}");
    if old != restored.title() {
        summary += &format!(" with its title {}", quoted(old));
    }
    let (_, now) = block_on(mind.pages().open(restored.id()))?;
    let (new, _) = mind.change(&summary, markdown::write(now.blocks()), |db| {
        HistoryService::new(db).restore(restored.id(), version)
    })?;
    mind.update_links()?;
    restored.set_title(new);
    Ok(page(&restored))
}
