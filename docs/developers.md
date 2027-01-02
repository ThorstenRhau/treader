# tReader for developers

How fast tReader is, how it works inside and how to build it. The
[README](../README.md) says what it does and how to install it.

## How fast it is

These are measurements of version 0.2.0 on the three readers, each on battery,
from 2026-12-30. All values are medians. The books and the screen size (the
Clara's) are the same on all three. The limits are the project's own goals, set
for the Clara. A value in bold misses its limit.

| Measure                         |  Limit |    Clara |        Q |   Era Lite |
| ------------------------------- | -----: | -------: | -------: | ---------: |
| First page ready, a novel       | 250 ms |   134 ms |    72 ms |     218 ms |
| Draw the next page              |  15 ms |   6.1 ms |   4.3 ms |     8.4 ms |
| New font size, a novel          | 150 ms |    28 ms |    15 ms |      38 ms |
| New font size, a long chapter   | 150 ms |   146 ms |    78 ms | **201 ms** |
| Lay out a long chapter          |    1 s |   630 ms |   362 ms | **1.18 s** |
| Peak memory, a novel            | 25 MiB | 12.0 MiB | 12.2 MiB |    9.7 MiB |
| Processor time to count a novel |    3 s |   1.48 s |   0.89 s |     2.97 s |

Drawing is a small part of a page turn. The Clara's screen itself takes about
0.35 s to show a new page, and drawing that page takes 6 ms.

A search for a word that is nowhere goes through the whole book:

| Book             | Clara |     Q | Era Lite |
| ---------------- | ----: | ----: | -------: |
| A novel          | 0.4 s | 0.2 s |    0.6 s |
| A long book      | 1.3 s | 0.6 s |    1.9 s |
| The largest book | 4.4 s | 2.1 s |    6.4 s |

The readers during the runs:

| Reader   | Processor cores    | Memory    |
| -------- | ------------------ | --------- |
| Clara    | 1, up to 1,000 MHz | 437 MiB   |
| Q        | 4, at 1,800 MHz    | 935 MiB   |
| Era Lite | 2, up to 1,008 MHz | 1,000 MiB |

The engine uses one core. [Measurements](measurements.md) has every run and how
it was made.

## How it works

One Rust library, the engine, turns an EPUB file into pages. It knows nothing
about Kobo or PocketBook. It draws each page as a gray image, and it also draws
the menu, the lists and the keyboard itself.

```mermaid
flowchart LR
    book[EPUB file] --> epub["epub<br/>unpack the file,<br/>find the reading order"]
    epub --> css["xml and style<br/>read XHTML,<br/>apply CSS"]
    css --> blocks["blocks<br/>headings, paragraphs,<br/>pictures, tables"]
    blocks --> text["text<br/>shape and hyphenate<br/>the words"]
    text --> layout["layout<br/>break lines<br/>and pages"]
    layout --> draw["draw<br/>one page as<br/>a gray image"]
    layout --> index["index and cache<br/>where each page starts,<br/>kept on disk"]
```

Each reader has a small host around the engine. The host passes touches in
and puts the gray image on the screen.

```mermaid
flowchart TB
    subgraph kobo [Kobo Clara BW]
        nickel["Nickel<br/>Kobo's own software"]
        plugin["plugin in C++<br/>loaded with NickelHook"]
        nickel --> plugin
        plugin --> kobocrate["kobo<br/>C interface in Rust"]
    end
    subgraph pb [PocketBook Era Lite and Q]
        library["The library<br/>Open with"] --> launcher["launcher<br/>treader.app"]
        launcher --> program["pocketbook<br/>program in Rust"]
        program <--> inkview["InkView<br/>screen, touch, light"]
    end
    subgraph engine [engine, the shared Rust library]
        session["session<br/>one open book: touches,<br/>place, bookmarks"]
        session --> reader["reader<br/>the pages, counted<br/>in the background"]
        session --> ui["ui<br/>menu, lists,<br/>keyboard, settings"]
    end
    kobocrate --> session
    program --> session
```

The engine opens a book at once and counts the pages of the whole book in the
background, in small steps, so that a touch never waits for it. It keeps the
result in a cache file for each book.

### How the engine draws text

We wrote the engine for this project and for one kind of screen: an e-ink
panel with 300 dots per inch and 16 levels of gray. HarfRust shapes the words
and skrifa reads the fonts. The line breaking, the page breaking and the code
that turns the outline of a letter into pixels are tReader's own.

Most of the care went into how a letter meets the pixels.

- The engine fits the heights of each font to rows of pixels. The tops of the
  "x", the "H" and the "l" fall on whole rows, so they are sharp and not gray.
  It leaves the widths alone and uses no hinting. On the Clara this looked
  clearer than the automatic hinter that we compared it with.
- It places each letter in steps of a quarter of a pixel, so that the space
  between letters stays even.
- It computes the edge of a letter in 256 steps of gray and maps them to the
  16 levels of the panel. It never dithers text. It dithers pictures with a
  fixed pattern, which keeps photographs and engravings clear.
- **Thickness** in the settings makes the strokes of any font bolder in steps
  of 0.15 pixels, for a panel that shows thin strokes too light. The lines and
  the pages stay where they are.

Tests cannot tell whether text looks good. So we drew pages for each of these
choices, looked at them enlarged, and then compared them on the readers
themselves. [The design](design.md#5-text) has the reasons, and
[Measurements](measurements.md) has the comparisons.

More to read:

- [The design](design.md) has the decisions and their reasons.
- [Integration](integration.md) says how the plugin works inside Nickel and how
  the program works with InkView.
- [Devices](devices.md) has what is known about the three readers.
- [Built-in fonts](fonts.md) says where the fonts come from.

## Build from source

The scripts are written for macOS with Homebrew. You need Rust from `rustup`
with the two ARM targets in `rust-toolchain.toml`, and `cargo-zigbuild`. The
Kobo plugin also needs kobuild, see [Building](integration.md#building).

```sh
scripts/check                          # formatting, lints, tests, Markdown
scripts/build-plugin <new folder>      # the package for the Clara BW
scripts/build-pocketbook <new folder>  # the packages for both PocketBooks
```

`scripts/check` also needs `cargo-nextest` and `rumdl`.
[AGENTS.md](../AGENTS.md) holds the rules for the code, and the `AGENTS.md` in
each folder its commands and details. They are written for the AI coding agents
that work on tReader, and they are useful for people too.

## About the history

I developed tReader in a private repository and published it with one fresh
commit on 2026-12-30. The earlier commits held notes about my own books and
readers that I wanted to keep private. The documents still name some of those
commits, and the tags `v0.1.0` and `v0.2.0`.
