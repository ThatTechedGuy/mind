//! What: the icons inside the program file.
//! Why: the default icons of GPUI Kit do not have some icons of the app, such as the pen of the
//! "Create page" row and the lock of a private note. The full icon set has them, but it adds
//! 7 MB to the program.
//! How: `icon_assets!` puts only the icons in its list into the program. `Assets` looks there
//! first, and then in the default icons of GPUI Kit.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

// Add the name of an icon here when the app uses one that is not in the default set.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        SquarePen,
        Lock,
        Trash,
        PenLine,
        SquareArrowOutUpRight,
        AppWindowMac,
        ArrowUpDown,
        ChevronsRight,
        Maximize2,
        ListFilter,
        Clock,
        LibraryBig
    ]
);

/// The icons of the app: the extra icons and the default icons of GPUI Kit.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // The default icons give an error for a path they do not have, thus the extra icons
        // come first.
        match ExtraIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        Ok(paths)
    }
}
