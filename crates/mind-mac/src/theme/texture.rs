//! What: the textures that a theme can draw over its backgrounds, such as paper grain.
//! Why: a theme can feel like a material, not only a set of flat colours.
//! How: one variant for each texture. No theme has a texture yet, thus the enum is empty, and
//! `Option<Texture>` of a theme is always `None`.

/// A texture over the backgrounds of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {}
