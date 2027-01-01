# tReader on the @DEVICE@

tReader is an EPUB reader for the @DEVICE@. It opens the EPUB books that you
pick in the reader's library. It has been tried on one @DEVICE@.

**Use this package on the @DEVICE@ only.** The other PocketBook model has a
package of its own, and the package for one model must not go on the other.

tReader runs only on firmware major version @FIRMWARE@. On another major
version, or if tReader cannot read the version, it shows a page with the reason
instead of the book, and notes the reason in `system/treader/last-error.log`.
That page has not been tried on a reader.

You get this package from the
[releases page](https://github.com/ThorstenRhau/treader/releases), or you build
it from the [repository](https://github.com/ThorstenRhau/treader) with
`scripts/build-pocketbook`.

After the steps in [Copy the files](#copy-the-files) you reach tReader by a long
press on a book and "Open with". Unless you had already made tReader the default,
a tap on a book opens it as before, with one exception: the reader may remember
"Open with" for that book, so that later taps on it open tReader too. The Q
records such a choice. That it beats the default rests on a public report.
To undo it, see
[Books that stay with tReader](#books-that-stay-with-treader). To open every EPUB
book in tReader with a tap, see
[Make tReader the default](#make-treader-the-default).

## Before you start: a backup

The commands in this guide are for the Terminal on a Mac. `treader-setup` also
needs Python 3.

Connect the reader, choose the drive and check its name with `ls /Volumes`. The
commands below take it to be `@VOLUME@`. If it has another name, write that name
in place of `@VOLUME@` in each command. Copy the whole drive to the Mac:

```sh
d="/Volumes/@VOLUME@"
ditto "$d" ~/"pocketbook-backup-@VOLUME@"
```

## Copy the files

`drive/` holds the files in the places where they go:

| File                       | What it is                         |
| -------------------------- | ---------------------------------- |
| `applications/treader.app` | The launcher, as a tile            |
| `system/bin/treader.app`   | The same, which "Open with" starts |
| `system/treader/treader`   | The program                        |
| `Books/broken.epub`        | A made-up book that cannot be read |

`treader-setup`, beside this file, runs on the Mac. With `open-with` it adds
tReader to "Open with" for EPUB books, at the end of the list, in the reader's
`system/config/extensions.cfg`. It wants both launchers on the reader, so the
files are copied first.

In a terminal, in this folder (`@FOLDER@`), copy the files, remove the `._`
files that macOS adds, run the setup and eject. This also removes older `._`
files of the folders `applications`, `Books`, `system` and `system/bin`, which
hold only Mac metadata.

```sh
d="/Volumes/@VOLUME@"
cp -X -R drive/ "$d/"
find "$d/system/treader" -name '._*' -delete
find "$d" "$d/applications" "$d/Books" "$d/system" "$d/system/bin" -maxdepth 1 \
  \( -name '._treader*' -o -name '._broken.epub' -o -name '._applications' \
  -o -name '._Books' -o -name '._system' -o -name '._bin' \) -delete
./treader-setup "$d" open-with
diskutil eject "$d"
```

The setup prints a line such as
`epub: was eink-reader.app (default); now eink-reader.app (default), treader.app.`,
with the readers that your list has, and then asks you to eject and restart. It
may also say that there is no `epub3` row: then tReader may be missing for
books named `.epub3`.

A line that starts with `treader-setup:` says why it stopped, for example
because the reader has no `extensions.cfg`. To see how the list is now, connect
the reader again and run this, which changes nothing:

```sh
d="/Volumes/@VOLUME@"
./treader-setup "$d" show
diskutil eject "$d"
```

## Make tReader the default

With the reader connected and the files copied, run this in this folder. A tap on
an EPUB book then opens tReader, and the setup remembers which reader did so
before. A book for which you chose another reader with "Open with" keeps that
reader, and so may books named `.epub3` if the setup says that there is no
`epub3` row.

```sh
d="/Volumes/@VOLUME@"
./treader-setup "$d" default
diskutil eject "$d"
```

To go back, run this. The remembered reader is the default again, and tReader
stays under "Open with". Your places, bookmarks, settings and the dictionary stay
too, because this changes only the reader's list of programs:

```sh
d="/Volumes/@VOLUME@"
./treader-setup "$d" restore
diskutil eject "$d"
```

Restart the reader after each.

## Reading

- **Swipe left or right**, or press a page button, to turn the page. The swipe
  may be slanted. In the bottom two thirds of the screen a short one is enough.
- **Tap the top right corner** to set a bookmark on the page. Another tap there
  removes it.
- **Tap a link** to follow it. The number of a footnote shows the note over the
  lower part of the page.
- **Tap anywhere else in the top third** to open the menu. A tap on the page above
  the menu, or a swipe, closes it.
- **Slide along an edge** for the light, and **press long on a word** for its
  definition, see below.

The menu shows the chapter, the page and how far you are in the book. You can
choose **Contents**, which also leads to the bookmarks, **Search**, **Go to
page**, **Settings**, **Close book**, and **Back** after a jump. On the narrow
screen of the Q some of these words are shorter. **Search** finds a word or phrase
in the open book. Type it and tap Search, then tap a match in the list to go to
its page, where it is marked in gray. **Previous** and **Next** go to the other
matches, and **Results** back to the list. A tap on the page closes the search.
However many matches you step through, one **Back** returns to the page where you
began. Capitals, accents and punctuation do not matter, so the keyboard has only
plain letters and digits. If nothing matches, words that are spelled a little
differently are shown. The list stops at 100 matches. In a very long book a
search can take some seconds.

**Settings** has two tabs. **Text** has the size, the thickness and the font.
**Layout** has the line spacing, the margins, how often the screen is refreshed,
justified text, hyphenation, the progress bar and the version of tReader, such as
`v0.1.0`. What you choose holds for all books, except the fonts
that a book carries, and is in the file `system/treader/settings.txt`, which you
can also edit.

A font of your own goes in the folder `system/fonts` on the drive. It needs either
two variable files, upright and italic, or four static ones: regular, italic,
bold and bold italic. It then shows in the list that **Font** opens.

tReader writes how far you read into the library's database, when you lock the
reader, go Home or connect USB: the page, all pages, whether the book is
finished, and the time. The library then shows it. This works on the PocketBook
Q and on the Era Lite. It does not change the position of PocketBook's own
reader, so that reader should still open a book where you left it there. But
tReader replaces the
progress that PocketBook's own reader left for a book: one that you finished
there and open in tReader at an earlier page is then shown as unfinished at that
page. Until tReader has counted the pages, the library gets the percent as a page
of 100, so page 37 of 100 means 37 percent. If the library shows nothing, look for
`no progress in the library` in `last-error.log`, see [Get help](#get-help).

A finger that slides up or down along the left edge of the page changes the
brightness of the light, and along the right edge its warmth. Slide fairly
straight: a slanted swipe turns the page. This works on the
Q and the Era Lite. It switches the automatic brightness or warmth
off, and tReader does not switch it on again.

A long press on a word, about a third of a second, shows its definition in a
panel at the bottom of the page. The definition comes from a dictionary that
you copy to the reader yourself, because tReader cannot read the dictionaries
of PocketBook's own reader. A long definition comes in parts: a swipe or a page
button shows the next one or the one before. A tap on the page above the panel
closes it, and a tap on the panel does nothing. The dictionary works on the
PocketBook Q and on the Era Lite.
See [The dictionary](#the-dictionary) for how to add one.

## The dictionary

### Add a dictionary

tReader reads one dictionary in the StarDict format from the folder
`system/treader/dictionary/` on the reader. It has been tried with the English
dictionary `en-en` of the project koreader-dicts, which is WordNet 3.0 with the
English Wiktionary, under the licence CC BY-SA 4.0.

1. Download `en-en.zip` from
   <https://github.com/DanielGregorini/koreader-dicts/releases> and unzip it.
   That gives a folder `en-en` with the files `en-en.ifo`, `en-en.idx`,
   `en-en.syn` and `en-en.dict.dz`.

2. Connect the reader, choose the drive, and copy the folder `en-en` into
   `system/treader/dictionary/`, so that the file
   `system/treader/dictionary/en-en/en-en.ifo` exists. In a terminal, in the
   folder that holds `en-en`:

   ```sh
   d="/Volumes/@VOLUME@"
   mkdir -p "$d/system/treader/dictionary"
   cp -X -R en-en "$d/system/treader/dictionary/"
   diskutil eject "$d"
   ```

The dictionary takes about 120 MB on the reader. macOS may leave files such as
`._en-en` and `._en-en.ifo` beside the ones that it copies. They do no harm:
tReader skips every name that starts with a dot.

tReader uses one dictionary: the first file that ends in `.ifo`, by name, in
`system/treader/dictionary/` or in a folder directly inside it.

**The first long press after you copied a dictionary takes longer.** tReader
then writes two files beside it, `en-en.idx.treader` and `en-en.syn.treader`,
9 MB together, which let it find a word fast. Leave them there. On the Q this is
quick, and on the Era Lite reasonably fast. Nobody has measured it.

### What a long press shows

The panel names the word that the dictionary found, in bold, and its meanings
below. For a plural or a past form it shows the base word: "geese" shows
"goose". It shows up to three words, one after the other. The word that you
held comes first if the dictionary has an entry for it, even a short one, and
then other words that the dictionary links to it, such as the base form or a
similar spelling: "feet" shows "feet" and then "foot", and "car" shows "car"
and then "cat". Among those others, the one with the longest entry comes first,
since that is most often the common word. A word with a capital letter also
shows the word in small letters: "Rose" shows "rose", the name "Rose" and then
"rise". Example sentences and pronunciations are left out, to keep the panel
short. A word that the dictionary does not have shows "No definition
found."

"No dictionary." means that tReader found no dictionary that it can read. The
line below says why. `no StarDict dictionary in` and a folder means that the
folder is missing or has no `.ifo` file: check the names in step 2. A line that
starts with the name of a file, such as `en-en.idx:`, says what is wrong with
that file. Copy the dictionary again then. tReader does not repair it.

## Books that stay with tReader

The reader keeps the choice of "Open with" for one book in
`system/config/handlers.cfg`, a line with the book's path, a colon and the
program. Such a line has been seen on the Q. By a public report, untried, that
choice beats the default, also after tReader is gone. With the
reader connected, this removes the lines that name tReader and ejects:

```sh
d="/Volumes/@VOLUME@"
[ -f "$d/system/config/handlers.cfg" ] &&
  sed -i '' '/:treader\.app/d' "$d/system/config/handlers.cfg"
rm -f "$d/system/config/._handlers.cfg"
diskutil eject "$d"
```

If such a book still opens in tReader, or does not open, look into that file, or
choose another reader for it with "Open with".

## Remove everything again

This takes tReader out of "Open with" and deletes it, with your places,
bookmarks, settings and the dictionary in its folder. If tReader is the default,
the reader that was the default before is it again. First do
[Books that stay with tReader](#books-that-stay-with-treader). Then connect the
reader again and, in this folder, take tReader out of the list:

```sh
d="/Volumes/@VOLUME@"
./treader-setup "$d" remove
```

Go on only if no line starts with `treader-setup:`. Otherwise the list may still
name tReader, so keep its files. The line says why the setup stopped.

```sh
d="/Volumes/@VOLUME@"
rm "$d/applications/treader.app" "$d/system/bin/treader.app" "$d/Books/broken.epub"
rm -r "$d/system/treader"
find "$d/applications" "$d/Books" "$d/system" "$d/system/bin" -maxdepth 1 \
  \( -name '._treader*' -o -name '._broken.epub' \) -delete
diskutil eject "$d"
```

One file stays on purpose: `system/config/extensions.cfg.before-treader`, the
list as it was before the setup first changed it. Delete it when you no longer
want it. If `system/bin` was not there before, it stays too, empty.

## If something goes wrong

- **A page says "tReader cannot open this book".** It gives the reason, which is
  also in `last-error.log`. Tap to close, and open the book with another reader
  through "Open with".
- **A firmware update brought another major version.** tReader no longer opens
  books. If it is your default, run `restore` as in
  [Make tReader the default](#make-treader-the-default).
- **tReader shows nothing or does not react.** Try Home or the power button, and
  connect USB, which should end it.
- **tReader closes by itself and you are back at Home.** Look in `stderr.log` and
  `last-error.log`. Your place since the last save is lost.
- **A book closes tReader each time you open it, and you chose Book’s fonts for
  it.** Delete `system/treader/book-fonts`. This takes back that choice for all
  books.
- **A book still closes tReader.** Read it in another reader.

To stop using tReader, see [Make tReader the default](#make-treader-the-default)
or [Remove everything again](#remove-everything-again).

## Get help

Open an [issue](https://github.com/ThorstenRhau/treader/issues) and say which
reader model and firmware version you have. These files in
`system/treader/` on the drive help to find the cause:

- `last-error.log`, if it is there: why things failed. It keeps the last 20
  lines, each with its time in UTC, and the newest is at the end.
- `stderr.log`, if it is there: what the program and the system printed when
  tReader failed.

**Read `last-error.log` and `stderr.log` before you share them.** They can name
your books and quote them: names of files inside a book, which often have the
title or the author, words from its markup or its text, and the name of your
chosen font. The other files there hold your places, bookmarks and settings, and
name your books. Do not share them.

## Licence

tReader is under the BSD 3-Clause licence. `LICENSES.txt` in this package has
the licence texts of everything in the programs.
