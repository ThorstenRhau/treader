# Built-in fonts

`fonts/` holds Amaron, Literata and Source Serif 4, all under the SIL Open Font
License 1.1. Each folder has its licence as `OFL.txt`.

| File                                     | SHA-256                                                            |
| ---------------------------------------- | ------------------------------------------------------------------ |
| `amaron/Amaron-Regular.ttf`              | `d621c3baba3c5042d0459f2373599a92a2b84ad783a8200471b7f58114749ecf` |
| `amaron/Amaron-Italic.ttf`               | `ed3c0e7c155bf4eacb9f12092b1fd21c0b9c26d2fea00d5e01d90c3f7d1145dc` |
| `amaron/Amaron-Bold.ttf`                 | `f5b877485d7279bd896ed31d974bbdb3e4486fd32c62df2eb403e1798836eaec` |
| `amaron/Amaron-BoldItalic.ttf`           | `e3c85b7bb560ad2dd6f577e0a6be9e5576ed08873d3ce8fac07f5db2171b6ac5` |
| `amaron/OFL.txt`                         | `b4a1dd624f883654f8ece81ee8991241028c9ff467519c753ee4a51ce4abcb42` |
| `literata/Literata.ttf`                  | `b41138c9373112f32abb589cc22e8674b06ed4048b0c513be922bdd26f274440` |
| `literata/Literata-Italic.ttf`           | `d483dfaeba9cbf4ce71d32a52ee65df82f7e35b15fff8d1011cdb242d1fcd465` |
| `literata/OFL.txt`                       | `8742963604cd89dc81437811a850018fc03b2bfad686d7422c8235967c87614e` |
| `source-serif-4/SourceSerif4.ttf`        | `97b2d4da6e3cb494b5a1e66ae176914d852ccabef49e0c02c0df25f3e39aca0b` |
| `source-serif-4/SourceSerif4-Italic.ttf` | `15fbc7e4679489a501998c3669272637a6646388ef7e4bd77eebb5bf967a1f42` |
| `source-serif-4/OFL.txt`                 | `5f94c3fd3a23131a417ab5a0c8452de57e70c3cfb9f604d88241f7065ebf9fd9` |

## Amaron

The default font. It is a wider Bitter by the author of Kobalt, in four static
fonts without an axis for weight or optical size.

- Version 0.26 of 2026-12-08, from `Amaron.zip` in the
  [release](https://github.com/nicoverbruggen/amaron/releases/tag/v0.26),
  downloaded on 2026-12-27. The zip has the SHA-256
  `d49348bef0a01f47e6665766e36c5761392849950595c138adc3b896cf9450fc`.
- The files are unchanged. `OFL.txt` is `LICENSE.txt` in the zip. "Amaron" is a
  Reserved Font Name: we may ship the fonts under that name as long as we do
  not modify them.
- According to its README, the other zips hold the same design for other uses.
  Amaron Text has a lighter regular and italic, Amaron R has more line spacing
  for KOReader, Amaron H has hints for Linux and Windows, and KF Amaron is
  adapted to Kobo's own renderer. tReader sets the line spacing itself and
  ignores hints in the font, so it uses the plain one.
- It has almost no Greek letters. Those come from Literata, see
  [missing letters](#missing-letters).
- Amaron has only 2 of the 25 lowercase Greek letters from alpha to omega, and
  all 32 basic lowercase Cyrillic letters (read from the fonts' character maps
  on 2026-12-27).
- Its word space is 0.278 of the text size, against 0.2 in Literata.

## Literata and Source Serif 4

Variable fonts, upright and italic, with axes for weight (`wght`) and optical
size (`opsz`). They come from [google/fonts](https://github.com/google/fonts),
commit `d50d12f162efc7bde4ce60f64b03949c56c9f317`, downloaded on 2026-12-27.
They are unchanged except for the names: upstream has `[opsz,wght]` before
`.ttf`.

Source Serif 4 Italic has no small capitals. The engine imitates them with
smaller capitals.

Literata has the Greek letters with accents of old Greek. Source Serif 4 has
only the common accents.

## Missing letters

A word with a letter that its font lacks is set whole in another built-in
family with the same weight and slant, if that family lacks fewer of the word's
letters. So a word stays in its own font if no other has more of its letters,
for example when no font has the missing one. The family that lacks the fewest
wins, and of equals the first of Amaron, Literata and Source Serif 4. A word
with several styles is treated as one word for each style.

Amaron lacks 269 different characters in the shown text of the books of a
private library, not counting Calibre's jacket page (measured on 2026-12-28 by
shaping the text):

| Shown by         | Characters | Books | What they are                                                               |
| ---------------- | ---------: | ----: | --------------------------------------------------------------------------- |
| Literata         |        134 |    53 | 131 Greek ones, in 48 books                                                 |
| Source Serif 4   |         10 |     5 | Raised letters, a ballot box, an eighth note, ff, ffi and ffl as one letter |
| No built-in font |        125 |   110 | See below. They stay empty boxes                                            |

No built-in font has these:

- U+FFFD, the replacement mark, in 38 books, and the control characters U+0080
  to U+009F in 34. Both are faults in the files, see
  [what real books need](library.md#defects).
- 107 others in 43 books. Most used are the full block (2 books), the
  prescription sign (1), the diamond suit (3) and the black star (2). The rest
  are rare: Chinese, other music signs, white squares, two Greek symbol forms,
  and a few letters of Hebrew, Arabic, Korean and other scripts.

Italic Greek from Literata slants less than the italic of Amaron beside it
(seen on drawn pages on 2026-12-28).
