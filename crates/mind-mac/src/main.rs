//! What: This file is responsible for the start point of the Mac app.
//! Why: the tests cannot call a `main` function, thus all the logic is in the library.
//! How: it calls the library and does nothing more.

fn main() {
    mind_mac::app::run();
}
