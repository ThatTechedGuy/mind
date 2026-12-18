//! What: This file is responsible for the view of one block of the editor. The view has the row
//! with the space of its depth, the block handle, the marker, and the text with the selection, the
//! marked text, and the caret. The marker and the text of a callout are in its box. A tabs block
//! shows the names of its tabs, and a picture block shows its picture.
//! Why: a key press must draw again only the block that it changed. The editor builds again on
//! each key, and its list asks for each item on the screen. When the item draws the block
//! itself, each key builds, lays out, and paints all the rows on the screen. A view entity
//! that GPUI did not notify, and that read nothing that changed, GPUI draws again from the last
//! frame with no work.
//! How: `BlockView` holds `BlockProps`, all that its row shows, and reads nothing other than
//! the theme. The editor makes the props of each item on the screen in each frame, and gives
//! them to the view only when they are different. GPUI draws again a view that changed while
//! it draws. Thus a key notifies the
//! view of the block of the caret, and the other rows stay as they are. A listener of the row
//! calls the editor through a weak handle, as in the other children of the editor.
//! A code block draws its text in parts of lines (`code_parts`), thus a key in a long code
//! block draws one part again.

use gpui_kit::{Div, EntityId, Stateful, WeakEntity};
use mind_editor::code::Language;

use super::{
    artifact::{ArtifactProps, mode_bar, page_body},
    block_drag::DraggedBlock,
    code_block::{BlockStyles, CodeColours},
    code_parts::{CodePart, code_parts},
    full_view::full_row,
    image::{PictureProps, picture_body},
    kinds::{KindStyle, divider},
    tabs::{TabsProps, tab_strip},
    text_layout::{BlockLayout, PlaceCell},
    text_runs::{InlineCode, styled_text},
    *,
};
use crate::{
    components::{
        OnClick, block_handle::block_handle, block_marker::block_marker, callout_box::callout_box,
        code_language::code_language,
    },
    theme::{
        BLOCK_INDENT, CODE_PADDING, CODE_PADDING_TOP, Palette, RADIUS_SMALL, SPACE_XS, code_fill,
    },
};

/// The hover group of the item of a block. The block handle shows while the pointer is on it.
pub(super) const BLOCK_GROUP: &str = "block-item";

/// The opacity of the blocks that a drag moves.
const DRAGGED_OPACITY: f32 = 0.4;

/// A value that the editor keeps in a cache and shares with the view. Two are equal when they
/// are the same entry of the cache, thus a compare does not walk the value.
pub(super) struct Shared<T>(pub Rc<T>);

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The text over the styles of a block: the marked text of macOS, or the selected text.
#[derive(Clone, PartialEq)]
pub(super) enum Over {
    /// The byte range that the input method of macOS still composes. It gets an underline.
    Marked(Range<usize>),
    /// The selected byte range. It gets the colour of the selection.
    Selected(Range<usize>),
}

/// All that the row of a block shows. The editor makes it for each block on the screen in each
/// frame, and a change of one field draws the row again.
#[derive(PartialEq)]
pub(super) struct BlockProps {
    /// The index of the block in the document.
    pub block: usize,
    /// The id of the block.
    pub id: BlockId,
    /// The text of the block.
    pub text: SharedString,
    /// The styles of the text.
    pub spans: Spans,
    /// The kind of the block.
    pub kind: BlockKind,
    /// The indent of the block.
    pub depth: u8,
    /// The number of a numbered item, or 0.
    pub number: usize,
    /// True while the menu of the block handle of this block is open.
    pub menu_open: bool,
    /// True while a drag of a block handle moves this block.
    pub dragged: bool,
    /// True when the block is in the block selection.
    pub selected: bool,
    /// The marked text or the selected text in this block.
    pub over: Option<Over>,
    /// The offset of the caret when it is in this block and shows, and true when it is at the
    /// end of the upper line of a soft wrap.
    pub caret: Option<(usize, bool)>,
    /// True while the pointer is on a link in this block that a click opens.
    pub hand: bool,
    /// The inline code and the description of the styles, when the block has styles.
    pub styles: Option<Shared<BlockStyles>>,
    /// The colours of a code block.
    pub code: Option<Shared<CodeColours>>,
    /// The names and the active tab of a tabs block.
    pub tabs: Option<TabsProps>,
    /// The picture of a picture block.
    pub picture: Option<PictureProps>,
    /// The mode, the height, and the web view of an HTML artifact.
    pub artifact: Option<ArtifactProps>,
    /// The size of a rem. A new zoom draws the row again.
    pub rem_size: Pixels,
}

