//! What: This file is responsible for the start of the program `mind`. It runs one command, or the MCP
//! server.
//! Why: AI assistants such as Claude Code and Amp work with the notes through this program. The Mac app does
//! not need to be open, but it shows each change at once when it is.
//! How: `command` reads the arguments, `actions` does the work through the services of `mind-core`, and
//! this file prints the answer. An error goes to stderr, and the program then ends with the code 1.

mod actions;
mod author;
mod command;
mod mind;
mod server;

use std::{
    io::{self, Write as _},
    process::ExitCode,
};

use mind::{Failure, Mind, Result};

fn main() -> ExitCode {
    let matches = command::command().get_matches();
    let answer = match command::action(&matches) {
        Ok(Some((action, args))) => {
            run(action, args).map(|answer| match matches.get_flag("json") {
                true => answer.to_string(),
                false => actions::text(&answer),
            })
        }
        Ok(None) => match server::serve() {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error) => Err(Failure::new(error.to_string())),
        },
        Err(error) => Err(Failure::new(error.to_string())),
    };
    match answer {
        Ok(answer) => {
            // The reader can go before the end, as `head` does. That is no error.
            let _ = writeln!(io::stdout(), "{}", answer.trim_end_matches('\n'));
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "mind: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Does `action` for the assistant that runs this command.
fn run(
    action: &actions::Action,
    args: serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value> {
    // A command that the assistant stops ends with its process.
    action.run(&Mind::open(&author::of_shell(), &|| false)?, args)
}
