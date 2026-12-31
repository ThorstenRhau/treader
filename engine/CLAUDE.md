# Engine

Instructions for `engine/`, the library that turns an EPUB into pages. Read
[AGENTS.md](../AGENTS.md) first. Paths here are relative to `engine/`.

## Contents

- [Modules](#modules)
- [Examples and measuring](#examples-and-measuring)
- [Books and code rules](#books-and-code-rules)

## Modules

The engine has no Qt, Nickel or InkView types. Its modules are in `src/`.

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
  [The format](../docs/integration.md#the-dictionary-on-pocketbook) and why
  tReader reads it itself. Works on all three devices.
- `test_epub.rs`, `test_fonts.rs` and `test_stardict.rs`: write tiny books,
  fonts and dictionaries for the tests, also those of `kobo` and `pocketbook`.
- `page-images/`: the approved images for the tests in `draw/page_images.rs`.
- `test-pictures/`: small drawn pictures for the tests. Never from a book.
- `examples/`: see [Examples and measuring](#examples-and-measuring).

## Examples and measuring

- `TREADER_LIBRARY=<folder> cargo run --release --example library` reads every
  EPUB under a folder. `--example layout` also lays them out and takes a few
  minutes. Both print counts, and their output must never contain titles, paths
  or text.
- A program that works on a real library gets a write-protected copy, never the
  original. On 2026-12-28 a review program wrote into a library and overwrote a
  book. Where only the original is at hand, run the program under a sandbox
  that refuses every write below the folder, as
  [the run of 2026-12-30](../docs/measurements.md#limits-against-hostile-books-2026-12-30)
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
  [fonts of the book](../docs/design.md#the-fonts-of-a-book). `screen` then opens
  the book with the choice on.

## Books and code rules

- Each module has unit tests with small XHTML and CSS strings. `src/test_epub.rs`
  builds tiny EPUB files.
- A test that needs a new folder in the temporary folder removes an old one
  first. A killed run leaves it behind, and macOS uses process ids again.
- When drawing changes, the page image tests fail and save the new images in
  `target/page-images/`. Compare them with those in `page-images/`, enlarged.
  To approve one, copy it there. If a test fails only on one platform, find the
  cause instead. The images cannot be merged: when a change that alters them
  moves onto a newer main, make them again on the new code and look at them.
- Passing tests do not show that text looks good. Before you call a text change
  good, draw pages and look at them, enlarged.
- The user repairs broken EPUB files in Calibre. tReader reports a clear error
  and does not repair them on the device.
