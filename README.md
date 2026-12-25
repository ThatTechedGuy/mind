<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/lockup-on-dark.png">
    <img alt="Mind" src=".github/assets/lockup-on-light.png" width="360">
  </picture>
</p>

<h3 align="center">Your notes. Fast, private, and on your Mac.</h3>

<p align="center">
  <a href="https://github.com/ThatTechedGuy/mind/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ThatTechedGuy/mind?label=download&color=F4AC3A"></a>
  <a href="https://github.com/ThatTechedGuy/mind/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ThatTechedGuy/mind/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="macOS 26 or later on Apple M4 or later" src="https://img.shields.io/badge/macOS-26%2B%20%C2%B7%20Apple%20M4%2B-1C222B">
</p>

<p align="center">
  <img alt="A note open in Mind, with the favourites and the private notes in the sidebar" src=".github/assets/screenshot-page.png" width="900">
</p>

Mind is a notes app for one person. It feels like Notion, but it is a native Mac app: it opens
in a moment, it works with no internet, and your notes never leave your Mac.

## Why Mind

- **Fast.** Mind draws on the GPU at the full refresh rate of your screen, up to 120 Hz. It
  draws only the part of a note that is on the screen, thus a note of 10,000 paragraphs
  scrolls like a short one.
- **Yours.** Your notes are in one database on your Mac. Mind needs no account and sends no
  usage data.
- **Offline.** Each feature works with no internet connection.
- **Familiar.** If you know Notion, you know Mind: the same sidebar, tabs, menus, and calm
  look, in light or dark.

## What you can do today

- Make a note with one click, and give it a title and an emoji or icon.
- Open notes in tabs, or open a second note in a side peek next to the first.
- Pin the notes that you use most to Favourites.
- Find any note with ⌘P, by its title or its text, also with a typing error.
- Find text in the open note with ⌘F.
- Link notes with `[[`, and see which notes link to the open one.
- See all your notes in the Library, sorted and filtered as you like.
- Rename, duplicate, or move a note to the Trash from its menu.
- See the old versions of a note, and restore one.
- Restore a note from the Trash in its first 30 days there.
- Open a note in a new window.
- Keep notes with the same fields in a database, as a table or as a board, each view with its own
  filter, sort, and group.
- Let an AI assistant, such as Claude Code or Amp, read and change your notes. You see each change at
  once, and you can undo it.

<p align="center">
  <img alt="The menu of a note in the sidebar" src=".github/assets/screenshot-menu.png" width="900">
</p>

## Coming next

Mind is in early development. Next on the list:

- A full block editor: headings, lists, to-dos, tables, code, images, and `/` commands.
- Sync between your Mac and your iPhone, with no account and no server that can read your
  notes.

## Download

Mind needs macOS 26 or later on a Mac with an Apple M4 chip or later. The release is built and
tuned for the M4. Mind does not support M1, M2, or M3 Macs, and a release can stop on them without a
warning. On those Macs, build Mind from source.

1. Download `Mind-<version>.dmg` from the
   [latest release](https://github.com/ThatTechedGuy/mind/releases/latest), open it, and drag
   **Mind** onto the Applications folder next to it.
2. Open Mind from Applications. macOS says that it could not verify Mind, because Apple does
   not notarize it (that needs a paid developer account). Click **Done**.
3. Open **System Settings › Privacy & Security**, scroll down to the message that Mind was
   blocked, and click **Open Anyway**. You do this one time only. Or do steps 2 and 3 in
   Terminal:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Mind.app
   ```

Mind updates itself. One time each day it looks for a new version, and it installs the new
version when you quit, thus the next time that you open Mind, you have the newest version.
Updates open with no extra step, because each release has the same signature.

## Use Mind with an AI assistant

Open **Settings › Assistants**. It has the command that adds Mind to Claude Code and to Amp: copy it
into Terminal. There you also choose what assistants can do:

- **Only read:** they change nothing.
- **Ask before each change:** Mind shows each change first, thus Mind must be open.
- **Change freely:** you can undo the last change in Mind, and each change with `mind change undo`. This is
  the first setting.

Undo takes back a whole change or nothing. It says no when you changed the same lines after the assistant. When the
assistant added, removed, or moved a line, it also says no when you did so on that page since. The page history can
have an older version. Restore there also takes back the changes after that version.

You can also pick the pages in which they can write. An assistant can move a note to the Trash, but only
you can delete it for ever. These rules are for the assistants that use Mind through its own program. A
program that opens the database file itself does not go through them.

The same program also works in Terminal and in scripts, with JSON for each command:

```sh
/Applications/Mind.app/Contents/Helpers/mind --help
/Applications/Mind.app/Contents/Helpers/mind page find "meeting" --json
```

## Build from source

You need the Xcode Command Line Tools and [rustup](https://rustup.rs). The repository sets the Rust version, and
rustup installs it on the first build.

```sh
git clone https://github.com/ThatTechedGuy/mind.git
cd mind
cargo build --release -p mind-cli
cargo run --release -p mind-mac
```

`mind-cli` is the program for AI assistants. The app works without it.

To rebuild faster while you work, use the Cranelift code generator of nightly Rust for the
crates of Mind. The dependencies still use LLVM. On GitHub's M1 Mac, a rebuild after an edit
to the app takes 5.6 s instead of 8.1 s, and the tests pass. Use it only for development: CI
and the releases use the Rust version of the repository.

```sh
rustup toolchain install nightly --component rustc-codegen-cranelift-preview
cargo +nightly -Zcodegen-backend run -p mind-mac \
  --config 'profile.dev.codegen-backend="cranelift"' \
  --config 'profile.dev.package."*".codegen-backend="llvm"'
```

To run the checks that each change must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The tests open the full app in windows with no screen, and click and type as a person does.

The tests of sync use a small S3 server in the test program. To run them also against a real
storage, give its address in `MIND_TEST_S3`. The other variables are for a bucket that is not the
local SeaweedFS one, which has the bucket `mind`, the key `mind`, and the secret `mind-secret`:

```sh
docker run -d --name mind-s3 -p 127.0.0.1:8333:8333 -e AWS_ACCESS_KEY_ID=mind \
  -e AWS_SECRET_ACCESS_KEY=mind-secret -e S3_BUCKET=mind chrislusf/seaweedfs:4.55 mini -dir=/data
MIND_TEST_S3=http://127.0.0.1:8333 cargo test -p mind-core --locked sync::

# A bucket of Cloudflare R2, or of Amazon S3 with its region, such as eu-west-1.
export MIND_TEST_S3=https://<account id>.r2.cloudflarestorage.com MIND_TEST_S3_REGION=auto
export MIND_TEST_S3_BUCKET=<bucket> MIND_TEST_S3_KEY_ID=<key id>
read -rs MIND_TEST_S3_SECRET && export MIND_TEST_S3_SECRET
cargo test -p mind-core --locked sync::
```

Use a bucket only for the tests, with a key for only that bucket. The tests leave their objects in
it. `read -s` keeps the secret out of the shell history, and no test prints the secret.
