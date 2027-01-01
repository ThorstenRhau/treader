# tReader

tReader is an EPUB reader for three e-ink readers: the Kobo Clara BW, the
PocketBook Era Lite and the PocketBook Q. You pick a book in the reader's own
library, and it opens in tReader instead of the built-in reader. tReader has
no library or file browser of its own.

I write tReader for myself, for the three readers that I own and use. You are
welcome to use it and to learn from it, but I support only these three readers
and do not plan to add others.

It aims for good-looking text, fast page turns and little battery use. It is
early software, tried on one reader of each model. Read
[Before you install](#before-you-install) first.

| <img src="docs/images/page.png" width="250" alt="The first page of a chapter">  |       <img src="docs/images/menu.png" width="250" alt="The menu over a page">       | <img src="docs/images/contents.png" width="250" alt="The list of contents">  |
| :-----------------------------------------------------------------------------: | :---------------------------------------------------------------------------------: | :--------------------------------------------------------------------------: |
|                                     A page                                      |                                      The menu                                       |                                   Contents                                   |
| <img src="docs/images/text.png" width="250" alt="The Text tab of the settings"> | <img src="docs/images/layout.png" width="250" alt="The Layout tab of the settings"> | <img src="docs/images/search.png" width="250" alt="The matches of a search"> |
|                                    The font                                     |                                     The layout                                      |                                    Search                                    |

tReader's engine drew these screens at the size of the Clara's screen. The
frame around them is a drawing. The book is Lewis Carroll's *Alice's
Adventures in Wonderland*, which is in the public domain.

## Why I made tReader

I wanted three things from a reader, and tReader is built around them.

- **Reading without distraction.** A page shows the text of the book and a
  thin bar for your progress. The menu, the settings and the search appear when
  you tap for them and are gone when you close them.
- **The reader's own library.** tReader has no second library to keep in step.
  You find a book where you always find it, in the library or the file list of
  your Kobo or PocketBook. The library also shows how far you have read.
- **Speed.** A book opens at once, and a page turn should never wait for the
  software. On the Clara BW the first page of a novel is ready in 134 ms, and
  drawing the next page takes 6 ms. See [How fast it is](#how-fast-it-is).

## How I want it to work

A touch screen that reacts to every touch gets in the way of reading. I often
opened a menu when I only meant to turn the page. So each part of tReader's
screen has one job.

- The bottom two thirds of the page are for turning pages. A swipe turns the
  page, also a short one, and a tap there does nothing, unless it is on a link.
- A tap in the top third opens the menu. A tap on the page above the menu, or a
  swipe, closes it again.
- A tap in the top right corner sets a bookmark, and another tap removes it.
- The left and right edges of the page are for the light. Slide a finger up
  or down along one of them, fairly straight. A slanted swipe turns the page.

## What tReader does

- It turns the page when you swipe, or when you press a page button on a
  PocketBook.
- It remembers your place in each book and keeps your bookmarks.
- The menu shows the page, your share of the book, the pages left in the
  chapter and how long you have read.
- **Contents** lists the chapters and your bookmarks. **Go to page** takes a
  page number.
- **Search** finds words and phrases in the open book, and words that are
  spelled almost the same.
- It shows pictures and tables and follows links. A tap on the number of a
  footnote shows the note over the lower part of the page.
- You choose the font, its size and thickness, the line spacing, the margins,
  justified text and hyphenation. Amaron, Literata and Source Serif 4 are built
  in. You can add your own fonts, and for one book you can use the fonts that
  the book carries.
- Hold a finger on a word to see its definition, from a StarDict dictionary
  that you add.
- Slide a finger along the left or right edge of the page to change the light.
- The reader's library shows how far you have read.

tReader reads EPUB only. On the Kobo, books in Kobo's own format (KEPUB), books
with copy protection and other formats open in Kobo's reader as before. If an
EPUB file is broken, tReader does not repair it. On a PocketBook it says what is
wrong when you open the book. On the Kobo, the book opens in Kobo's reader. On
all three, the reason is in the file `last-error.log` in tReader's folder.

## Supported readers

These are the readers that I own and use. tReader supports no others.

| Reader              | Firmware | Tried on                 | Screen      |
| ------------------- | -------- | ------------------------ | ----------- |
| Kobo Clara BW       | 4        | 4.46.23852               | 1072 x 1448 |
| PocketBook Era Lite | 6        | 6, exact version unknown | 1264 x 1680 |
| PocketBook Q        | 7        | 7.0.284                  | 788 x 1576  |

The check has run on these three readers, where it lets tReader open books.
What tReader does on another firmware version has not been tried on a reader.

tReader checks the firmware version of the reader. If the first number differs
from the one in the table, tReader stands aside. On the Kobo, all books then
open in Kobo's reader. On a PocketBook, tReader shows a message and does not
open the book. A later version of tReader may support more firmware versions.

## Before you install

- tReader is not made or supported by Rakuten Kobo or PocketBook.
- On the Kobo, tReader is a plugin that Kobo's software loads when the reader
  starts. A fault in the plugin can crash the Clara. In the worst case only a
  factory reset helps, and that erases the reader.
- Back up your reader before you install. The steps to recover a Clara that
  does not start are in the package, but nobody has had to try them yet.
- The steps in the packages are written for the Terminal on a Mac.

## Install tReader

Download the package for your reader from the
[releases page](https://github.com/ThorstenRhau/treader/releases), or
[build it yourself](#build-from-source). Each package holds the files for the
reader, a README with every step, and the licence texts. The README in the
package is the full guide. This is the short version.

### Kobo Clara BW

1. Connect the Clara to your computer and copy the whole drive as a backup.
2. If you have NickelMenu, run the check in the package. It tests whether the
   Clara can load the plugin, and it runs none of the plugin's code.
3. Copy `KoboRoot.tgz` from the package to the folder `.kobo` on the Clara.
4. Eject the Clara. It shows an update and restarts.

To switch tReader off, delete the file `.adds/treader/enabled` on the Clara.
All books then open in Kobo's reader. To remove tReader, also restart the
Clara. Switch tReader off before you update the firmware.

### PocketBook Era Lite and PocketBook Q

Each of the two readers has its own package.

1. Connect the reader to your computer and copy the whole drive as a backup.
2. Copy the content of the folder `drive` in the package to the reader.
3. Run `./treader-setup <path to the reader's drive> open-with` in the package
   folder. It adds tReader to "Open with" for EPUB books. It needs Python 3.
4. Eject the reader and restart it.

Hold a finger on a book in the library and choose "Open with" to open it in
tReader. The package's README says how to make tReader the default for EPUB,
and how to remove it again.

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

| Book                | Clara |      Q | Era Lite |
| ------------------- | ----: | -----: | -------: |
| A novel             | 0.4 s |  0.2 s |    0.6 s |
| A long book         | 1.3 s |  0.6 s |    1.9 s |
| The largest book    | 4.4 s |  2.1 s |    6.4 s |

The readers during the runs:

| Reader   | Processor cores      | Memory    |
| -------- | -------------------- | --------- |
| Clara    | 1, up to 1,000 MHz   | 437 MiB   |
| Q        | 4, at 1,800 MHz      | 935 MiB   |
| Era Lite | 2, up to 1,008 MHz   | 1,000 MiB |

The engine uses one core. [Measurements](docs/measurements.md) has every run
and how it was made.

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
themselves. [The design](docs/design.md#5-text) has the reasons, and
[Measurements](docs/measurements.md) has the comparisons.

More to read:

- [The design](docs/design.md) has the decisions and their reasons.
- [Integration](docs/integration.md) says how the plugin works inside Nickel
  and how the program works with InkView.
- [Devices](docs/devices.md) has what is known about the three readers.
- [Built-in fonts](docs/fonts.md) says where the fonts come from.

## Build from source

The scripts are written for macOS with Homebrew. You need Rust from `rustup`
with the two ARM targets in `rust-toolchain.toml`, and `cargo-zigbuild`. The
Kobo plugin also needs kobuild, see
[Building](docs/integration.md#building).

```sh
scripts/check                          # formatting, lints, tests, Markdown
scripts/build-plugin <new folder>      # the package for the Clara BW
scripts/build-pocketbook <new folder>  # the packages for both PocketBooks
```

`scripts/check` also needs `cargo-nextest` and `rumdl`. [AGENTS.md](AGENTS.md)
holds the rules for the code, and the `AGENTS.md` in each folder its commands
and details. They are written for the AI coding agents that work on tReader,
and they are useful for people too.

## Report a problem

Open an [issue](https://github.com/ThorstenRhau/treader/issues) and say which
reader and firmware version you have. tReader keeps its last errors in the
file `last-error.log` in its folder on the reader. The file can name your
books, so read it before you share it.

This is a personal project. I fix what I can reproduce on my own readers, in
my spare time. I do not take requests for other readers or other firmware.

For a security problem, see [SECURITY.md](SECURITY.md).

## About the history

I developed tReader in a private repository and published it with one fresh
commit on 2026-12-30. The earlier commits held notes about my own books and
readers that I wanted to keep private. The documents still name some of those
commits, and the tags `v0.1.0` and `v0.2.0`.

## Thanks

Thank you to the people behind [KOReader](https://github.com/koreader/koreader)
and [Kobalt](https://github.com/nicoverbruggen/kobalt). Both readers gave me
the inspiration for tReader, and both showed me what a reader on these devices
can be. The bar at the bottom of the page follows the look of KOReader's, and
the font sizes count as Kobalt's do. tReader's default font, Amaron, is by the
author of Kobalt, and the way the plugin shows its screen inside Kobo's
software is adapted from Kobalt.

## Licence

tReader is under the [BSD 3-Clause licence](LICENSE). The built-in fonts are
under the SIL Open Font License. [Third-party notices](THIRD_PARTY_NOTICES.md)
lists the code from others in this repository, and each package has the
licence texts of everything in its programs in `LICENSES.txt`.
