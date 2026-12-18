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

use gpui_kit::{
    Div, EntityId, ExternalPaths, Image, MouseUpEvent, PathPromptOptions, Stateful, WeakEntity,
};
use mind_core::{Error, MAX_ASSET_BYTES};
use mind_editor::{Picture, pictures};

use super::*;
use crate::{
    components::{
        OnClick, OnPick,
        image_frame::{add_image, image_frame},
    },
    services::alert,
    theme::{Palette, REM_SIZE, dp},
};

/// The message of the alert when a picture is not added.
const PICTURE_NOT_ADDED: &str = "Mind could not add the picture";

/// The value that a drag of the edge of a picture carries: the view and the block. Two views of
/// one note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ResizePicture {
    /// The view of the edge.
    view: EntityId,
    /// The picture block.
    block: BlockId,
}

/// A drag of the edge of a picture, while it goes on.
#[derive(Clone, Copy)]
pub(super) struct PictureResize {
    /// The picture block.
    block: BlockId,
    /// The width under the pointer, in pixels at 100% zoom.
    width: f32,
}

/// All that the row of a picture block shows of its picture.
#[derive(Clone)]
pub(super) struct PictureProps {
    /// The values of the picture.
    picture: Picture,
    /// The width on the page, in pixels at 100% zoom.
    width: f32,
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
        self.picture == other.picture && self.width == other.width && same_image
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
    let editor = editor.clone();
    let on_resize: OnPick<Pixels> = Rc::new(move |width, window, cx| {
        let _ = editor.update(cx, |editor, cx| {
            editor.resize_picture(id, width, window, cx)
        });
    });
    let drag = ResizePicture { view, block: id };
    let frame = image_frame(
        block,
        dp(props.width),
        ratio,
        props.image.clone(),
        drag,
        on_resize,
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
    /// The first ask of a picture starts the read of its bytes.
    pub(super) fn picture_props(
        &self,
        id: BlockId,
        kind: BlockKind,
        cx: &mut App,
    ) -> Option<PictureProps> {
        let picture = kind.picture()?;
        let image = picture.asset.and_then(|asset| {
            // A read first: the update is necessary only for the first ask.
            self.pictures.read(cx).image(asset).unwrap_or_else(|| {
                self.pictures
                    .update(cx, |pictures, cx| pictures.load(asset, cx));
                None
            })
        });
        let width = self
            .picture_resize
            .filter(|resize| resize.block == id)
            .map_or(picture.shown_width() as f32, |resize| resize.width);
        Some(PictureProps {
            picture,
            width,
            image,
        })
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

    /// Follows a drag of the edge of picture `block` to the frame width `width`.
    fn resize_picture(
        &mut self,
        block: BlockId,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = f32::from(width) / f32::from(window.rem_size()) * f32::from(REM_SIZE);
        let width = width.max(f32::from(Picture::MIN_WIDTH));
        self.picture_resize = Some(PictureResize { block, width });
        cx.notify();
    }

    /// Ends the drag of the edge of a picture. With `keep`, the picture gets the new width in
    /// one `SetKinds` op.
    fn end_picture_resize(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(resize) = self.picture_resize.take() else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let Some(index) = document.index_of(resize.block) else {
            return;
        };
        let kind = document.blocks()[index].kind();
        let Some(picture) = kind.picture().filter(|_| keep) else {
            return;
        };
        let new = BlockKind::Image(picture.with_width(resize.width));
        if new != kind {
            self.set_kind(index, new, cx);
        }
    }

    /// Adds the listeners of a drag of the edge of a picture to the editor element. A mouse up
    /// in the editor keeps the new width, and a mouse up outside it gives the old width back.
    pub(super) fn follow_picture_resize(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_picture_resize(true, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_picture_resize(false, cx)),
            )
    }
}
