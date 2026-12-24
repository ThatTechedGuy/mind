//! What: This file is responsible for the actions on the settings of Mind, the access of the assistants, and
//! the changes that the assistants made.
//! Why: an assistant can read what the user lets it do, and can take back its own mistakes. It cannot change
//! its access.
//! How: the name of the user is in the list of the settings, because the settings window of the app has it
//! also. Undo goes through the core as each other change.

use futures_executor::block_on;
use mind_core::{
    Access, AccessMode, AssistantsService, ChangeId, PageTree, PeopleService, SettingsService,
    date_time,
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::{Args, id},
    pages::{self, part},
    question::quoted,
};
use crate::mind::{Failure, Mind, Result, title};

/// The name of the setting with the name of the user.
const USER_NAME: &str = "user_name";

pub fn access(mind: &Mind, _: &Args) -> Result<Value> {
    let Access { mode, pages } = block_on(AssistantsService::new(mind.db()).access())?;
    let mode = match mode {
        AccessMode::OnlyRead => "only read",
        AccessMode::Ask => "ask before each change",
        AccessMode::Free => "change freely",
    };
    let tree = mind.tree()?;
    let write = match pages {
        None => "all pages".into(),
        Some(pages) => {
            let pages = pages.into_iter().map(|id| named(&tree, id));
            Value::Array(pages.collect())
        }
    };
    Ok(json!({ "mode": mode, "write_in": write }))
}

/// The id and the title of the page `page`. A page in the Trash has no title here.
fn named(tree: &PageTree, page: mind_core::PageId) -> Value {
    json!({ "id": pages::id(page), "title": tree.page(page).map(title) })
}

pub fn list(mind: &Mind, _: &Args) -> Result<Value> {
    let me = block_on(PeopleService::new(mind.db()).me())?;
    let mut settings = vec![json!({ "name": USER_NAME, "value": me.name() })];
    for setting in block_on(SettingsService::new(mind.db()).list())? {
        settings.push(json!({
            "name": setting.name,
            "value": setting.value,
            "choices": setting.choices,
        }));
    }
    Ok(json!({ "settings": settings }))
}

pub fn set(mind: &Mind, args: &Args) -> Result<Value> {
    let name = args.need("name");
    let value = args.line("value").unwrap_or_default();
    let all = list(mind, args)?;
    let mut all = all["settings"].as_array().into_iter().flatten();
    let old = all.find(|setting| setting["name"] == name);
    let old = old.and_then(|setting| setting["value"].as_str());
    let old = old.unwrap_or_default();
    let summary = format!(
        "Change the setting {} from {} to {}",
        quoted(name),
        quoted(old),
        quoted(&value)
    );
    if name == USER_NAME {
        mind.change(&summary, old, |db| {
            PeopleService::new(db).set_my_name(&value)
        })?;
    } else {
        mind.change(&summary, old, |db| {
            SettingsService::new(db).set(name, &value)
        })?;
    }
    Ok(json!({ "name": name, "value": value }))
}

pub fn changes(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let mut changes = block_on(AssistantsService::new(mind.db()).changes_after(None))?;
    changes.reverse();
    Ok(part(args, "changes", &changes, |change| {
        let pages = change.pages.iter().map(|&page| named(&tree, page));
        json!({
            "id": Uuid::from(change.id).to_string(),
            "by": change.author,
            "made": date_time(change.made),
            "what": change.summary,
            "pages": pages.collect::<Vec<_>>(),
        })
    }))
}

pub fn undo(mind: &Mind, args: &Args) -> Result<Value> {
    let wanted = ChangeId::from(id(args.need("change"))?);
    let changes = block_on(AssistantsService::new(mind.db()).changes_after(None))?;
    let change = changes.iter().find(|change| change.id == wanted);
    let change = change.ok_or_else(|| {
        Failure::new("no change has this id, or the change was taken back already")
    })?;
    let summary = format!("Undo of {}: {}", change.author, change.summary);
    mind.change(&summary, (), |db| AssistantsService::new(db).undo(wanted))?;
    mind.update_links()?;
    Ok(json!({ "undone": args.need("change") }))
}
