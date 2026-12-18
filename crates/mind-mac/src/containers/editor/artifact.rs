//! What: This file is responsible for the HTML artifacts of the editor. It switches an artifact
//! between its code and its page, keeps a web view for each page on the screen, and sets the
//! height of a page with a drag of its bottom edge.
//! Why: the mode and the height are in the kind of the block, thus each change is one `SetKinds`
//! op of today: the database keeps it, each view of the note shows it, and ⌘Z takes it back. A web
//! view costs memory and CPU, thus only a page on the screen has one.
//! How: `artifact_props` gives the row of an artifact its mode, its height, and its web view. For
//! a page, it asks `Pages` for the web view of the block. `Pages` makes the web view the first
//! time, through the `MakeWebView` of the app, and gives it a new page only when the HTML changed.
//! Each item that the list lays out marks its block. After the list, `Pages::sweep` drops each
//! web view whose row the list did not lay out, thus a row that leaves the screen drops its web
//! view. The row holds only a weak handle, thus `Pages` is the one owner. The page of each web
//! view has the policy of `mind_editor::artifact`: no internet. During a drag of the edge, the
//! view keeps the height in `ArtifactResize`, and the mouse up gives one `SetKinds`.

use std::{
    collections::HashSet,
    rc::{Rc, Weak},
};

use gpui_kit::{Div, EntityId, MouseUpEvent, Stateful, WeakEntity};
use mind_editor::{Artifact, artifact};

use super::*;
use crate::{
    components::{OnPick, artifact_bar::artifact_bar, artifact_frame::artifact_frame},
    services::web_views::{MakeWebView, Page, WebView},
    theme::{Palette, REM_SIZE, SPACE_XS, dp},
};

/// The value that a drag of the bottom edge of a page carries: the view and the block. Two views
/// of one note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ResizeArtifact {
    /// The view of the edge.
    view: EntityId,
    /// The artifact block.
    block: BlockId,
}

/// A drag of the bottom edge of a page, while it goes on.
#[derive(Clone, Copy)]
pub(super) struct ArtifactResize {
    /// The artifact block.
    block: BlockId,
    /// The height under the pointer, in pixels at 100% zoom.
    height: f32,
}

/// The web view of the page of one artifact, and the HTML that it shows.
struct Shown {
    /// The web view, or `None` when it was not made.
    view: Option<Rc<dyn WebView>>,
    /// The HTML that the web view shows.
    html: String,
}

/// The web views of the pages on the screen.
#[derive(Default)]
pub(super) struct Pages {
    /// The web view of each artifact whose page was on the screen in the last frame.
    shown: RefCell<HashMap<BlockId, Shown>>,
    /// The artifacts that the list laid out in this frame.
    laid_out: RefCell<HashSet<BlockId>>,
    /// True when the list laid out an item in this frame.
    list_laid_out: Cell<bool>,
}

impl Pages {
    /// Notes that the list laid out an item in this frame.
    pub(super) fn note_item(&self) {
        self.list_laid_out.set(true);
    }

    /// Drops each web view whose row the list did not lay out in this frame. It runs after the
    /// list. A frame in which the list laid out nothing keeps all of them.
    pub(super) fn sweep(&self) {
        if !self.list_laid_out.replace(false) {
            return;
        }
        let mut laid_out = self.laid_out.borrow_mut();
        self.shown
            .borrow_mut()
            .retain(|block, _| laid_out.contains(block));
        laid_out.clear();
    }
}

/// The HTML artifacts of one editor.
pub(super) struct Artifacts {
    /// Makes the web views: WebKit in the app, and a fake in the tests.
    make: MakeWebView,
    /// The web views of the pages on the screen. The canvas after the list sweeps them.
    pub(super) pages: Rc<Pages>,
    /// The drag of the bottom edge of a page, while it goes on.
    resize: Option<ArtifactResize>,
}

impl Artifacts {
    /// The artifacts of an editor that makes its web views with `make`.
    pub(super) fn new(make: MakeWebView) -> Self {
        Self {
            make,
            pages: Rc::default(),
            resize: None,
        }
    }
}

/// All that the row of an artifact shows of it, other than its HTML.
#[derive(Clone)]
pub(super) struct ArtifactProps {
    /// True when the row shows the page. False when it shows the code.
    page: bool,
    /// The height of the page, in pixels at 100% zoom.
    height: f32,
    /// The web view of the page. The editor owns it.
    view: Option<Weak<dyn WebView>>,
}

