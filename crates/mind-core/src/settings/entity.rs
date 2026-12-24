//! What: This file is responsible for one setting of the app, as the database keeps it.
//! Why: the app writes it, and the `mind` command reads it.
//! How: plain texts. The app gives the allowed values, thus the core can refuse the others.

/// A setting of the app, such as `theme_mode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The name.
    pub name: String,
    /// The value now.
    pub value: String,
    /// The allowed values.
    pub choices: Vec<String>,
}
