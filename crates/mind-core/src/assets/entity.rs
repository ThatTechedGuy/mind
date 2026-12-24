//! What: This file is responsible for the types of a file of a page: its format, and the facts
//! that the apps need when they add one.
//! Why: Mind keeps only pictures that each Mac and each iPhone can show, and of a size that the
//! database can keep (decision 4 of Slice 4).
//! How: `AssetFormat` has the four formats with their database codes. A code never changes
//! after a release. `Asset` is the result of an add: the id, the format, and the size in pixels,
//! which the picture block keeps.

use mind_editor::AssetId;

/// The largest file that Mind keeps: 20 MB.
pub const MAX_ASSET_BYTES: usize = 20 * 1024 * 1024;

/// The format of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetFormat {
    /// A PNG picture.
    Png,
    /// A JPEG picture.
    Jpeg,
    /// A GIF picture, which can move.
    Gif,
    /// A WebP picture.
    Webp,
}

impl AssetFormat {
    /// The usual end of the name of a file with this format.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    /// The number that the database keeps for this format.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Png => 0,
            Self::Jpeg => 1,
            Self::Gif => 2,
            Self::Webp => 3,
        }
    }

    /// The format with this code, or `None` for a code that this version does not know.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Png,
            1 => Self::Jpeg,
            2 => Self::Gif,
            3 => Self::Webp,
            _ => return None,
        })
    }
}

/// A file that the database keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asset {
    /// The id of the file.
    pub id: AssetId,
    /// The format of the picture.
    pub format: AssetFormat,
    /// The width and the height of the picture, in pixels.
    pub size: (u32, u32),
}