/// The view of one block.
pub(super) struct BlockView {
    /// All that the row shows.
    props: BlockProps,
    /// The editor, which the listeners of the row call.
    editor: WeakEntity<EditorView>,
    /// The id of the editor, which a drag of the block handle carries.
    editor_id: EntityId,
    /// The keyboard focus of the editor, for the text input that the row of the caret
    /// registers.
    focus: FocusHandle,
    /// The text layout of the last render, or `None` for a divider.
    layout: Option<BlockLayout>,
    /// The text layouts of the blocks on the screen, by index, which the editor shares. A
    /// render puts the new layout in it, and the editor puts the layout of a row that GPUI
    /// draws from the last frame.
    layouts: Rc<RefCell<HashMap<usize, BlockLayout>>>,
    /// The place of the caret, which the editor shares. The row of the caret puts it there
    /// when it lays out.
    caret_place: PlaceCell,
    /// The views of the parts of the text of a code block, in the order of the text.
    parts: Vec<Entity<CodePart>>,
}

impl BlockView {
    /// Makes the view of a block with `props`, in the editor `editor` with the keyboard focus
    /// `focus`, the text layouts `layouts`, and the place of the caret `caret_place`.
    pub fn new(
        props: BlockProps,
        editor: WeakEntity<EditorView>,
        editor_id: EntityId,
        focus: FocusHandle,
        (layouts, caret_place): (Rc<RefCell<HashMap<usize, BlockLayout>>>, PlaceCell),
    ) -> Self {
        Self {
            props,
            editor,
            editor_id,
            focus,
            layout: None,
            layouts,
            caret_place,
            parts: Vec::new(),
        }
    }

    /// Gives the view `props`. The editor calls it while the list draws, thus GPUI draws the
    /// view again in the same frame, and a notify is not necessary. A notify while GPUI draws
    /// would also keep the view dirty, and the next frame would build the editor again.
    pub fn set_props(&mut self, props: BlockProps) {
        self.props = props;
    }

    /// The props of the view.
    pub fn props(&self) -> &BlockProps {
        &self.props
    }

    /// The text layout of the last render, or `None` for a divider.
    pub fn layout(&self) -> Option<&BlockLayout> {
        self.layout.as_ref()
    }

    /// A listener that calls `f` on the editor, when the editor is still open.
    fn on<E: 'static>(
        &self,
        f: impl Fn(&mut EditorView, &E, &mut Window, &mut Context<EditorView>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let editor = self.editor.clone();
        move |event, window, cx| {
            let _ = editor.update(cx, |editor, cx| f(editor, event, window, cx));
        }
    }

    /// A click callback that calls `f` on the editor.
    fn on_click(
        &self,
        f: impl Fn(&mut EditorView, &mut Window, &mut Context<EditorView>) + 'static,
    ) -> OnClick {
        let editor = self.editor.clone();
        Rc::new(move |window, cx| {
            let _ = editor.update(cx, |editor, cx| f(editor, window, cx));
        })
    }

    /// The highlight of `over`: an underline of `border` for the marked text, or `selection`,
    /// the colour of the selection, for the selected text. An empty selection has none.
    fn highlight(
        over: &Option<Over>,
        selection: Rgba,
        border: Pixels,
    ) -> Option<(Range<usize>, HighlightStyle)> {
        match over.clone()? {
            Over::Marked(range) => {
                let underline = UnderlineStyle {
                    thickness: border,
                    ..UnderlineStyle::default()
                };
                let style = HighlightStyle {
                    underline: Some(underline),
                    ..HighlightStyle::default()
                };
                Some((range, style))
            }
            Over::Selected(range) => (!range.is_empty()).then(|| {
                let style = HighlightStyle {
                    background_color: Some(selection.into()),
                    ..HighlightStyle::default()
                };
                (range, style)
            }),
        }
    }

    /// Gives `body`, the text of a code block, the fill and the padding of a code block, and
    /// the button of `shown`, its language. The code of an artifact gets the switch to its page
    /// in the place of the button.
    fn code_frame(&self, body: Div, shown: Option<Language>, theme: &Theme) -> Div {
        let (block, id) = (self.props.block, self.props.id);
        let palette = theme.palette();
        let top = match &self.props.artifact {
            Some(values) => div()
                .absolute()
                .top(SPACE_XS)
                .left(SPACE_XS)
                .right(SPACE_XS)
                .child(mode_bar(&self.editor, (block, id), false, values, theme))
                .into_any_element(),
            None => {
                let on_click = self.on_click(move |editor, window, cx| {
                    editor.open_language_menu(block, window, cx);
                });
                let name = shown.unwrap_or(Language::PlainText).name();
                let font = theme.fonts().ui;
                code_language(block, name, on_click, (palette, font)).into_any_element()
            }
        };
        body.relative()
            .bg(code_fill(theme.is_dark()))
            .rounded(RADIUS_SMALL)
            .px(CODE_PADDING)
            .pb(CODE_PADDING)
            .pt(CODE_PADDING_TOP)
            .child(top)
    }

