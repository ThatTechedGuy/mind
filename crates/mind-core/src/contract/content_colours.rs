//! The content colours of design standard section 1.4.

/// A colour for text, for the highlight behind text, and for a select option.
///
/// The `default` option of the design standard is the absence of a colour.
/// Thus it has no variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentColour {
    /// The colour `gray`.
    Gray,
    /// The colour `brown`.
    Brown,
    /// The colour `orange`.
    Orange,
    /// The colour `yellow`.
    Yellow,
    /// The colour `green`.
    Green,
    /// The colour `blue`.
    Blue,
    /// The colour `purple`.
    Purple,
    /// The colour `pink`.
    Pink,
    /// The colour `red`.
    Red,
}

impl ContentColour {
    /// Each content colour, in the order of the design standard.
    pub const ALL: [Self; 9] = [
        Self::Gray,
        Self::Brown,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Red,
    ];

    /// Returns the name of the colour in a vault file, for example `red`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Brown => "brown",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Red => "red",
        }
    }

    /// Returns the colour that has this name in a vault file.
    ///
    /// The function returns `None` for `default` and for each other text.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|colour| colour.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_colour_name_gives_its_colour() {
        for colour in ContentColour::ALL {
            assert_eq!(ContentColour::from_name(colour.name()), Some(colour));
        }
    }

    #[test]
    fn names_are_those_of_the_design_standard() {
        let names: Vec<&str> = ContentColour::ALL
            .iter()
            .map(|colour| colour.name())
            .collect();
        assert_eq!(
            names,
            [
                "gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red"
            ]
        );
    }

    #[test]
    fn default_and_unknown_names_give_no_colour() {
        assert_eq!(ContentColour::from_name("default"), None);
        assert_eq!(ContentColour::from_name("Red"), None);
        assert_eq!(ContentColour::from_name(""), None);
    }
}
