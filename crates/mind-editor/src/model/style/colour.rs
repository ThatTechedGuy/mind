//! What: This file is responsible for the ten content colours of the design standard. They are for
//! the text and for a highlight.
//! Why: the colour menu, the database, and the views must use the same list, thus a new colour
//! is one new entry here.
//! How: `Colour` is an enum, and `Colour::ALL` lists each one, "default" first. Its code is
//! one byte for the database. The app gives each colour its values for light and dark.

/// One content colour. `Default` is no colour: the text keeps the colour of its block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Colour {
    /// No colour.
    #[default]
    Default,
    /// Gray.
    Gray,
    /// Brown.
    Brown,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
    /// Red.
    Red,
}

impl Colour {
    /// All the colours, in the order of the colour menu.
    pub const ALL: [Colour; 10] = [
        Colour::Default,
        Colour::Gray,
        Colour::Brown,
        Colour::Orange,
        Colour::Yellow,
        Colour::Green,
        Colour::Blue,
        Colour::Purple,
        Colour::Pink,
        Colour::Red,
    ];

    /// The name of the colour for a person, such as "red".
    pub fn name(self) -> &'static str {
        match self {
            Colour::Default => "default",
            Colour::Gray => "gray",
            Colour::Brown => "brown",
            Colour::Orange => "orange",
            Colour::Yellow => "yellow",
            Colour::Green => "green",
            Colour::Blue => "blue",
            Colour::Purple => "purple",
            Colour::Pink => "pink",
            Colour::Red => "red",
        }
    }

    /// The code that the database keeps. A released colour keeps its code.
    pub fn code(self) -> u8 {
        match self {
            Colour::Default => 0,
            Colour::Gray => 1,
            Colour::Brown => 2,
            Colour::Orange => 3,
            Colour::Yellow => 4,
            Colour::Green => 5,
            Colour::Blue => 6,
            Colour::Purple => 7,
            Colour::Pink => 8,
            Colour::Red => 9,
        }
    }

    /// The colour with this code, or `None` for a code of no colour.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|colour| colour.code() == code)
    }
}
