//! What: This file is responsible for the values of an HTML artifact: its mode, code or page, its
//! internet switch, and the height of its page.
//! Why: the mode, the switch, and the height are in the kind of the block, as the open state of a
//! toggle is. Thus each change is one `SetKinds` op: the database keeps it, each view of the note
//! shows it, and ⌘Z takes it back.
//! How: one small `Copy` struct. `height` is in pixels at 100% zoom, thus ⌘+ and ⌘− zoom it as
//! they zoom the text. `with_height` keeps a height from a drag in its limits.

/// The values of an HTML artifact block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Artifact {
    /// True when the block shows the live page. False when it shows the HTML as code.
    pub page: bool,
    /// True when the page can load from the internet and open links. A new artifact has it
    /// off (decision 6 of Slice 4).
    pub internet: bool,
    /// The height of the page, in pixels at 100% zoom.
    pub height: u16,
}

impl Default for Artifact {
    fn default() -> Self {
        Self::NEW
    }
}

impl Artifact {
    /// The smallest height that a drag of the bottom edge gives, in pixels at 100% zoom.
    pub const MIN_HEIGHT: u16 = 80;

    /// A new artifact: it shows its code, thus the user can type the HTML. It has no internet
    /// (decision 6 of Slice 4), and its page is 400 pixels high (decision 7 of Slice 4).
    pub const NEW: Self = Self {
        page: false,
        internet: false,
        height: 400,
    };

    /// This artifact with the height `height` in pixels at 100% zoom, at least `MIN_HEIGHT`.
    pub fn with_height(self, height: f32) -> Self {
        let height = height
            .round()
            .clamp(f32::from(Self::MIN_HEIGHT), f32::from(u16::MAX));
        Self {
            height: height as u16,
            ..self
        }
    }
}
