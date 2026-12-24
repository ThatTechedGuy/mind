//! What: This file is responsible for the actions on pictures: add a file to a page, and write a picture of
//! a page to a file.
//! Why: Markdown has only the address of a picture. An assistant works on the same Mac, thus the path of a
//! file is enough for the picture itself.
//! How: `add` reads the file, and the core refuses a file that is not a picture. `save` never writes over a
//! file that is there. The name of a new file must end as a picture, thus no other program reads the file as
//! something else.

use std::{fs, io::Write as _, path::Path};

use futures_executor::block_on;
use mind_core::{AssetFormat, AssetsService, MAX_ASSET_BYTES};
use mind_editor::AssetId;
use serde_json::{Value, json};

use super::{
    args::{Args, id},
    pages::page_with_text,
    question::quoted,
};
use crate::mind::{Failure, Mind, Result, title};

/// A failure of the file at `path`.
fn failed(path: &str, error: std::io::Error) -> Failure {
    Failure::new(format!("{path}: {error}"))
}

pub fn add(mind: &Mind, args: &Args) -> Result<Value> {
    let page = page_with_text(mind, args.need_page("page")?)?;
    let path = args.need("file");
    let facts = fs::metadata(path).map_err(|error| failed(path, error))?;
    // A device or a pipe has no end, and a large file is not a picture that Mind keeps.
    if !facts.is_file() || facts.len() > MAX_ASSET_BYTES as u64 {
        return Err(Failure::new(format!(
            "{path} is not a picture of {} MB or less",
            MAX_ASSET_BYTES / (1024 * 1024)
        )));
    }
    let bytes = fs::read(path).map_err(|error| failed(path, error))?;
    // The file can change during the question also.
    let summary = format!(
        "Add the picture {} to {}",
        quoted(path),
        quoted(title(&page))
    );
    let added = mind.change(&summary, bytes.clone(), |db| {
        AssetsService::new(db).add_to_page(page.id(), bytes)
    })?;
    Ok(json!({ "picture": format!("mind://file/{}", added.id.uuid()) }))
}

pub fn save(mind: &Mind, args: &Args) -> Result<Value> {
    let picture = AssetId::from_uuid(id(args.need("picture"))?);
    let path = args.need("file");
    if !Path::new(path).is_absolute() {
        return Err(Failure::new(format!("{path} is not a full path")));
    }
    let (format, bytes) = block_on(AssetsService::new(mind.db()).bytes(picture))?;
    let end = Path::new(path).extension().unwrap_or_default();
    let end = end.to_string_lossy().to_lowercase();
    if end != format.extension() && (format, &*end) != (AssetFormat::Jpeg, "jpeg") {
        let extension = format.extension();
        return Err(Failure::new(format!(
            "the name of this picture must end with .{extension}"
        )));
    }
    let file = fs::File::create_new(path);
    file.and_then(|mut file| file.write_all(&bytes))
        .map_err(|error| failed(path, error))?;
    Ok(json!({ "file": path }))
}
