//! What: This file is responsible for the Sync tab of the settings. With sync off, the user picks the first
//! Mac or another Mac. The first Mac picks Amazon S3, Cloudflare R2, or another S3 storage, and has only the
//! fields of that storage. Another Mac has the field of a setup code. With sync on, it has the state of sync,
//! the storage, the setup code after Touch ID, and the button that turns sync off. The list of the changes
//! that met shows under the state, thus a click on the sync icon shows it at once.
//! Why: the user starts sync on the first Mac with an S3 bucket, and on each other Mac with the code. Without
//! the code nobody can read the bucket, thus the tab asks the user to keep it in a password manager.
//! How: a component. The settings own the fields, the work on its way, and its error, and give each click to
//! a callback. An error shows under the part that failed.

use gpui_kit::{
    AnyElement, App, Div, Entity, SharedString, TestSupportExt as _, Window,
    base::input::InputState,
    component::{
        Disableable as _, Icon, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
};
use mind_core::SyncState;

use crate::{
    components::{
        OnClick, OnPick,
        controls::{copy_field, destructive, field_box, segment},
        option_row::option_row,
        settings_tab::{setting_label, setting_row, settings_tab},
        sync_status::{SyncLook, sync_look},
    },
    theme::{
        CONTROL_HEIGHT, Palette, RED, ROW_HEIGHT, SPACE, SPACE_L, SPACE_XL, SPACE_XS, TEXT_SMALL,
        Theme,
    },
};

/// The advice under the setup code.
const KEEP_CODE: &str = "Keep this code in your password manager. Nobody can read the notes in the bucket \
                         without it, and there is no reset.";

/// A part of the tab that does work and can fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStep {
    /// Start sync on the first Mac.
    Start,
    /// Join with a setup code.
    Join,
    /// Show the setup code.
    ShowCode,
}

/// The kind of storage that the user picked. Each kind shows only the fields that it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageKind {
    /// Amazon S3: the region, the bucket, and the keys.
    AmazonS3,
    /// Cloudflare R2: the address of the bucket, and the keys.
    CloudflareR2,
    /// Another storage with the S3 API: the address, the region, the bucket, and the keys.
    Other,
}

impl StorageKind {
    /// The advice over the fields.
    fn hint(self) -> &'static str {
        match self {
            Self::AmazonS3 => "Use a bucket and an access key for only that bucket.",
            Self::CloudflareR2 => {
                "Copy the S3 API address from the settings of the bucket. Make an API token with \
                 Object Read & Write for only that bucket."
            }
            Self::Other => {
                "Any storage with the S3 API. Use a bucket and an access key for only that bucket."
            }
        }
    }
}

/// The fields of the storage, in the order that they show.
#[derive(Clone)]
pub struct StorageFields {
    /// The web address of another S3 storage.
    pub address: Entity<InputState>,
    /// The S3 API address of a bucket of Cloudflare R2, with the bucket at its end.
    pub r2_address: Entity<InputState>,
    /// The region of the bucket.
    pub region: Entity<InputState>,
    /// The name of the bucket.
    pub bucket: Entity<InputState>,
    /// The id of the access key.
    pub key_id: Entity<InputState>,
    /// The secret of the access key, as dots.
    pub secret: Entity<InputState>,
}

/// What the tab does on a click.
pub struct SyncCallbacks {
    /// "Turn on sync".
    pub on_start: OnClick,
    /// "Join".
    pub on_join: OnClick,
    /// "Try again".
    pub on_try_again: OnClick,
    /// "Show code".
    pub on_show_code: OnClick,
    /// "Hide code".
    pub on_hide_code: OnClick,
    /// "Turn off".
    pub on_turn_off: OnClick,
    /// Gives `true` for "Another Mac syncs already", and `false` for the first Mac.
    pub on_pick_join: OnPick<bool>,
    /// Gives the kind of storage that the user picked.
    pub on_pick_kind: OnPick<StorageKind>,
}

/// The Sync tab.
#[derive(IntoElement)]
pub struct SyncForm {
    /// The state of sync, or `None` while it is off.
    pub state: Option<SyncState>,
    /// The bucket and the address of the storage, while sync is on.
    pub place: Option<SharedString>,
    /// The kind of storage that the user picked.
    pub kind: StorageKind,
    /// The fields of the storage.
    pub storage: StorageFields,
    /// The field of the setup code of another Mac.
    pub join_code: Entity<InputState>,
    /// Whether the user picked "Another Mac syncs already".
    pub join: bool,
    /// The work on its way.
    pub busy: Option<SyncStep>,
    /// The last failure, and the part that failed.
    pub error: Option<(SyncStep, SharedString)>,
    /// The setup code, after a new start or after Touch ID.
    pub code: Option<SharedString>,
    /// What each button does.
    pub callbacks: SyncCallbacks,
    /// The list of the changes that met. It shows under the state while sync is on, and at the end while
    /// sync is off.
    pub met: Option<AnyElement>,
}

