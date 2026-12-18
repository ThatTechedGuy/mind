//! What: This file is responsible for the values of a picture block: the id of its file, its width
//! on the page, and its shape.
//! Why: the row of a picture must have its height before the file loads, or the page jumps when
//! the picture comes. Thus the kind keeps the size of the picture in pixels. A new width is a new
//! kind, thus it is one `SetKinds` op, and ⌘Z takes it back.
//! How: one small `Copy` struct. `width` is in pixels at 100% zoom, and 0 means the width of the
//! file. `shown_width` and `ratio` give the size on the page with the shape of the file.

use crate::AssetId;

/// The values of a picture block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Picture {
    /// The file of the picture. `None` for an empty picture block, which shows "Add an image".
    pub asset: Option<AssetId>,
    /// The width on the page, in pixels at 100% zoom. 0 means the width of the file.
    pub width: u16,
    /// The width and the height of the file, in pixels. (0, 0) for an empty picture block.
    pub size: (u32, u32),
}

impl Picture {
    /// The smallest width that a drag of the edge gives, in pixels at 100% zoom.
    pub const MIN_WIDTH: u16 = 48;

    /// An empty picture block, with no file.
    pub const EMPTY: Self = Self {
        asset: None,
        width: 0,
        size: (0, 0),
    };

    /// The picture of file `asset`, which is `size` pixels, at the width of the file.
    pub fn new(asset: AssetId, size: (u32, u32)) -> Self {
        Self {
            asset: Some(asset),
            width: 0,
            size,
        }
    }

    /// The width on the page, in pixels at 100% zoom: `width`, or the width of the file when
    /// `width` is 0. The view makes it smaller when the text column is narrower.
    pub fn shown_width(self) -> u32 {
        match self.width {
            0 => self.size.0,
            width => u32::from(width),
        }
    }

    /// The width of the file divided by its height, which gives the height of the row before
    /// the file loads. `None` for an empty picture block.
    pub fn ratio(self) -> Option<f32> {
        match self.size {
            (0, _) | (_, 0) => None,
            (w, h) => Some(w as f32 / h as f32),
        }
    }

    /// This picture with the width `width` in pixels at 100% zoom, at least `MIN_WIDTH`.
    pub fn with_width(self, width: f32) -> Self {
        let width = width
            .round()
            .clamp(f32::from(Self::MIN_WIDTH), f32::from(u16::MAX));
        Self {
            width: width as u16,
            ..self
        }
    }
}
