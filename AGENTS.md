# AGENTS.md - tReader

tReader is an EPUB reader for a Kobo Clara BW (first), a PocketBook Era Lite
and a PocketBook Q. It opens the book that the user picks in the device's own
library. It has no library, book list or file browser.

Read `docs/index.md` before you change architecture or behavior.
`docs/design.md` is the approved design.

## Contents

- [Where the details are](#where-the-details-are)
- [Commands](#commands)
- [Who makes a change](#who-makes-a-change)
- [Code](#code)
- [Documentation](#documentation)
- [Commits](#commits)
- [Versions](#versions)

## Where the details are

This file holds the rules for every change. The rules for a folder are in its
`AGENTS.md`, with a `CLAUDE.md` beside it as a symlink. Claude Code loads it
when it reads a file there, but not when it only runs a command. Read that file
before you change the folder or run its programs. A rule that also matters
outside its folder belongs here.

- `engine/AGENTS.md`: the modules of the engine, its examples, and the rules
  for drawing, text and books.
- `kobo/AGENTS.md`: the Nickel plugin for the Clara BW.
- `pocketbook/AGENTS.md`: the reader for the two PocketBooks.
- `tools/AGENTS.md`: `bench` and `snapshot`, and how to measure on a device.
- `scripts/AGENTS.md`: the commands for checks, builds, packages and sample
  books.
- `docs/AGENTS.md`: how to write and record the documentation.
- `docs/releasing.md`: versions, tags and releases. Read it only when a tag or
  a release is asked for.
- `docs/dependencies.md`: what tReader takes from others and how to check for
  newer versions. Read it when a dependency or an update is asked about, and
  keep it true when you add or change one.
- `docs/` holds the design, the device notes and the measurements. `docs/images/`
  holds the README's pictures, and `docs/trials.md` lists what is still to try
  on the devices.
- `fonts/` holds the built-in fonts with their licences. `licenses/` holds the
  licence texts that `scripts/licenses` cannot find elsewhere, and the list of
  the hyphenation patterns' headers. `vendor/simplecss/` is the crate with one
  changed line; its `Cargo.toml` says why, and when it goes.

## Commands

- `scripts/check` runs formatting, clippy, the tests, `scripts/licenses` and
  rumdl. Run it before you finish. CI runs the same script. It does not cover
  the C++ in `kobo/plugin/`, see `kobo/AGENTS.md`.

- Homebrew's `rust` comes first on `PATH` and has no ARM targets. The scripts
  choose the right Rust themselves, but prefix your own `cargo` commands on the
  Mac:

  ```sh
  PATH="$(brew --prefix rustup)/bin:$PATH" cargo test
  ```

- Do not run `rustup` or install software without asking.

- The sources of the crates are on the Mac in
  `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/<crate>-<version>/`.
  Write that path out: Claude Code refuses to read after a `cd` to a path with
  `*`.

## Who makes a change

This applies to a session that the user starts in this folder. A subagent with
a brief follows its brief and starts no subagents because of this section.

- A change to behavior, or to code in `engine/`, `kobo/`, `pocketbook/`,
  `tools/` or `scripts/`: write a short spec of what changes, what must not and
  how to tell that it worked. Make a change that stays inside one module
  yourself, in this folder, with its tests and docs. Give a larger one to an
  implementer subagent in its own worktree (the Agent tool's
  `isolation: "worktree"`), which makes it with its tests and docs and does not
  commit. A separate reviewer subagent gets the spec and the change, not the
  report of whoever made it. It reviews the diff against the spec, this
  file and the `AGENTS.md` of each changed folder and, where tests reach the
  changed code, breaks it on purpose to see that a test fails, then puts it
  back. Whoever made the change fixes what the reviewer finds. Before you
  commit, bring a change from a worktree, new files too, into this folder, read
  the diff and run `scripts/check` here.
- Docs, README wording, comments and other small fixes that change no behavior,
  also in those folders: edit them directly and run `scripts/check`.
- A worktree starts from `origin/main`, without unpushed commits or uncommitted
  changes, so start one only when `main` is clean and pushed, and ask the user
  otherwise. Each builds a `target/` of several gigabytes: remove a worktree
  when its change is committed or dropped.

## Code

- Choose the smallest solution that works.
- Write the test first. Each module has unit tests.
- A test that needs a new folder in the temporary folder removes an old one
  first. A killed run leaves it behind, and macOS uses process ids again.
- Add no guards for cases that do not happen in practice. The library run
  shows what happens in real books.
- Crates come only from the list in `docs/design.md`. Ask before adding
  another.
- KOReader, CREngine and Kobalt's engine Blaze are GPL or AGPL. Take facts from
  them, never code.
- Never put a book, or text or titles from one, in the repository. The one
  exception is `docs/images/`, the pictures of the README: they show the
  public-domain text of Alice's Adventures in Wonderland, Project Gutenberg's
  book 11, drawn with `--example screen` (the user, 2026-12-30). Keep the
  pages with Project Gutenberg's name and licence out of them.
- A program that works on a real library gets a write-protected copy, never the
  original. On 2026-12-28 a review program wrote into a library and overwrote a
  book. Where only the original is at hand, run the program under a sandbox
  that refuses every write below the folder, as
  [the run of 2026-12-30](docs/measurements.md#limits-against-hostile-books-2026-12-30)
  did. Its output must never contain titles, paths or text.
- Copy nothing to a device unless the user says so. An approved proposal in
  [the release procedure](docs/releasing.md#the-release-procedure) says so for
  that version. When you install tReader on a device, leave `broken.epub` out,
  also the one in `drive/Books` for a PocketBook, unless the user asks for the
  trial with it (the user, 2026-12-30).
- Build what goes on a device for longer than a trial from the commit of a tag,
  without changes, so that the Layout tab shows the tag alone.

## Documentation

Write short, plain English without em or en dashes, with metric units and ISO
dates. More rules are in [docs/AGENTS.md](docs/AGENTS.md).

The repository is public since 2026-12-30 (the user). Keep out of every file:
how many books the user's library holds and numbers that give it away, the ids
of books in it, where the books come from, the user's words as a quote, and the
clock times of the user's sessions. Give a count of more than 200 books as a
share, and name a book of a benchmark by a letter.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org):
`type(scope): description`. Add a body when the reason is not clear from the
subject.

Commits are signed through 1Password. If signing fails, report it. Never commit
unsigned.

On GitHub, `main` refuses force pushes and deletion, for the owner too, so a
pushed commit stays. Secret scanning with push protection is on, and a workflow
run for anyone from outside waits for the owner's approval.

## Versions

A version is a signed, annotated tag `vMAJOR.MINOR.PATCH` on `main`, and the
user approves its number and text before the tag is made. Read
[docs/releasing.md](docs/releasing.md) when a tag or a release is asked for.