    /// The marker of the block, such as its bullet, or `None` for a kind with no marker.
    fn marker(&self, palette: &Palette) -> Option<AnyElement> {
        let props = &self.props;
        let (block, kind) = (props.block, props.kind);
        // Only a to-do, a toggle, and a toggle heading get the callback, thus the other blocks
        // make no closure.
        let on_marker = match kind {
            BlockKind::Todo { .. } => {
                Some(self.on_click(move |editor, _, cx| editor.toggle_check(block, cx)))
            }
            BlockKind::Toggle { .. }
            | BlockKind::ToggleHeading1 { .. }
            | BlockKind::ToggleHeading2 { .. }
            | BlockKind::ToggleHeading3 { .. }
            | BlockKind::ToggleHeading4 { .. } => {
                Some(self.on_click(move |editor, _, cx| editor.toggle_open(block, cx)))
            }
            BlockKind::Paragraph
            | BlockKind::Heading1
            | BlockKind::Heading2
            | BlockKind::Heading3
            | BlockKind::Heading4
            | BlockKind::BulletItem
            | BlockKind::NumberedItem
            | BlockKind::Quote
            | BlockKind::Divider
            | BlockKind::Code { .. }
            | BlockKind::Callout { .. }
            | BlockKind::Tabs { .. }
            | BlockKind::Tab
            | BlockKind::Image(_)
            | BlockKind::Artifact(_) => None,
        };
        let line = KindStyle::of(kind).line;
        block_marker(
            block,
            kind,
            props.depth,
            props.number,
            line,
            palette,
            on_marker,
        )
    }

    /// The row up to the marker: the space of the depth and the block handle. An artifact in
    /// the full view gets the row of the full view.
    fn row(&self, palette: &Palette) -> Stateful<Div> {
        let props = &self.props;
        let (block, depth) = (props.block, props.depth);
        if props.artifact.as_ref().is_some_and(|values| values.full) {
            return full_row(block);
        }
        let style = KindStyle::of(props.kind);
        let on_add = self.on_click(move |editor, window, cx| editor.add_below(block, window, cx));
        let on_open = (!props.menu_open).then(|| {
            self.on_click(move |editor, window, cx| editor.open_block_menu(block, window, cx))
        });
        let drag = DraggedBlock {
            view: self.editor_id,
            block: props.id,
        };
        let handle = block_handle(
            block,
            style.line,
            BLOCK_GROUP.into(),
            on_add,
            on_open,
            drag,
            palette,
        );
        div()
            .id(("block", block as u64))
            .w_full()
            .flex()
            .when(props.selected, |this| {
                this.bg(palette.text_selection).rounded(RADIUS_SMALL)
            })
            .mt(style.top)
            .mb(style.bottom)
            .py(BLOCK_PADDING_Y)
            .px(BLOCK_PADDING_X)
            // As in Notion, the blocks that a drag moves are pale until the drop.
            .when(props.dragged, |this| this.opacity(DRAGGED_OPACITY))
            .child(div().flex_none().w(BLOCK_INDENT * f32::from(depth)))
            .child(handle)
    }
}

