//! What: This file is responsible for the types of an action: its name, its help, its parameters, and the
//! function that does it.
//! Why: `mind` gives each action as a command and as a tool of MCP. Both come from one value, thus they
//! cannot differ.
//! How: `table` has all the actions. Each other file has the functions of one part of Mind. A function
//! gets the notes and the checked arguments, and gives JSON. `text` gives the JSON as lines to read.

mod args;
mod blocks;
mod databases;
mod fields;
mod history;
mod pages;
mod pictures;
mod places;
mod question;
mod rows;
mod settings;
mod table;
mod text;
mod texts;
mod views;

use serde_json::{Map, Value};

use crate::mind::{Mind, Result};
use args::Args;
pub use table::ACTIONS;

/// The most times that an action starts again. Each time, another change was written, thus more is not usual.
const TRIES: usize = 100;

/// One thing that the user can do in Mind, for an assistant.
pub struct Action {
    /// The words of the command, such as "page rename". The tool has the name "page_rename".
    pub name: &'static str,
    /// What it does.
    pub help: &'static str,
    /// The parameters. The needed ones come first.
    pub params: &'static [Param],
    /// Whether it changes nothing, in the notes and on the disk.
    pub reads: bool,
    run: fn(&Mind, &Args) -> Result<Value>,
}

impl Action {
    /// Does the action with the arguments `given`. An action reads the notes and then writes them. When
    /// somebody else changed them between the two, nothing is written, and the action starts again. It also
    /// starts again after a yes of the user.
    pub fn run(&self, mind: &Mind, given: Map<String, Value>) -> Result<Value> {
        let args = Args::new(self, given)?;
        let mut tries = 0..TRIES;
        loop {
            match (self.run)(mind, &args) {
                Err(failure) if failure.again && tries.next().is_some() => {}
                answer => return answer,
            }
        }
    }

    /// The name of the tool of MCP.
    pub fn tool(&self) -> String {
        self.name.replace(' ', "_")
    }
}

/// A parameter of an action.
pub struct Param {
    /// The name.
    pub name: &'static str,
    /// What it is.
    pub help: &'static str,
    /// The type of its value.
    pub kind: Kind,
    /// Whether the action does not work without it.
    pub needed: bool,
}

/// The type of the value of a parameter.
#[derive(Clone, Copy)]
pub enum Kind {
    /// One text, such as an id or a title.
    Text,
    /// A text of many lines. In Terminal, `-` reads it from stdin.
    Markdown,
    /// One of these words.
    OneOf(&'static [&'static str]),
    /// A number of things.
    Count,
    /// Yes or no.
    Flag,
    /// A list of texts.
    Texts,
    /// A text for each name.
    Values,
}

impl Kind {
    /// The value that fits, for the message of an error.
    fn wanted(self) -> String {
        match self {
            Self::Text | Self::Markdown => "a text".to_owned(),
            Self::OneOf(words) => format!("one of: {}", words.join(", ")),
            Self::Count => "a number, 0 or more".to_owned(),
            Self::Flag => "true or false".to_owned(),
            Self::Texts => "a list of texts".to_owned(),
            Self::Values => "an object with a text for each name".to_owned(),
        }
    }
}

pub use text::text;
