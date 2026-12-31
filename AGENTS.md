# AGENTS.md - tReader

tReader is an EPUB reader for a Kobo Clara BW (first), a PocketBook Era Lite
and a PocketBook Q. It opens the book that the user picks in the device's own
library. It has no library, book list or file browser.

Read `docs/index.md` before you change architecture or behavior.
`docs/design.md` is the approved design.

## Structure

One Cargo workspace. Parts are added when they have content.

- `engine/` is the library that turns an EPUB into pages. It has no Qt, Nickel
  or InkView types.
  - `epub`: the zip file, reading order, table of contents and start of reading.
  - `xml`: parses the XML files of a book, which may use HTML's named entities,
    and refuses a file that nests too deep.
  - `error`: why a book or one of its files cannot be shown.
  - `error_log`: `last-error.log`, which keeps the last 20 errors with their
    times.
  - `firmware`: whether tReader runs on a device's firmware, which only the major
    version that it was built for does.
  - `embedded`: the fonts that a book carries in its `@font-face` rules.
  - `style`: the CSS cascade. `default.css` gives HTML its usual meaning.
  - `blocks`: turns one spine file into a flat list of blocks, the input for
    layout.
  - `chapters`: finds the chapters, also in books without a table of contents.
  - `index`: the lengths of the files, the chapters and where all pages start,
    for page numbers and shares of the book.
  - `cache`: keeps the index in a file for each book. Any change that moves page
    starts or chapters needs a new `VERSION` there: in `blocks`, `chapters` or
    `layout`, but also in `style`, `text`, the reading order of `epub`, a font
    crate or a built-in font. A test there notices most of these changes.
  - `text`: shapes words, hyphenates them and keeps them in a cache. `own` finds
    and reads the user's own fonts.
  - `settings`: what the user can choose.
  - `choices`: the file `settings.txt` with what the user chose, and the steps
    of each value.
  - `links`: tells a note from another link.
  - `light`: what a slide along an edge of the page does to the light.
  - `layout`: applies the settings (`look`), breaks lines (`lines`,
    `paragraph`) and pages (`pages`), divides tables into columns (`table`),
    places glyphs, underlines and lines through text (`decorations`), finds the
    areas of links (`links`), and the word under a point, for the dictionary, and
    the places of a match (`words`).
  - `draw`: draws a page as a gray image. `raster` turns outlines into images
    and `glyphs` keeps them. `picture` reads, scales and dithers the pictures.
  - `reader`: turns the pages of one spine file, and reads the others in the
    background, in small steps.
  - `search`: finds words in the whole book, exactly or with a few other
    letters. It has no UI.
  - `session`: a whole book as the user reads it, with touches, jumps and the
    way back, its saved place and its `bookmarks`. `panels` decides what a tap
    does, and `search` does so for the panels of the search.
  - `places`: reads and writes the files with the saved places and the bookmarks.
  - `stopwatch`: the time of a session, without the time asleep.
  - `ui`: what tReader draws itself around the book: the `progress` box, the
    `menu`, the number `pad`, the `keyboard`, a `list` (the contents, the
    bookmarks, the matches and the fonts), the bar and the mark of a match
    (`found`), a `note`, the `definition` of a word, the sign of a `bookmark`, the
    two tabs for the `look` and the `notice` of a light's value.
    Each file has its look in constants at the top, and says what a touch hits.
    `icons` has the outlines of the icons, the tick and the round corners, `head`
    the tabs or the title above the settings and a list, `words` the shorter
    words for a narrow screen, and `fits` the test that all of it has room on the
    three screens.
  - `dictionary`: which forms of a touched word are asked for, and a
    definition's HTML as XHTML for the panel. `stardict` reads the user's
    StarDict dictionary from the folder `dictionary` in tReader's folder.
    [The format](docs/integration.md#the-dictionary-on-pocketbook) and why
    tReader reads it itself. Works on all three devices.
  - `test_epub.rs`, `test_fonts.rs` and `test_stardict.rs`: write tiny books,
    fonts and dictionaries for the tests, also those of `kobo` and `pocketbook`.
  - `page-images/`: the approved images for the tests in `draw/page_images.rs`.
  - `test-pictures/`: small drawn pictures for the tests. Never from a book.
  - `examples/`: `library` reads a whole folder of books and `layout` also
    lays them out. Both print counts. `render` draws a page to a PNG file,
    `screen` draws what a device shows after some touches, `draw` measures the
    time for drawing, and `search` that of a search.
- `kobo/` is the Nickel plugin for the Clara BW. It opens the EPUB books of
  Kobo's library, and has run on the user's Clara since 2026-12-28.
  [How it works](docs/integration.md#the-plugin).
  - `src/lib.rs`: the C interface to `engine`, in the engine library. It also
    looks a word up in the user's dictionary and shows the definition.
  - `plugin/`: the C++ part that Nickel loads at its start. It times a long
    press and passes touches on. Keep it small and without decisions that Rust
    can make, because it has no tests and a fault in it can keep the device from
    starting. `treader.h` is the C interface.
  - `nickelhook/`: NickelHook, unchanged, except that `nhplugin.json` is ours.
  - `firmware-symbols`: the symbols of the firmware that the plugin may use.
  - `package/`: the user's README, the check that runs before installing, and
    `measure.sh`, which samples a reading session on the device.
- `pocketbook/` is for the two PocketBooks: the reader, which has run on the Q
  and the Era Lite since 2026-12-29.
  - `src/host.rs`: the [rules of reading](docs/design.md#pocketbook),
    events in and actions out, without InkView.
  - `src/firmware.rs`: reads the version from InkView's text, and has the major
    version that each build is for.
  - `src/progress.rs`: writes how far a book was read into the
    [library's database](docs/integration.md#progress-in-the-library), without
    InkView. Works on the Q and the Era Lite.
  - `src/test_library.rs`: the schema of that database, for the tests.
  - `src/inkview.rs`: loads InkView when the program runs, and has all `unsafe`
    code for it. Its signatures are those of both headers in the build kit,
    except the five `hw_` functions of the light, which only `inkinternal.h` of
    the hard-float kit declares.
  - `src/sqlite.rs`: the device's SQLite, loaded the same way.
  - `src/bin/treader/`: the reader. `run.rs` is the thin part around InkView,
    which no test reaches. Keep decisions out of it.
  - `package/`: the launcher, `treader-setup` and the user's README.
  - `tests/`: run the launcher and `treader-setup` on made-up folders.
- `tools/` holds `bench`, for the Mac, and `snapshot`, for the devices, without
  Qt or Nickel.
  - `src/`: what they share.
  - `src/bin/bench/`: measures the
    [limits](docs/measurements.md#the-limits-today), the first opening of chosen
    books, the user's font and the background work.
  - `src/bin/snapshot.rs`: notes battery and processor use in a file.
- `fonts/` holds the built-in fonts with their licences.
- `licenses/` holds the licence texts that `scripts/licenses` cannot find
  elsewhere, and the list of the hyphenation patterns' headers.
- `vendor/simplecss/` is the crate with one changed line. Its `Cargo.toml` says
  why, and when it goes.
- `docs/images/` holds the README's pictures.
- `docs/trials.md` lists what is still to try on the devices.
- `scripts/` holds the commands below.

## Commands

- `scripts/check` runs formatting, clippy, the tests, `scripts/licenses` and
  rumdl. Run it before you finish. CI runs the same script.
- `scripts/licenses <file>` writes the licence texts of everything in the device
  programs, which the build scripts put into each package as `LICENSES.txt`. It,
  and so `scripts/check`, fails for a crate without a licence file that it knows,
  or if `licenses/hypher-patterns.txt` is for another hypher version than
  `Cargo.lock`: the head of that file says how to make it again.
- `scripts/coverage` prints test coverage per file.
- `scripts/build-arm` builds for the Clara BW, the Era Lite and the Q. For the
  Clara it links with `scripts/clara.ld`, because of the
  [loader problem](docs/devices.md#loader-problem).
- `scripts/build-pocketbook <new folder>` builds the reader for both
  PocketBooks and writes the folders `era-lite-reader` and `q-reader`. Each has
  `drive/`, which holds the files as they go on the reader, a README with the
  steps, `LICENSES.txt`, and `treader-setup`, which the Mac runs. With the build
  kit it also checks each program's ABI, loader and glibc needs. The Q and the
  Clara share a target triple with other flags, so the Q's build is in
  `target/q`.
- `scripts/broken-epub <new file>` writes a book that tReader cannot read, for
  the trials. `scripts/build-plugin` and `scripts/build-pocketbook` put one in
  their packages.
- `scripts/build-plugin <new folder>` builds the Nickel plugin with kobuild,
  checks both libraries and writes the package for the user. With `--panic`
  first, it builds a version that fails at every book. `scripts/check` covers
  the Rust part but not the C++ part, so run this after a change in `kobo/`.
- `scripts/version` prints the [version](#versions) of this checkout, such as
  `v0.1.0` or `v0.1.0-3-g1a2b3c4-dirty`.
- `scripts/long-chapter <new file>` writes the book with one long chapter for the
  benchmark. `bench` takes a file that names the user's books, so keep it out of
  the repository, like the results. `tools/src/bin/bench/books.rs` describes it.
- `TREADER_LIBRARY=<folder> cargo run --release --example library` reads every
  EPUB under a folder. `--example layout` also lays them out and takes a few
  minutes. Their output must never contain titles, paths or text.
- A program that works on a real library gets a write-protected copy, never the
  original. On 2026-12-28 a review program wrote into a library and overwrote a
  book. Where only the original is at hand, run the program under a sandbox
  that refuses every write below the folder, as
  [the run of 2026-12-30](docs/measurements.md#limits-against-hostile-books-2026-12-30)
  did.
- `cargo run --release --example render -- <book> <spine item> <page> <image>`
  draws a page, and `--example draw -- <book> <spine item> <page>` measures it.
  Both count from 0. Keep images of real books out of the repository.
- `cargo run --release --example screen -- <book> <page> <image> [<touch>...]`
  opens a book as a device does, at a page counted from 1, and draws the screen
  after touches such as `500,700` for a tap and `next` for a swipe. The image
  must end in `.png`.
- `cargo run --release --example search -- <book> <words>` measures a search
  through a book. It prints only counts and times.
- `TREADER_SETTINGS=<file>` gives `render`, `screen`, `layout` and `draw` the
  values of a file like the reader's `settings.txt`, such as `margins = 80`,
  except the font, which only `TREADER_FAMILY` chooses.
- `TREADER_BOOK_FONTS=1` gives the same four the
  [fonts of the book](docs/design.md#the-fonts-of-a-book). `screen` then opens
  the book with the choice on.

The scripts choose the right Rust themselves. Homebrew's `rust` comes first on
`PATH` and has no ARM targets, so prefix your own `cargo` commands on the Mac:

```sh
PATH="$(brew --prefix rustup)/bin:$PATH" cargo test
```

Do not run `rustup` or install software without asking.

## Who makes a change

This is for a session that the user starts in this folder. A subagent with a
brief follows its brief and starts no subagents because of this section.

- A change to behavior, or to code in `engine/`, `kobo/`, `pocketbook/`,
  `tools/` or `scripts/`: write a short spec of what changes, what must not and
  how to tell that it worked. Make a change that stays inside one module
  yourself, in this folder, with its tests and docs. Give a larger one to an
  implementer subagent in its own worktree (the Agent tool's
  `isolation: "worktree"`), which makes it with its tests and docs and does not
  commit. A separate reviewer subagent gets the spec and the change, not the
  report of whoever made it. It reviews the diff against the spec and this file
  and, where tests reach the changed code, breaks it on purpose to see that a
  test fails, then puts it back. Whoever made the change fixes what the
  reviewer finds. Before you commit, bring a change from a worktree, new files
  too, into this folder, read the diff and run `scripts/check` here.
- Docs, README wording, comments and other small fixes that change no behavior,
  also in those folders: edit them directly and run `scripts/check`.
- A worktree starts from `origin/main`, without unpushed commits or uncommitted
  changes, so start one only when `main` is clean and pushed, and ask the user
  otherwise. Each builds a `target/` of several gigabytes: remove a worktree
  when its change is committed or dropped.

## Code

- Choose the smallest solution that works.
- Write the test first. Each module has unit tests with small XHTML and CSS
  strings. `test_epub.rs` builds tiny EPUB files.
- A test that needs a new folder in the temporary folder removes an old one
  first. A killed run leaves it behind, and macOS uses process ids again.
- When drawing changes, the page image tests fail and save the new images in
  `target/page-images/`. Compare them with those in `engine/page-images/`,
  enlarged. To approve one, copy it there. If a test fails only on one
  platform, find the cause instead. The images cannot be merged: when a change
  that alters them moves onto a newer main, make them again on the new code and
  look at them.
- Passing tests do not show that text looks good. Before you call a text change
  good, draw pages and look at them, enlarged.
- Add no guards for cases that do not happen in practice. The library run
  shows what happens in real books.
- The user repairs broken EPUB files in Calibre. tReader reports a clear error
  and does not repair them on the device.
- Crates come only from the list in `docs/design.md`. Ask before adding
  another.
- KOReader, CREngine and Kobalt's engine Blaze are GPL or AGPL. Take facts from
  them, never code.
- Before the first trial on the Clara of new calls into Nickel, compare them
  with how Kobalt does the same thing (`src/hosts/kobo/nickel-qt5/`, MIT). It
  is a second witness beside the firmware's machine code.
- Never put a book, or text or titles from one, in the repository. The one
  exception is `docs/images/`, the pictures of the README: they show the
  public-domain text of Alice's Adventures in Wonderland, Project Gutenberg's
  book 11, drawn with `--example screen` (the user, 2026-12-30). Keep the
  pages with Project Gutenberg's name and licence out of them.
- Copy nothing to a device unless the user says so.
- When you install tReader on a device, leave `broken.epub` out, also the one
  in `drive/Books` for a PocketBook, unless the user asks for the trial with it
  (the user, 2026-12-30).

## Documentation

Write short, plain English without em or en dashes, with metric units and ISO
dates. Record measurements in `docs/measurements.md` and device facts in
`docs/devices.md`, with the date and how you know. Keep `docs/design.md` true
when a decision changes. Two branches that each add a section at the end of
`docs/measurements.md` conflict when the second is applied.

The repository is public since 2026-12-30 (the user). Keep out of every
file: how many books the user's library holds and numbers that give it away,
the ids of books in it, where the books come from, the user's words as a quote,
and the clock times of the user's sessions. Give a count of more than 200 books
as a share, and name a book of a benchmark by a letter.

Times for the Clara that are worked out from the Mac are estimates: about 30
times for layout, 60 for drawing text and 20 to 30 for pictures, as
[measured](docs/measurements.md#the-factors-measured). Only a run on the device
settles a limit. `bench` runs on the Mac only. On a device, `snapshot` and, on
the Clara, `kobo/package/measure.sh` measure battery, processor time and sleep.
[docs/device-benchmark.md](docs/device-benchmark.md) says how to build the
runner that measured the limits on all three devices. It stays out of the
repository, and it is removed from a device after its run (the user,
2026-12-30).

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

A version is a signed, annotated tag `vMAJOR.MINOR.PATCH` on `main`, as in the
user's other repositories. Its text is `Release vMAJOR.MINOR.PATCH`, an empty
line, and one line starting with `-` for each thing that the user will notice.
The user approves the number and the text before the tag is made.

`scripts/version` prints the version of a checkout from the newest such tag,
and the three build scripts give it to the build as `TREADER_VERSION`, which
[the Layout tab shows](docs/design.md#the-layout-panel). Nothing
else holds a version: the `version` in each `Cargo.toml` stays `0.1.0`. Build
what goes on a device for longer than a trial from the commit of a tag, without
changes, so that the tab shows the tag alone.

A release on GitHub belongs to a tag and is made when the user says so, after
the tag's build was tried on the three devices. Its text is the lines of the
tag and a table of which file is for which reader and firmware. It holds one
zip file for each reader, made with `zip -r -X` from the packages that the two
build scripts wrote at the tag, as for `v0.3.0`:

| File                                         | Folder in it       |
| -------------------------------------------- | ------------------ |
| `treader-<version>-kobo-clara-bw.zip`        | `treader-clara-bw` |
| `treader-<version>-pocketbook-era-lite.zip`  | `era-lite-reader`  |
| `treader-<version>-pocketbook-q.zip`         | `q-reader`         |

The PocketBook guides name their folder, so keep those two names. Before the
upload, see that no archive holds a `._` file, `.DS_Store` or a path of the
home folder, and after it, that GitHub's checksums match the local ones.
