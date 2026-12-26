//! What: This file is responsible for the commands of Terminal. It makes them from the table of the actions,
//! and reads the arguments of a command.
//! Why: an assistant with a shell finds each action with `mind --help`, and a script gets JSON.
//! How: the first word of an action is a group, such as `page`, and the second one is a command in it. A
//! needed parameter has a place, and the others have a name, as `--inside`. The arguments become the same
//! JSON object that a tool of MCP gets, thus one check is enough for both.

use std::io::{self, Read as _};

use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use serde_json::{Map, Value};

use crate::actions::{ACTIONS, Action, Kind, Param};

/// The name of the command that starts the MCP server.
pub const MCP: &str = "mcp";

/// The version of Mind. The release build gives it in `MIND_VERSION`, from the tag. Other builds have the
/// version of the crate.
pub const VERSION: &str = match option_env!("MIND_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// The groups of the commands and what they are for.
const GROUPS: &[(&str, &str)] = &[
    ("page", "Pages and their text"),
    ("trash", "The pages in the Trash"),
    ("block", "The blocks of a page"),
    ("link", "The links between pages"),
    ("favourite", "The favourites in the sidebar"),
    ("history", "The old versions of a page"),
    ("database", "Databases"),
    ("field", "The fields of a database"),
    ("choice", "The choices of a field"),
    ("view", "The views of a database"),
    ("row", "The rows of a database"),
    ("picture", "The pictures of a page"),
    ("setting", "The settings of Mind"),
    ("change", "The changes that assistants made, and Undo"),
];

/// The command `mind`.
pub fn command() -> Command {
    let json = Arg::new("json")
        .long("json")
        .help("Print JSON")
        .action(ArgAction::SetTrue)
        .global(true);
    let server = Command::new(MCP).about("Run the MCP server on stdin and stdout");
    let groups = GROUPS.iter().map(|&(group, about)| {
        let inside = ACTIONS.iter().filter_map(move |action| {
            let (first, name) = action.name.split_once(' ')?;
            (first == group).then(|| of(action, name))
        });
        Command::new(group)
            .about(about)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(inside)
    });
    let single = ACTIONS.iter().filter(|action| !action.name.contains(' '));
    Command::new("mind")
        .about("Reads and changes the notes of Mind, for AI assistants")
        .version(VERSION)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .arg(json)
        .subcommands(groups)
        .subcommands(single.map(|action| of(action, action.name)))
        .subcommand(server)
}

/// The command `name` of `action`.
fn of(action: &Action, name: &'static str) -> Command {
    Command::new(name)
        .about(action.help)
        .args(action.params.iter().map(arg))
}

/// The argument of `param`.
fn arg(param: &Param) -> Arg {
    let arg = Arg::new(param.name).help(param.help);
    let arg = match param.needed {
        true => arg.required(true),
        false => arg.long(param.name),
    };
    // A text can start with "-", such as an item of a list.
    match param.kind {
        Kind::Text => arg.allow_hyphen_values(true),
        Kind::Markdown => {
            let help = format!("{} “-” reads it from stdin.", param.help);
            arg.allow_hyphen_values(true).help(help)
        }
        Kind::OneOf(words) => arg.value_parser(words.to_vec()),
        Kind::Count => arg.value_parser(value_parser!(u64)),
        Kind::Flag => arg.action(ArgAction::SetTrue),
        Kind::Texts if param.needed => arg.num_args(1..),
        Kind::Texts => arg.action(ArgAction::Append).allow_hyphen_values(true),
        Kind::Values => arg
            .action(ArgAction::Append)
            .allow_hyphen_values(true)
            .value_name("FIELD=VALUE")
            .value_parser(|text: &str| match text.split_once('=') {
                Some((name, value)) => Ok((name.to_owned(), value.to_owned())),
                None => Err("it must be FIELD=VALUE"),
            }),
    }
}

/// The action of `matches` and its arguments, or `None` for the MCP server.
pub fn action(matches: &ArgMatches) -> io::Result<Option<(&'static Action, Map<String, Value>)>> {
    let (group, inside) = matches.subcommand().expect("clap needs a command");
    let (name, matches) = match inside.subcommand() {
        Some((name, matches)) => (format!("{group} {name}"), matches),
        None => (group.to_owned(), inside),
    };
    let Some(action) = ACTIONS.iter().find(|action| action.name == name) else {
        return Ok(None);
    };
    let stdin = action.params.iter().filter(|param| {
        matches!(param.kind, Kind::Markdown)
            && matches
                .get_one::<String>(param.name)
                .is_some_and(|text| text == "-")
    });
    // The second one would get an empty text, which can remove a part of a note.
    if stdin.count() > 1 {
        return Err(io::Error::other("only one text can come from stdin"));
    }
    let mut args = Map::new();
    for param in action.params {
        if let Some(value) = value(param, matches)? {
            args.insert(param.name.to_owned(), value);
        }
    }
    Ok(Some((action, args)))
}

/// The value of `param` as a tool of MCP gets it.
fn value(param: &Param, matches: &ArgMatches) -> io::Result<Option<Value>> {
    let name = param.name;
    let text = || matches.get_one::<String>(name).cloned();
    Ok(match param.kind {
        Kind::Text | Kind::OneOf(_) => text().map(Value::from),
        Kind::Markdown => match text().as_deref() {
            Some("-") => Some(io::read_to_string(io::stdin().by_ref())?.into()),
            text => text.map(Value::from),
        },
        Kind::Count => matches.get_one::<u64>(name).map(|&count| count.into()),
        Kind::Flag => Some(matches.get_flag(name).into()),
        Kind::Texts => matches
            .get_many::<String>(name)
            .map(|texts| texts.cloned().collect()),
        Kind::Values => matches
            .get_many::<(String, String)>(name)
            .map(|values| values.cloned().collect()),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{ACTIONS, MCP, command};
    use crate::server::tool;

    /// Each command has a tool with the same parameters, and each tool has a command. A new action with a
    /// first word that is not a group would have no command.
    #[test]
    fn the_commands_and_the_tools_are_the_same() {
        let mut command = command();
        command.build();
        let mut commands = BTreeMap::new();
        for group in command.get_subcommands() {
            let inside: Vec<_> = group.get_subcommands().collect();
            let inside = match inside[..] {
                [] => vec![(group.get_name().to_owned(), group)],
                _ => inside
                    .into_iter()
                    .map(|one| (format!("{}_{}", group.get_name(), one.get_name()), one))
                    .collect(),
            };
            for (name, one) in inside {
                let params = one.get_arguments().filter(|arg| !arg.is_global_set());
                let params = params.filter(|arg| arg.get_id() != "help");
                let params: BTreeMap<String, bool> = params
                    .map(|arg| (arg.get_id().to_string(), arg.is_required_set()))
                    .collect();
                commands.insert(name, params);
            }
        }
        commands.remove(MCP);
        commands.retain(|name, _| !name.starts_with("help") && !name.ends_with("_help"));
        let tools: BTreeMap<_, _> = ACTIONS
            .iter()
            .map(tool)
            .map(|tool| {
                let needed = tool.input_schema["required"].as_array().unwrap();
                let params = tool.input_schema["properties"].as_object().unwrap();
                let params = params
                    .keys()
                    .map(|name| (name.clone(), needed.iter().any(|needed| needed == name)))
                    .collect();
                (tool.name.to_string(), params)
            })
            .collect();
        assert_eq!(commands, tools);
        assert!(tools.len() > 40);
    }
}
