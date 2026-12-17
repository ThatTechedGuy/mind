//! What: This file is responsible for the marks of text, such as bold, and a set of marks.
//! Why: the toolbar, the shortcuts, the database, and the views must use the same list of
//! marks, thus a new mark is one new entry here.
//! How: `Mark` is an enum, and `Mark::ALL` lists each one. `Marks` keeps a set of marks as
//! bits in one byte, thus a style is small and needs no allocation.

/// One mark of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Underlined text.
    Underline,
    /// Struck-through text.
    Strikethrough,
    /// Inline code: a monospace font with a fill.
    Code,
}

impl Mark {
    /// All the marks, in the order of the toolbar.
    pub const ALL: [Mark; 5] = [
        Mark::Bold,
        Mark::Italic,
        Mark::Underline,
        Mark::Strikethrough,
        Mark::Code,
    ];

    /// The name of the mark for a person, such as "bold".
    pub fn name(self) -> &'static str {
        match self {
            Mark::Bold => "bold",
            Mark::Italic => "italic",
            Mark::Underline => "underline",
            Mark::Strikethrough => "strikethrough",
            Mark::Code => "code",
        }
    }

    /// The bit of the mark in `Marks`. The database keeps these bits, thus a released mark
    /// keeps its bit.
    fn bit(self) -> u8 {
        match self {
            Mark::Bold => 1,
            Mark::Italic => 1 << 1,
            Mark::Underline => 1 << 2,
            Mark::Strikethrough => 1 << 3,
            Mark::Code => 1 << 4,
        }
    }
}

/// A set of marks, in one byte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Marks(u8);

impl Marks {
    /// True when the set has `mark`.
    pub fn contains(self, mark: Mark) -> bool {
        self.0 & mark.bit() != 0
    }

    /// The set with `mark` added.
    pub fn with(self, mark: Mark) -> Self {
        Self(self.0 | mark.bit())
    }

    /// The set with `mark` removed.
    pub fn without(self, mark: Mark) -> Self {
        Self(self.0 & !mark.bit())
    }

    /// The byte that the database keeps.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// The set from the byte of the database, or `None` when it has a bit of no mark.
    pub fn from_bits(bits: u8) -> Option<Self> {
        let known = Mark::ALL.iter().fold(0, |all, mark| all | mark.bit());
        (bits & !known == 0).then_some(Self(bits))
    }

    /// The marks of the set, in the order of `Mark::ALL`.
    pub fn iter(self) -> impl Iterator<Item = Mark> {
        Mark::ALL
            .into_iter()
            .filter(move |mark| self.contains(*mark))
    }
}
