//! What: This file is responsible for the picture blocks of the editor. A paste of a picture, a
//! drop of a file, and "Add an image" add a picture, and a drag of the edge of a picture sets
//! its width.
//! Why: the picture is in the kind of the block, thus each change is an op of today: the
//! database keeps it, each view of the note shows it, and ⌘Z takes it back. The file must be in
//! the database before the block points to it, thus a failed save makes no block.
//! How: `add_picture` saves the bytes through `Pictures` first. When the save is done,
//! `pictures::place` of `mind-editor` gives the ops, and the new picture block is selected, thus
//! Backspace removes it. A failure shows an alert. During a drag of the edge, the view keeps the
//! width in `PictureResize` and draws only that row again. The mouse up gives one `SetKinds`,
//! thus ⌘Z gives the old width in one step. `picture_props` gives the row its picture, and
//! starts the read of the bytes when the row first comes on the screen.

use std::{fs, path::PathBuf, sync::Arc};

use gpui_kit::{EntityId, ExternalPaths, Image, PathPromptOptions, WeakEntity};
use mind_core::{Error, MAX_ASSET_BYTES};
use mind_editor::{Picture, pictures};

use super::{
    resize::{ResizeBlock, on_resize},
    *,
};
use crate::{
    components::{
        OnClick,
        image_frame::{add_image, image_frame},
    },
    services::alert,
    theme::{Palette, dp},
};

/// The message of the alert when a picture is not added.
const PICTURE_NOT_ADDED: &str = "Mind could not add the picture";

/// All that the row of a picture block shows of its picture.
#[derive(Clone)]
pub(super) struct PictureProps {
    /// The values of the picture, with the width of a drag of its edge.
    picture: Picture,
    /// The bytes of the picture, or `None` while they load.
    image: Option<Arc<Image>>,
}

impl PartialEq for PictureProps {
    /// Two props are equal when they show the same bytes. A compare of the bytes themselves
    /// would read 20 MB in each frame.
    fn eq(&self, other: &Self) -> bool {
        let same_image = match (&self.image, &other.image) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.picture == other.picture && same_image
    }
}

/// The body of the row of picture block `block`, with id `id`, in the view `view`: the frame of
/// its picture, or "Add an image" when it has no file. The callbacks call `editor`.
pub(super) fn picture_body(
    editor: &WeakEntity<EditorView>,
    view: EntityId,
    (block, id): (usize, BlockId),
    props: &PictureProps,
    palette: &Palette,
) -> AnyElement {
    let ratio = props
        .picture
        .ratio()
        .filter(|_| props.picture.asset.is_some());
    let Some(ratio) = ratio else {
        let editor = editor.clone();
        let on_add: OnClick = Rc::new(move |_, cx| {
            let _ = editor.update(cx, |editor, cx| editor.pick_picture(id, cx));
        });
        return add_image(block, on_add, palette);
    };
    let drag = ResizeBlock {
        view,
        block: id,
        column: 0,
    };
    let frame = image_frame(
        block,
        dp(props.picture.shown_width() as f32),
        ratio,
        props.image.clone(),
        drag,
        on_resize(editor, drag),
        palette,
    );
    div().flex_1().min_w_0().child(frame).into_any_element()
}

/// The bytes of the file at `path`. It refuses a file over the size limit before it reads it.
fn read_file(path: PathBuf) -> mind_core::Result<Vec<u8>> {
    let size = fs::metadata(&path)?.len();
    if size > MAX_ASSET_BYTES as u64 {
        return Err(Error::TooLarge {
            size: usize::try_from(size).unwrap_or(usize::MAX),
            limit: MAX_ASSET_BYTES,
        });
    }
    Ok(fs::read(path)?)
}

impl EditorView {
    /// The picture of block `id` of kind `kind`, or `None` for a kind that is not a picture.
    /// During a drag of its edge, it has the width under the pointer. The first ask of a picture
    /// starts the read of its bytes.
    pub(super) fn picture_props(
        &self,
        id: BlockId,
        kind: BlockKind,
        cx: &mut App,
    ) -> Option<PictureProps> {
        let picture = self.resized(id, kind).picture()?;
        let image = picture.asset.and_then(|asset| {
            // A read first: the update is necessary only for the first ask.
            self.pictures.read(cx).image(asset).unwrap_or_else(|| {
                self.pictures
                    .update(cx, |pictures, cx| pictures.load(asset, cx));
                None
            })
        });
        Some(PictureProps { picture, image })
    }

    /// Adds the picture on the clipboard at the block of the caret, or at the selected block.
    /// Returns false when the clipboard has no picture, thus the paste of text goes on.
    pub(super) fn paste_picture(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(block) = self
            .caret()
            .map(|caret| caret.block)
            .or(self.block_selection.map(|selection| selection.head))
        else {
            return false;
        };
        let image = cx.read_from_clipboard().and_then(|item| {
            item.into_entries().find_map(|entry| match entry {
                ClipboardEntry::Image(image) => Some(image),
                _ => None,
            })
        });
        let Some(image) = image else {
            return false;
        };
        let id = self.note.read(cx).document().blocks()[block].id();
        self.add_picture(id, async move { Ok(image.bytes) }, cx);
        true
    }

    /// Adds the first file of `paths`, which the user dropped on block `block`.
    // shortcut: a drop of many files adds only the first; add each when users drop many.
    pub(super) fn drop_files(
        &mut self,
        block: usize,
        paths: &ExternalPaths,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = paths.0.first().cloned() else {
            return;
        };
        let id = self.note.read(cx).document().blocks()[block].id();
        self.add_file(id, path, cx);
    }

    /// Asks the user for a picture file, and adds it to the empty picture block `block`.
    fn pick_picture(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            // The user cancelled, or macOS did not show the panel.
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.add_file(block, path, cx));
        })
        .detach();
    }

    /// Reads the file at `path` off the UI thread, and adds it at block `block`.
    fn add_file(&mut self, block: BlockId, path: PathBuf, cx: &mut Context<Self>) {
        let bytes = cx
            .background_executor()
            .spawn(async move { read_file(path) });
        self.add_picture(block, bytes, cx);
    }

    /// Saves the picture in `bytes`, and then gives it to block `block` or puts it after the
    /// block. A failure shows an alert and makes no block.
    fn add_picture(
        &mut self,
        block: BlockId,
        bytes: impl Future<Output = mind_core::Result<Vec<u8>>> + 'static,
        cx: &mut Context<Self>,
    ) {
        let pictures = self.pictures.clone();
        cx.spawn(async move |this, cx| {
            let added = match bytes.await {
                Ok(bytes) => cx.update(|cx| pictures.read(cx).add(bytes)).await,
                Err(error) => Err(error),
            };
            match added {
                Ok(asset) => {
                    let picture = Picture::new(asset.id, asset.size);
                    let _ = this.update(cx, |this, cx| this.place_picture(block, picture, cx));
                }
                Err(error) => cx.update(|cx| alert::show(PICTURE_NOT_ADDED, &error, cx)),
            }
        })
        .detach();
    }

    /// Gives `picture` to block `block`, or puts it after the block, and selects the picture.
    /// A block that went while the file saved gets nothing: the next start removes the file.
    fn place_picture(&mut self, block: BlockId, picture: Picture, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let Some(index) = document.index_of(block) else {
            return;
        };
        let (ops, at) = pictures::place(document, index, picture);
        self.apply(ops, cx);
        self.select_blocks(BlockSelection::block(at), cx);
        cx.notify();
    }
}
