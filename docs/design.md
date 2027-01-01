# Design

Status: approved 2026-12-27. The engine reads books, lays them out as pages of
positioned glyphs and draws the pages as gray images. Since 2026-12-28 the
plugin runs on the user's Clara and opens its EPUB books. Since 2026-12-29 the
reader for PocketBook runs on the user's Q and Era Lite, where it is the
[default for EPUB](devices.md#the-pocketbooks).
[Still to build or try](#still-to-build-or-try) has what is missing, and
[History](history.md) how it got here.

Marks: **[T]** tested, **[S]** read in a source, **[P]** only a public report
says so, **[U]** unverified. Kobalt is another reader for Kobo, and Nickel is
Kobo's own software. Times come from
[Measurements](measurements.md), device facts from [Devices](devices.md).

## What tReader is

The user selects or opens a book in the device's own library app, and the EPUB
file opens in tReader. tReader does not act as a library app.

So tReader has no library, book list or file browser.

On 2026-12-28, after reading in tReader on the Clara, the user asked to make
tReader the default reader there, so that no file needs to be renamed. So every
EPUB book opens in tReader, except Kobo's own KEPUB (`.kepub.epub`) and books
named `.kobo.epub`. A book that tReader cannot open,
such as one with copy protection, opens in Kobo's reader.
[Which books](integration.md#which-books) has the rule.

Priorities, in order: battery, time from tapping a book to reading, page turn
speed, memory use. None of them counts if the text does not look good.

On 2026-12-28 the user decided that speed without good looking text is not
desirable. So text that looks right comes before speed when the two conflict.
The first case is the [main text size](#4-style): 19 books of a real library
open more slowly so that it is right. Another is the
[cleaner joints](measurements.md#overlapping-contours) of overlapping strokes,
which stay although they are one reason why a new text size
[got slower](measurements.md#the-new-size-in-the-long-chapter).

## The finding that shapes the design

A throwaway program with shaping, hyphenation and total-fit line breaking, but
without CSS or page breaking, gave these times on the Clara **[T]**:

| Work                                      | Short book (495,000 characters) | Long book (2,633,000) |
| ----------------------------------------- | ------------------------------: | --------------------: |
| Parse and lay out the whole book          |                          0.84 s |                 3.1 s |
| Lay out the same book again at a new size |                          0.20 s |                1.13 s |
| Of the first row, total-fit line breaking |                          0.13 s |                0.76 s |

Even if the real engine is twice as heavy, a typical book takes seconds, once.
So tReader needs no page-estimate model, partial-chapter layout or large
document cache, all of which Kobalt has.

Total-fit is also visibly better. On one page of the short book at Clara width,
the widest word space fell from 5.4 to 2.6 times normal, compared with greedy
breaking without hyphens **[T]**.

## 1. Pipeline and data model

1. **Open.** Read the zip directory, the package file, the table of contents,
   `encryption.xml` if there is one and, in a book with font files, every `.css`
   file. A book with copy protection is refused here, so that it is never shown
   as garbage.
2. **Blocks.** Inflate one spine file (one XHTML file in reading order), parse
   it, apply CSS, and produce a flat list of blocks: paragraphs, headings,
   images and rules, with styled text runs. Drop the XML tree.
3. **Layout.** Shape each word once and keep the result by word and font.
   Shaping (choosing and positioning glyphs) is independent of size, so a size
   change only repeats line breaking. Then break lines and pages.
4. **Draw.** Blend cached glyph bitmaps into an 8-bit gray page. A picture is
   read, decoded, scaled and dithered straight into the page, row by row. Its
   bytes are dropped before the next one, and there is no picture cache: the
   three page images are the cache. Before layout, the engine reads each picture
   file once, only as far as its size is, which is at the start of nearly all.

Layout always starts at the beginning of a spine file, so page breaks are the
same however you arrive. At opening, only the file with the saved position is
laid out before the page appears. The rest of the book follows in the
background.

In memory: blocks of the current file, the word cache (cleared at 4 MB), glyph
bitmaps (cleared at 1 MB), page tables, and three page images (previous,
current, next; 4.7 MB in total on the Clara). While the user has chosen the
[fonts of a book](#the-fonts-of-a-book), they are in memory too. The book file
itself is never read whole.

*Alternative:* start layout near the saved position, as Kobalt does. Page
breaks then shift, so we add it only if the gate shows that long files are too
slow.

## 2. Cache on disk

One small file per book, in two parts:

| Part                                  | Content                                                                      | Key                                                                   |
| ------------------------------------- | ---------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Index                                 | Main text style, characters per file, chapters                               | Hash of the zip directory, version                                    |
| Page tables, for the two latest looks | Block, line, position and pictures where each page starts, 16 bytes per page | Index key, and a hash of the settings, screen size and own font files |

With one look the median file has 6 KB, 95 percent up to 18 KB and the largest
573 KB **[T]**. The files are in the folder `cache` beside the saved places,
named by a hash of the book's path. A file that does not fit the book or the
version, or whose own hash at its end shows damage, counts as none and is made
again. `VERSION` in `engine/src/cache.rs` covers the format,
the layout and the built-in fonts, and a test with a made-up book fails when one
of the first two changes. Own font files are hashed whole when they are read, so
a changed one never meets old page starts, and the fonts of a book are covered
by the hash of its zip directory. The letter thickness and the number
of page turns between flashes are not part of the key, because they move no
text. A new field in `Settings` changes the key all the same, so after such an
update each book is counted once again. The position in a page table gives the
page of a chapter without reading its file.

Nothing deletes old files. 100 books take about 0.8 MB, and up to twice that
with two looks. The user can delete the folder at any time, because everything
in it can be made again.

Reopening parses one file and lays out only the paragraphs on the saved page. If
a page starts inside a table with columns, its block is the first one of the
table row, and its line the one in that row. Layout must then begin at the first
block of the table, because all of it decides the widths of the columns.

The cache is written at sleep or close, and only if it changed. The saved
position is written at the same moments, to one text file with a line for each
book. It is written only if a page was turned since the book opened: with
another look, the page with the position starts before it, and looking at it
must not move the position back. The position is also written before each lookup
in the [dictionary](#the-dictionary). Page turns write nothing. A crash can
therefore lose the position since the last sleep or lookup. On the Clara a
[panic](#a-panic-on-the-clara) does not.
[Bookmarks](#bookmarks) are written when they change.

*Alternative:* store the finished layout, as CREngine does. That means far
larger writes for little gain.

### When a file cannot be read

Since 2026-12-31. A missing file counts as empty. After any other error, the
files `places`, `bookmarks` and `book-fonts` are not replaced, because that
would lose the lines of all other books. `last-error.log` then names the file.
Known and accepted after two reviews, while such a file stays unreadable **[S]**:

- No place is saved for any book, and each opens at its start.
- A long press on a word after a page turn shows no definition, because the
  place is written first.
- If `book-fonts` is the file and the user turns **Book's fonts** on, the
  settings are written again at each page.
- If `bookmarks` is the file and a changed bookmark waits to be written, the
  counted pages are not saved either.
- If `bookmarks` can be read again after the book was opened, the next change of
  a bookmark replaces that book's older ones, which were not read.

A read error in the book while its pages are counted keeps the count out of the
cache for that session, except when the book ends too early, which another try
does not change. A style sheet or the size of a picture that fails to load is
not noticed, so page starts made without it can get into the cache **[S]**.

## 3. Position, page numbers, chapters

- **Position** is the spine file plus the number of characters shown before it
  in that file, without white space. Elements hidden by CSS do not count. The
  position survives any change of look, and converts to Nickel's DOM point and
  PocketBook's EPUB CFI **[S]**. Pictures have the position of the text after
  them, so a saved place also has the number of pictures and rules passed at its
  position. Without that number, a place at the start of a page of pictures could
  open an earlier one. A place is on the last page that starts at it or before
  it, so links, chapters and their page numbers all find a picture at the bottom
  of a page on that page. A link or chapter at a rule means what comes after the
  rule. A blank page can have the same place as the page after it, so a book
  closed on it opens again one page later.
- **A book without a saved place** opens where the book says that reading
  starts, so usually after the cover and the title page. An EPUB 3 names the
  start with a `bodymatter` link in the `landmarks` of its nav document, an
  EPUB 2 with a `text` reference in the `guide` of its package file. If a book
  has both, the landmarks win. If the start names an anchor that its file lacks,
  the book opens at the start of that file. The book opens at its first page if
  it names no start, if the file of the start is not in the reading order,
  cannot be read or shows nothing, or if more than half of the book, by the
  sizes of the files in the zip, lies in the files before it. Some books name
  their last file by mistake. Opening at the start is not a jump: there is no
  way back to take, turning back shows the pages before it, and no place is
  saved until the reader moves.
- **Percent** is the number of the page divided by the number of pages, rounded
  down, so that only the last page has 100. The fill of the progress box is the
  same share, and its marks stand at the pages where chapters start. The user
  decided this on 2026-12-28, because the percent and the page number should fit
  together. Until the pages are counted, the share is an estimate: the
  characters up to the end of the page divided by all characters, with the sizes
  of the files in the zip for those that are not read yet. It stays below 100
  while a file that is not read yet follows, because that may hold pages with
  only pictures, and the library would take the book as read. So a book whose
  last file shows nothing can end at 99 on the Clara while its pages are not
  counted because an earlier count crashed.
- **Page numbers** are exact when background layout ends. Until then there is an
  estimate, from the files laid out so far and their sizes in the zip. Before
  the first of them is a long one, such as at the cover, it can be far off, so
  no total is shown until it is exact (decided on 2026-12-28).
- **Chapters** come from the first of these sources that leaves no part longer
  than half of the book without a chapter start: the table of contents, h1 to h3
  headings, paragraphs that look like titles, and spine files, labelled with
  their first words. If none does, the first one with at least two places
  counts, and if there is none, the book has no chapters. Many tables of
  contents in [real books](library.md#contents) name only front matter.
  A title-like paragraph is "Chapter", "Part" or "Book" with a number, a
  prologue or the like, or only a number up to 999, in digits, Roman numerals or
  English words. More than 100 of them are page numbers and do not count. Spine
  files count from ten on, because converted books are cut into a few files at
  places without meaning. The contents list and the marks in the progress box
  need the chapters.
- **The chapter of a page** is the last one that starts on it or before it. So a
  page with a heading in its middle belongs to the new chapter, in the same way
  as the fill of the progress box counts to the end of the page, and as the
  contents give the number of that page. A page that was reached through the
  contents belongs to the chapter that was chosen there: 7,787 of the 80,247
  chapters in a real library share their first page with the next one.
- **Links** to places in the book have an area around their letters on each
  line. A touch means the nearest one, at most 40 px (3.4 mm) away, because the
  number of a note is only about 12 px wide. Links out of the book and links
  around pictures are left out.
- **A note** is what a link leads to if all of this holds. Its label, without
  brackets and full stops, is one character, or two to four digits, roman
  numerals (i, v, x, l) or `* † ‡ § ¶`. It leads to a later place. It is raised,
  or the first or second block there links back to its file. A link that is not
  raised and is all of its paragraph is none, as it is mostly the number of a
  chapter, which leads to the contents. The note ends
  before the next heading, the next element that a link can point to, or the
  next link to an earlier place, but its first six characters never end it, as a
  number can have a paragraph of its own. A note of over 1,500 characters is an
  ordinary link.
- **Jumps** follow a link, or go to a chapter, to a [bookmark](#bookmarks) or
  to a page number, which works once the pages are counted. The last ten places
  that jumps left can be gone back to, one by one. The way back is lost when the
  book is closed, but the place after a jump is saved like any other. That place
  is the target, also in the middle of a page or on the page already shown, and
  a change of the look keeps it on the page. A page number has no target but the
  start of its page, and that of the shown page moves nothing. A link or
  chapter that comes after pictures in its file opens the page with what follows
  it, not that of a picture before it. A link to a picture at the bottom of a
  page opens that page. A link to a missing anchor opens the start of its file.
  One to a missing file, or to a file that cannot be read or shows nothing, does
  nothing. A jump by a link that shows another page counts as a page turn for
  the flash. Go, a chapter, Back and Go to the note leave a panel, so they flash
  at once (section 6).

The page itself has no header or footer text. The menu shows the page number,
the percent, the pages left in the chapter and the time of this reading session.

**Touch.** What a touch means is decided in this order:

1. If something lies over the page, the touch is for that.
2. A swipe to the side turns the page. One that is upright does nothing, unless
   it is a [slide along an edge](#light-at-the-edges). On a page with nothing
   over it, a move is upright only if it goes more than twice as far up or down
   as to the side, about 63 degrees from horizontal (`is_upright` in
   `engine/src/light.rs`). A swipe is a move of 100 px (8.5 mm) or more either
   way (`SHORTEST_SWIPE` in `engine/src/session.rs`). In the bottom two thirds
   of the screen, 40 px (3.4 mm) to the side are enough for a move that is not
   upright (`SHORTEST_SHORT_SWIPE`).
3. A tap in the top right corner sets or removes a [bookmark](#bookmarks), also
   on a link there.
4. A tap on a link follows it, or shows its note.
5. Any other tap in the top third of the screen opens the menu, also at the very
   top, and on a link that leads nowhere or to the same page. In the bottom two
   thirds it does nothing: nothing is drawn or written.

With a panel over the page, every swipe still needs 100 px, and one is upright
from 45 degrees. A short move over a button stays a tap, and a slanted one still
turns the screens of a list.

On 2026-12-29, after reading on the Clara, the user reported that swipes to
change the page often opened the menu by mistake and sometimes changed the
warmth. The user proposed that only a tap in the top half of the screen opens
the menu, and that a light or warmth slide needs a somewhat longer first
distance. Both were built that day, and on the Clara the user
[reported](devices.md#treader-on-the-clara) that the menu rule works **[T]**.

On 2027-01-01 the user reported that swipes still sometimes did nothing, and
sometimes changed the brightness or the warmth. Then the limit between sideways
and upright was 45 degrees, so a steep swipe was upright: in the middle of the
page it did nothing, and from an edge it was a slide. A swipe under 100 px was a
tap, which below the menu's area does nothing. The user approved the same day
the limit of 2 to 1, the 40 px and the menu in the top third only. After the
first use on the Clara that day the user found that all works well **[T]**,
without naming each rule. They are not tried on a PocketBook **[U]**.

The 40 px apply only to the bare page below the top third, where a tap does
nothing except on a link. Elsewhere a slipped tap on a small target (a link, a
button of a panel, the bookmark corner) would turn the page or close the panel.
The accepted cost: a tap on a link or a note mark there that slips 40 px to the
side turns the page. A long press is given up after 30 px (`holdReach` in
`kobo/plugin/plugin.cpp`), so a hold that drifts 40 px to the side also turns
the page on release, and so does a resting thumb that rolls that far. No finger
slip has been measured.

Two more things follow from the rules. On a page whose whole top third is
working links or note marks, the menu opens only after turning the page. And an
upright move of 100 to 199 px along an edge does nothing: no tap, no page turn
and no bookmark from the corner.

**The menu, number pad, contents, bookmarks, search and notes** lie over the
page. On 2026-12-28 the menu opened and worked on the Clara, typing on the number
pad felt good to the user, and a tap on the number of a note showed the note
**[T]**. The user has not reported on the contents there **[U]**. They are built
in `ui`, and `session/panels.rs` decides what a touch in them does.

**The look** is the user's choice of 2026-12-30, from mock-ups. The user
[tried it on the Clara](history.md#tried-on-the-clara) that day, with the
package of `v0.2.0`, and found that all that is new works as expected and looks
good **[T]**. It is not tried on a PocketBook **[U]**. What was tried on the
devices before that day had the same functions behind other buttons.

The rules behind it come from these sources, read on 2026-12-30 **[S]**:

- Only black and white, no large black areas, and bold words with a thick line
  for what is chosen: a
  [design system for e-paper](https://dl.acm.org/doi/10.1145/3772318.3791459)
  (CHI 2026).
- An icon with its word, because
  [few icons are understood alone](https://www.nngroup.com/articles/icon-usability/).
- A check box in place of a button that names its own state, because
  [one label cannot say both the state and what a tap does](https://www.nngroup.com/articles/state-switch-buttons/).
- Minus, value and plus, because
  [steppers](https://www.nngroup.com/articles/input-steppers/) suit small
  changes of an exact value.
- The same sources ask for
  [targets of 9 to 10 mm](https://www.nngroup.com/articles/touch-target-size/).
  The user kept 7.5 mm on 2026-12-30, from what they found on the Clara.
- No source was found on lines of 1 px or round corners on E Ink. On the Clara
  the user found the look good on 2026-12-30, without naming either **[T]**.
  Both wait for a trial on a PocketBook **[U]**.

How it is drawn:

- They are white, end above the progress box, and have a black line of 3 px at
  the top, except the lists, which cover the page. The bar of a match can also be
  [at the top of the screen](#search). A panel may cut a line of the page in
  half. The text is in Amaron at 34 px, and titles at 38 px in weight 600,
  whatever font and size the book has.
- All is black and white, apart from smooth edges. Only the progress box and the
  words of a match on the page have gray.
- The weight of a line says what it is: 1 px between the rows of a list, 2 px for
  the edge of a button and the rule under a head, 4 px for the edge of the main
  action, 6 px under the chosen tab, and 10 px for the bar beside the current
  row.
- Buttons are 88 px (7.5 mm) high with round corners of 10 px, and 20 px are
  between two rows. In three columns they are 304 px (26 mm) wide on the Clara,
  and in the bar of a match 220 px (19 mm) in four. A button in a head is 72 px
  high. The keys of the [keyboard](#search) with a letter or a digit are
  narrower. A touch up to 10 px beside a button means it.
- The main action of a panel has bold words and the thicker edge: **Go** on the
  number pad and **Search** on the keyboard.
- An icon always has its word below it. `ui/icons.rs` has the icons, the tick
  and the round corners as outlines, which the engine draws as it draws letters.
- **Lower buttons**, decided by the user on 2026-12-30, who found them quite big.
  Until then they were 104 px (9 mm) high with 24 px between the rows. 88 px is
  also the height of a row in a list.
- **A narrow screen**, below 900 px, is that of the PocketBook Q (788x1576).
  There words and buttons are 24 px from the sides instead of 48, and 16 px lie
  between two buttons instead of 32, so that a button is 236 px (20 mm) wide.
  Where two buttons are that close, a touch between them that is within 10 px of
  both means the left one. A test draws all that tReader shows around a book on
  the screens of the three devices and checks that each word has room. Wider
  screens, among them the Era Lite, are drawn as the Clara. On 2026-12-29 the
  user accepted the words on the Q after reading there, and found that the menu,
  the contents and the two panels
  [work on the Era Lite](devices.md#pocketbook-era-lite) **[T]**.
- A tap outside closes a panel, and so does a swipe, without a page turn. A tap
  inside it that means no button does nothing, so that a finger that just misses
  one does not close the panel. That is so beside the buttons, on the words of
  the panel, where a button is missing, and on the Clara and the Era Lite in the
  middle 12 px between two columns.
- Everywhere else between two buttons a tap means one of them, because each
  reaches 10 px: between two rows, which are 20 px apart, between the columns on
  the narrow screen, and between two letters or digits of the keyboard.
- For the plugin they are pages like any other, so it knows nothing of them and
  the C interface has not grown. They do not count as page turns. When one of
  them leaves the screen, it flashes (section 6).
- A panel has no saved place of its own. It stays open during sleep, and is gone
  when the book is opened again.

**A narrow screen has some shorter words**, where the usual ones
[have no room](measurements.md#words-on-the-qs-screen-2026-12-28). All are in
`ui/words.rs`. The user accepted those of notes, messages and lists on
2026-12-29, after reading on the Q. Those of the menu and the settings are from
the mock-ups of 2026-12-30, except "Marks" and the page number in two lines,
which are our choice
([the widths](measurements.md#the-new-menu-on-the-qs-screen-2026-12-30)):

| Clara and Era Lite                               | Q                               |
| ------------------------------------------------ | ------------------------------- |
| "Go to page" and "Close book" in the menu        | "Go to" and "Close"             |
| "Bookmarks" in the menu                          | "Marks"                         |
| "10%" over "of the book"                         | "10%" over "of book"            |
| "12000 of 20000" over "page"                     | "12000" over "of 20000"         |
| "Line spacing"                                   | "Spacing"                       |
| "Hyphenation"                                    | "Hyphens"                       |
| "Go to the note"                                 | "Go to note"                    |
| "There is no page 900. The last page is 456."    | "No page 900. The last is 456." |
| "Not possible: the pages are not counted."       | "The pages are not counted."    |
| "Tap the top right corner of a page to set one." | The same in two rows            |

A page number in a book of less than 10,000 pages stays in one line.

The menu, from the top down. It is 395 px high on the Clara, and 483 with a way
back:

- The chapter, cut with an ellipsis if it is too long.
- A row of numbers, each with its words below it: the page, the percent, the
  pages left in the chapter and the session time, as "12 min" or "1 h 5 min" over
  "read". They reach from margin to margin with equal space between them. A tap
  on the page number is the same as Go to page.
- The time is without sleep: it stops when the plugin saves the place, and runs
  again when the plugin's timer first asks for prepared pages after a wake. A
  clock that is set back adds nothing.
- The pages left are "47 pages" or "1 page" over "left in chapter", or "Last
  page" over "of the chapter". They are the pages after the shown one, up to the
  page before that of the next entry in the list of chapters, at any level, or up
  to the end of the book. So a chapter chosen in the contents that shares its
  first page with the next one is on its "Last page". The number shows once the
  pages are counted, on a page whose chapter has a title.
- **Back** has a row of its own, all of which means it, only when there is a
  place to go back to. The menu then grows upwards, so nothing below moves.
- A bar of five cells, each an icon with its word: **Contents**,
  **[Search](#search)**, **Go to page**, **Settings**, which opens the
  [Text tab](#the-text-panel), and **Close book**. A tap anywhere in a cell means
  it. Search works at once, also while the pages are counted.
- Until the pages are counted, it says "Counting pages" and shows no number,
  since an estimate looks like something to jump to. Contents and Go to page then
  answer "Not yet: the pages are being counted." They work as soon as the count
  is done, also in a menu that is open. In a book whose count
  [crashed](integration.md#a-book-that-crashes-or-hangs-treader) the menu says
  that its pages are not counted.
- A book without chapters has **Bookmarks** where **Contents** would be. So has
  a book whose count crashed, if its chapters are not known. While the pages of
  a new book are counted, it is **Contents**, which answers "Not yet", so the
  list of bookmarks opens only after the count.

The number pad, which the user approved on 2026-12-28 with keys of 104 px. The
keys of 88 px were on the Clara in the trial of 2026-12-30, in which the user
found that all that is new works, without naming the pad **[T]**. They are not
tried on a PocketBook **[U]**:

- It takes no more digits than the last page has. The range, for example "1 to
  456", is below the number. "Go" without a page of that number says why it does
  nothing: "There is no page 900. The last page is 456."

The contents:

- 13 chapters on each screen, in rows of 88 px, with their page numbers. They
  open at the current chapter, which is bold with a black bar at the edge of the
  screen. Each level is indented by 40 px, up to four levels.
- Swipes to the side, up and down and two buttons turn the screens. A swipe does
  not close this list. Only the rows on the screen are prepared, so the longest
  list of a real library, with 3,225 chapters, opens as fast as a short one.
- The two buttons are squares at the lower left, "‹" and "›", with the shown
  screen between them, such as "1 of 3". At the first and the last screen one of
  them is missing, and the other stays where it is. A list of one screen has
  neither them nor the count. So it is in every list, also on a narrow screen,
  which had no such buttons until 2026-12-30.
- **Contents** and **Bookmarks** are two tabs in the head, and a tap on the other
  one shows its list. A book without contents has only the tab of the
  [bookmarks](#bookmarks).

### Bookmarks

On 2026-12-28, after reading a chapter on the Clara, the user missed a bookmark
that can be recalled later, set with a single tap in the top right corner of the
screen. All of it is built and checked on the Mac, and the user found that
bookmarks work on the Clara (2026-12-28) **[T]**.

- A tap in a square of 130 px (11 mm) at the top right sets a bookmark on the
  page, and a tap there on a page that has one removes it. The page is shown
  again without a flash, and it is no page turn. A swipe that starts there turns
  the page, and while a panel is open the corner means nothing of its own.
- **The sign** is a black folded corner with sides of 32 px (2.7 mm). It is drawn
  on a copy of the page, so a prepared page never keeps an old one. In margins of
  24 px and more it covered no text, see
  [Measurements](measurements.md#the-sign-of-a-bookmark-2026-12-28).
- **A bookmark is the [place](#3-position-page-numbers-chapters) where its page
  started**, not a page number. After a change of the look it is on the page that
  holds that place. Bookmarks that then share a page are removed together. A
  blank page and the page after it can both show the sign, as they can have
  [one place](#3-position-page-numbers-chapters).
- **The list** has the bookmarks in the order of the book, drawn and turned as
  the contents are: the first words of the page, below them the chapter if there
  is one, and the page number once the pages are counted. A tap on a row jumps
  there, so **Back** leads back. A list without bookmarks says how to set one.
- **Kept** in the file `bookmarks` beside the saved places, one line each: the
  three numbers of the place, the path of the book, a tab and up to 90 characters
  from the start of the page. It is written at once, in a way that a crash cannot
  leave half a file, and again at sleep if that failed. Other lines stay as they
  are, also those that cannot be read, and so does the bookmark of a file that
  the book no longer has, which is not shown. An older tReader leaves the file
  alone. Nothing goes into Kobo's own bookmarks or database.
- **Order in the file:** the bookmarks are not sorted when they are read. Only
  `write_bookmarks` writes them, from a list that insertion keeps in the order
  of the book, as since the first version with bookmarks (`98cb79e`). So a file
  that was put out of order by hand is shown and searched in that order.

### Search

On 2026-12-30 the user asked to search for a word or phrase in the open book, to
step through the matches, and that upper and lower case do not matter. Similar
matches were asked for if their cost is reasonable, and
[it is](measurements.md#search-2026-12-30). The user
[tried it on the Clara](history.md#tried-on-the-clara) on 2026-12-30 and found
that it works as expected **[T]**. It is not tried on a PocketBook **[U]**.
`search` finds the matches,
`session/search.rs` decides what a touch does, and `ui` draws the panels.

What matches:

- The typed words and the text of the book are compared without case, without
  marks on the Latin letters of most European languages and of pinyin (å and ä
  are a, ø is o), but not of Vietnamese, and without apostrophes, so "dont"
  finds "don't". The apostrophes are the straight one, both curly single quotes
  (U+2018 and U+2019) and U+02BC. Soft hyphens and characters without a width
  (U+200B, U+200C, U+200D and U+2060) are passed over too. Any run of
  spaces, punctuation and dashes counts as one space, so "well known" finds
  "well-known", and a phrase is found across a line break or a comma.
- A match can be a part of a word: "art" finds "party". It lies within one
  paragraph, heading or table cell.
- The search reads the book from its start and stops at 100 matches. It needs no
  page numbers. It skips a file that cannot be read.
- **Similar matches** have at most 1 letter or digit added, left out or changed
  if 4 to 7 characters are typed, and at most 2 from 8 on. Shorter words have none.
  They are shown only if the book has no exact match, because they would
  otherwise crowd out the exact ones.
- The search runs inside the touch that asks for it, and the screen does not
  change meanwhile. On the Clara a search through the whole book took 0.4 s for
  a short book and 4.4 s for the one with the most work
  ([measured](measurements.md#search-on-the-devices)) **[T]**.

The keyboard:

- It is tReader's own and not that of Nickel or InkView. So it looks the same on
  the three devices, the tests reach it, and the C++ part of the plugin stays
  small.
- It has the 26 small letters as on a QWERTY keyboard, a row of digits above them,
  and **Delete**, **Space**, **Search** and **Cancel**. There are no keys for
  capitals, marked letters and punctuation, because the comparison passes over
  them. It does not pass over digits, so without keys for them a year such as
  "1984" could not be found. The user decided on them on 2026-12-30.
- It covers more than half of the Clara's screen, from 560 px down.
- A key with a letter or a digit is 86 x 88 px (7.3 x 7.5 mm) on the Clara, with
  12 px between two, and 66 px wide with 8 px between two on the Q. A tap between
  two of them means one of the two. A tap beside the two shorter rows does nothing.
- It takes 60 characters. If they are wider than the line, their end is shown.
- **Search** without words says "Type a word first." Without any match it keeps
  the words and says "No match in this book."

The matches:

- The list is drawn and turned like the bookmarks: the words around the match,
  the chapter, and the page number once the pages are counted. The words start at
  most 16 characters before the match, so that the match has room in a row on the
  Q. The heading is "Matches", "First 100 matches", "No exact match. Similar:" or
  "First 100 similar matches". **New search**, right of it, opens an empty
  keyboard.
- A tap on a row goes to the page. The words of the match are on light gray
  there, whole words also if only a part matches. If the match runs over the end
  of a page, the part on the shown page is marked.
- A bar says which match it is, such as "Match 3 of 20" or "Match 3 of the first
  100", and has **Previous**, **Next**, **Results** for the list, and **Close**.
  The Q has no room for Close, and a tap on the page does the same. The bar is
  above the progress box, or at the top of the screen if it would cover the match
  there.
- The matches are kept until the next search or until the book is closed, also
  when the look changes. **Search** in the menu then opens the list, at the match
  that was last gone to, or else at the first one from the shown page on.
- **The way back:** a walk through the matches notes one way back, however many
  steps it has, so it does not use up the ten. **Back** leads to the page where
  the walk began, also if that page has a match itself. A walk goes on through
  **Previous**, **Next** and **Results**. It ends when the bar or the list is left
  for the page or for a new search, and the next match begins another one. A walk
  that never leaves its first page notes nothing.

### The Text panel

The user asked on 2026-12-28 to change the font, the size and the line spacing
in the reader, and later that day also the margins, the letter thickness, the
alignment, hyphenation, the progress box and how often the screen is refreshed
with a flash.
**Settings** in the menu opens a panel with two tabs, **Text** and **Layout**,
because one with all of it would cover the page that serves as the live example.
It is at the bottom, as low as the rows of its tab allow. A tap on the other tab
shows it, and **Done** closes the panel.

A row with a number has the name of the setting at the left, and at the right a
button with a minus sign, the value and a button with a plus sign. Minus lowers
the number and plus raises it. At an end a button does nothing.

The Text tab is about the letters:

| Row       | At the right                                               |
| --------- | ---------------------------------------------------------- |
| Size      | Minus, "9" or "9.5", plus                                  |
| Thickness | Minus, "1", plus                                           |
| Font      | One button with the name of the family, which opens a list |

- [Size](#the-text-size) is in points and goes in steps of 0.5 from 6 to 17
  (25 to 71 px on the Clara).
- [Letter thickness](#5-text) goes in steps of 1 from 0, the font as it is, to
  6. From pages drawn on the Mac: a step is hard to see by itself, 6 looks like
  a semibold with letters that are still open at 24 px, and at 10 they close up
  **[T]**. How it looks on the Clara is not known **[U]**. The words of the
  panels are drawn with the chosen thickness too.
- The button with the font opens a list over all of the page, drawn as the
  contents are:
  **Book's fonts** if the book [carries fonts](#the-fonts-of-a-book), the
  built-in families, then the complete own ones in alphabetical order, with the
  shown one marked, on as many screens as they need. A tap on a name, or
  **Cancel**, goes back to the panel. A family that cannot be read leaves the
  page in the old font, and the panel says "Cannot read the font" and its name.
- **Done**, a tap above the panel or a swipe closes it with a flash, as the menu.
- Each change lays the page out at once, from the place where the reader was
  before the first change, until a page is turned or jumped to. So trying sizes
  and going back shows the same page, and the saved place does not move. The
  pages are then counted again in the background. The counts of the two latest
  counted looks are kept, so going back to one needs no new count. A change
  that moves no text, of the thickness or of the flashes, keeps the page and
  its count.
- A change holds for all books, except **Book's fonts**, which holds for the
  book. It is kept in `settings.txt` in the plugin's folder, written once the
  page with it is drawn, so that a look that crashes the drawing is not kept. A
  page turn writes nothing.
- The books with **Book's fonts** are in the file `book-fonts` beside the saved
  places, one path on a line, written at the same moment. An older version of
  tReader leaves it alone, and `places` and `settings.txt` are as before. A tap
  on a family takes the book off the list and makes that family the user's.

The file has one named value on each line, which can also be edited by hand:

```text
font = Amaron
size pt = 9
thickness = 1
line spacing = 125
margins = 24
full refresh = 6
alignment = left
hyphenation = on
progress box = on
```

It is read when a book opens. A line that is missing, unknown or has an
impossible value leaves the default for that value only, so a file with only
some of the lines works. A number outside the range of its buttons is
impossible. A family that cannot be read gives Amaron, and `last-error.log`
says why. Its name stays in the file, so that it works again once the font is
complete.

#### The text size

On 2026-12-28 the user found that the numbers of the size in pixels meant
nothing, and asked for a default of 9, as in KOReader and Kobalt. So the size is
in typographic points of 1/72 inch, as in Kobalt.

- **Pixels:** the engine lays out whole pixels, `round(points * dpi / 72)` with
  the dpi of `Settings::screen`, which is 300. So 9 is 38 px, the size from
  before, and 8.5 and 9.5 are 35 and 40 px. The user found that the size in
  points works on the Clara (2026-12-28) **[T]**.
- **File:** the line is `size pt`. A line `size` from an older version is in
  pixels and is ignored, so the size is then 9. Only whole and half points
  count.
- **Kobalt** **[S]**, read on 2026-12-28: its number is points, turned into
  pixels [in the same
  way](https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/support/reading_density.h).
  Its own default is 11, and 9 is what the user had set. It goes from 6 to 48
  points, in steps of 0.5 below 32.
- **KOReader** **[S]**, read on 2026-12-28: its main number is another scale.
  The pixels are the number times about 1.79 on the Clara without a DPI of the
  user's own, from the [width of the
  screen](https://github.com/koreader/koreader-base/blob/master/ffi/framebuffer.lua)
  (`scaleBySize`), rounded up. So about 21 there is 9 points here. The [lowest
  number](https://github.com/koreader/koreader/blob/fa1386ed2c5ce69f42b56daa1fa53c28b4606c91/frontend/ui/data/creoptions.lua)
  is 12 and the [default
  22](https://github.com/koreader/koreader/blob/fa1386ed2c5ce69f42b56daa1fa53c28b4606c91/defaults.lua).
  Only a long press on the name of the setting [shows
  points](https://github.com/koreader/koreader/blob/fa1386ed2c5ce69f42b56daa1fa53c28b4606c91/frontend/ui/data/optionsutil.lua),
  such as "21 (9.12 pt)".

### The Layout panel

This is the other tab of the panel:

| Row          | What it has                                                      |
| ------------ | ---------------------------------------------------------------- |
| Line spacing | Minus, "125%", plus                                              |
| Margins      | Minus, "24", plus                                                |
| Full refresh | Minus, "6 pages" or "1 page", plus                               |
| Check boxes  | "Justified", "Hyphenation" and "Progress bar", each with its box |

A check box has a tick when its setting is on, and a tap on the box or its word
changes it. The three parts of that row that a tap can mean meet in the middle
between a word and the next box. Without hyphenation, a word is still cut if it
is wider than the line. In `settings.txt` the last one is still `progress box`.

On the Q's narrow screen some of these words are
[shorter](#3-position-page-numbers-chapters). Those of the Text tab all fit.

Below the check boxes, at the right margin, is the version of tReader, because
the user asked on 2026-12-30 to be able to see which version runs on each
device. It is what `git describe` says of the built
commit: `v0.1.0` on the commit of a tag, and `v0.1.0-3-g1a2b3c4` three commits
after it, with `-dirty` when changes were not committed. The scripts that build
for a device pass it to the build, see
[Versions and releases](releasing.md). Any other build shows `dev`. The longest
version that is likely, such as `v10.10.10-999-g1a2b3c4-dirty`, has room on the
Q. It was in the menu for a part of that day.

- Line spacing goes in steps of 5 from 90 to 170 percent ([why](#line-spacing)).
- Margins are one value: the sides, with the top and the bottom half of it. It
  goes in steps of 8 px (0.7 mm) from 16 to 80 (1.4 to 6.8 mm). At 8 px the
  ink of the sample reached the screen's edge and past it, see
  [Measurements](measurements.md#margins-and-the-other-layout-settings-2026-12-28).
  The buttons of the contents would cover its last row from 136 px on.
- The refresh, the flash of the whole screen, comes from every page to every
  20th, in steps of 1 ([section 6](#6-battery)). How much ghosting a high number
  leaves is not known **[U]**.
- Without the progress box, the text gets its 24 px. At the default size and
  spacing that is less than a line, so a page holds as many lines as with it.
  The panels and the menu stay where they are, with blank paper below them, so
  no button moves when the box goes or comes.

### Line spacing

Line spacing adds to each line a share of its text size, or of the size of the
main text if that is smaller, so it changes headings less than the text
(`engine/src/layout/look.rs`). The low end, 90 percent, is the user's decision
of 2026-12-28. Lines touch there on nearly every page, which the user accepts,
and the page above the panel shows it. At 110 percent about one page in a
thousand touches at 38 px, and a few in a hundred at 24 px **[T]**, see
[Measurements](measurements.md#line-spacing-2026-12-28). The high end, 170
percent, is our choice: there the lines still read as one text.

Below 110 percent, the tails of the last line of a page would reach into the
space above the progress box, and a note panel would cut them off. Both ends of
the text area then keep free what a line has lost compared with 110 percent, at
most 8 px (`engine/src/settings.rs`). From 110 percent up, the pages are the
same as without this.

A note:

- It is in the font of the book at 90 percent of its size, with the main style of
  its own paragraphs. It covers at most 60 percent of the screen, and a tap
  anywhere closes it.
- A note without room shows its start and a button **Go to the note**.

**The progress box** is a narrow outlined box in a strip that tReader reserves
below the text. It is filled with gray up to the current place in the book and
has a black mark at each chapter. It is in the style of KOReader's footer bar
but drawn by our own code, since KOReader is AGPL.

On 2026-12-28 the user chose box A of three, from pictures on the Mac, and later
that day saw it with its chapter marks on the Clara **[T]**.

- It is 14 px high (1.2 mm), with a black outline of 2 px. The part read is gray
  170, and each mark is black, 2 px wide and as high as the inside of the box.
- It is as wide as the text, stands on the bottom margin and has 10 px above it.
- All chapters of all levels get a mark. A mark less than 6 px from the one
  before it, or from an end of the box, is left out, so the Clara shows at most
  169.
- It is filled up to the end of the page, so it is full on the last one.
- The box and its space take 24 px from the height of the text
  (`Settings::strip`). A height of 0 shows no box, which the user can choose in
  the [Layout panel](#the-layout-panel).
- Until the pages are counted, the fill is an estimate and there are no marks.
  They then come with the next turn. The page on the screen is not drawn again
  for them.

`Reader` draws the box with each page, so a prepared page has it and a turn costs
nothing more.

### Light at the edges

On 2026-12-28 the user asked to adjust the brightness and the colour
temperature of the light by swiping up and down at the far left and far right of
the screen. Built that day, and the user saw the slide work on the Clara
**[T]**. Of the notice of the value, added later that day, the user found that
it looks and works well, without ghosting **[T]**.

- A slide up or down along the left edge changes the brightness, along the right
  edge the colour temperature. Up is brighter and warmer.
- Each edge is 13 percent of the width, 139 px or about 12 mm, as for the
  brightness in Kobo's reader.
- The right edge takes in the top right corner, where a tap sets or removes a
  [bookmark](#bookmarks). A touch there that stays a tap is the bookmark's. A
  slide that starts there changes the light and sets no bookmark, also if the
  finger comes back before it leaves. From there it has little room upwards, so
  it mostly makes the light colder.
- It starts at any moment at which a finger that came down in an edge is down,
  200 px (17 mm, twice as far as a swipe) or more up or down from where it came
  down, and more than twice as far that way as to the side. Once the slide has
  started, that finger belongs to the light until it leaves, also outside the
  edge and if it comes back.
- The 200 px were 100 px until 2026-12-29. Until 2027-01-01 a slide only had to
  go further up or down than to the side, and page swipes
  [still changed the light](#3-position-page-numbers-chapters), where the trial
  of the limit of 2 to 1 is noted too.
- Meanwhile another finger does what it always does, but starts no second
  slide. So a thumb that holds the reader and moves that far on an edge changes
  the light, and the other hand still turns pages and, in the top third, opens
  the menu. A slide that has started goes on under a menu that is opened this
  way.
- The light counts from where the slide starts, not from where the finger came
  down, so it does not jump. A move of the whole height of the screen would be
  the whole range, 0 to 100 percent or 6400 to 1500 K. One slide reaches about
  86 percent of it, because of the first 200 px.
- A tap or a sideways swipe in an edge works as before, unless on the way the
  finger is at such a place. That also holds if it ends as a tap, or first went
  far to the side.
- With the menu, another panel, a list or a note open, no slide starts.
- A small notice in the middle of the page says the value: `Brightness 45%` for
  the left edge, `Warmth 30%` for the right one. The user asked on 2026-12-28 to
  be told which warmth and light value was set. Brightness is Nickel's 0 to
  100. Warmth is a percent of the range from 6400 K, 0 percent, to 1500 K, 100
  percent, so that up is more for both.
- The notice shows when the shown percent has not changed for 150 ms, and when
  the finger lifts. The panel takes about a quarter of a second for it, while
  the light changes at once. So a finger whose percent changes more often than
  every 150 ms sees no number until it slows, rests or lifts. A slow slide
  shows the numbers on the way.
- It goes 1.5 s after the finger has lifted, or before that with the next page,
  menu or other thing that redraws the screen, and at sleep. It takes no touch.
  It comes and goes without a flash, like the sign of a bookmark, and counts as
  no page turn.
- It is a white box with a thin frame, because large black areas leave traces,
  and it stands where a thumb at either edge does not cover it.
- A slide on the right switches Nickel's automatic temperature off, or the new
  value would not stay.
- Kobo's setting "Swipe left edge to adjust brightness" is not obeyed for now.

[The plugin](integration.md#light) has how the light is set and stored. The
engine says which light a finger changes and the new value
(`engine/src/light.rs`), and draws the notice over the page
(`engine/src/ui/notice.rs`). The plugin calls Nickel and times the notice.

**On PocketBook** the same rules are built in `pocketbook/src/host.rs`, on
2026-12-29. The user tried them on the Q that day and answered yes to each of:
a slide starts on each edge, up on the right edge is warmer, the value is still
there after a lock and after a restart, and the notice shows and leaves
**[T]**. On the [Era Lite](devices.md#pocketbook-era-lite) the user slid along
both edges that day, and it works as expected **[T]**. Which light the right
edge changed there was not reported. What differs:

- InkView has one pointer, so there is no other finger. A page button still
  turns the page during a slide, which then goes on.
- InkView's values are whole percents, so a light is set only when its percent
  changes. Warmth is InkView's colour, 0 to 100, and 100 is the warm end, as
  the user saw on the Q **[T]**. The engine's Kelvin only serve to count.
- A light that is switched off counts as 0. The end of a slide switches it on,
  or off at 0. On the Q a slide turns a light on that was switched off, the
  user found on 2026-12-29 **[T]**.
- If InkView cannot read or set a light, its edge starts no slide.
- A slide on the left switches the automatic brightness off, one on the right
  the automatic warmth, also if the light ends where it was. tReader does not
  switch them on again.
- At a lock, at Home and at USB, a slide ends and its value is kept. That may
  switch on a light that is off, which is not tried: on 2026-12-29 the user
  judged a lock during a slide to be unrealistic.

[InkView](integration.md#the-light-on-pocketbook) has the calls and what is
still open.

### The dictionary

Asked for on 2026-12-28: a long press on a word shows its dictionary
definition.

All three devices have the same dictionary and the same panel. Decided by the
user on 2026-12-29:

- tReader reads a StarDict dictionary of the user's itself, as Kobalt does, and
  shows concise definitions in a panel of its own. This was for the Q.
- The Clara gets the same: the dictionary made for the PocketBook is ported to
  it. Nickel's window is gone.

Decided by the user on 2026-12-28, and it still holds:

- A hold of 350 ms, as in Kobo's reader.
- A long press on a link looks up the word, and only a tap follows the link.
- No Wikipedia or web search buttons, only dictionary lookup. For anything
  online the user takes a phone or a computer.
- English first, and only English to start with.

What has run where:

- It [works on the Q](history.md#the-dictionary-on-the-q), as the user found on
  2026-12-29 **[T]**.
- It [works on the Clara](history.md#tried-on-the-clara), as the user found on
  2026-12-29 **[T]**.
- It [works on the Era Lite](devices.md#pocketbook-era-lite), as the user found
  on 2026-12-29 **[T]**.
- The order of the headwords in rule 3 below is newer than the first two of
  these trials. It
  [works on the Q](history.md#the-dictionary-on-the-q) and
  [on the Clara](history.md#tried-on-the-clara), as the user found later on
  2026-12-29 **[T]**. The Era Lite has only run this order.

What was before:

- On the Clara, Nickel's own dictionary window, built and tried there on
  2026-12-28 **[T]**. What was read about it is in
  [Kobo's dictionary](history.md#kobos-dictionary). tReader does not decrypt
  Kobo's dictionary and does not take the text of a definition out of Nickel.
- On the Q, earlier on 2026-12-29, the panel with the text of PocketBook's own
  dictionary. That dictionary is where tReader's user may not read, as
  [three trials on the Q](history.md#pocketbooks-own-dictionary) showed **[T]**.

**How it behaves,** on all devices:

- A finger that rests for 350 ms within 30 px (2.5 mm) looks the word up while it
  is still down, and its release then does nothing. More movement ends the long
  press.
- Without a word under the finger (white space, a picture, a number, a numbered
  or starred mark of a note), or while a panel is open, nothing happens at
  350 ms, and the release is the tap it always was. So such a hold in the top
  right corner sets a bookmark.
- A word is what stands between signs that are no letters. A hyphen, a dash or a
  slash in the text divides it, an apostrophe inside stays, a final "'s" goes,
  and accents stay. A word that the end of a line or page hyphenates, or that a
  change of style divides, is looked up whole. The part of it that is a drop cap
  alone is not found. Letters after a digit, as in "21st", are no word.
- Limits of this first version: "U.S." gives "U" and "e.g." gives "e", "MP3"
  gives "MP", and a note mark of letters joins its word ("river" with the mark
  "iv" gives "riveriv").
- The place is written before each lookup, and nothing else for it, so that a
  lookup that ends the program does not lose it.
- The dictionary is in the folder `dictionary` of tReader's folder on the drive:
  the first `.ifo` file, by path, in that folder or in a folder directly inside
  it, with the files `.idx`, `.dict.dz` and `.syn` of the same name. Names that
  start with a dot are skipped, because macOS leaves such files beside the ones
  that it copies. The user's is `en-en` of [koreader-dicts][kdicts], in the
  folder `dictionary/en-en/`.
- The first long press after a dictionary was copied takes longer: tReader
  then writes two side files beside it, of 3.3 MB and 6.1 MB for the user's,
  with the place of every entry. That takes
  [115 ms on the Mac](measurements.md#the-dictionary-on-the-mac-2026-12-29).
  The user found it quick on the Q, where nobody measured it, and reasonably
  fast the first time and then quick on the Era Lite **[T]**. On the Clara it
  took a second, maybe 2 seconds, by the user's count on 2026-12-29, and was
  quick after that **[T]**. There it is one call on Nickel's GUI
  thread, and Kobo's [`sickel`](integration.md#the-plugin) restarts a device
  whose Nickel does not answer for 10 or 60 seconds, so a much larger
  dictionary could come near that. The place is written before, and a side
  file that was finished stays.
- Three rules choose what a touched word shows. The agent that built the
  reader chose them on 2026-12-29, after lookups in the user's dictionary on
  the Mac. The user was told, and decided the new rule 3 on 2026-12-29 after
  the trial on the Clara.
  1. The word is asked for in small letters and as it stands in the book, if
     that differs, and what both give counts. So a word at the start of a
     sentence finds the common word as well as the name: "Rose" finds "rose"
     and "Rose". The page gives the word with straight apostrophes and
     without soft hyphens. Since 2026-12-31 both are asked for as a
     dictionary spells them: a joined letter such as "ﬁ" (U+FB00 to U+FB06)
     as its letters, and a letter with an accent that stands apart after it
     as one letter, as the "e" and U+0301 of "café". That covers the accented
     letters of Latin-1 (grave, acute, circumflex, tilde, diaeresis, ring and
     cedilla). Another accent that stands apart stays, and such a word is
     still not found.
  2. For each of these, the dictionary gives the headword with exactly these
     letters, and the headwords that its list of word forms names: "weir" for
     "weirs", and both "ran" and "run" for "ran", which has an entry of its
     own. If there is neither, it gives the same two with the letters of ASCII
     folded to one case.
  3. Of all these headwords, each once, three are shown, each under its name.
     First come the touched word's own entries, which rule 2 found as
     headwords, then those that only the list of word forms names. In each of
     the two groups the longest definition comes first. A common word has a
     long definition in this dictionary, and the rare and dialect words that
     share a form with it have short ones. So "ran" shows "ran", "run" and
     "rin", "Rose" shows "rose", "Rose" and "rise", and "geese", which has no
     entry of its own, shows "goose". Until 2026-12-29 the three longest of all
     were shown. The list of word forms also links spelling variants and
     dialect words, so such a word with a longer definition stood before the
     touched one: "with" showed "withe" first, and "car" showed "cat"
     ([measured](measurements.md#the-touched-words-own-entry-first-2026-12-29)).
- Before these rules, with the headword alone, "feet" and "was" showed only
  rare senses of their own, and with the word as it stands first, "Rose" and
  "Will" showed only the names. A word without an entry of its own still shows
  the longest first, which the third rule does not fix: "blew" shows "blue"
  before "blow". "don’t" shows "don't" first, and then "done", which the list
  of word forms names for it. An own entry also takes one of the three places
  from the others: "is" showed "us", "I" and "be", and now shows "is", "us" and
  "I", without "be".
- The panel is tReader's own, in the look of a note: at the bottom of the page,
  at most 60 percent of the screen, in the book's font at the size of a note.
  It is always at the bottom, also when the word is there, and no line marks
  the word.
- The first line of an answer names the headword that the dictionary found, in
  bold, so that another word is not taken for the touched one. Then comes the
  definition, one paragraph for each of its lines, with a gap of half a line
  between them, no indent and a ragged right edge, whatever the book has. Bold
  and italic stay, and colours go.
- Left out of a definition, to keep it concise: a line that is a quoted
  example, which is all italic and stands between “ and ”, and a line that is a
  pronunciation, which starts with a slash or `[` and ends with a slash or `]`.
  In the user's dictionary that leaves out 90 536 of the 90 566 pronunciations
  and [no other line](integration.md#the-dictionary-on-pocketbook).
- A word that is not found shows itself and "No definition found." So does a
  find without text, under its headword. Without a dictionary the panel says
  "No dictionary." and why, with the name of the file that is missing or
  wrong. So every long press on a word shows a panel.
- A definition that has no room in the panel is shown in parts. A swipe
  forward shows the next part and back the one before, and at either end
  nothing happens. A small counter such as "2 / 5" stands below the text, and
  every part is as high as the highest panel, so that the panel stays in place.
  A definition of one part is as high as its text, and a swipe does nothing
  there.
- A tap above the panel closes it, turns no page and flashes the screen, as a
  note leaves. The count to the next flash then starts again. A tap on the
  panel does nothing. Sleep and a lock keep the panel. The user tried the taps
  on the Q on 2026-12-29 **[T]**. On the Clara and the Era Lite the user was
  asked to try them the same day, and found that
  [everything works](history.md#tried-on-the-clara) on the Clara and that
  the [dictionary works well](devices.md#pocketbook-era-lite) on the Era Lite
  **[T]**. Which taps were tried on those two was not reported.

**What differs between the devices:**

| Device     | Folder for the dictionary     | Parts turn with         | Also ends a long press                                    |
| ---------- | ----------------------------- | ----------------------- | --------------------------------------------------------- |
| Clara      | `.adds/treader/dictionary/`   | A swipe                 | A second finger, sleep, USB                               |
| PocketBook | `system/treader/dictionary/`  | A swipe, a page button  | The slide of a light, a page button, a lock, Home and USB |

- InkView has one pointer, so on a PocketBook no second finger ends a long
  press.
- On the Clara the plugin times the 350 ms and measures the 30 px. On a
  PocketBook `pocketbook/src/host.rs` does, and the device is
  [held awake](#pocketbook) meanwhile.
- If the place cannot be written, no device shows a panel, and the reason is in
  `last-error.log`. On the Clara the release is then a tap, and on a PocketBook
  it does nothing.

The engine does the rest for all devices. `layout/words.rs` finds the word: each
page keeps where the parts of its lines are, and the text of the book gives the
whole word. `dictionary/stardict.rs` reads the files of the dictionary, and
`dictionary.rs` chooses the forms and turns the HTML of a definition into the
paragraphs. `ui/definition.rs` lays the text out and draws the panel, which
`Session::define` opens.
[The dictionary on PocketBook](integration.md#the-dictionary-on-pocketbook) has
the format with its sources and what the user's dictionary holds.

Free dictionaries, looked up on 2026-12-28, with sizes asked from the servers
without downloading. The last one is the user's on all three devices since
2026-12-29. It takes 119 MB on the drive, and 128 MB with tReader's side files:

| Dictionary                                        | Licence      | Size                                  | Content                                         |
| ------------------------------------------------- | ------------ | ------------------------------------- | ----------------------------------------------- |
| [Wiktionary, English, for Kobo][rd-en]            | CC BY-SA 4.0 | 58 MB, 71 MB with word origins        | 1.5 million words and forms                     |
| [Wiktionary, Swedish, for Kobo][rd-sv]            | CC BY-SA 4.0 | 7.5 MB, 8.1 MB with word origins      | 552,000 words and forms, explained in Swedish   |
| [Open English WordNet][oewn]                      | CC BY 4.0    | 11 MB (2025 edition, XML)             | 154,000 entries, no pronouns or prepositions    |
| [English WordNet and Wiktionary][kdicts] StarDict | CC BY-SA 4.0 | 92 MB, with a list of forms           | Kobalt's choice for other devices               |

The first two are by reader.dict, in [Kobo's format][dicthtml], and go in
`.kobo/custom-dict` by [their guide][rd-howto], for Kobo's reader. tReader
reads only the last one.

[rd-en]: https://www.reader-dict.com/en/download/en
[rd-sv]: https://www.reader-dict.com/sv/download/sv
[rd-howto]: https://www.reader-dict.com/howto/kobo?dict=en-en
[oewn]: https://en-word.net/
[kdicts]: https://github.com/DanielGregorini/koreader-dicts
[dicthtml]: https://pgaskin.net/dictutil/dicthtml/format.html

## 4. Style

There is one CSS cascade: type, class, id, descendant, child, adjacent sibling
(`+`), attribute and `:first-child` selectors, plus inline styles. The rules in
`@media all` and `@media not amzn-mobi` blocks apply, and other `@media` blocks
are skipped.
Those for `screen` are skipped too: in the library, the only pages they would
change are changed by margins on the body, which would make pictures smaller
and not the text. A whole style sheet is skipped if its `<link>` or `<style>`
element has `media="print"`, since 2026-12-31. With another `media` it applies.

A book can come from anywhere, so two limits keep a rule from filling the stack
or freezing the device. Since 2026-12-30:

- A rule whose selector has more than 64 parts, such as the two of `p + p`, is
  passed over, and the other rules of the sheet apply. simplecss calls itself
  for each part. It does not show the parts, so `style` counts them by matching
  the selector against a stand-in element.
- A match ends once a search for a parent has reached the outermost element.
  simplecss tries every combination of ancestors for descendant parts, which
  could take forever. Ending there gives the same answer: it tries the nearest
  elements first, so whatever it would still try has fewer ancestors, and all of
  those were already refused. A test compares generated selectors with simplecss
  alone.

The times before and after, and what still costs time, are in
[Measurements](measurements.md#limits-against-hostile-books-2026-12-30).

**Your look (default).** The *main text style* has the text size with the most
characters in the book's five largest files, excluding Calibre's jacket page,
and is the most common paragraph style of that size. One file is not enough,
because an index or notes can have more markup than any chapter. If less than
three quarters of the text in the five has the same size, the next 15 files
count too. Everything is read relative to this style:

- Your settings replace font, base size, weight, line spacing, page margins,
  paragraph indent, alignment and hyphenation. Text that the book justifies is
  still left-aligned if that is your setting.
- The book keeps its meaning: italic, bold, small caps, superscript, centred
  and right-aligned text, relative heading sizes, insets, hanging indents,
  lists, page breaks and hidden elements.
- The book's ordinary paragraph gap becomes your indent. A larger gap stays,
  because it marks a scene break, but takes at most half of the page. The first
  paragraph after a heading or a break gets no indent.
- White space at the start of an ordinary paragraph is not shown. Many books
  use it as an indent. Lines that belong together, such as verse, keep it. If it
  shifts a line after a forced break, the paragraph keeps its shape: all its
  white space shows, and it gets no indent.
- Text colours are ignored.
- `text-decoration` and `text-decoration-line` give [underlines and lines
  through text](#underlines). `u` and `ins` are underlined, and `s`, `strike`
  and `del` struck through, unless the book says otherwise. The text of a link,
  also of one out of the book, has no line, so that links look as they did
  before lines were drawn. That holds wherever the book puts the line: on the
  link, inside it or around it, as many converted books do. A line around a
  link stops at it and goes on after it.
- A paragraph without an indent keeps none if the book indents its ordinary
  paragraphs. If the book uses gaps instead, paragraphs that touch each other,
  such as verse, get none either.
- Insets are measured from the ordinary paragraphs. Together they take at most
  half of the text width.
- Padding around a block counts as margin, but the margins around it do not
  merge through it.
- Borders and background colours are not drawn. So the gray box of Calibre's
  jacket page is lost, while its padding stays. A count of 2026-12-28, not
  checked again, found 54 books where that page then needs one page more.
- Lengths can be in `em`, `rem`, `%` and the absolute units of CSS 2: `px`, `pt`,
  `in` (96 px), `cm` (96/2.54 px), `mm` (a tenth of a `cm`) and `pc` (16 px). An
  `ex` is half an `em`, because the user's font is not known when styles are
  worked out. Every other unit, such as `vh`, `vw` and `ch`, is ignored unless
  the length is zero (`parse_measure` in `engine/src/style/declaration.rs`).
  [Some books](library.md#what-the-main-text-asks-for) give indents in inches.
- `break-before` and `break-after` mean the same as `page-break-before` and
  `page-break-after`. `page`, `always`, `left`, `right`, `recto` and `verso`
  force a page break, and `auto`, `avoid` and `avoid-page` do not. Other values
  and `break-inside` are ignored.
- `align` with `left`, `right` or `center` on `td`, `th` and `tr` aligns the
  text of the cells, unless the book's CSS says otherwise. A `th` is centred
  without its own `align`, whatever its row says.
- A `q` gets no quotation marks. HTML's default rendering adds them, but
  [the books that use `q`](library.md#what-the-epub-standards-ask-for) switch
  them off with `q::before`, which tReader does not read.
- A list has bullets or numbers left of its items, as `list-style` says, in the
  style of the item. They are not part of the text, so they do not count in
  positions. A list with marks is inset from the ordinary text by at least 1.6
  times the text size of its items, and by more for long or wide numbers, within
  the limit on insets. A number that Roman numerals or letters cannot say is
  shown in digits. `ul` and `ol` have the padding that browsers give them.
  `menu` and `dir` have it as a margin, because old converted books indent with
  `dir` and set its margin to nothing.
- `text-transform` sets capitals or small letters. `capitalize` is ignored. A
  letter whose capital is two letters counts as two in positions.
- Inline text that `vertical-align` raises or lowers, by name or by at least
  0.15 em and less than 1 em, is superscript or subscript, at most 0.83 times
  the size of the text beside it. `top` and `text-top` raise only text that is
  smaller than what is around it. Table cells and blocks are not moved.
- Preformatted text often holds an old text file of short lines. A line break
  becomes a space where it is there only because the next word had no room: the
  line has at most 80 characters, it and the next word make more than 64, and
  the next line does not start with white space or hold columns of spaces.
  All breaks of such a paragraph stay where more than one line in ten is longer
  than 80, as each line is then a paragraph of its own, and where no more than a
  third of the breaks between two lines would go, as in verse, a cast or an
  index. So do the breaks of a part between empty lines in which a line after
  the first is indented by two spaces or more, as in verse or above a
  signature. Where lines were joined, two spaces after a sentence become one.
  A few lines that were meant to be apart are still joined, such as a signature
  that follows a full line without an indent, or an address in the licence at
  the end of an old file.
- Headings are left-aligned unless the book centres them or sets them to the
  right, and are hyphenated only if a word is wider than the line.
- A **drop cap** is one or two characters in an element with `float: left`, at
  the start of a paragraph, that are over 1.2 times as large as the text around
  them. The first lines stand beside it, and the paragraph has no indent. The
  letter is 0.75 lines high for each time that its size in the book is that of
  the text, and at least two and at most four lines. Its top, with any accent, is
  level with the capitals of the first line, and it stands on the baseline of its
  last one. It is a line lower if the text is too short, or if it would take over
  a third of the width. Beside a single line it is as large as the text. A letter
  that reaches far below its baseline, such as Q, has one more line beside it. A
  quote before the letter hangs into the margin. Headings, centred text and
  table cells have no drop caps. Other `float` is ignored.

**Tables.** The cells of a row stand side by side, if that is easy to read. If
not, each cell is a paragraph like any other.

- A column gets the width of its longest line. If the page is too narrow for
  that, the wide columns share equally what the others leave. The gap between
  two columns is 0.6 times the text size. A cell that covers several columns
  does not count for their widths, and a column in which no cell starts takes no
  room.
- Text in columns is left-aligned unless the book centres it or sets it to the
  right. It has no indent, and only a word wider than its column is hyphenated.
  If any cell needs several lines, there is a quarter of a line between the
  rows. At least half a line is above and below the table.
- Only the last cell of a row can go on over a page break, under the same rule
  for single lines as a paragraph. The rest of another cell would come after the
  start of the next one. The position of a page is that of the first cell with
  text on its first line.
- The cells stay paragraphs if the table has a picture, a rule or a list with
  marks in it, if a cell covers several rows, if a cell that needs several lines
  would be narrower than 5 times the text size, or 9 times if it breaks 8 lines
  or more, if a word would be cut, or if a cell before the last one of its row is
  higher than a page. So they do if a row has two cells with 8 or more broken
  lines each, which are often two texts side by side. The same goes for two cells
  of a row that have the same number of lines in the book, three or more, if one
  of those lines has to be broken, because the lines would no longer stand beside
  their partners. Each table is judged at the user's text size, so a larger size
  can turn it into paragraphs.
- Borders, colours and the widths that the book asks for are ignored. A table
  inside a cell is part of that cell, and a head row is not repeated.

The defaults are the settings the user has in Kobalt: Amaron at 38 px (9 points
on the Clara), 125% line spacing, margins of 24 px left and right and 12 px top
and bottom, left-aligned, with hyphenation. The indent is 1.2 times the text
size. The progress box takes 24 px more at the bottom, so that 29 lines fit.
On 2026-12-28 Kobalt on the Clara had
[another font and hyphenation](measurements.md#what-the-clara-was-set-to): its
default font and "Auto".

Calibre's body margin and `@page` rules disappear without special code.

**Publisher mode (per book).** The book's own fonts, sizes, line height,
margins, indents and alignment apply. Your page margins remain as a minimum. Of
this, only the [fonts of a book](#the-fonts-of-a-book) are built. Everything
else stays yours with them.

Not supported: absolute positioning, columns other than those of tables,
right-to-left layout, and floats other than drop caps.

**Pictures** are blocks of their own, also where the book puts them in a line.
So where small pictures stand for words, they break up the sentence.
Their size on the page is, in this order:

1. A picture in an SVG wrapper, usually a cover, fills the text area as far as
   its shape allows.
2. A width or height in CSS or in the `img` element counts, as a share of the
   text area or as other lengths. With both, the picture fits inside them.
3. Otherwise one pixel of the picture is 1/16 of the text size, as in browsers,
   so 2.4 screen pixels at 38 px.

A block around a picture that has a width of its own, also an inline block,
takes the place of the text area's width: percentages are of it, and the picture
is no wider. Its own width in percent is one of such a block around it, or else
of the text area less the percentage side margins of the blocks around it.
Converted books often size ornaments and figures only like this.

A picture keeps its shape and is never larger than the text area. It follows the
alignment of its text. It is centred if it, or a block with a width around it,
has `auto` margins on both sides. A centred picture with equal side margins is
in the middle of the page, and so is one that is alone in its file.

A short centred block after a picture, of at most three lines and a quarter of
the page, is its caption: it stays on the page, and the picture makes room for
it. A picture also makes room for the headings right above it, unless they take
more than half of the page. A short centred title that starts a section counts
as a heading. A table with columns never does, also if its first cell is a
heading, so a picture right below one keeps its size.

A picture that cannot be read is a light box two lines high, or fills the area
that was kept for it if only its data is damaged. SVG files are not drawn and
leave their space empty. Most of those in real books are lines and ornaments
between scenes.

A small file can claim or hold a very large picture. Pictures with more than
16,384 pixels on a side or 16.8 million in all are not read. A progressive JPEG,
one that has its colours one after another and an interlaced PNG are kept whole
in memory while they are read, so their limit is 8.4 million pixels, where such
a JPEG takes 107 MB. CMYK JPEG files cannot be read as gray and are not read.

Those limits count pixels, and the file of a picture comes on top. For the size
of a JPEG whose header lies far into its file, layout reads the whole file,
because without that read such a picture gets no size. For the one large such
JPEG in the library, drawing it needs more memory than that read anyway
([measured](measurements.md#the-memory-for-pictures-2026-12-28)).

## 5. Text

- **Fonts:** Amaron, Literata and Source Serif 4 are [built in](fonts.md). Your
  own fonts come from the folder `fonts` at the root of the Clara's drive, and
  from `system/fonts` on a PocketBook. A family is either two variable fonts,
  upright and italic, with a weight axis, or four static ones: regular, italic,
  bold and bold italic. TrueType and OpenType files work. The user has one family
  at a time, and a book may add [its own](#the-fonts-of-a-book).
- **Choosing:** in the [Text panel](#the-text-panel). The list has the families
  that are complete by their tables, so a folder is read, but no font, until one
  is chosen. A family that is cut off or otherwise broken is found then.
- **Finding own fonts:** by what the files say, not by their names: the family
  name, and the italic and bold marks in the OS/2 table. Only those tables are
  read, so a folder with many fonts costs little, see
  [Measurements](measurements.md#an-own-font-2026-12-28).
- **Own fonts in memory:** the files of the chosen family are read, not mapped.
  A mapping needs unsafe code, and if the drive goes away under it, as when USB
  connects, the process is killed, and so Nickel. The user's own font takes
  1.8 MB as two variable files.
- **Missing letters:** a word with a letter that its font lacks is set whole in
  a built-in family with the same weight and slant, at optical size 11, if that
  family lacks fewer of its letters. Two fonts inside one word look wrong, and
  Greek accents need the font's own rules. The family that lacks the fewest
  wins, and of equals the first of Amaron, Literata and Source Serif 4. An own
  font never lends letters to another family. A word in a font of a book takes
  them from the user's family first, also an own one, and no font of a book
  lends any.
  [Built-in fonts](fonts.md#missing-letters) says which letters none of them
  has. A glyph that a damaged font names but does not have counts as missing
  too, so the word changes family, and nothing is written to `last-error.log`
  (`engine/src/text/mod.rs`).
- **Shaping:** kerning and ligatures by HarfRust, one word at a time, in the
  book's language, so that a font's own letters for it are used (its `locl`
  rules): in Turkish no "fi" ligature swallows the dot of the i, and Romanian
  has commas under s and t. A book without a language is shaped without these.
- **Dashes and ellipses:** a line may break after one, or after a hyphen, so
  the two sides are shaped apart. When they share a line, they are moved by the
  kerning between them, as in one word, unless they differ in face or size
  ([distances](measurements.md#kerning-after-a-dash-or-an-ellipsis)). The two
  sides of a zero-width space are not kerned: shaped as one, an "f" and an "i"
  there would even become a ligature **[T]**.
- **Optical size:** four steps, chosen by the text size in points (below 8,
  below 14, below 24, and larger). Letter widths differ between them, so a
  continuous axis would mean shaping every word again at each new size. A font
  without this axis, such as Amaron, keeps its shaped words at every size.
- **Units:** positions are whole numbers of 1/64 pixel, and line heights and
  baselines whole pixels.
- **Line breaking:** total-fit (Knuth-Plass) chooses the breaks for a whole
  paragraph instead of line by line. It avoids consecutive hyphens and tight
  lines next to loose ones. Word spaces shrink by at most a quarter. That limit
  was chosen by [comparing pages and counts](measurements.md#tight-word-spaces).
  If a line is still loose, letters may spread by up to 2%. A non-breaking space
  breaks only where the words that it joins are wider than a line, and stretches
  like any space in justified text. In left-aligned text no space changes, and a
  line is as loose as the room it leaves against an eighth of the paragraph's
  width (`engine/src/layout/lines.rs`). So a short line costs little and a
  hyphen much: lines are
  [often left short](measurements.md#the-text-flow-2026-12-29) where the next
  word or part of one would have fitted.
- **Narrow screens:** with Amaron, 8.7% of justified lines at Q width have
  spaces over twice normal, against 1.1% at Clara width **[T]**. Left-aligned
  text, the default everywhere, avoids this.
- **Hyphenation:** Liang patterns for the book's language. An undefined
  language counts as English. The language is the first part of the book's tag:
  an empty one, `und` and `eng` are English, with the same patterns for every
  region, and another tag of two letters gets the patterns that `hypher` has for
  it. Other codes of three letters, such as `deu` or `swe`, and tags of another
  form get no hyphenation. A `lang` attribute inside the book is not read. Only
  runs of 5 letters or more are hyphenated, capitals too, with at least 2
  letters before the break and 3 after it in English, 2 and 2 in Swedish
  (`engine/src/text/hyphen.rs` and `hypher`'s bounds). Soft hyphens in a word
  replace the patterns for it. The user's switch replaces the book's `hyphens`
  property, which is not read. It covers left-aligned and justified text only:
  headings, centred and right-aligned text and table cells are not hyphenated,
  except that a word wider than the line is split, with the switch on or off.
- **Hanging punctuation:** hyphens, full stops, commas and closing quotes
  extend slightly into the right margin, but never beyond the screen. Opening
  quotes extend into the left margin [only in some lines](#the-left-margin).
  Centred text does not hang. The line breaker takes all this into account. In
  margins narrower than the default 24 px it hangs only half the way, because
  the ink of an italic quote reaches up to 4 px past the place of its glyph
  **[T]**.
- **Pages:** at least two lines of a paragraph on each side of a page break,
  and headings stay with the text below. A rule or an ornament such as
  "* * *" is never first on a page. The lines beside a drop cap stay on one page.
  A page does not end in a hyphen that tReader added: the line after a
  hyphenated one stays with it. A hyphen of the text, as in "well-known", moves
  nothing. A word can still be split over two pages where there is no other
  place to break, as on pages of very few lines, and in a table with columns.
  A page ends early for these rules, usually by one line
  ([counts](measurements.md#page-ends)).
- **Glyph shapes:** fit the heights of each font to rows of pixels, and leave
  widths alone. The tops of its "x", "H" and "l", with the two edges that letter
  thickness adds, fall on whole rows. Up to the height of the "x" every height is
  stretched by one factor. Between the "x", "H" and "l" the map of heights is
  linear, and above the highest of them the factor of the "x" holds again. Two
  of these heights less than half a pixel apart get the same row. A capital or
  tall letter that is missing or not above the "x" is not fitted, and a font
  without an "x" stays as it is. All letters of a font go through the same map,
  so letters of the same height stay equal. If the "x" of a font rises more than
  a hundredth above both its "v" and the x height that it states, as in
  the italic of the user's own font, the higher of those two is used. No
  built-in font does.
  There is no hinting. This makes the tops of small letters, capitals and tall
  letters crisp. Round tops, as of "O", rise a little higher and are not on a
  row. Of the digits, "5" and "7" of Amaron and Literata are as high as the "H"
  and stand on its row, and the others can be partly gray.
  The user compared stretching by one factor on the Clara with skrifa's
  automatic hinter, which makes some letters of Amaron half a pixel higher than
  others, and found it clearer **[T]**, see
  [Measurements](measurements.md#fitting-letters-to-pixels). Capitals and tall
  letters are fitted since 2026-12-28. The user could hardly tell that apart from
  fitting the "x" alone on the Clara, and chose the one that in theory should be
  sharper **[T]**. Keeping the fit of the "x" alone would also have been
  defensible: the fit makes some digits and other tops softer, see
  [Measurements](measurements.md#capitals-and-tall-letters).
- **Glyph positions:** quarter-pixel horizontal steps, for even letter
  spacing. The images of a letter at all four positions are made at once, so
  its outline is read only once.
- **Gray:** edge coverage is computed in 256 steps and mapped to the panel's 16
  levels by one neutral table. The user saw no difference on the Clara between
  a lighter, a neutral and a darker table **[T]**, so there is no choice.
  Where strokes of a letter overlap, the pixels at their edges count
  [only once](measurements.md#overlapping-contours).
- **Pictures:** scaled with a triangle filter and dithered to the 16 levels with
  an ordered 8 x 8 pattern (Bayer). On photographs and engravings, enlarged, it
  looks the same as Floyd and Steinberg's method, is faster and keeps no rows.
  Text is never dithered.
- **Weight:** variable fonts use their weight axis. Static fonts have regular
  and bold.
- **Letter thickness** is a setting of its own. It makes the strokes of any font
  bolder. The room that each letter takes on the line stays, and so do line
  breaks and pages. One step adds 0.15 pixels, half of it on each side, and is
  the default. The [Text panel](#the-text-panel) has 0 to 6 steps. It comes
  after the fit of heights, so that each edge of the outline moves as far in both
  directions. Horizontal strokes become bolder too, so that thick and thin
  strokes keep their difference. Each letter then moves up by the edge that was
  added below it.
  With the fit, which counts both edges, flat bottoms stay on the baseline and
  the tops of the "x", "H" and "l" on rows of pixels at every step. The height of
  letters therefore follows the fit and not the thickness: a thicker step can
  leave letters as high as before. At some sizes and steps the "x" is a pixel
  higher than without thickness, and capitals and tall letters then grow too.
  How this looks on the Clara is not known **[U]**, see
  [Measurements](measurements.md#thickness-and-whole-pixels).

**Known limits.**

- **Imitated small capitals are too light.** A font without small capitals gets
  capitals at 80 percent of the size (`SMALL_CAPS_SIZE` in
  `engine/src/layout/paragraph.rs`), so their strokes are 20 percent thinner: a
  stem of the user's own font is 3.6 px at 38 px and 2.9 px in the imitation,
  by a study of 2026-12-28, not measured again.
- **All usual text sizes get one optical size.** Sizes from 8 to 13.5 pt use the
  design for 11 pt (`optical_size` in `engine/src/text/font.rs`). At 11,
  Literata is 3.7 percent narrower than at 9, and its word space 210 font units
  instead of 230, by the same study. Amaron and the user's own font have no
  such axis.
- **The top of "Ǻ" can be cut off** on the first line of a page, at large sizes
  with close lines. Seen on the Mac at 17 points and 90 percent line spacing on
  2026-12-29 **[T]**.

**Looked at and left as it is**, by the study of 2026-12-28:

- **Kerning with the word space** is lost, because words are shaped one at a
  time. Amaron and Literata have none. The user's own font would move by up to
  0.9 px at 38 px, and Source Serif 4 by up to 1.5 px for four capitals.
- **No sideways hinting.** With quarter-pixel positions stems stay solid, and
  snapping them would cost the even spacing for no gain that could be measured.
- **No gamma curve.** An E Ink datasheet for an older panel of this size
  (ED060KG1) spaces the gray levels evenly in lightness, not in reflected light
  **[S]**. If the Clara does the same, edges already look a little heavier than
  their shape, as on a computer screen without gamma correction **[U]**.
- **The `GRAD` axis of the user's own font is not used.** It makes strokes
  heavier without changing widths or the font's heights. Letter thickness already
  makes every font heavier and keeps flat tops and bottoms on rows of pixels.

### The text flow

On 2026-12-29 the user, who had read a novel on the Clara, found the text flow
unfamiliar, and decided four things after a check.

#### The left margin

The question was whether to stop quotes from hanging into the left margin, at
least on indented first lines, and whether hanging punctuation should go
entirely for left-aligned text. The answer was yes. Which of the two it answers
was read by the agent that did the work, not said by the user: yes to what
follows.

- An indented first line never hangs to the left, so that a paragraph that
  starts with a quote is indented as much as any other.
- In left-aligned text no line hangs to the left, headings included. tReader
  never justifies a heading, so no left-aligned heading hangs on the left, also
  with justified text.
- Justified text keeps hanging on lines without an indent, and right-aligned
  text where a line fills the width.
- The quote before a [drop cap](#4-style) still hangs.

On headings the user was asked the same day whether left-aligned headings, which
still let an opening quote hang into the margin, should follow the same rule as
body text. The recommendation was yes, for consistency, as a small change, and
the user agreed (2026-12-29).

Hanging on the right is as before. Checked on the Mac, not tried on a device
**[U]**.

#### Underlines

Asked whether to draw underlines, the user said yes. Checked on the Mac. On the
Clara the user [reported](devices.md#treader-on-the-clara) on 2026-12-29 that
underlines work **[T]**. Lines through text are not tried there **[U]**.

- A line is a black rule, placed and as thick as the font says (`post` for an
  underline, `OS/2` for a line through), in whole pixels and at least one, so
  that it is sharp. A font without the values gets a line a tenth of the size
  below the baseline, or three tenths above it, a twentieth thick.
- At 38 px an underline is 2 px thick, 4 px below the baseline in Amaron and
  Literata and 2 px in Source Serif 4.
- It goes on under the spaces inside its element, also the stretched ones of a
  justified line, but not under an indent or the space that ends a line. Its
  place and thickness come from the largest text in the stretch, so raised text
  inside it does not move it.
- A known limit: an underlined drop cap letter itself gets no rule, and no book
  in the library that uses decorations has one (0 found on 2026-12-29).
- As in CSS, `text-decoration: none` does not remove the line of an element
  around.
- The lines are kept beside the styles of the text, not in them, so they never
  split a word and move no line or page break.
- `overline`, and the colour, style and thickness of a line, are ignored.

#### Unchanged

- Line breaking stays, because the user's feeling is that text with fewer
  hyphenations is easier to read (2026-12-29).
- The foot of the page stays as it is (2026-12-29).

### The fonts of a book

The user can choose, for one book, the fonts that the book carries, as **Book's
fonts** in the [Text panel](#the-text-panel). Only the fonts change: size, line
spacing, margins, thickness and alignment stay the user's.

The rest of publisher mode was left out, after a plan of 2026-12-28 compared
pages drawn on the Mac with throwaway code **[T]**:

- In books that have fonts of their own, those fonts give nearly all of the
  book's character.
- In the three books without fonts whose pages were looked at, the publisher's
  layout made them worse (wide margins, loose lines, gaps as on a web page) or
  only justified them.
- Few books have fonts that matter: 1.6 percent have their main text in a font
  of their own and 0.7 percent more only headings or special passages, 2.3
  percent together. Among the newest it is more, with main text in an own font
  in 9 percent.

What **Book's fonts** does:

- **Finding:** `@font-face` rules in the `.css` files of the book, not in the
  `<style>` of a page. A rule counts if the book has its file. The entry is
  offered if such a style sheet also gives text one of these families in a
  `font-family`, so that it is not offered in vain.
- **Which text:** that for which `font-family`, in a style sheet or a `style`
  attribute, names a family of the book, the first such name of its list.
  Generic names such as `serif` and names that the book lacks mean the user's
  font. The `font` shorthand is not read.
- **Files of a family:** regular, italic, bold and bold italic. Of two for the
  same, the one whose weight is nearer 400 or 700 is taken, then the larger one.
  One book has two regular files of one family, and its text is meant for the
  larger.
- **Missing styles:** a missing italic is the upright font, slanted by 0.2 when
  it is drawn, since italic has a meaning. A missing bold is the regular one.
  Made-up bold made letters touch.
- **Missing letters:** [as above](#5-text), from the user's family first.
- **Missing "-":** a font that is cut down to its letters may lack it. Words in
  any font without it, also one of the user's own, are not hyphenated, also not
  at a soft hyphen, since each added hyphen would show as an empty box, or not
  at all.
- **Broken and obscured fonts:** each file must pass the check that own fonts
  pass. If one cannot be read, the page stays in the user's font and the panel
  says "Cannot read the font Book’s fonts." A choice from before is then dropped
  at the next change of the look. Fonts obscured in Adobe's way are revealed with
  the first identifier of the book that is a UUID. A font that
  passes the check could still crash the engine. So on the Clara a book whose
  last opening ended Nickel, or that made the engine panic at the opening or
  while a page was drawn in advance, loses the choice. An
  ordinary error, such as a damaged file, keeps it, and the reader for
  PocketBook [never takes it back](#pocketbook).
- **Not read:** WOFF, WOFF2 and the IDPF way to obscure a font. No book of the
  library has one.

## 6. Battery

Nickel suspends the processor no sooner than three seconds after the last
screen update **[S]**. Work inside that window uses energy but does not
lengthen the time awake.

- After a turn: show the prepared page, draw the next one, then continue
  background layout.
- The engine has no thread of its own. It works on Nickel's GUI thread, or on
  that of InkView's event loop, for about 20 ms at a time, with a timer that
  runs only while there is work. The time is checked after each step, which is a
  paragraph, the reading of a file or the drawing of a page, so a tap waits for
  those 20 ms and one step at most. An engine thread was planned and is not
  built. With 95 percent of the books, no step but drawing should take the
  Clara longer than 0.15 s. In two runs of `bench` there, the longest
  step in two long books took 0.16 to 0.19 s **[T]**. The slowest one in the
  library, a paragraph, should take 2.3 s, an estimate from
  [the Mac](measurements.md#pages-and-chapters-of-the-whole-book-2026-12-28).
- tReader never delays suspend to finish layout. The work goes on after the
  wake.
- No repeating timers. Session time is calculated when shown, and the page has
  no clock.
- Panels and typed digits use the same flashless update of the whole screen as a
  page turn ([why](integration.md#waveforms)).
- When the menu, the number pad, the contents or a note leaves the screen, the
  page comes with a flash: after a tap that closes it, a swipe, Cancel, Close or
  a jump, also one to the page that is shown. The count of turns then
  starts again, and the jump is not counted. Decided on 2026-12-28. The user
  first asked for a full page refresh on leaving the menu. After the menu's
  flash on the Clara **[T]**, the user added that closing a footnote should do
  the same. The flash after a note is not tried there **[U]**.
- A tap in the list of [matches](#search) flashes too, although the bar of the
  match stays open, because the list covered the whole page. **Previous** and
  **Next** in the bar count as page turns, so every sixth one flashes and not
  each of them.
- Text turns use partial GLR16, a flashless waveform (the voltage pattern that
  moves the ink). Every sixth page turn, forward or backward, shows its page
  with a full GC16 flash instead, which clears ghosting. The count starts again
  at opening and after sleep, when the screen flashes too. A new chapter alone
  causes no flash. Decided on 2026-12-28, when the user asked after reading on
  the Clara for an E Ink screen refresh every 6 pages. Later that day
  the user asked to choose the number: six is the default, and the
  [Layout panel](#the-layout-panel) goes from every turn to every 20th. A flash
  around large pictures is planned and not built. On 2026-12-28 the user
  compared this on the Clara with a full update without a flash at every turn,
  found the partial updates calmer, and the other way was dropped. The two were
  compared in a test version with a switch **[T]**.
- In a [reading session](measurements.md#a-reading-session-on-the-clara-2026-12-28)
  on 2026-12-28 the Clara slept about 90% of the time.
- On PocketBook we wait in InkView's own event loop instead of polling every
  10 ms. With sleep mode on and about 2 s without input, InkView suspends the
  device inside that loop, also with work queued (read on 2026-12-28 **[S]**
  **[P]**, [InkView](integration.md#inkview)). So tReader
  [holds the device awake](#pocketbook) only until the pages beside the shown one
  are drawn, and never for counting pages. One session on the Q had
  [time asleep](devices.md#the-pocketbooks) **[T]**. How much a PocketBook sleeps
  while reading is not measured **[U]**.

## 7. Crates

These ten are approved. Versions, licences and dates come from crates.io on
2026-12-27 **[S]**. A crate is added when the first code needs it.

| Crate             | Licence                 | Released   | Use, and what it replaces                                     |
| ----------------- | ----------------------- | ---------- | ------------------------------------------------------------- |
| harfrust 0.16.2   | MIT                     | 2026-11-27 | Shaping; replaces HarfBuzz (C++)                              |
| skrifa 0.50.0     | MIT or Apache-2.0       | 2026-11-10 | Font outlines and variable fonts; replaces FreeType (C)       |
| hypher 0.1.8      | MIT or Apache-2.0       | 2026-09-17 | Hyphenation patterns, their licences below                    |
| roxmltree 0.21.3  | MIT or Apache-2.0       | 2026-12-11 | XML parsing                                                   |
| simplecss 0.2.2   | MIT or Apache-2.0       | 2025-01-06 | CSS parsing and selector matching                             |
| miniz_oxide 0.9.1 | MIT, Zlib or Apache-2.0 | 2026-03-13 | Inflate for zip, and for the dictionary                       |
| libc 0.2.192      | MIT or Apache-2.0       | 2026-12-20 | Framebuffer, loading InkView                                  |
| zune-jpeg 0.5.19  | MIT, Apache-2.0 or Zlib | 2026-12-23 | JPEG pictures                                                 |
| png 0.18.1        | MIT or Apache-2.0       | 2026-02-14 | PNG pictures and the test page images                         |
| gif 0.14.2        | MIT or Apache-2.0       | 2026-04-09 | GIF pictures, in 62 books; without its default feature        |

All are pure Rust except libc, which only declares system functions. harfrust,
skrifa, hypher, roxmltree, miniz_oxide and png ran on the Clara in the
experiment **[T]**. simplecss and zune-jpeg ran there on 2026-12-28, when
`bench` [opened books and drew their JPEG
covers](measurements.md#opening-a-book-for-the-first-time) **[T]**. gif builds
for ARM and has only run on the Mac. zune-jpeg has NEON code for 64-bit ARM
only **[S]**, so JPEG decoding will be slower here.

- roxmltree reads all but 8 of 70,730 spine files in a real library **[T]**.
  We replace named entities such as `&nbsp;` before parsing. A malformed file is
  an error with a reason. A book that cannot be opened goes to Kobo's reader on
  the Clara and shows a page with the reason on a PocketBook. A damaged chapter
  that is met while reading closes the book.
- simplecss is a copy in `vendor/simplecss` since 2026-12-31, with one changed
  line: 0.2.2 cannot read a name with a letter from U+00A0 to U+00ED, such as å,
  ä or é. The user asked for this fix. No book of the library
  [has such a name](library.md#defects). The copy goes when a release has the
  change. A search on that day found no report of the fault to simplecss, and
  the user decided not to make one, so the copy may stay for good.
- simplecss reads 98.5% of the selectors in 4,354 style sheets **[T]**. It
  skips `@font-face`, which we read ourselves for the
  [fonts of a book](#the-fonts-of-a-book). Two known
  limits, in about five books: a value with a slash, such as
  `font: 1em/1.2 serif`, or a nested `calc()` drops the rest of its rule, and a
  selector it does not know drops the selectors after it in the same list.
  [Style](#4-style) has how long a selector may be and how a match ends.
- We read the zip directory ourselves, so no zip crate is needed.
- hypher's patterns have licences of their own, not all the crate's. The Slovak
  file in hypher 0.1.8 states GPL version 2 or later. Its source project,
  tex-hyphen, changed it to MIT on 2026-02-18, and hypher took that over after
  0.1.8. The compiled Slovak patterns in the crate of 0.1.8 are the same file,
  byte for byte, as at hypher's commit with the new licence, compared on
  2026-12-30 **[T]**. The user decided that day to use them under the MIT
  licence, so they do not hold back a release. `LICENSES.txt` in the packages
  prints both headers and says so. The next hypher release brings the new
  header itself.

**We write ourselves:** line and page breaking, the glyph rasteriser and the
glyph cache. **Rejected:** parley does not hyphenate yet **[S]**, and we found
no total-fit in it. cosmic-text brings its own layout and font lookup, harfrust
succeeds rustybuzz, and swash overlaps skrifa.

On PocketBook, `libc` loads InkView with `dlopen`
([Loading InkView](#pocketbook)).

PocketBook progress needs SQLite. tReader takes the firmware's own
`libsqlite3.so.0`, loaded with `dlopen` and optional: without it there is no
progress, and reading works. The Q and the Era Lite have it **[T]**
([what is known](integration.md#progress-in-the-library)). Only if it
fails on a device is the user asked for `libsqlite3-sys` with its own SQLite
source, an eleventh crate.

**Licence:** BSD 3-Clause. Nothing here needs GPL code, and Kobalt's
integration code is MIT. Since 2026-12-30 each package carries `LICENSES.txt`,
with the licence texts of everything in its programs, made by
`scripts/licenses`.

## 8. Code structure

One Cargo workspace. Parts are added when they have content.

| Part         | Content                                                                                         |
| ------------ | ----------------------------------------------------------------------------------------------- |
| `engine`     | Library. [Modules](../engine/AGENTS.md#modules) lists them. No Qt, Nickel or InkView types      |
| `kobo`       | The plugin for Nickel: a small C++ library, and `engine` with a C interface as a second library |
| `pocketbook` | A program that loads InkView and calls `engine` itself. It has run on the Q and the Era Lite    |
| `tools`      | `bench`, for the Mac, and `snapshot`, for the devices                                           |

As planned on 2026-12-28, `pocketbook` is a Rust program of its own that calls
`engine::session::Session` directly, with its touch and timer rules in a module
without InkView types, and `kobo` stayed as it was. Moving those rules into
`engine` for both readers would save no code and would cost a trial on the
Clara, and Kobo and PocketBook differ in just this part. It can move if a third
reader comes, or if the plugin's touch code needs a real change anyway.

The examples `render`, `screen` and `draw` of `engine` draw single pages on the
Mac, and `search` measures a search.
The [prototype](history.md#the-prototype-and-the-gate), which held all code for
the panel and the touch panel and showed
on the Clara's panel what `bench` does, was removed on 2026-12-29. Without its
messages a run on the Clara would stall, which is
[a conclusion and not tried](devices.md#sleep-during-a-long-program). So `bench`
now runs on the Mac only.

`ui` draws the menu, contents list and settings as pixels, identically on all
devices. The Kobo plugin is then one Qt widget that shows an image and passes
on taps. This avoids the 0.7 s that Kobalt spends building controls at each
opening **[S]**.

The functions of the C interface are: whether tReader is for this firmware,
open, fetch the page, touch, the word at a
point, which light a finger changes, that light's new value, the percent that
the value shows, the page with the notice of that value, prepare the next pages
and the page numbers for a short time, save, percent, and close. Each that works
on a book catches Rust panics. If opening fails for any reason, the plugin opens
the book in Nickel. If something fails later, the page closes, and the reason is
in a file. Only a panic while a page is drawn in advance
[keeps the book open](#a-panic-on-the-clara).
[Progress](integration.md#reading-progress) goes through one of Nickel's own
functions, on the C++ side. If that fails, the book stays open.

Nickel loads only the small C++ library when it starts. That library loads the
engine at the first book that the user opens while tReader is switched on, of any
kind, since the engine checks the firmware before the book's name is asked for.
So a fault in the engine cannot keep the Clara from starting, except if the
firmware lacks a function that a book needs: then the engine is loaded at the
start, to check the firmware. [The plugin](integration.md#the-plugin) has the
details.

Left out until needed: plugin systems, an abstraction for a second engine,
themes, bidirectional text.

### A panic on the Clara

Decided and built on 2026-12-31, tried on the Mac only **[T]**, not on a device
**[U]**.

- **The place is kept.** After any caught panic, the place of the last page that
  was shown is written. The place after the touch would be wrong: a page can
  panic only when it is drawn, and the book would then open at that page. If the
  place cannot be written, the reason is in the log, and the book opens anew at
  the place saved before.
- **A panic at a touch**, or when its page is drawn, closes the book.
- **A panic while a page beside the shown one is drawn in advance** does not.
  Otherwise a book whose place is right before a page that always panics would
  close at the first touch of each opening. The book loses its own fonts, which
  may be the cause, and is opened anew at the same place. Until it is closed,
  no more pages are drawn in advance, so turns are slower, and its pages are not
  counted, because the count draws them too. If opening it anew fails, the book
  closes at the next touch.
- **The next touch or long press** after that does nothing but show the page
  anew, with a flash. The screen still has the old page until then, maybe with a
  panel that is gone, or in the book's own font.
- **Lost at opening anew:** the way back of links, the matches of a search, the
  time of the session, the turns until the next flash, and a page count that was
  finished but not saved.
- **Not counted there:** a book whose place is right before such a page is not
  counted while it opens at that place. If it was not counted before, Contents
  and Go to page stay off there, and Kobo's library gets an estimated percent.
- **Ways past such a page:** Search, a bookmark or a link to another file of the
  book. If the page panics only when it is drawn, places later in the same file
  work too, and so do Contents and Go to page once the pages were counted at an
  earlier opening. If it panics in layout, nothing after it in its file can be
  shown, and the pages of the book are never counted.
- **Left as it is,** read from the code and not run **[U]**: a book that was
  shown in its own fonts is opened anew in the user's font. The page at the kept
  place can then hold the bad text itself. The first touch closes the book, and
  later openings fail at the first page and go to Kobo's reader.

### Kept on purpose

On 2026-12-28 a review for simplicity went over the code added that day and
found little to remove (`2606ae3`). These were weighed and kept:

- `HeightMap::apply` in `engine/src/draw/glyphs.rs` looks as if it could be one
  loop that starts at `(0.0, 0.0)`. That loop computes `(height * to) / x`, the
  code `height * (to / x)`, and the order decides drawn pixels. Compared over all
  glyphs of the built-in families (upright and italic, weights 400 and 700,
  25 to 71 px, thickness 0 to 6, 4 positions): 17,775 glyph images and 36,798
  pixels differ, none by more than one gray level (17 of 255), and point
  coordinates by at most 3.8e-6 px **[T]**. The page image tests were not run
  with that form.
- In `kobo/plugin/plugin.cpp`, `flash` followed by `update` comes three times
  (counted on 2026-12-29). They are not one call: with `update` inside `flash`,
  `viewWillAppear`, which calls only `flash` today, would call it too, and only
  the device can show the effect on a wake.
- The timer `stop` calls in `leave` and `fetch` stay. The light notice was built
  so that nothing is left running after it is gone (`60a0a9e`). For the hold and
  notice timers, checks of `book` and `isNoticed` would make a late firing
  harmless. The timer for background work has no such check, so `leave` must
  stop it.
- `treader_notice` is its own function of the C interface. As part of
  `treader_page` it would add two unused arguments to the call that fetches each
  page.
- In the plugin, `kept` (the light value last stored) stays apart from `start`
  (the value where the slide began). They differ after a `save` during a slide,
  and it could not be shown that no touch arrives after `save`.
- Guards for real cases: `listed_bookmarks` leaves out bookmarks in spine files
  that a replaced edition no longer has, and `has_upright` in
  `engine/src/text/font.rs` serves a family with only a bold italic file. Two
  serve fonts of a book that are cut down to a few letters. Without the one in
  `fit_to_pixels` (`engine/src/draw/glyphs.rs`), a blank "x" overflows the fit
  of heights. Without the stand-in for `capital_height`
  (`engine/src/text/mod.rs`), a one-line drop cap in a font without an "H"
  divides by zero, and a taller one gets the wrong size.

Two later reviews for simplicity went over the PocketBook code (`608efbe`,
`c82965d`). These were weighed and kept:

- `treader-setup` removes the `._` files that macOS makes beside the files it
  wrote: nobody has verified that PocketBook's firmware ignores them in
  `system/config`.
- The tests that use SQLite skip where the library is missing instead of
  failing: whether GitHub's runner has `libsqlite3.so.0` is not verified **[U]**.
- `treader-setup` is about 240 lines against an intended 150. No way to 150
  without dropping behaviour has been found.

## 9. Tests

- **Unit tests** come first for each module, using small XHTML and CSS strings.
- **Page images:** exact comparison with approved PNGs. They should match on
  macOS and Linux because the fonts are in the repository and layout uses
  integers. skrifa scales outlines in fixed-point numbers. Our own drawing
  code, with the fit of heights, uses only floating-point operations that
  IEEE 754 rounds exactly, and a constant gray table. CI on Linux confirms it
  **[T]**.
- **Drawing ends.** Very small text, and parentheses of some fonts at ordinary
  sizes, could make drawing loop for ever. This was fixed on 2026-12-29 in
  `engine/src/draw/raster.rs`, with tests.
- **Gutenberg books:** planned and not built. About eight would be pinned by
  checksum and downloaded by a script
  ([candidates](library.md#test-books)).
- **A private library:** a local command reads every book and reports errors
  and time, and later very loose lines. It never enters the repository or CI,
  and its output has no titles.
- **Benchmarks:** `bench` writes a text file. It runs on the Mac only since
  2026-12-29. For a run on the devices a runner is
  [built outside the repository](device-benchmark.md).
- **The Nickel plugin:** the C interface has unit tests. The C++ part has none,
  because Qt 5 is not on the Mac. `scripts/build-plugin` checks both libraries,
  and [the trials](trials.md#to-try-on-the-clara) list what to try on the Clara.
- **The firmware version of a PocketBook build:** no test or check notices a
  wrong `BUILT_FOR` in `pocketbook/src/firmware.rs`. A review on 2026-12-30
  swapped the two values and all tests passed **[T]**. Such a build refuses
  every book on that reader, so a trial on both readers shows it.
- **The PocketBook reader:** no test reaches
  `pocketbook/src/bin/treader/run.rs` or the calls of InkView, so these
  breakages pass every check and only a trial on a device shows them: asking for
  the framebuffer at every draw (which maps the memory anew each time), a missing
  `activate()`, holding awake and letting sleep swapped, the two lights or
  their two timers swapped, a kept light set as a temporary one, a flash at a
  page turn, a partial update of half the screen, and a panic hook that does not
  abort. `open.rs` sends events
  to an opened book. That the actions come back through `Shown::handle`
  ([issue 1](https://github.com/ThorstenRhau/treader/issues/1)) is checked since
  2026-12-29, by the test of a slide there.
- **A trial covers one build.** After the clean-up in `2606ae3`, 1,203 pages
  from the `render` example in 7 setting variants and 1,184 screens from the
  `screen` example, from four EPUB files made of the repository's fonts, test
  pictures and made-up text, were byte-identical to those before, and no
  approved page image changed. The libraries of the default build differed also
  in unrelated functions, among them JPEG, PNG and package parsing code, which
  the compiler had arranged differently. Built with one codegen unit, they
  differed only in the functions whose source had changed **[T]**. So after a
  change of the source, the default build does not keep the machine code that
  was tried on the device, even where no behaviour changed.

## 10. Prototype and gate

The prototype passed the gate on 2026-12-27, so tReader keeps its own engine.
[The limits today](measurements.md#the-limits-today) has each limit and its
latest value, and [History](history.md#the-prototype-and-the-gate) the gate as
it was.

## 11. Steps after the gate

[History](history.md#the-steps-after-the-gate) has the ten steps and the jobs for
PocketBook, with what became of each.

### Still to build or try

Not built:

- The rest of publisher mode. Only the [fonts of a book](#the-fonts-of-a-book)
  are there.
- A flash around [large pictures](#6-battery).
- PocketBook's own reader for a book that tReader [cannot open](#pocketbook).
- An engine thread, if one is still wanted ([battery](#6-battery)). Both hosts
  work in slices.
- The [tests with Gutenberg books](#9-tests).
- Limits for what a hostile book [can still do](#12-risks). The user decided
  on 2026-12-30 not to build one for the memory that a long list of selectors
  takes: only a book that is made for it has such a style sheet, and no report
  of one in an EPUB was found.

Not decided: the [tile](#pocketbook) on a PocketBook.

Not measured:

- The battery and the speed against the readers that the devices come with, on
  all three devices. For the Clara there is one
  [reading session](measurements.md#a-reading-session-on-the-clara-2026-12-28)
  with tReader alone.
- The time from a tap in the library to the page
  ([the limits today](measurements.md#the-limits-today)).

Done on 2026-12-30: the licence texts are in the packages
([decisions](#decisions)).

Not tried:

- On all three devices: that tReader stands aside on another firmware version.
  The [firmware check](trials.md#the-firmware-check-to-try) of 2026-12-30 itself
  ran on all three that day, and books opened as before.
- On the Clara: a broken book, the build that fails at every book, and what else
  the plugin's section lists as [not tried](integration.md#tried-on-the-clara).
  The [steps to try](trials.md#to-try-on-the-clara) are listed separately.
- On the PocketBooks: the [open questions](integration.md#open-questions).
- On the PocketBooks: the [search](#search), with its keyboard and how long it
  takes, the [lower buttons](#3-position-page-numbers-chapters) and the new look
  of 2026-12-30. On the Clara the user found on 2026-12-30 that they work. How
  long a search takes in a long book there is not reported.

Nothing is written to a PocketBook without the user's word in that session. The
packages for a trial are built from the current `main` with
`scripts/build-pocketbook` right before it.

## 12. Risks

| #   | Risk                                                                                                                                                                          | Cheapest early test                                                                                                 |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| 1   | Opening inside Nickel takes over 1 s whatever the engine does                                                                                                                 | On the Clara a book opens instantly, the user says (2026-12-28). The engine alone took up to 1.9 s **[T]**          |
| 2   | Drawing the next page sometimes takes over 15 ms. In two runs on the Clara the median was 5.5 and 6.8 ms, about 5% took 9 ms or more, and the slowest 104 and 19 ms **[T]**   | Find on the Clara which pages are slow                                                                              |
| 3   | Nickel draws over the page: after a wake its clock could cover the top line of the prototype's page **[T]**. The plugin replaces Nickel's page                                | Wake the plugin many times                                                                                          |
| 4   | Battery does not improve                                                                                                                                                      | The `snapshot` command with Nickel and Kobalt                                                                       |
| 5   | Text looks too light or dark on the panel                                                                                                                                     | The letter thickness in steps on one test page                                                                      |
| 6   | A firmware update breaks the plugin                                                                                                                                           | Stand aside on another major version **[U]**, not on an update within one. NickelHook's failsafe **[S]**            |
| 7   | The main text style is wrong for some books                                                                                                                                   | Run the detection over a real library                                                                               |
| 8   | A crash while Nickel loads the plugin keeps the Clara from starting, and USB with it                                                                                          | The check before installing, passed on 2026-12-28. The plugin's part that loads at the start is small **[T: size]** |
| 9   | A large picture takes long to draw, and holds up Nickel, because the engine has no thread of its own                                                                          | The slowest first page takes 1.8 to 1.9 s and 47 MiB on the Clara **[T]**, see below                                |

Risk 9 was [measured on 2026-12-28](measurements.md#opening-a-book-for-the-first-time).
The slowest first page of the library is a progressive JPEG cover. It took
1.76 and 1.88 s in two runs on the Clara, and a peak of 46.6 MiB in the later
one, where `bench` held all three page images **[T]**. The gate's limit of
25 MiB was set for reading the short book, which takes 11.2 MiB, and this cover
is far over it. For pictures the only limit is the engine's own: a progressive
JPEG may have 8 million pixels, which takes 107 MB ([style](#4-style)). Its
file comes on top, see
[The memory for pictures](measurements.md#the-memory-for-pictures-2026-12-28).

The first risk of the original design is settled: at layout the Clara is about
30 times slower than the Mac, not 40 times or more **[T]**. Drawing text is
about 60 times slower and pictures 19 to 30 times, see
[Measurements](measurements.md#the-factors-measured). The gate also showed that
the engine is within all its limits on the Clara.

A book can come from anywhere, and a full stack or a failed allocation ends the
program, which no guard for panics catches. Inside Nickel it ends Nickel, and a
hang freezes the Clara. Since 2026-12-30 four limits guard against this:

1. A file whose elements nest more than 256 deep, the outermost one included, is
   refused with a reason. This holds for all XML of a book. Real books reach 15.
2. A glyph whose image would be wider or taller than 1,792 px is not drawn, and
   its place stays empty. The longest screen side is 1,680 px. The limit is
   about 25 em at the largest text setting. An outline also gets no more lines
   for its curves once it has 65,536 corners.
3. A CSS rule whose selector has more than 64 parts is passed over
   ([style](#4-style)).
4. The match of a selector ends once it has reached the outermost element
   ([style](#4-style)).

No approved page image and no page start in the tests changed, so the cache
`VERSION` stays. Over a real library the counts of books, pages, lines and
hyphens are the same with and without the limits
([measured](measurements.md#limits-against-hostile-books-2026-12-30)) **[T]**.
The limits have not run on a device **[U]**.

Open, and not fixed **[T]** on the Mac
([figures](measurements.md#limits-against-hostile-books-2026-12-30)):

- **Memory, the most serious.** simplecss copies all declarations of a rule for
  each selector of a comma list. A style sheet of about 240 kB took 16.1 GB.
  This needs only a style sheet and the default settings.
- **Time for styling** grows with rules times elements times depth, and with
  very large class values or very many comments. Some made-up cases took 5 to
  12 s on the Mac, which would be minutes on the Clara **[U]**.
- **Crossing edges** in a glyph of a book's own font cost time before its size
  is checked. This needs the [fonts of the book](#the-fonts-of-a-book), which
  are off unless the user chooses them. The limit on images is also for each
  glyph, not for a page.
- **A very long word** makes layout panic from about 65,536 bytes on, which is
  about 21,850 Chinese letters without a space. Its time grows with the square
  of its length, fastest if it is full of ligatures. A web address of 300 bytes
  takes about 1 ms on the Clara, by estimate **[U]**. On the Kobo the calls into
  the engine catch panics, and on a PocketBook a panic ends the program. No
  host was tried **[U]**.
- **Thousands of tables** in a row that each start a page fill the stack when
  the book is opened again at a late page.
- **An entity made of other entities** makes a book of about 1 kB take over
  800 MB, and millions of empty elements in a file of 63 MB take 1.4 GB.
- **One very long CSS rule or `style` attribute** takes time that grows with the
  square of its length.
- **Many copies of a large picture** on one page are each decoded again.
- **A whole chapter in one table cell** makes each page of it slow. This is
  sound HTML, but no real book with it is known.
- **A word wider than the line, with a style of its own for each letter**, runs
  off the screen. A decorated title could have this.
- **In debug builds only**, a selector with 100,000 comments fills the stack,
  and a `font-size` of a 1 with 30 zeros, in `em`, panics. The number has to be
  written out: the form `1e30em` is not read, and its declaration is left out.

## PocketBook

The reader runs on the user's [Q and Era Lite](devices.md#the-pocketbooks) since
2026-12-29 and is the default for EPUB on both. It was planned on 2026-12-28, and
[History](history.md#the-plan-for-pocketbook) has the plan with its seven
decisions. Four of them hold today. On 2026-12-29 the user asked for the third and
accepted the fourth. The first two are not confirmed:

- tReader ends when the user goes Home, and stays open at a lock.
- It does not reopen the last book at power on, at first.
- It writes percent, finished and last read into PocketBook's database, and no
  position.
- The Q's narrow screen has [shorter words](#3-position-page-numbers-chapters).

**Open since 2026-12-29: should the reader have a tile?** Its package puts
one under Applications (`applications/treader.app`). Books are opened from the
library, so a start from the tile is expected to bring no book and to show only
"No book was chosen" **[U]**. No step of a trial uses it, and `treader-setup`
wants both launchers. The other way is that the reader appears only under "Open
with". Dropping the tile would remove a `cp` and a part of a `chmod` in
`scripts/build-pocketbook`, the launcher's line for `applications`, rows of the
package's README, one of the two programs that `treader-setup` asks for, and the
tile's turn in the tests of the launcher and the setup.

**The structure** is a program of its own in `pocketbook`, beside `kobo`
(section 8). Each device gets its own package, `era-lite-reader` or
`q-reader`, from the same source, so that no launcher has to find the ABI,
which is hard where both loaders exist. The wrong one should not start and
should break nothing **[U]**. The program waits in `InkViewMain`, and its files
are in `/mnt/ext1/system/treader`, not under `applications`, where PocketBook
lists `.txt` files as books. Own fonts come from `/mnt/ext1/system/fonts`.

**Loading InkView.** `dlopen`, so that the build needs no kit. The launcher sets
`GLIBC_TUNABLES=glibc.rtld.execstack=2` for the
[executable stack](devices.md#the-executable-stack), since it is one line in a
script that is needed anyway. A second way, a copy of our program with `PF_X` set
in its `GNU_STACK` header, was removed on 2026-12-29, after a trial showed that
the tunable [works on both readers](devices.md#the-executable-stack) **[T]**.

**Saving.** At hide and background, which are expected to cover the lock and
Home (**[U]**), at USB, at `EVT_SUBTASKCLOSE` for our own task, at
`EVT_SAVESTATE` and at exit, and never at a page turn. A signal
[gives exit without hide](integration.md#inkview), so the save at exit is needed,
and nothing is saved after InkView's loop, which most likely never returns. There
is no timer after the last turn, which would write after nearly each page. So, as
on the Clara, a crash loses the place since the last save. The place is also
written before each lookup in the [dictionary](#the-dictionary).

**Awake.** `iv_sleepmode(0)` from an event until the pages beside the shown one
are drawn, and while the timer of a notice or of a hold runs, at most 1.5 s.
Never while hidden or locked. Counting pages never holds the device awake: it
runs in the 2 s after each touch and goes on after the next one (section 6). A
page is drawn and sent within the handling of its touch, so that it is not left
until the next tap. The lookup of a word is done within the handling of the
hold timer, for the same reason. The design does not depend on what timers do
in a suspend: the timer that prepares pages fires once and is started again by
each event, so a lost one does no harm, and the hold and notice timers end while
the device is held awake. If the device sleeps less than 80% of a quiet reading
session, there is no release.

**Home and lock.** Hidden without the lock, tReader saves and ends. Hidden with
the lock (`get_keylock()`), it saves and stays. A tap on a book is then always a
fresh start, which needs no hand over between two processes and leaves no hidden
process that must be kept from holding the device awake. The price is the open
panel, the way back of links and the session's time, and a new opening, which
the Clara does in about 0.3 s for an ordinary book. Because the last book is not
to be reopened, tReader does not write InkView's `CURRENTBOOK`. So a book that
crashes it is not opened again at power on, and the files `opening` and
`counting` are left out.
That holds unless the firmware
[registers a launched book](integration.md#inkview) by itself **[U]**.
By Kobalt's source, even an unused InkView screen clears the firmware's
current-book marker when its program exits (`main.cpp` **[S]**, unverified on a
device). So after tReader the device may open no book at power on, which fits
that decision. PocketBook's own light control may also send a hide event: by the
kits it is [a task of its own](integration.md#inkview), so opening it may close
the book, as may a lock whose hide comes before the key lock is set. The book is
saved then, and the rule stays while the order of the events is not known. The
plan has a [fallback](history.md#the-plan-for-pocketbook), untried, if they
cannot be told apart.

**Progress.** Built on 2026-12-29 and tested on the Mac **[T]**. It works on
the Q and on the Era Lite, as the user found that day **[T]**. One insert that
updates on conflict, for one row of `books_settings`, inside `BEGIN IMMEDIATE`
with a timeout of 750 ms and no second
try. It happens at a save, after the place is written, if a page was drawn since
the last try. If it worked, the library is told.

| Column                                                         | Value                                                                                    |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `cpage`                                                        | The page, counted from 1                                                                 |
| `npage`                                                        | All pages                                                                                |
| `completed`                                                    | 1 if the percent is 100, as on the Clara, else 0                                         |
| `completed_ts`                                                 | Now, only when `completed` changes, also from NULL. The firmware's triggers write it too |
| `opentime`                                                     | Now                                                                                      |
| `position`, `position_ts`, `favorite`, `favorite_ts`, `custom` | Not touched                                                                              |

The times are [Unix seconds](integration.md#progress-in-the-library).

- Counted from 1, the percent of the Calibre plugin is that of tReader's menu on
  every page of books up to 3,000 pages, and 100 on the last one (compared on the
  Mac **[T]**). From 0, as Kobalt writes, a book never reaches 100.
- Before the pages are counted, `cpage` is the estimated percent and `npage` 100.
- The position stays, because tReader cannot read PocketBook's format back, and
  a made-up one would send another reader to a wrong place. `position_ts` stays
  too, because with a new time the old position would win a sync. The price is
  that older progress in Calibre can win once, if the book was also read
  elsewhere.
- Unlike Kobalt, a row that changed since the opening is not a reason to give up,
  because our columns count from nothing. So on a device with both, a write of
  tReader's can stand although Kobalt's would be later, since Kobalt
  [gives up then](integration.md#progress-in-the-library). The two are separate
  processes, so there is no conflict of hooks as
  [on the Clara](integration.md#together-with-kobalt).
- A book that the library has not listed, or lists twice, gets nothing, and
  `last-error.log` says so. The same goes for a profile that the database does
  not have, a database that is missing or stays locked, and an SQLite that does
  not load.
- `last-error.log` keeps the last 20 reasons. If the progress fails together
  with the place or a damaged chapter, both are there, and the reason of the
  other one is the newer.

**Page buttons.** `NEXT` and `NEXT2` turn forward, `PREV` and `PREV2` back, at
`EVT_KEYPRESS`. A held button turns one page. A button does what a swipe does,
also in lists and panels. A finger that is still down is forgotten then, so its
rest is no long press and its lift no tap on the new page. Only the slide of a
light goes on. The program keeps orientation 0 and follows the direction that the
firmware reports, so the firmware's own setting for the buttons holds.

**Light and dictionary** work on both devices **[T]**:
[light at the edges](#light-at-the-edges) and [the dictionary](#the-dictionary).

**The screen.** `FullUpdate` for a flash and `PartialUpdate` for a page turn.
The DPI is what `get_screen_dpi` says, and 300 if it says 0 or less. There is no
guard for the registers d8 to d15: whether an update changes them is not known.

**A book that cannot be opened** shows its reason. Not built: that the launcher
then starts PocketBook's own reader, if that works from a script **[U]**. The
launcher cannot learn this from tReader's exit status, which is
[0 once the screen is open](integration.md#inkview). So how the launcher is to
learn it is not decided: for example from a file that tReader writes for it, or
else tReader only shows its own clear error. The program to start would be
`/ebrmain/bin/eink-reader.app`, with the book. Neither that path nor starting it
so has been tried **[U]**. InkView also has
[calls that open a book](integration.md#inkview).

**Rejected or not planned.**

- The program does not set `GLIBC_TUNABLES` and start itself again: that is a
  second start at each opening, code for it, and it depends on the same loader
  as the launcher's line.
- Several fingers and rotation: no need for them has been seen.

**The rules of reading** are built in `pocketbook/src/host.rs` and tested on the
Mac. `Host` owns the `Session`, takes events and answers with actions. These
points the plan did not settle:

- The device is held awake after every draw, also of a panel or a notice, until
  the first timer that finds no page to draw. `Session` has no way to ask
  beforehand whether the pages beside the shown one are drawn.
- While work is left, every event starts the timer again, since a sleep may
  have lost it. Only a move of the finger does not, or a finger that keeps
  moving would put the work off.
- Between two parts of the work the timer waits 1 ms, not 0 as on the Clara,
  because what InkView does with a timer of 0 ms is not known. By the kits it
  [comes after about 20 ms](integration.md#inkview), so counting pages takes
  longer than the Mac suggests **[S]**.
- The 20 ms of a part are measured with a clock that the program passes in, so
  that tests use made-up times. The session time stays in `Session`.
- After it has asked to end the program, `Host` answers nothing, because
  `CloseApp` [sends a hide and an exit](integration.md#inkview).
- A finger that is down when the program leaves the screen is forgotten. A
  page button or a new touch while hidden is not ignored: InkView is expected
  to send none, which is not known **[U]**. If it did, the page would turn
  under the lock and the device be held awake. Ignoring them would leave the
  book dead after a lock if no show event came.
- A save while the book is shown, as at `EVT_SAVESTATE`, also starts the count
  to a flash again and stops the session time until the next touch or timer,
  because `Session::save` does both. Nothing in the kit libraries sends that
  event **[S]**. If something on a device sends it often, no flash comes and
  reading time is lost.

**The reader program**, `pocketbook/src/bin/treader/`, was built on 2026-12-28.
It takes the first argument that ends in
`.epub` or `.epub3`, and opens it as the Clara's plugin does: `places`,
`settings.txt`, `bookmarks`, `book-fonts`, `cache` and `last-error.log` in our
folder. `package/treader-setup` puts it under "Open with", and can make it the
default. Choices made while building it:

- **The screen.** At `EVT_INIT` the program makes its task the active one,
  without which [no update draws](integration.md#inkview). It asks for the
  framebuffer once, because each time attaches it anew.
- **Show.** Both `EVT_SHOW` and `EVT_FOREGROUND` draw, since a return may send
  only the second. When both come, at the start or after a hide, only the first
  one draws, so that the screen flashes once. The same one again draws again,
  and a touch, a page button or a save ends the wait for the other one. If
  something covers the program without hiding it before any of those, and the
  return sends only the other one, nothing draws once **[U]**.
- **Repaint.** `EVT_REPAINT` does nothing. The hard-float kit sends it after a
  turn by 180 degrees **[S]**, and we set the orientation ourselves. Whether that
  is enough is [open](integration.md#open-questions).
- **Hidden.** Both `EVT_HIDE` and `EVT_BACKGROUND` count. After the first one
  without a lock, `Host` answers nothing more. At a lock, the second one saves
  again, which writes only what has changed, so nothing keeps them apart.
- **Page buttons.** Only `EVT_KEYPRESS` counts, so that a press turns one page
  also if it arrives as `EVT_KEYPRESS_EXT` too. Which button is which is what
  the firmware's codes say. On the Q, page buttons
  [turned the parts of a definition](history.md#the-dictionary-on-the-q) on
  2026-12-29 **[T]**. Which of the four were pressed, and which way each goes, was
  not reported **[U]**.
- **Timer.** A weak one, which [the loop does not count](integration.md#inkview)
  when it chooses how long to suspend, so counting pages does not wake the
  device **[S]**.
- **Sleep mode.** It is switched off and on without asking first. It is a word
  of our own process and on at the start **[S]**, so there is nothing to give
  back, also after a failure.
- **A book that cannot be opened** gets a page of tReader's own with the
  engine's reason, which also goes into `last-error.log`, and a tap or a page
  button ends the program. A start without a book gets such a page too. Not
  InkView's `Message`: the headers do not say when it returns or who dismisses
  it. The engine has no error page, and the Clara shows none, since Kobo's
  reader takes the book there. So the program lays one paragraph out with the
  engine. The end of a touch closes the page, with no look for its start: by
  both kits' libraries InkView [drops an up without a
  down](integration.md#inkview) and never sends `EVT_POINTERCANCEL`, so the tap
  that started the program does not reach it **[S]**. If newer firmware passes
  such an up on, the page closes as soon as it appears, which `broken.epub` in
  the package shows at once. On the Q the page stayed until the user tapped it on
  2026-12-29, and then closed without a crash **[T]**.
- **Another major firmware version** gets the same page, with that reason. The
  program then reads no settings, touches no light and leaves the library's
  database alone. It asks InkView's
  [`GetSoftwareVersion`](integration.md#inkview). An unreadable text or a missing
  function counts as another version. On both readers the build of 2026-12-30
  opened books as before, so the version is read and accepted **[T]**. The page
  for another version is not tried on a reader **[U]**.
- **The launcher** sets the tunable and runs the program. If InkView does not
  load, the program ends with 3, a failure like any other. What the program
  prints stays in `/tmp` unless it ends with a failure.
- **A panic** goes into `last-error.log` and aborts the program, both in the
  panic hook. Unwinding would not do: in InkView's loop it makes a second panic,
  and before the loop the program would end with status 0.
- **A crash repeats.** There is no call of `Session::forget_book_fonts`, which
  the Clara makes after a crash at opening. So a book whose own fonts or whose
  page count crash tReader does so at each opening. For the fonts, deleting
  `system/treader/book-fonts` helps, which takes back that choice for all books.
  For the count there is no way but to read the book in another reader.

## Decisions

Settled on 2026-12-27:

1. The design, the gate and the ten crates are approved.
2. The built-in fonts are Amaron, Literata and Source Serif 4, plus the user's
   own from the reader's `fonts` folder.
3. Books are plain EPUB, not KEPUB.
4. If the gate fails and we fall back to CREngine, a change to a GPL licence is
   acceptable.
5. The prototype and NickelMenu may go on the Clara BW.
6. The Rust targets for all three devices are installed on the Mac.
7. The defaults are the user's settings in Kobalt (section 4). They override
   the book, also where it asks for justified text.
8. Letter thickness is a setting of its own, for every font. The default is one
   step.
9. There is one neutral gray table and no choice.
10. A progress box with a mark at each chapter is the only thing on the page
    besides the book. It replaces the number of pages left in the chapter,
    which the page does not show. Since 2026-12-28 the menu does.
11. The menu shows the page number, the percent and the session time.
12. A swipe turns the page, and a tap opens the menu, unless it is on a link.
    Since 2026-12-29 only a tap in the top half did, and since 2027-01-01 only one
    in the top third does.
13. The gate is passed, with the text rated about the same as in the other
    readers instead of better on three passages
    ([the gate](history.md#the-prototype-and-the-gate)).
14. Letters are fitted to pixels by stretching each font upwards, and there is
    no hinting (section 5).
15. kobuild 1.0.0-rc may be installed on the Mac.

Settled on 2026-12-28:

1. The user's own font, a commercial font that the user has a licence for, is not
   built in. It comes from the reader's `fonts` folder and must render
   correctly.
2. tReader is the Clara's reader for EPUB books, without renaming files
   ([What tReader is](#what-treader-is)).
3. The screen flashes at every sixth page turn (section 6). Since item 12 this
   is the default.
4. The percent and the progress box count pages and not text, so that they fit
   the page number (section 3).
5. The menu goes to a page number that the user types on a number pad
   (section 3).
6. A panel may cut a line of the page in half, and a swipe in the contents turns
   the list (section 3).
7. Kobalt is [removed from the Clara](integration.md#together-with-kobalt).
8. The menu shows the pages left in the chapter, as the user asked (section 3).
9. The screen flashes when the menu, what is behind it or a note is left
   (section 6).
10. In Kobo's library a book is finished if tReader is on its last page when it
    saves. So a user who reads the last page and turns back before closing has a
    book that is being read ([why](integration.md#reading-progress)).
11. The font, the size and the line spacing are changed in a panel in the
    reader, and kept in `settings.txt` with one named value on each line. It
    replaces `font.txt` ([the Text panel](#the-text-panel)).
12. The margins, the letter thickness, the alignment, hyphenation, the progress
    box and the number of page turns between flashes are changed in the reader
    too, and apply to all books.
13. The test of the screen, the page turns of `prototype`, is removed. The user
    agreed to this, because the reader draws through Nickel and uses none of
    that code, and the page turns of
    [the gate](measurements.md#the-gate-on-the-clara-2026-12-27) and of
    [the second run](measurements.md#the-second-run-on-the-clara-2026-12-28)
    are recorded. The progress display of `prototype` stayed until 2026-12-29
    (section 8).
14. For one book the user can choose the fonts that the book carries, as
    **Book's fonts** in the font list. The rest of publisher mode is not part of
    this ([the fonts of a book](#the-fonts-of-a-book)).
15. The text size is shown and kept in points, and the default is 9
    ([the text size](#the-text-size)).
16. The progress box is box A of three (section 3).

Settled on 2026-12-29:

1. Only a tap in the top half of the screen opens the menu, and a slide along an
   edge needs a longer move to start, to keep page swipes from doing either
   ([touch](#3-position-page-numbers-chapters)). Since 2027-01-01 it is the top
   third. The start at 200 px is our
   choice for the somewhat longer distance, and not yet confirmed.
2. A book that was never opened opens at the start of reading that it names
   ([position](#3-position-page-numbers-chapters)). A start after more than
   half of the book does not count, which the user confirmed on 2026-12-29.
3. tReader follows the EPUB standards where that makes sense, which the user
   left to us. We took that to mean where
   [real books](library.md#what-the-epub-standards-ask-for) use a thing and the
   page gains from it: the units of CSS 2, `break-before` and `break-after`,
   and `align` on table cells ([style](#4-style)). A `q` gets no marks, and
   the `alt` text of a picture that cannot be shown is left out. The user had
   asked for that text before the count showed what those texts are, and
   confirmed both on 2026-12-29.
4. tReader reads a StarDict dictionary of the user's itself, on all three
   devices, and shows it in a panel of its own. On the Clara that replaces
   Nickel's window ([the dictionary](#the-dictionary)).
5. The entry of the touched word itself comes first in that panel.
6. An indented first line and left-aligned text do not hang into the left margin,
   headings included ([the left margin](#the-left-margin)).
7. Underlines are drawn ([underlines](#underlines)).
8. Line breaking and the foot of the page stay as they are
   ([unchanged](#unchanged)).
9. The [shorter words](#3-position-page-numbers-chapters) for the Q's narrow
   screen are accepted.
10. The probe for the PocketBooks and the prototype are removed. Both are in Git
    history at commit `eb45173`.
11. tReader runs only on the major firmware version that it was built for: 4 on
    the Clara, 6 on the Era Lite and 7 on the Q. On another one, or if the
    version cannot be read, it stands aside: the Clara opens every book in Kobo's
    reader, and a PocketBook shows the reason instead of the book (the user,
    2026-12-30, which replaces the decision not to check). A version is three
    numbers with points, and only the first must match. Later releases may
    support more versions. On 2026-12-30 all three devices opened books as
    before with this check **[T]**. Standing aside is not tried on a device
    **[U]**.
12. Every package carries `LICENSES.txt`, with the licence texts of everything in
    its programs (2026-12-30, before the builds are shared).
13. Lines do not break after thin and hair spaces. It was built and taken out
    again the same day: such spaces are
    [rare in the library](library.md#safe-to-leave-out), and the rule needed
    three exceptions
    ([measured](measurements.md#style-sheets-and-thin-spaces-2026-12-29)).
14. Parsed style sheets are not kept between spine files, because few books have
    [large ones](measurements.md#style-sheets-and-thin-spaces-2026-12-29).
15. tReader writes percent, finished and last read into PocketBook's database, and
    no position ([PocketBook](#pocketbook)).
16. tReader is the default reader for EPUB on both PocketBooks, and Kobalt was
    removed from the Era Lite ([devices](devices.md#pocketbook-era-lite)).
17. `last-error.log` keeps the last 20 errors, each with its time in UTC, not
    only the last one.
18. The launcher loads InkView in one way, with the tunable, and the patched copy
    of the program is removed
    ([the executable stack](devices.md#the-executable-stack)).

Settled on 2026-12-30:

1. The [look](#3-position-page-numbers-chapters) of the menu, the panels and the
   lists, from mock-ups: icons with words in the menu, one panel with two tabs
   for the settings, tabs for the contents and the bookmarks, and only black and
   white. The progress box stays exactly as it was.

Chosen on 2026-12-28, and not yet confirmed by the user:

- For [the fonts of a book](#the-fonts-of-a-book): the file `book-fonts`, that
  missing letters come from the user's family first, that the larger of two
  files of one weight is taken, that a book whose style sheets give no text any
  of its families has no entry, and that on the Clara a book whose opening
  crashed loses the choice.
- In the [Text panel](#the-text-panel): the steps of size and line spacing, the
  ends of size, the high end of line spacing, one choice for all books and the
  file `settings.txt`, whose name ends in `.txt` because text editors on a Mac
  add it.
- In its two tabs: the names of the new lines in `settings.txt`, and the ranges
  and steps of the thickness, the margins and the flashes.
- For [bookmarks](#bookmarks): the sign and its size, the size of the corner, the
  words of the list, the chapter below them, that the list opens at its first
  screen, and the form of the file.
- For the [light at the edges](#light-at-the-edges): that up is warmer, that a
  slide on the right switches the automatic temperature off, that Kobo's setting
  for the left edge is not obeyed, the width of the edges and the range of one
  screen height.
- In margins narrower than 24 px, punctuation [hangs](#5-text) half the way.
- Without the progress box, the menu and the panels stay where they are.
- Below 110 percent [line spacing](#line-spacing), a little room stays free at
  both ends of the text area, so a page holds slightly less.
- A book named `.kobo.epub` stays in Kobo's reader.
- A book whose last opening ended Nickel opens in Kobo's reader once
  ([why](integration.md#a-book-that-crashes-or-hangs-treader)).
- A finished book that is opened again is being read in Kobo's library, as in
  Kobo's reader ([why](integration.md#reading-progress)).
- Until the pages are counted, Kobo's library gets the estimated percent that the
  menu shows (section 3).
- In the [fit of heights](#5-text): the "H" and the "l" stand for capitals and
  tall letters. A known flaw: in the user's own font at 9 pt the dots of "Ö" are
  parted from the letter by gray rows only, where the fit of the "x" alone left
  them nearly white ([measured](measurements.md#capitals-and-tall-letters)). How
  that looks on the Clara is not known **[U]**.

Chosen for the first plugin on 2026-12-27. The user has not confirmed these yet,
and each is easy to change:

1. The plugin is two libraries, and Nickel loads only the small one at its start
   (section 8). One library would be simpler, but a fault in the engine could
   then keep the Clara from starting.
2. Deleting one file on the drive switches the plugin off, and the next start
   removes it.
3. A tap in the top eighth closed the book until there was a menu, which has a
   button for that.
4. All saved places are in one text file that the user can read.
5. The engine refuses files over 64 MB inside a book. If memory runs out, Rust
   ends the whole process, and so Nickel. Since 2026-12-30 it also refuses a file
   that nests too deep, and has other [limits](#12-risks).
6. A damaged chapter closes the book with a message in a file. Passing over it
   would hide that text is missing. An error page comes later.
7. The plugin checked only that Nickel has the five functions it needs, not the
   firmware version. Since 2026-12-30 it checks both (decision 11 above).
