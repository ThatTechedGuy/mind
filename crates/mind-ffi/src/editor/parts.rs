//! What: This file is responsible for the values of one kind of block: the check of a to-do, the
//! open state of a toggle, the language of code, the fill of a callout, the tabs, a picture, and an
//! HTML artifact.
//! Why: these controls are in the row of the block, and each of them changes only that block.
//! How: most of them give the block the same kind with a new value, as one `SetKinds` op, thus Undo
//! takes it back. `mind_editor::tabs` has the rules of the tabs, and `pictures` finds the place of a
//! new picture. `artifact_policy` gives the rules of the web view of an artifact.

use std::time::Duration;

use boltffi::*;
use mind_editor::{
    Artifact, AssetId, BlockKind, Op, artifact, code::Language, pictures, table, tabs,
};
use uuid::Uuid;

use super::{Change, Editor, State, TextColour};
use crate::Picture;

/// The rules for the web view of the page of an artifact.
#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactPolicy {
    /// The address of the page. The app gives the HTML from the memory at this address.
    pub url: String,
    /// The `Content-Security-Policy` header of the page.
    pub csp: String,
    /// Whether the page can use WebRTC.
    pub webrtc: bool,
}

/// The rules for the page of an artifact, with its internet switch `internet`.
#[export]
pub fn artifact_policy(internet: bool) -> ArtifactPolicy {
    ArtifactPolicy {
        url: artifact::PAGE_URL.to_owned(),
        csp: artifact::policy(internet).to_owned(),
        webrtc: artifact::webrtc(internet),
    }
}

/// Whether the page of an artifact can go to `url`. The app refuses each other address.
#[export]
pub fn artifact_may_go(url: &str) -> bool {
    artifact::may_go(url)
}

/// Whether the app opens `url`, which a page refused, in the browser. `since_last` is the number of
/// seconds since the last link that a page opened, or `nil` for the first one.
#[export]
pub fn artifact_opens(url: &str, internet: bool, since_last: Option<f64>) -> bool {
    let since_last = since_last.map(|seconds| Duration::from_secs_f64(seconds.max(0.)));
    artifact::opens(url, internet, since_last)
}

/// The names of the languages of code, in the order of the menu.
#[export]
pub fn languages() -> Vec<String> {
    let names = Language::ALL.into_iter().map(Language::name);
    names.map(str::to_owned).collect()
}

#[export]
impl Editor {
    /// Checks the to-do `block`, or takes its check away.
    pub fn toggle_check(&self, block: Uuid) -> Change {
        self.set_kind(block, |kind| match kind {
            BlockKind::Todo { checked } => BlockKind::Todo { checked: !checked },
            kind => kind,
        })
    }

    /// Opens the toggle `block`, or closes it.
    pub fn toggle_open(&self, block: Uuid) -> Change {
        self.set_kind(block, |kind| match kind.open() {
            Some(open) => kind.with_open(!open),
            None => kind,
        })
    }

    /// Gives the code block `block` the language with the name `name`, or the language that its
    /// text looks like for `nil`.
    pub fn set_language(&self, block: Uuid, name: Option<String>) -> Change {
        let mut all = Language::ALL.into_iter();
        let language = name.and_then(|name| all.find(|language| language.name() == name));
        self.set_kind(block, |kind| match kind {
            BlockKind::Code { .. } => BlockKind::Code { language },
            kind => kind,
        })
    }

    /// Gives the callout or the cell `block` the fill `colour`.
    pub fn set_fill(&self, block: Uuid, colour: TextColour) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            if state.document.blocks()[index].kind().is_cell() {
                state.edit(table::fill(&state.document, &[index], colour.into()));
            } else {
                state.set_kind(index, |kind| kind.with_colour(colour.into()));
            }
            None
        })
    }

    /// Shows the page of the artifact `block`, or its HTML when `page` is false.
    pub fn show_page(&self, block: Uuid, page: bool) -> Change {
        self.set_artifact(block, |values| Artifact { page, ..values })
    }

    /// Lets the page of the artifact `block` load from the internet, or stops it.
    pub fn set_internet(&self, block: Uuid, internet: bool) -> Change {
        self.set_artifact(block, |values| Artifact { internet, ..values })
    }

    /// Gives the picture `block` the width `size`, or the page of the artifact `block` the height
    /// `size`.
    pub fn set_size(&self, block: Uuid, size: f32) -> Change {
        self.set_kind(block, |kind| kind.with_size(size))
    }

    /// Puts `picture` in the empty picture block or paragraph `block`, or after another block.
    pub fn place_picture(&self, block: Uuid, picture: Picture) -> Change {
        self.change(|state| {
            let size = (picture.width, picture.height);
            let picture = mind_editor::Picture::new(AssetId::from_uuid(picture.asset), size);
            let (ops, _) = pictures::place(&state.document, state.index(block)?, picture);
            state.edit(ops);
            None
        })
    }

    /// Shows the tab `tab` of the tabs block `block`.
    pub fn pick_tab(&self, block: Uuid, tab: u32) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            state.edit(tabs::pick(&state.document, index, tab as usize));
            None
        })
    }

    /// Adds a tab to the tabs block `block`, and shows it.
    pub fn add_tab(&self, block: Uuid) -> Change {
        self.change(|state| {
            let added = tabs::add(&state.document, state.index(block)?);
            state.edit_to(added)
        })
    }

    /// Gives the tab `tab` of the tabs block `block` the name `name`.
    pub fn rename_tab(&self, block: Uuid, tab: u32, name: String) -> Change {
        self.change(|state| {
            let all = state.document.tabs(state.index(block)?);
            let tab = *all.get(tab as usize)?;
            state.edit(tabs::rename(&state.document, tab, &name));
            None
        })
    }

    /// Removes the tab `tab` of the tabs block `block` with its blocks.
    pub fn remove_tab(&self, block: Uuid, tab: u32) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            let exists = (tab as usize) < state.document.tabs(index).len();
            let ops = exists.then(|| tabs::remove(&state.document, index, tab as usize));
            state.edit(ops.into_iter().flatten());
            None
        })
    }
}

impl Editor {
    /// Gives the block `block` the kind that `new` makes from its kind.
    fn set_kind(&self, block: Uuid, new: impl FnOnce(BlockKind) -> BlockKind) -> Change {
        self.change(|state| {
            state.set_kind(state.index(block)?, new);
            None
        })
    }

    /// Gives the artifact `block` the values that `new` makes from its values.
    fn set_artifact(&self, block: Uuid, new: impl FnOnce(Artifact) -> Artifact) -> Change {
        self.set_kind(block, |kind| match kind {
            BlockKind::Artifact(values) => BlockKind::Artifact(new(values)),
            kind => kind,
        })
    }
}

impl State {
    /// Gives block `index` the kind that `new` makes from its kind. The same kind makes no undo
    /// group.
    pub(super) fn set_kind(&mut self, index: usize, new: impl FnOnce(BlockKind) -> BlockKind) {
        let block = &self.document.blocks()[index];
        let (old, new) = (block.kind(), new(block.kind()));
        let op = (old != new).then(|| Op::SetKinds {
            block: block.id(),
            from: vec![old],
            to: vec![new],
        });
        self.edit(op);
    }
}