impl RenderOnce for SyncForm {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let tab = settings_tab("Sync", palette);
        let met = self.met.take();
        match self.state.clone() {
            None => tab.child(self.off(palette, cx)).children(met),
            Some(state) => tab.child(self.on(&state, met, palette, cx)),
        }
    }
}

impl SyncForm {
    /// The tab while sync is off: the pick of the first Mac or another Mac, and its form.
    fn off(&self, palette: &Palette, cx: &App) -> Div {
        let picks = [
            (
                false,
                "sync-first",
                "This is my first Mac",
                "Use your own S3 bucket.",
            ),
            (
                true,
                "sync-other",
                "Another Mac syncs already",
                "Use its setup code.",
            ),
        ];
        let picks = picks.map(|(join, id, label, hint)| {
            let on_pick = self.callbacks.on_pick_join.clone();
            let text = div()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(SPACE);
            let hint = div()
                .text_size(TEXT_SMALL)
                .text_color(palette.content_secondary)
                .child(hint);
            option_row(
                id,
                text.child(label).child(hint),
                false,
                self.join == join,
                palette,
            )
            .h_auto()
            .min_h(ROW_HEIGHT)
            .on_click(move |_, window, cx| on_pick(join, window, cx))
            .test_support()
            .aria_label(label)
            .aria_selected(self.join == join)
        });
        div()
            .child(
                div()
                    .pt(SPACE_XL)
                    .text_color(palette.content_secondary)
                    .child(
                        "Sync keeps your notes the same on your Macs, through your own S3 bucket. \
                         Mind encrypts the notes before they leave this Mac.",
                    ),
            )
            .child(div().pt(SPACE).children(picks))
            .child(match self.join {
                false => self.first(palette, cx),
                true => self.other(palette),
            })
    }

    /// The form of the first Mac: the kind of storage, and its fields.
    fn first(&self, palette: &Palette, cx: &App) -> Div {
        let storage = &self.storage;
        // Two fields in each row, thus the form fits in the panel with no scroll.
        let pair = |one: Div, other: Div| {
            div()
                .flex()
                .gap(SPACE_L)
                .child(one.flex_1().min_w_0())
                .child(other.flex_1().min_w_0())
        };
        let region_bucket = || {
            pair(
                field("Region", "sync-region", &storage.region, palette),
                field("Bucket", "sync-bucket", &storage.bucket, palette),
            )
        };
        let fields = match self.kind {
            StorageKind::AmazonS3 => div().child(region_bucket()),
            StorageKind::CloudflareR2 => div().child(field(
                "S3 API address",
                "sync-r2-address",
                &storage.r2_address,
                palette,
            )),
            StorageKind::Other => div()
                .child(field("Address", "sync-address", &storage.address, palette))
                .child(region_bucket()),
        };
        div()
            .child(setting_label("Your storage", self.kind.hint(), palette).pt(SPACE_L))
            .child(self.kinds(cx))
            .child(fields)
            .child(pair(
                field("Access key ID", "sync-key-id", &storage.key_id, palette),
                field("Secret access key", "sync-secret", &storage.secret, palette),
            ))
            .child(self.action(
                SyncStep::Start,
                &self.callbacks.on_start,
                "sync-start",
                "Turn on sync",
            ))
    }

    /// The buttons that pick the kind of storage. They wrap when the panel is narrow, such as at 150%.
    fn kinds(&self, cx: &App) -> Div {
        let buttons = [
            (StorageKind::AmazonS3, "storage-s3", "Amazon S3"),
            (StorageKind::CloudflareR2, "storage-r2", "Cloudflare R2"),
            (StorageKind::Other, "storage-custom", "Other"),
        ];
        let buttons = buttons.map(|(kind, id, label)| {
            let (picked, on_pick) = (self.kind == kind, self.callbacks.on_pick_kind.clone());
            Button::new(id)
                .small()
                .label(label)
                .custom(segment(picked, cx))
                .selected(picked)
                .on_click(move |_, window, cx| on_pick(kind, window, cx))
        });
        div()
            .pt(SPACE)
            .flex()
            .flex_wrap()
            .gap(SPACE_XS)
            .children(buttons)
    }

    /// The form of another Mac: the setup code.
    fn other(&self, palette: &Palette) -> Div {
        div()
            .child(
                setting_label(
                    "Join with the setup code",
                    "Copy it from Settings → Sync on a Mac that syncs.",
                    palette,
                )
                .pt(SPACE_L),
            )
            .child(field(
                "Setup code",
                "sync-join-code",
                &self.join_code,
                palette,
            ))
            .child(self.action(SyncStep::Join, &self.callbacks.on_join, "sync-join", "Join"))
    }

