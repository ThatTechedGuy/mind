//! What: This file is responsible for the list of the end-to-end tests of the `mind` program.
//! Why: one test program links one time, thus the tests build faster than one program for each file.
//! How: each module tests one part. The tests run the real program with a temporary HOME. `app` and
//! `access` also open the real app on the same file. They share the steps of the tests of the app.

mod access;
mod app;
mod commands;
mod databases;
mod program;
mod questions;
mod server;
#[path = "../../../mind-mac/tests/e2e/support.rs"]
#[expect(dead_code, reason = "the tests of the app use the other steps")]
mod support;
mod sync;
