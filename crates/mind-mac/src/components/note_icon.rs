//! What: This file is responsible for the icon of a note as the app draws it. The icon is an emoji,
//! or a line icon of the app's own set.
//! Why: as in Notion, the user can give a note an emoji or an icon in the style of the rest of
//! the app. The rows of the sidebar and the rename popover draw it.
//! How: the database keeps the icon as text. An emoji is the emoji itself. A line icon is
//! `icon:` and the file name of its SVG, such as `icon:rocket`, thus the database needs no
//! other column and an emoji can never look like a line icon. A line icon takes the text
//! colour of the element around it, as the other icons of the app do.

use gpui_kit::{App, Rems, SharedString, Window, assets::IconName, div, prelude::*, svg};

/// The start of the stored value of a line icon.
const LINE_ICON: &str = "icon:";

/// The line icons of the icon picker, in groups, ten in each line. Each one must also be in
/// `icon_assets!` or in the default set of GPUI Kit, else it draws as an empty box.
pub const LINE_ICONS: &[(&str, &[IconName])] = {
    use IconName::*;
    &[
        (
            "Notes",
            &[
                FileText,
                Notebook,
                NotebookPen,
                Book,
                BookOpen,
                Bookmark,
                ClipboardList,
                ListTodo,
                SquareCheckBig,
                StickyNote,
                Newspaper,
                Archive,
                Folder,
                Inbox,
                Mail,
                Pencil,
                PenTool,
                Quote,
                Paperclip,
                ReceiptText,
            ],
        ),
        (
            "Work",
            &[
                Briefcase,
                Building2,
                Calendar,
                CalendarDays,
                Clock,
                ChartLine,
                ChartPie,
                ChartBar,
                Presentation,
                Target,
                Flag,
                Trophy,
                Award,
                Kanban,
                LayoutDashboard,
                Layers,
                Wallet,
                Banknote,
                Scale,
                Landmark,
            ],
        ),
        (
            "Tech",
            &[
                Code, Terminal, Database, Server, Cpu, Laptop, Smartphone, Tv, Headphones, Mic,
                Camera, Image, Film, Printer, Wrench, Hammer, Bug, GitBranch, Github, Atom,
            ],
        ),
        (
            "Life",
            &[
                House,
                Heart,
                Star,
                User,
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
                Palette,
            ],
        ),
        (
            "Travel and nature",
            &[
                Plane, Car, Bike, Bus, TrainFront, Ship, MapPin, Globe, Compass, Tent, Mountain,
                Sun, Moon, Cloud, CloudRain, Snowflake, Umbrella, Flame, Leaf, Trees,
            ],
        ),
        (
            "Symbols",
            &[
                Check,
                X,
                Plus,
                Circle,
                Square,
                Triangle,
                Hexagon,
                Sparkles,
                Zap,
                Bell,
                MessageCircle,
                Link,
                Hash,
                AtSign,
                Info,
                CircleAlert,
                Lightbulb,
                Key,
                Lock,
                Rocket,
            ],
        ),
    ]
};

/// The stored value of the line icon `icon`, such as `icon:rocket`.
pub fn line_icon_value(icon: IconName) -> String {
    let path = icon.path();
    // Each path is `icons/<name>.svg`.
    let name = path
        .strip_prefix("icons/")
        .and_then(|path| path.strip_suffix(".svg"))
        .unwrap_or(&path);
    format!("{LINE_ICON}{name}")
}

/// The icon of a note, `size` wide and high, from its stored value.
#[derive(IntoElement)]
pub struct NoteIcon {
    value: SharedString,
    size: Rems,
}

impl NoteIcon {
    /// The icon with the stored value `value`, an emoji or a line icon.
    pub fn new(value: impl Into<SharedString>, size: Rems) -> Self {
        Self {
            value: value.into(),
            size,
        }
    }
}

impl RenderOnce for NoteIcon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        match self.value.strip_prefix(LINE_ICON) {
            Some(name) => svg()
                .path(SharedString::from(format!("icons/{name}.svg")))
                .flex_none()
                .size(self.size)
                .text_color(window.text_style().color)
                .into_any_element(),
            None => div()
                .text_size(self.size)
                .line_height(self.size)
                .child(self.value)
                .into_any_element(),
        }
    }
}
