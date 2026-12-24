//! What: This file is responsible for the icons inside the program file.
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
        FilePlus,
        Lock,
        Trash,
        Undo2,
        PenLine,
        SquareArrowOutUpRight,
        AppWindowMac,
        ArrowUpDown,
        ChevronsRight,
        Maximize2,
        Minimize2,
        ListFilter,
        Clock,
        LibraryBig,
        FaceSlightlySmiling,
        GripVertical,
        // The table menu and the column handle.
        GripHorizontal,
        Eraser,
        PanelTop,
        ArrowDownAZ,
        ArrowDownZA,
        MoveHorizontal,
        // The kinds of the fields of a database, and the table view.
        TextAlignStart,
        CircleChevronDown,
        List,
        SquareCheck,
        ArrowUpRight,
        Table,
        // The buttons of the format toolbar.
        Bold,
        Italic,
        Underline,
        Strikethrough,
        // The line icons of the icon picker that are not in the default set.
        Notebook,
        NotebookPen,
        Book,
        Bookmark,
        ClipboardList,
        ListTodo,
        SquareCheckBig,
        StickyNote,
        Newspaper,
        Archive,
        Mail,
        Pencil,
        PenTool,
        Quote,
        Paperclip,
        ReceiptText,
        Briefcase,
        CalendarDays,
        ChartLine,
        ChartBar,
        Presentation,
        Target,
        Flag,
        Trophy,
        Award,
        Kanban,
        Layers,
        Wallet,
        Banknote,
        Scale,
        Landmark,
        Code,
        Terminal,
        Database,
        Server,
        Laptop,
        Smartphone,
        Tv,
        Headphones,
        Camera,
        Image,
        Film,
        Printer,
        Wrench,
        Hammer,
        Bug,
        GitBranch,
        Atom,
        House,
        Users,
        Baby,
        GraduationCap,
        Dumbbell,
        Pill,
        Stethoscope,
        ShoppingCart,
        Gift,
        Coffee,
        Utensils,
        Pizza,
        Cake,
        Wine,
        Music,
        Gamepad2,
        Plane,
        Car,
        Bike,
        Bus,
        TrainFront,
        Ship,
        MapPin,
        Compass,
        Tent,
        Mountain,
        Cloud,
        CloudRain,
        Snowflake,
        Umbrella,
        Flame,
        Leaf,
        Trees,
        X,
        Circle,
        Triangle,
        Hexagon,
        Sparkles,
        Zap,
        MessageCircle,
        Link,
        Hash,
        AtSign,
        Lightbulb,
        Key,
        Rocket,
        // The tab and the states of sync.
        Cloud,
        CloudCheck,
        CloudSync,
        CloudOff,
        CloudAlert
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{
        database_table::kind_icon, format_toolbar::look, note_icon::LINE_ICONS,
    };
    use gpui_kit::assets::IconName;
    use mind_core::FieldKind;
    use mind_editor::Mark;

    /// Each icon of the icon picker, the format toolbar, the table menu, the page tree, and the
    /// databases loads.
    /// An icon that is not in `icon_assets!` or in the default set draws as an empty box, and no
    /// other check finds it.
    #[test]
    fn each_icon_of_the_picker_and_the_toolbar_loads() {
        let picker = LINE_ICONS
            .iter()
            .flat_map(|&(_, icons)| icons.iter().copied());
        let toolbar = Mark::ALL.into_iter().map(|mark| look(mark).0);
        let buttons = [
            IconName::Link,
            IconName::Palette,
            IconName::GripHorizontal,
            IconName::Eraser,
            IconName::PanelTop,
            IconName::PanelLeft,
            IconName::ArrowDownAZ,
            IconName::ArrowDownZA,
            IconName::MoveHorizontal,
            IconName::ArrowLeft,
            IconName::ArrowRight,
            IconName::FilePlus,
            IconName::Plus,
            IconName::ChevronRight,
            IconName::Table,
            IconName::Kanban,
            IconName::Database,
            IconName::ArrowUpRight,
            IconName::Cloud,
            IconName::CloudCheck,
            IconName::CloudSync,
            IconName::CloudOff,
            IconName::CloudAlert,
        ];
        let kinds = [FieldKind::Title]
            .into_iter()
            .chain(FieldKind::SIMPLE)
            .map(kind_icon);
        for icon in picker.chain(toolbar).chain(buttons).chain(kinds) {
            let path = icon.path();
            assert!(
                matches!(Assets.load(&path), Ok(Some(_))),
                "{path} is not in the app"
            );
        }
    }
}
