# What real books need

A survey of the books in a private library on 2026-12-27. All are EPUB, 98 %
EPUB 2 and 2 % EPUB 3. None has a fixed layout.

The counts and shares are of books, unless noted. They are upper bounds,
because the survey did not compute the full CSS cascade. Calibre's jacket page
is not counted. The survey's script and raw data are gone and the counts were
**not checked** again. [Measurements](measurements.md#reading-a-library-2026-12-27) has what the
engine found later the same day in all books. Where the two differ, those
numbers come from the engine.

"Step" means one of the [steps after the gate](history.md#the-steps-after-the-gate).
The support below was read in the engine's code on 2026-12-27.

## Nearly every book

| Share of books | What they use                                        |
| -------------: | ---------------------------------------------------- |
|     nearly all | An NCX table of contents                             |
|  98 % and 96 % | Class selectors and type selectors                   |
|           98 % | `text-align`, with centred text in ca 64 % of books  |
|  91 % and 24 % | JPEG and PNG images                                  |
|           71 % | An SVG wrapper around the cover image                |
|           73 % | Headings, `h1` to `h6`                               |
|           59 % | Bold                                                 |
|           54 % | Italic, in 16 % of those only through CSS            |
|           45 % | Forced page breaks                                   |
|        ca 40 % | Scene breaks                                         |

Supported today: the NCX is read, as is an EPUB 3 nav document. Class and type
selectors, left, right, centred and justified text, headings, bold, italic,
`page-break-before`, `page-break-after`, larger gaps and ornaments between
scenes, JPEG and PNG pictures, and the picture inside an SVG wrapper all work.
CSS3's `break-before` and `break-after` work like the two older names. The
contents are a list in the menu, and the progress box has a mark at each chapter.

## Some books

| Books or share | What they use                                                    | Today                                 | Step |
| -------------: | ---------------------------------------------------------------- | ------------------------------------- | ---- |
|           33 % | Blocks inset from the left, or `blockquote`                      | Margins work                          |      |
|           38 % | `padding` on other blocks than lists and table cells             | Counts as margin that does not merge  |      |
|        ca 16 % | Gaps between paragraphs in place of indents                      | Yes                                   |      |
|           15 % | Progressive JPEG, 558 different files                            | Yes                                   |      |
|           25 % | 5 or more internal links                                         | A tap follows them                    |      |
|           22 % | Contents entries that point to anchors inside a file             | Yes                                   |      |
|        ca 10 % | Negative `text-indent` (hanging indent)                          | Yes                                   |      |
|    9 % and 3 % | Superscript and subscript                                        | Yes                                   |      |
|    8 % and 6 % | Monospace and preformatted text                                  | Kept, cut-off lines joined, body font | None |
|            7 % | Tables: 92 of 2x2 or larger, 28 with 4 or more columns, 1 nested | In columns if that is easy to read    |      |
|            150 | Lists                                                            | With bullets and numbers              |      |
|         ca 140 | `display: none`                                                  | Yes                                   |      |
|            102 | Links to notes                                                   | A tap shows the note in a panel       |      |
|            102 | Small capitals                                                   | `font-variant: small-caps` works      | 8    |
|             93 | Drop caps, which float in 33 of them                             | Yes. Others are large letters in line |      |
|       75 to 79 | Embedded fonts, 8 of them obfuscated (IDPF or Adobe), no WOFF    | On the user's choice, see below       | 9    |
|          ca 80 | `text-transform`                                                 | Yes, but not `capitalize`             |      |
|          ca 47 | Floats around images or boxes                                    | `float` is ignored                    | None |
|             62 | GIF                                                              | The first frame                       |      |
|             19 | Pictures that are not in the book, or are empty                  | A light box                           | None |
|              8 | SVG files as pictures, mostly lines and ornaments                | Not drawn, the space stays empty      | None |
|         54, 13 | Greek, any and 20 or more characters                             | Yes, from Literata, word by word      |      |
|          25, 9 | Cyrillic, any and 20 or more characters                          | Yes, Amaron has them                  |      |

[Built-in fonts](fonts.md#missing-letters) says which font shows what Amaron
lacks. Of Cyrillic, only three odd letters in one broken book stay boxes.

On 2026-12-28, 79 books had font files. [Book's
fonts](design.md#the-fonts-of-a-book) is offered for 73 of them. 3 have their
`@font-face` rules only in the `<style>` of their pages, and in 3 no style sheet
gives any text a family of the book. The 8 obscured books all use Adobe's way,
and no book uses the IDPF way, WOFF or WOFF2.

The counts of links and notes are from the engine, on 2026-12-28. 27 % of the
books have 81,783 links to places in the book. 1,198 of them lead to a missing anchor
and 369 to a missing file, and 5,986 lead to a note, by
[the rule](design.md#3-position-page-numbers-chapters). Some books keep a note
right after its paragraph, and there the note that the rule finds can take in the
text that follows. The panel for notes has to deal with that. The rule also
takes some page references and letters of an index for notes.

At 38 px, 278 of the 1,060 tables with text in two or more columns stand in
columns, in 113 books. Of the 782 others, 567 are in a single book, which prints
two versions of a text side by side. [The design](design.md#4-style) has the
rules.

The counts of the rows on pictures and on `padding`, and of tables and drop
caps that the engine finds, are from 2026-12-28.
[The design](design.md#4-style) says how large pictures are shown.

## Safe to leave out

|    Books | What they use                                                   |
| -------: | --------------------------------------------------------------- |
|        0 | MathML, ruby, vertical text, fixed layout                       |
|        0 | Right-to-left markup                                            |
|     6, 1 | CJK text, any and 20 or more characters                         |
|        0 | Columns                                                         |
|        6 | Real vector SVG                                                 |
|       24 | `position: absolute`, mostly page or line numbers in the margin |
|        4 | `:first-child`                                                  |
| 9 and 12 | Sibling and child selectors                                     |
| 17 to 22 | `::before` or `::after`                                         |
|       15 | `::first-line`                                                  |
|        4 | Soft hyphens                                                    |

The engine does handle `:first-child`, child (`>`) and adjacent sibling (`+`)
selectors and soft hyphens. It does not apply `::before`, `::after` or
`::first-line`.

Lines do not break after thin, hair, en and em spaces (U+2002 to U+2006 and
U+2008 to U+200A). In a write-protected copy of the library, 42 books have such
a space at all, in 7,142 places. 1 book has them beside a dash (16
places), 1 has them between two letters (85 places) and none between two digits
([counted on 2026-12-29](measurements.md#style-sheets-and-thin-spaces-2026-12-29)).

## Contents

- 18 % of the books have an empty table of contents and 20 % have one entry,
  mostly "Start". Of the others, 184 name no place in more than half of the
  book, and 17 name only one. So the engine has
  [other sources for chapters](design.md#3-position-page-numbers-chapters).

- What it finds, on 2026-12-28:

  | Source                                                  | Share of books |
  | ------------------------------------------------------- | -------------: |
  | Table of contents                                       |           58 % |
  | Headings                                                |           11 % |
  | Title-like paragraphs, such as "CHAPTER 7" or "Four"    |           13 % |
  | Spine files                                             |            1 % |
  | None, two thirds of them under 50,000 characters        |           16 % |

- 49 books have page numbers left in their text that would look like more than
  100 titles, and these do not count. In about 27 others, some page numbers
  still show up as chapters.

- The median is 13 entries, the 95th percentile 79 and the largest 3,225.

- The depth is 1 in 70 % of the books, 2 in 7 % and 3 or more in 6 %.

## Language

Nearly all books are in English and 1 is in Swedish, although many are tagged
`und` or not at all
([counts](measurements.md#reading-a-library-2026-12-27)). The engine hyphenates
both cases as English.

## What the main text asks for

Counted on the Mac on 2026-12-28 with throwaway code, by the engine's cascade,
for the main text of every book with text. Not checked again. Units and
rare properties are counted over all the CSS.

| Property       | Share of books                                                                                            |
| -------------- | --------------------------------------------------------------------------------------------------------- |
| Alignment      | 44 % justified, 7 % left, 50 % say nothing                                                                |
| Line height    | 65 % none, 33 % have 1.2, 1 % 1.21 to 1.35, under 1 % up to 1.55, near 1.1 (under 1 %) or 1.0 (under 1 %) |
| Paragraph gap  | 30 % none, 64 % from 0.5 to 1.2 em, mostly the browser's default                                          |
| Indent         | 55 % none, 44 % from 1 to 2 em, the largest 3 em                                                          |
| Side margins   | 91 % within 24 px, 5 % up to 60 px, 4 % up to 110 px, under 1 % more, up to 311 px                        |
| Main text size | 95 % have 1 em, 1 book is below 0.7 em (0.5 em), the largest is 1.29 em                                   |

- Font sizes are given in `em` in 91 % of the books, in words in 12 %, in
  percent in 7 %, in `pt` in 77 books and in `px` in 33. Line heights are mostly
  plain numbers. 44 books give indents in inches.
- `letter-spacing` is used in 120 books, `word-spacing` in 72, `hyphens` in 44
  and the `font` shorthand in 4.
- 72 books have a line height below 1 somewhere in the CSS and 42 have 0, none
  of them for the main text.

Fonts, from the same count:

- The most common main fonts that books carry are Charis, in 19 books, and
  FreeSerif, in 8.
- The main text of 180 books names a font that the book does not have, mostly
  `serif` or Times New Roman. 8 of them ask for `monospace` and 22 for a sans
  font.
- 33 books have `@font-face` rules but no usable file.
- Of 186 families, 65 have all four styles and 74 only the regular one.
- Bold is missing in 10 books, nearly always for a few headings, and italic in
  3. Only one of these books has much text in the missing style, 4,900
  characters.
- 44 font files lack the basic Latin letters.
- This count found 436 font files, 243 CFF and 193 TrueType. [Sizes](#sizes)
  says 229 and 157. The two counts differ, and neither was checked again. This
  count also found 50 obscured font files, in 8 books. That is exactly the
  difference, so the other count may have left them out, which is our
  inference.

## Sizes

| Per book or file          |  Median | 95th percentile | 99th percentile | Largest |
| ------------------------- | ------: | --------------: | --------------: | ------: |
| Characters                | 395,000 |          1.29 M |          1.97 M |  5.24 M |
| Spine files               |      14 |              79 |             237 |     593 |
| Largest XHTML file, bytes |  63,000 |         311,000 |         493,000 | 805,000 |
| Zip file                  |  315 KB |          1.6 MB |          7.4 MB |   85 MB |
| Images                    |       1 |              15 |             101 |   1,700 |
| Largest image, megapixels |    0.37 |             3.2 |             3.6 |     6.5 |

- Images in all books: 9,875 JPEG, 5,620 PNG, 642 GIF and 30 SVG. None is CMYK.
  2 books have interlaced PNG and 10 have 16-bit PNG.
- Embedded font files: 229 CFF and 157 TrueType. A book that has fonts carries a
  median of 1.4 MB of them, and at most 9.8 MB.

## Defects

| Books | Defect                              | What the engine does                  |
| ----: | ----------------------------------- | ------------------------------------- |
|     3 | Missing files in the manifest       | Fails only when it needs such a file  |
|    13 | A missing CSS file                  | Goes on without it                    |
|    66 | CSS parse errors                    | Ignores what it cannot read           |
|    38 | U+FFFD in the text                  | Shows an empty box                    |
|    34 | Control characters U+0080 to U+009F | Shows empty boxes                     |
|    99 | `linear="no"` in the reading order  | Reads it, and treats it like the rest |

The control characters are quotes, dashes and ellipses of Windows-1252 whose
bytes were kept as characters, 32,411 of them. Repair such a file in Calibre.
The counts of these two rows are from the engine on 2026-12-28.

The U+FFFD characters are in the files themselves. The engine would put them in
place of bytes that are not UTF-8, but on 2026-12-29 none of the 70,874 spine
files of a copy of the library had any, by the `library` example.

A review on 2026-12-31 found more faults, and a throwaway program counted their
causes in a write-protected copy of the library. The last four were left as
they were at first, and fixed later that day:

| Books | Cause                                           | What the engine does                         |
| ----: | ----------------------------------------------- | -------------------------------------------- |
|     0 | A CSS name with a letter such as å, ä or é      | Reads it, with a changed simplecss           |
|     0 | A soft hyphen before a word                     | Adds no hyphen there                         |
|     0 | `media="print"` on a style sheet                | Skips it, like an `@media print` block       |
|     4 | An embedded font with letters but without "-"   | With Book's fonts, hyphenates no word in it  |
|     6 | Accents apart from their letter                 | Asks the dictionary for the one letter       |
|     3 | Joined letters as one character, such as U+FB01 | Asks the dictionary for the separate letters |

The dictionary change covers the accented letters of Latin-1
([design](design.md#the-dictionary)).

## What the EPUB standards ask for

[EPUB 2.0.1](https://idpf.org/epub/20/spec/OPS_2.0.1_draft.htm) requires a
subset of CSS 2, with all its selectors and units.
[EPUB 3.3](https://www.w3.org/TR/epub-rs-33/) names no subset: a reader must
support CSS as the web has it, should give HTML its default rendering and should
read the properties with the prefix `-epub-`.

Counted on 2026-12-29 in a write-protected copy of the library, with throwaway
scripts that search the CSS and the pages for patterns. The
counts are books and upper bounds, and were **not checked** again.

| Books | What they use                                            | tReader                                     |
| ----: | -------------------------------------------------------- | ------------------------------------------- |
|    75 | Lengths in `in`, mostly indents and side margins         | Read since 2026-12-29                       |
|    27 | Lengths in `ex`, and 3 in `cm` and 2 in `mm`             | Read since 2026-12-29                       |
|    24 | `align` on `td`, `th` or `tr`                            | Read since 2026-12-29                       |
|    17 | `break-before` or `break-after`, 1 with `page`           | Read since 2026-12-29                       |
|    10 | `q`                                                      | No marks, which is what all 10 ask for      |
|    59 | `hyphens: none` or `manual`, 33 as `-epub-hyphens`       | Not read. The user's setting decides        |
|    37 | A `height` in `vh`, on pictures                          | Ignored                                     |
|   171 | A `width` on `hr` in CSS, and 26 as an attribute         | Ignored. A rule is as wide as its block     |
|    87 | `page-break-inside: avoid`, and 55 `orphans` or `widows` | Not read                                    |
|   197 | `text-align: inherit` on a class                         | Ignored, which changes nothing, see below   |
|    28 | `::before` or `::after`, 16 `::first-line`               | Not applied                                 |
|    10 | `::first-letter`                                         | Not applied, so no drop cap from it         |
|    12 | `@media screen`                                          | Skipped, by [the design](design.md#4-style) |
|     4 | The `font` shorthand                                     | Not read                                    |
|     2 | `@import`, of sheets with fewer than 10 rules            | Not followed                                |
|     3 | `-epub-text-align-last`, and 2 `-epub-writing-mode`      | Not read                                    |
|     0 | `oeb-page-head`, `oeb-page-foot`, `[epub\|type]`         |                                             |
|     0 | WebP, WOFF or WOFF2 files, MathML                        | Not read                                    |

- All 10 books with `q` set thoughts in italics with it and switch the marks of
  HTML off. In them `q::before { content: "" }` stands as a rule for a class,
  so a search for `q::before` or `quotes` finds nothing. Marks for `q`
  were built and taken out again on 2026-12-29, after a drawn page showed them.
- In no book is a class with `text-align: inherit` on an element whose type has
  a rule for `text-align`, so far as a search for plain type selectors tells.
- 41 % of the books have `@namespace`, and none uses a prefix in an attribute
  selector.

Outside CSS, from the same count:

| Books or share | What they have                                                 | tReader                                  |
| -------------: | -------------------------------------------------------------- | ---------------------------------------- |
|           10 % | A start of reading, 9 % of books in `guide`, 44 in `landmarks` | A new book opens there, since 2026-12-29 |
|             65 | Printed page numbers in the NCX, and 42 in the nav document    | Not read                                 |
|             72 | `lang` or `xml:lang` on a phrase or paragraph                  | Hyphenation follows the book's language  |
|              8 | `epub:type="noteref"` or `role="doc-noteref"`                  | Notes are found by the look of the link  |
|             26 | A picture that is SVG or missing, 15 of them with `alt`        | The `alt` text is not shown              |

- Of those starts, 62 % have less than half a percent of the book before them,
  36 % have up to 5%, 3 up to 10%, and 2 are the last file of the book. The
  [design](design.md#3-position-page-numbers-chapters) has the rule that leaves
  those two out. By the engine's own count, with the `library` example, 10 % of
  the books have a start in the reading order, and it uses 97 % of these. The
  others name the first page, or are those two.
- The `alt` texts of the pictures that cannot be shown are names of icons of
  social networks, in 8 books, and words such as "ornament", "logo" and "001".
- No book has fixed layout, sound, video, right-to-left text, UTF-16 or
  fallbacks in its manifest. 11 have a `script` element, which tReader does not
  run.

## Test books

Proposed public-domain books from [Project Gutenberg](https://www.gutenberg.org)
for [section 9 of the design](design.md#9-tests), by number: 2600, 731, 1342,
28885, 1322, 3300, 57052 (in Swedish), 1079, 2701 and 201. The numbers were
checked on 2026-12-27. None is downloaded or pinned yet. `scripts/long-chapter`
uses another one, number 145.