impl Render for BlockView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let row = self.row(palette);
        let props = &self.props;
        let (block, kind) = (props.block, props.kind);
        if !kind.has_text() {
            self.layout = None;
            self.parts.clear();
            // A divider, a tabs block, a picture, and the page of an artifact take no caret, thus
            // a click selects the block, and a drag from it selects more blocks. A tabs block
            // shows the names of its tabs.
            let at = (block, props.id);
            let body = match (&props.tabs, &props.picture, &props.artifact) {
                (Some(tabs), _, _) => tab_strip(&self.editor, block, tabs).into_any_element(),
                (None, Some(picture), _) => {
                    picture_body(&self.editor, self.editor_id, at, picture, palette)
                }
                (None, None, Some(page)) => {
                    page_body(&self.editor, self.editor_id, at, page, theme)
                }
                (None, None, None) => divider(palette),
            };
            return row
                .child(body)
                .on_mouse_down(
                    MouseButton::Left,
                    self.on(move |editor, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        editor.start_margin_drag(block, window, cx);
                        editor.select_blocks(BlockSelection::block(block), cx);
                    }),
                )
                .test_support()
                .aria_label(props.text.clone())
                .aria_selected(props.selected)
                .into_any_element();
        }
        let style = KindStyle::of(kind);
        let checked = kind == BlockKind::Todo { checked: true };
        let border = BORDER.to_pixels(window.rem_size());
        let over = Self::highlight(&props.over, palette.text_selection, border);
        let dark = theme.is_dark();
        // A code block has the colours of its language, with the selection over them, in
        // parts of lines.
        let (styled, layout, code) = match props.code.as_ref().map(|code| code.0.clone()) {
            Some(colours) => {
                let text = self.props.text.clone();
                let size = window.viewport_size();
                let (column, layout) = code_parts(
                    &mut self.parts,
                    &text,
                    &colours.tokens,
                    over,
                    dark,
                    size,
                    cx,
                );
                (column.into_any_element(), layout, Some(colours.shown))
            }
            None => {
                self.parts.clear();
                let none = InlineCode::default();
                let code = props.styles.as_ref().map_or(&none, |styles| &styles.0.code);
                let text = props.text.clone();
                let styled = styled_text(text, &props.spans, code, over, dark, border);
                let layout = BlockLayout::one(styled.layout().clone());
                (styled.into_any_element(), layout, None)
            }
        };
        // The parts above needed `cx`, thus the theme comes again.
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let props = &self.props;
        let caret = props.caret;
        let color = palette.content_primary;
        // `min_w_0` lets a long word wrap and not make the row wider.
        let body = style
            .apply(div().flex_1().min_w_0(), theme.fonts().heading)
            // As in Notion, a done to-do is grey and struck through.
            .when(checked, |this| {
                this.text_color(palette.content_tertiary).line_through()
            })
            .child(styled)
            .when(props.hand, |this| this.cursor_pointer())
            .when_some(code, |this, shown| self.code_frame(this, shown, theme))
            // The caret paints after the text has its layout of this frame.
            .when_some(caret, |this, (offset, upstream)| {
                let layout = layout.clone();
                let (editor, focus) = (self.editor.clone(), self.focus.clone());
                let caret_place = self.caret_place.clone();
                this.child(
                    canvas(
                        // The text before the canvas has its layout of this frame here, thus
                        // the editor can scroll the caret onto the screen after the list.
                        move |_, window, _| {
                            let top = caret_top(&layout, offset, upstream);
                            let width = CARET_WIDTH.to_pixels(window.rem_size());
                            let place = Bounds::new(top, size(width, layout.line_height()));
                            caret_place.set(Some(place));
                            place
                        },
                        move |bounds, place, window, cx| {
                            window.paint_quad(fill(place, color));
                            // GPUI does not paint the list into a scroll layer while the list
                            // holds the text input of the focus. In a layer, GPUI draws each
                            // row on the screen again at each key. The editor registers the
                            // same input after the list, and macOS uses the last one, thus this
                            // one changes only the layer.
                            if let Some(editor) = editor.upgrade() {
                                let input = ElementInputHandler::new(bounds, editor);
                                window.handle_input(&focus, input, cx);
                            }
                        },
                    )
                    .absolute()
                    .size_0(),
                )
            });
        let said = props
            .styles
            .as_ref()
            .and_then(|styles| styles.0.said.clone());
        let (text, selected) = (props.text.clone(), props.selected);
        // A callout draws its marker, the icon, and its text in its box.
        let marker = self.marker(palette);
        let row = match kind.colour() {
            Some(colour) => row.child(callout_box(block, colour, marker, body, dark)),
            None => row.children(marker).child(body),
        };
        let element = row
            .on_mouse_down(
                MouseButton::Left,
                self.on(move |editor, event: &MouseDownEvent, window, cx| {
                    // The space below the last block must not also get the click.
                    cx.stop_propagation();
                    editor.press_link(block, event, cx);
                    editor.click(block, event, window, cx);
                }),
            )
            .on_mouse_move(self.on(move |editor, event: &MouseMoveEvent, window, cx| {
                editor.hover_link(block, event.position, cx);
                // A drag of a block handle does not select text.
                let selects = editor.block_drag.is_none()
                    && editor.margin_drag.is_none()
                    && !cx.has_active_drag();
                if event.dragging() && selects && editor.focus.is_focused(window) {
                    editor.drag(block, event.position, cx);
                }
            }))
            .test_support()
            .aria_label(text)
            .when_some(said, |this, said| this.aria_description(said))
            .aria_selected(selected)
            .into_any_element();
        self.layouts.borrow_mut().insert(block, layout.clone());
        self.layout = Some(layout);
        element
    }
}