impl PartialEq for ArtifactProps {
    /// Two props are equal when they show the same web view.
    fn eq(&self, other: &Self) -> bool {
        let same_view = match (&self.view, &other.view) {
            (Some(a), Some(b)) => Weak::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.page == other.page && self.height == other.height && same_view
    }
}

/// The page of `html`, with the policy of no internet.
fn page(html: &str) -> Page {
    Page {
        url: artifact::PAGE_URL,
        html: html.to_owned(),
        csp: artifact::NO_INTERNET,
        may_go: artifact::may_go,
    }
}

/// The switch between the code and the page of artifact `block`, with id `id`, in the editor
/// `editor`. The row shows the page when `page` is true.
pub(super) fn mode_bar(
    editor: &WeakEntity<EditorView>,
    (block, id): (usize, BlockId),
    page: bool,
    palette: &Palette,
) -> impl IntoElement {
    let editor = editor.clone();
    let on_pick: OnPick<bool> = Rc::new(move |page, window, cx| {
        let _ = editor.update(cx, |editor, cx| editor.pick_mode(id, page, window, cx));
    });
    artifact_bar(block, page, on_pick, palette)
}

/// The body of the row of artifact `block`, with id `id`, while it shows its page: the switch,
/// and the frame of the page. The callbacks call `editor`, and a drag carries `view`.
pub(super) fn page_body(
    editor: &WeakEntity<EditorView>,
    view: EntityId,
    (block, id): (usize, BlockId),
    props: &ArtifactProps,
    palette: &Palette,
) -> AnyElement {
    let bar = mode_bar(editor, (block, id), true, palette);
    let editor = editor.clone();
    let on_resize: OnPick<Pixels> = Rc::new(move |height, window, cx| {
        let _ = editor.update(cx, |editor, cx| {
            editor.resize_artifact(id, height, window, cx)
        });
    });
    let page = props
        .view
        .as_ref()
        .and_then(Weak::upgrade)
        .map(|view| view.element());
    let drag = ResizeArtifact { view, block: id };
    let frame = artifact_frame(block, dp(props.height), page, drag, on_resize, palette);
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(SPACE_XS)
        .child(bar)
        .child(frame)
        .into_any_element()
}

impl EditorView {
    /// What the row of block `id`, of kind `kind` and with the text `html`, shows of its
    /// artifact, or `None` for a kind that is not an artifact. A page gets its web view.
    pub(super) fn artifact_props(
        &self,
        (id, kind, html): (BlockId, BlockKind, &str),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<ArtifactProps> {
        let values = kind.artifact()?;
        let height = self
            .artifacts
            .resize
            .filter(|resize| resize.block == id)
            .map_or(f32::from(values.height), |resize| resize.height);
        let view = values
            .page
            .then(|| self.web_view(id, html, window, cx))
            .flatten();
        Some(ArtifactProps {
            page: values.page,
            height,
            view: view.as_ref().map(Rc::downgrade),
        })
    }

    /// The web view of the page of artifact `id`, which shows `html`. It makes the web view the
    /// first time, and gives it the new HTML when the HTML changed.
    fn web_view(
        &self,
        id: BlockId,
        html: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Rc<dyn WebView>> {
        let pages = &self.artifacts.pages;
        pages.laid_out.borrow_mut().insert(id);
        if let Some(shown) = pages.shown.borrow_mut().get_mut(&id) {
            if shown.html != html {
                if let Some(view) = &shown.view {
                    view.load(page(html));
                }
                shown.html = html.to_owned();
            }
            return shown.view.clone();
        }
        let view = match (self.artifacts.make)(page(html), window, cx) {
            Ok(view) => Some(view),
            // The row keeps its empty frame, and the code is still there. A new web view is
            // tried only when the row comes on the screen again.
            Err(error) => {
                eprintln!("mind: the page of the artifact did not open: {error:#}");
                None
            }
        };
        let shown = Shown {
            view: view.clone(),
            html: html.to_owned(),
        };
        pages.shown.borrow_mut().insert(id, shown);
        view
    }

    /// Shows the page of artifact `block` when `page` is true, or else its code. The page
    /// selects the block, because its HTML is not on the screen. The code puts the caret at the
    /// end of the HTML.
    fn pick_mode(
        &mut self,
        block: BlockId,
        page: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let document = self.note.read(cx).document();
        let Some(index) = document.index_of(block) else {
            return;
        };
        let data = &document.blocks()[index];
        let (kind, end) = (data.kind(), data.text().len());
        let Some(values) = kind.artifact().filter(|values| values.page != page) else {
            return;
        };
        self.set_kind(index, BlockKind::Artifact(Artifact { page, ..values }), cx);
        match page {
            true => self.select_blocks(BlockSelection::block(index), cx),
            false => {
                self.block_selection = None;
                window.focus(&self.focus, cx);
                self.move_to(Caret::new(index, end), false, false, cx);
            }
        }
    }

    /// Follows a drag of the bottom edge of the page of artifact `block` to the frame height
    /// `height`.
    fn resize_artifact(
        &mut self,
        block: BlockId,
        height: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let height = f32::from(height) / f32::from(window.rem_size()) * f32::from(REM_SIZE);
        let height = height.max(f32::from(Artifact::MIN_HEIGHT));
        self.artifacts.resize = Some(ArtifactResize { block, height });
        cx.notify();
    }

    /// Ends the drag of the bottom edge of a page. With `keep`, the artifact gets the new height
    /// in one `SetKinds` op.
    fn end_artifact_resize(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(resize) = self.artifacts.resize.take() else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let Some(index) = document.index_of(resize.block) else {
            return;
        };
        let kind = document.blocks()[index].kind();
        let Some(values) = kind.artifact().filter(|_| keep) else {
            return;
        };
        let new = BlockKind::Artifact(values.with_height(resize.height));
        if new != kind {
            self.set_kind(index, new, cx);
        }
    }

    /// Adds the listeners of a drag of the bottom edge of a page to the editor element. A mouse
    /// up in the editor keeps the new height, and a mouse up outside it gives the old height
    /// back.
    pub(super) fn follow_artifact_resize(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_artifact_resize(true, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_artifact_resize(false, cx)),
            )
    }
}
