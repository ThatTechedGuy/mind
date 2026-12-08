//! What: the components: parts of the window that draw only what they get, as props.
//! Why: a component has no state and calls no service, thus it is easy to read and to change.
//! A container gives it the data and the callbacks.
//! How: each one is a `RenderOnce` type, or a function that returns elements. A component
//! calls back into its container with an `OnClick`, or an `OnTab` for one tab of a row.

#[cfg(feature = "frame-meter")]
pub mod frame_meter_switch;
pub mod note_icon;
pub mod page_bar;
pub mod page_row;
pub mod profile_form;
pub mod settings_tab;
pub mod tab_bar;
pub mod theme_cards;

use std::rc::Rc;

use gpui_kit::{App, Window};

/// A callback for a click in a component. The container makes it from a weak handle to itself,
/// thus the component does not keep the container alive.
pub type OnClick = Rc<dyn Fn(&mut Window, &mut App)>;
