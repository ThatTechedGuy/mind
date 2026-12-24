//! What: This file is responsible for the name of the assistant that uses `mind`.
//! Why: the user sees this name on each change, in the page history, and in the questions.
//! How: an MCP client tells its name when it starts. For a command of Terminal, the environment tells which
//! assistant runs the shell. The name is only for the user: it gives no access.

use std::env;

use rmcp::model::Implementation;

/// The assistants that Mind knows: the start of the name of the MCP client, the variable that is set in the
/// shell with the start of its value, and the name to show.
const KNOWN: [(&str, (&str, &str), &str); 2] = [
    ("claude-code", ("CLAUDECODE", ""), "Claude Code"),
    ("amp", ("AGENT", "amp"), "Amp"),
];

/// The longest name to show.
const LONGEST: usize = 40;

/// The name of the MCP client `client`.
pub fn of_client(client: Option<Implementation>) -> String {
    let Some(client) = client else {
        return "An assistant".to_owned();
    };
    let name = client.name.to_lowercase();
    if let Some((_, _, known)) = KNOWN.iter().find(|(start, _, _)| name.starts_with(start)) {
        return (*known).to_owned();
    }
    let name = client.title.unwrap_or(client.name);
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.is_empty() {
        true => "An assistant".to_owned(),
        false => name.chars().take(LONGEST).collect(),
    }
}

/// The name of the assistant that runs this command.
pub fn of_shell() -> String {
    let known = KNOWN.iter().find(|(_, (variable, start), _)| {
        env::var(variable).is_ok_and(|value| value.starts_with(start))
    });
    known
        .map_or("The mind command", |(_, _, name)| name)
        .to_owned()
}
