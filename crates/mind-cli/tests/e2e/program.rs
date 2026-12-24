//! What: This file is responsible for running the `mind` program in a test.
//! Why: each test must use its own notes, and never those of the person who runs the tests.
//! How: `Home` is a temporary home folder with a database. It starts the program with this HOME and with the
//! name of Claude Code, and gives what the program printed.

use std::{
    fs,
    io::Write as _,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
};

use mind_core::{Database, PagesService};
use mind_mac::app::Paths;
use serde_json::Value;

use crate::support::TempFolder;

/// A temporary home folder with a database.
pub struct Home {
    path: PathBuf,
    /// The database, as the user has it.
    pub db: Database,
    /// The folder goes away with it.
    _folder: TempFolder,
}

impl Home {
    pub fn new() -> Self {
        let folder = TempFolder::new();
        let path = folder.paths().database.with_file_name("home");
        Self {
            db: Database::open(Database::file_of(&path)).unwrap(),
            path,
            _folder: folder,
        }
    }

    /// The paths of the app.
    pub fn paths(&self) -> Paths {
        Paths {
            database: Database::file_of(&self.path),
            preferences: self.path.join("preferences"),
        }
    }

    /// A file in the folder with these bytes.
    pub fn file(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.path.join(name);
        fs::write(&path, bytes).unwrap();
        path.display().to_string()
    }

    pub fn pages(&self) -> PagesService {
        PagesService::new(&self.db)
    }

    /// The program with `args`, as Claude Code starts it.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mind"));
        command
            .args(args)
            .env("HOME", &self.path)
            .env_remove("AGENT")
            .env("CLAUDECODE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Starts the program with `args`, and does not wait for its end.
    pub fn start(&self, args: &[&str]) -> Child {
        self.command(args).spawn().unwrap()
    }

    /// Runs the program with `args` and with `input` on stdin.
    pub fn run_with(&self, args: &[&str], input: &str) -> Output {
        let mut child = self.start(args);
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    /// Runs the program, which must do its work, and returns what it prints.
    #[track_caller]
    pub fn mind(&self, args: &[&str]) -> String {
        let output = self.run_with(args, "");
        assert!(output.status.success(), "{args:?}: {}", errors(&output));
        String::from_utf8(output.stdout).unwrap()
    }

    /// As `mind`, but returns the JSON.
    #[track_caller]
    pub fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.mind(&[args, &["--json"]].concat())).unwrap()
    }

    /// Runs the program, which must make the thing with the id that this returns.
    #[track_caller]
    pub fn made(&self, args: &[&str]) -> String {
        self.json(args)["id"].as_str().unwrap().to_owned()
    }

    /// Runs the program, which must fail, and returns its error.
    #[track_caller]
    pub fn error(&self, args: &[&str]) -> String {
        let output = self.run_with(args, "");
        assert!(!output.status.success(), "{args:?} did its work");
        assert!(output.stdout.is_empty());
        errors(&output)
    }

    /// The Markdown of the page `id`, as the program gives it.
    #[track_caller]
    pub fn markdown(&self, id: &str) -> String {
        let answer = self.json(&["page", "read", id]);
        answer["markdown"].as_str().unwrap().trim_end().to_owned()
    }
}

/// What the program printed on stderr.
pub fn errors(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The values `name` of the list `list` of `answer`.
pub fn all(answer: &Value, list: &str, name: &str) -> Vec<String> {
    let items = answer[list].as_array().unwrap().iter();
    items
        .map(|item| item[name].as_str().unwrap_or_default().to_owned())
        .collect()
}