    /// The tab while sync is on, with the changes that met `met` under the state.
    fn on(&self, state: &SyncState, met: Option<AnyElement>, palette: &Palette, cx: &App) -> Div {
        let look = sync_look(state);
        let callbacks = &self.callbacks;
        let code_shown = self.code.is_some();
        let (on_code, code_label) = match code_shown {
            true => (callbacks.on_hide_code.clone(), "Hide code"),
            false => (callbacks.on_show_code.clone(), "Show code"),
        };
        let on_turn_off = callbacks.on_turn_off.clone();
        div()
            .child(self.state_row(&look, palette))
            .children(met)
            .children(
                self.place
                    .clone()
                    .map(|place| setting_row("Storage", place, palette, div())),
            )
            .child(setting_row(
                "Setup code",
                "Add another Mac with it. Mind asks for Touch ID or your password first.",
                palette,
                Button::new("sync-show-code")
                    .outline()
                    .small()
                    .label(code_label)
                    .loading(self.busy == Some(SyncStep::ShowCode))
                    .on_click(move |_, window, cx| on_code(window, cx)),
            ))
            .children(self.error_of(SyncStep::ShowCode))
            .children(self.code.as_ref().map(|code| self.code_box(code, palette)))
            .child(setting_row(
                "Turn off sync",
                "This Mac stops syncing. The notes stay on this Mac and in the bucket.",
                palette,
                Button::new("sync-turn-off")
                    .custom(destructive(cx))
                    .small()
                    .label("Turn off")
                    .on_click(move |_, window, cx| on_turn_off(window, cx)),
            ))
    }

    /// The icon and the words of the state, its reason, and "Try again" when it helps.
    fn state_row(&self, look: &SyncLook, palette: &Palette) -> impl IntoElement + use<> {
        let on_try_again = self.callbacks.on_try_again.clone();
        let colour = match look.stopped {
            true => RED,
            false => palette.content_primary,
        };
        let title = div()
            .flex()
            .items_center()
            .gap(SPACE)
            .text_color(colour)
            .child(Icon::new(look.icon))
            .child(look.title);
        let reason = look.reason.clone().map(|reason| {
            div()
                .id("sync-reason")
                .text_size(TEXT_SMALL)
                .text_color(palette.content_secondary)
                .child(reason.clone())
                .test_support()
                .aria_label(reason)
        });
        let again = look.reason.is_some().then(|| {
            Button::new("sync-try-again")
                .outline()
                .small()
                .label("Try again")
                .on_click(move |_, window, cx| on_try_again(window, cx))
        });
        div()
            .id("sync-state")
            .pt(SPACE_XL)
            .flex()
            .items_center()
            .justify_between()
            .gap(SPACE_L)
            .child(div().min_w_0().child(title).children(reason))
            .children(again.map(|again| div().flex_none().child(again)))
            .test_support()
            .aria_label(look.title)
    }

    /// The setup code with its copy button, and the advice to keep it.
    fn code_box(&self, code: &SharedString, palette: &Palette) -> Div {
        div()
            .pt(SPACE)
            .child(copy_field("sync-code", code, palette))
            .child(
                div()
                    .id("sync-keep-code")
                    .pt(SPACE_XS)
                    .text_size(TEXT_SMALL)
                    .text_color(palette.content_secondary)
                    .child(KEEP_CODE)
                    .test_support()
                    .aria_label(KEEP_CODE),
            )
    }

    /// The button of `step`, which waits while the step works, with the error of the step under it.
    fn action(
        &self,
        step: SyncStep,
        on_click: &OnClick,
        id: &'static str,
        label: &'static str,
    ) -> Div {
        let callback = on_click.clone();
        let busy = self.busy == Some(step);
        // The button is as wide as its label.
        div()
            .pt(SPACE_L)
            .flex()
            .flex_col()
            .items_start()
            .child(
                Button::new(id)
                    .primary()
                    .small()
                    .label(if busy { "Checking…" } else { label })
                    .loading(busy)
                    .disabled(self.busy.is_some())
                    .on_click(move |_, window, cx| callback(window, cx)),
            )
            .children(self.error_of(step))
    }

    /// The error of `step`, in red, when the last failure was in it.
    fn error_of(&self, step: SyncStep) -> Option<impl IntoElement + use<>> {
        let (_, text) = self.error.clone().filter(|(failed, _)| *failed == step)?;
        Some(
            div()
                .id("sync-error")
                .pt(SPACE_XS)
                .text_size(TEXT_SMALL)
                .text_color(RED)
                .child(text.clone())
                .test_support()
                .aria_label(text),
        )
    }
}

/// A field with its label over it.
fn field(
    label: &'static str,
    id: &'static str,
    input: &Entity<InputState>,
    palette: &Palette,
) -> Div {
    div()
        .pt(SPACE)
        .child(
            div()
                .text_size(TEXT_SMALL)
                .text_color(palette.content_secondary)
                .child(label),
        )
        .child(
            field_box(id, palette)
                .mt(SPACE_XS)
                .h(CONTROL_HEIGHT)
                .bg(palette.bg_base)
                .child(input.clone())
                .test_support()
                .aria_label(label),
        )
}
