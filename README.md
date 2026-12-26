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
  <img alt="A note in Mind with a callout, to-dos, and a list, and the favourites and the page tree in the sidebar" src=".github/assets/screenshot-page.png" width="900">
</p>

Mind is a notes app for one person. It feels like Notion, but it is a native Mac app: it opens in a moment,
it works with no internet, and your notes stay in one file on your Mac.

## Why Mind

- **Fast.** Mind draws on the GPU at the full refresh rate of your screen, up to 120 Hz. It draws only the
  part of a note that is on the screen, thus a note of 10,000 paragraphs scrolls like a short one.
- **Yours.** Your notes are in one database on your Mac. Mind needs no account and sends no usage data.
- **Offline.** Mind needs no internet. It goes online only to look for updates, for sync when you turn it
  on, and for an HTML artifact when you let it.
- **Familiar.** If you know Notion, you know Mind: the same sidebar, tabs, blocks, `/` menu, and calm look,
  in light or dark.

## Write

- Type `/` for each kind of block: headings, bulleted, numbered, and to-do lists, quotes, dividers,
  toggles, callouts, tabs, tables, pictures, code with the colours of 18 languages, and HTML artifacts.
- Select text to make it bold, italic, coloured, or a link. Drag a block by its handle to a new place.
- Put pages inside pages. The sidebar shows them as a tree, and you drag them to a new place.
- Open notes in tabs, next to each other in a side peek, or in a new window. Pin the notes that you use
  most to Favourites.

## Find and link

<p align="center">
  <img alt="Quick find with ⌘P: the search finds “quarterly” when you type “quartrely”" src=".github/assets/screenshot-find.png" width="900">
</p>

- Press ⌘P to find a note by its title or its text, also with a typing error.
- Press ⌘F to find text in the open note.
- Type `[[` to link to another note. Each note shows the notes that link to it.
- See all your notes in the Library, sorted and filtered as you like.

## Go back in time

<p align="center">
  <img alt="Page history: the old versions of a note by time, with who made each one, and Restore" src=".github/assets/screenshot-history.png" width="900">
</p>

- Mind keeps the old versions of each note. Open **Page history** in the menu of a note, look at a version,
  and restore it. The text from before the restore becomes a version too.
- A note that you delete goes to the Trash. You can restore it there for 30 days.

## Databases

<p align="center">
  <img alt="A reading list database as a board, grouped by status" src=".github/assets/screenshot-board.png" width="900">
</p>

Keep notes with the same fields in a database, such as books, trips, or tasks. Each row is a note. Show a
database as a table or as a board, and give each view its own filter, sort, and group.

## Let an AI assistant help

Claude Code, Amp, and other assistants with MCP can read and change your notes through `mind`, a program
in Mind.app. You see each change at once, with the name of the assistant, and you can undo it. You choose
what assistants can do. [How to set it up](#use-mind-with-an-ai-assistant).

## Sync your Macs (early)

<p align="center">
  <img alt="Settings › Sync: pick Amazon S3, Cloudflare R2, or another storage, and give the bucket and the keys" src=".github/assets/screenshot-sync.png" width="900">
</p>

Sync keeps your notes the same on two or more Macs, through a bucket that you own on Amazon S3, Cloudflare
R2, or another storage with the S3 requests. There is no server of Mind. Mind encrypts your notes before
they leave your Mac, and only the setup code can open them. The keys and the setup code stay in the
Keychain of your Mac.

> [!WARNING]
> Sync is new. Its tests ran only against a local S3 server, not yet against real Amazon S3 or Cloudflare
> R2. Start with a new, empty bucket and with notes that do not matter. Keep your important notes out of
> sync until it has worked for you for some time.

1. On the first Mac, open **Settings › Sync**, pick **This is my first Mac**, and give your storage, the
   bucket, and an access key for only that bucket.
2. Click **Show code**. Mind asks for Touch ID or your password, then shows the setup code.
3. On the next Mac, pick **Another Mac syncs already**, and give the setup code.

An icon in the sidebar shows when Mind syncs, when it is offline, and when it has a problem. When two Macs
change the same words at the same time, Mind keeps both texts, marks the line, and lists it for you.

## Not yet in Mind

- **No iPhone app.** Mind is only for the Mac now.
- **No iCloud.** Sync works only through a bucket of your own.
- **No sharing.** Mind is for one person.

## Download

Mind needs macOS 26 or later on a Mac with an Apple M4 chip or later. The release is built and tuned for
the M4. Mind does not support M1, M2, or M3 Macs, and a release can stop on them without a warning. On
those Macs, build Mind from source.

1. Download `Mind-<version>.dmg` from the
   [latest release](https://github.com/ThatTechedGuy/mind/releases/latest), open it, and drag **Mind**
   onto the Applications folder next to it.
2. Open Mind from Applications. macOS says that it could not verify Mind, because Apple does not notarize
   it (that needs a paid developer account). Click **Done**.
3. Open **System Settings › Privacy & Security**, scroll down to the message that Mind was blocked, and
   click **Open Anyway**. You do this one time only. Or do steps 2 and 3 in Terminal:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Mind.app
   ```

Mind updates itself. One time each day it looks for a new version, and it installs the new version when
you quit, thus the next time that you open Mind, you have the newest version. Updates open with no extra
step, because each release has the same signature. An update keeps your notes.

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
