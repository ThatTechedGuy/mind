//! What: the parts of a code block in the editor: the colours of its text, its frame, and the
//! menu of its language.
//! Why: a code block shows its text in the colours of its language, as in Notion. Typing must
//! stay fast, also in a long page with many code blocks.
//! How: `mind_editor::code` gives the language and the tokens. The view keeps them for each
//! code block, with the text and the picked language that they come from. A frame scans again
//! only a block whose text or language changed, thus a key scans one block, and a scroll scans
//! none. The inline code and the description of the styles of a block are kept in the same way, with
//! its text and its styles. An op that removes a block makes the view forget its entries. The
//! theme gives each kind of token its colour in light and in dark. The button of the
//! language opens a menu with "Auto-detect" and each language. A pick is a change of the kind
//! of the block, thus ⌘Z takes it back, and the database keeps it.

use gpui_kit::{
    ClickEvent, Div,
    component::menu::{PopupMenu, PopupMenuItem},
};
use mind_editor::{
    Block,
    code::{Language, Token, detect, highlight},
};

use super::{
    text_runs::{InlineCode, describe, inline_code},
    *,
};
use crate::{
    components::{OnClick, code_language::code_language},
    theme::{CODE_PADDING, CODE_PADDING_TOP, MENU_WIDTH, RADIUS_SMALL, code_fill, token_colour},
};

/// The colours of one code block, and the text and the picked language that they come from.
pub(super) struct CodeColours {
    /// The text that the tokens come from.
    text: String,
    /// The language that the user picked, or `None` for the language that the text looks like.
    picked: Option<Language>,
    /// The language of the colours: the picked one, or else the one that the text looks like.
    shown: Option<Language>,
    /// The coloured pieces of the text.
    tokens: Vec<Token>,
}

/// What a frame needs from the styles of one block: the colours of its inline code and its
/// description, and the text and the styles that they come from.
pub(super) struct BlockStyles {
    /// The text that the colours and the description come from.
    text: String,
    /// The styles that the colours and the description come from.
    spans: Spans,
    /// The coloured pieces of the inline code.
    pub(super) code: InlineCode,
    /// The styles in words, for VoiceOver.
    pub(super) said: Option<SharedString>,
}

impl EditorView {
    /// The colours of the inline code and the description of `block`, or `None` when it has no
    /// styles. A frame builds them again only when the text or the styles changed.
    pub(super) fn block_styles(&self, block: &Block) -> Option<Rc<BlockStyles>> {
        let (text, spans) = (block.text(), block.spans());
        if spans.is_empty() {
            return None;
        }
        let mut cache = self.styles.borrow_mut();
        let fresh = cache
            .get(&block.id())
            .is_some_and(|styles| styles.text == text && styles.spans == *spans);
        if !fresh {
            let styles = BlockStyles {
                text: text.to_owned(),
                spans: spans.clone(),
                code: inline_code(text, spans),
                said: describe(text, spans),
            };
            cache.insert(block.id(), Rc::new(styles));
        }
        Some(cache[&block.id()].clone())
    }

    /// Forgets the colours and the styles of the blocks `ids`, which an op removed.
    pub(super) fn forget_blocks(&self, ids: impl Iterator<Item = BlockId>) {
        let (mut code, mut styles) = (self.code.borrow_mut(), self.styles.borrow_mut());
        for id in ids {
            code.remove(&id);
            styles.remove(&id);
        }
    }

    /// The language that code block `block` shows, and the colours of its text on a dark page
    /// when `dark` is true. `picked` is the language of its kind.
    pub(super) fn code_colours(
        &self,
        block: &Block,
        picked: Option<Language>,
        dark: bool,
    ) -> (Option<Language>, Vec<(Range<usize>, HighlightStyle)>) {
        let mut cache = self.code.borrow_mut();
        let text = block.text();
        let fresh = cache
            .get(&block.id())
            .is_some_and(|colours| colours.picked == picked && colours.text == text);
        if !fresh {
            let shown = picked.or_else(|| detect(text));
            let tokens = shown.map_or_else(Vec::new, |language| highlight(text, language));
            let colours = CodeColours {
                text: text.to_owned(),
                picked,
                shown,
                tokens,
            };
            cache.insert(block.id(), colours);
        }
        let colours = &cache[&block.id()];
        let highlights = colours
            .tokens
            .iter()
            .map(|token| {
                let style = HighlightStyle {
                    color: Some(token_colour(token.kind, dark).into()),
                    ..HighlightStyle::default()
                };
                (token.range.clone(), style)
            })
            .collect();
        (colours.shown, highlights)
    }

    /// Gives `body`, the text of code block `block`, the fill and the padding of a code block,
    /// and the button of `shown`, its language.
    pub(super) fn code_frame(
        &self,
        block: usize,
        body: Div,
        shown: Option<Language>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::global(cx);
        let view = cx.weak_entity();
        let on_click: OnClick = Rc::new(move |window, cx| {
            let _ = view.update(cx, |view, cx| view.open_language_menu(block, window, cx));
        });
        let name = shown.unwrap_or(Language::PlainText).name();
        body.relative()
            .bg(code_fill(theme.is_dark()))
            .rounded(RADIUS_SMALL)
            .px(CODE_PADDING)
            .pb(CODE_PADDING)
            .pt(CODE_PADDING_TOP)
            .child(code_language(block, name, on_click, theme.palette()))
    }

    /// Opens the menu of the languages of code block `block` at the pointer.
    fn open_language_menu(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        let data = &self.note.read(cx).document().blocks()[block];
        let BlockKind::Code { language: picked } = data.kind() else {
            return;
        };
        let id = data.id();
        let view = cx.weak_entity();
        self.open_menu(
            id,
            move |menu, _, cx| {
                let pick = move |language| {
                    let view = view.clone();
                    move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                        let _ = view.update(cx, |view, cx| {
                            view.pick_language(id, language, window, cx);
                        });
                    }
                };
                let menu = menu.min_w(Theme::global(cx).to_px(MENU_WIDTH)).item(
                    PopupMenuItem::new("Auto-detect")
                        .checked(picked.is_none())
                        .on_click(pick(None)),
                );
                Language::ALL
                    .into_iter()
                    .fold(menu, |menu: PopupMenu, language| {
                        menu.item(
                            PopupMenuItem::new(language.name())
                                .checked(picked == Some(language))
                                .on_click(pick(Some(language))),
                        )
                    })
            },
            window,
            cx,
        );
    }

    /// Gives code block `id` the language `language`, or the language of its text for `None`,
    /// and gives the focus back to the text.
    fn pick_language(
        &mut self,
        id: BlockId,
        language: Option<Language>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.block_menu = None;
        window.focus(&self.focus, cx);
        let document = self.note.read(cx).document();
        let Some(block) = document.index_of(id) else {
            return;
        };
        let kind = BlockKind::Code { language };
        if document.blocks()[block].kind() != kind {
            self.set_kind(block, kind, cx);
        }
    }
}
