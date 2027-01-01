# tReader for the Kobo Clara BW

tReader is an EPUB reader for the Kobo Clara BW. It opens the EPUB books that
you pick in Kobo's library. It has been tried on one Clara BW with firmware
4.46.23852. A fault can crash the Clara, and in the worst case only a factory
reset helps, which erases it.

tReader runs only on firmware major version 4, which is any version that starts
with `4.`. You find your version under More, Settings, Device information. On
another major version, or if tReader cannot read the version, it stands aside:
every book opens in Kobo's own reader, and `.adds/treader/last-error.log` says
why. On firmware 5 or 6 the Clara most likely does not load tReader at all, and
then nothing is written. Standing aside has not been tried on a Clara.

You get this package from the
[releases page](https://github.com/ThorstenRhau/treader/releases), or you build
it from the [repository](https://github.com/ThorstenRhau/treader) with
`scripts/build-plugin`.

All commands below are for the Terminal on a Mac, in this folder, with the Clara
connected over USB. End each visit with
`diskutil eject /Volumes/KOBOeReader`.

## 1. Back up

Copy the whole Clara to the Mac. This takes a while:

```sh
ditto /Volumes/KOBOeReader ~/Desktop/clara_backup
```

If Kobalt is installed, remove it first, as the two cannot work together. Delete
only the file `.adds/kobalt/releases/uninstall` (in older versions
`.adds/kobalt/uninstall`), eject and restart. Kobalt then removes itself, and
your books and reading data stay. NickelMenu can stay.

## 2. Check without installing

This check is optional, and it needs
[NickelMenu](https://pgaskin.net/NickelMenu/). It tests whether the Clara can
load the two files of the plugin, and whether its system has 20 MB of free space
for them, which is separate from the space for your books. It runs none of the
plugin's code.

1. Copy the check, and eject:

   ```sh
   cp -RX check/.adds /Volumes/KOBOeReader/
   ```

2. Choose "tReader check" in NickelMenu. If it is not there, restart the Clara.

3. It must show two lines that start with `GOOD`. If it shows anything else, do
   not install. A line that starts with `BAD` gives the reason, and the details
   are in `.adds/treader/check/result.log`.

4. You can delete the check afterwards:

   ```sh
   rm -r /Volumes/KOBOeReader/.adds/treader/check /Volumes/KOBOeReader/.adds/nm/treader-check
   ```

## 3. Install

```sh
cp -X KoboRoot.tgz /Volumes/KOBOeReader/.kobo/
```

Eject. The Clara shows an update and restarts by itself. The same command
installs a newer version.

## Reading

- **Swipe left or right** to turn the page. The swipe may be slanted. In the
  bottom two thirds of the screen a short one, about 4 mm to the side, is
  enough.
- **Tap the top right corner** to set a bookmark on the page. A black folded
  corner shows it, and another tap there removes it.
- **Slide up or down along an edge** to change the [light](#light): the left edge
  for the brightness, the right one for the colour temperature.
- **Hold a finger on a word** to see its definition, from a
  [dictionary](#dictionary) that you copy to the Clara.
- **Tap a link** to follow it. The number of a footnote shows the note over the
  lower part of the page, and another tap closes it. If a note is too long for
  that, a button takes you to it.
- **Tap anywhere else in the top third** to open the menu. Anywhere else in the
  bottom two thirds, a tap does nothing. A tap on the page above the menu, or a
  swipe, closes it.

The menu shows the chapter and the pages left in it, the page, how far you are
in the book, and how long you have read since you opened it, without the time
asleep. What you can choose there:

- **Contents** lists the chapters with their pages. Tap one to go there. Swipe or
  use the buttons to see more of a long list. The tab **Bookmarks** lists your
  bookmarks with the first words of each page. Tap one to go there. In a book
  without contents, the menu has **Bookmarks** itself.
- **Go to page** opens a number pad. A tap on the page number in the menu does
  the same. Type a page and tap Go.
- **Search** finds a word or phrase in the open book. Type it and tap Search, then
  tap a match in the list to go to its page, where it is marked in gray.
  **Previous** and **Next** go to the other matches, and **Results** back to the
  list. Capitals, accents and punctuation do not matter, so the keyboard has only
  plain letters and digits. If nothing matches, words that are spelled a little
  differently are shown. The list stops at 100 matches. In a very long book a
  search can take some seconds.
- **Back** is there after you followed a link, or went to a chapter, a bookmark,
  a match or a page. It returns to where you were, up to ten times. However many
  matches you step through, one **Back** returns to the page where you began.
- **Settings** changes how the pages look, see [below](#text-and-layout), and
  shows the version of tReader under **Layout**, such as `v0.1.0`.
- **Close book** goes back to the library. The menu is the only way to close a
  book.

The box at the bottom of each page shows how far you are, with a mark at each
chapter. You can turn it off under **Settings**, **Layout**.

Text that a book underlines or strikes through shows so, except links. In
left-aligned text, no line reaches into the left margin, also one that starts
with a quote. The one exception is a quote before the large first letter of a
chapter, which stands in the margin.

When you open a book for the first time, tReader counts its pages while you read.
After an update that moves pages, it counts the pages of every book again, once.
Until that is done, the box has no marks, and the menu shows no page numbers and
cannot go to a page or a chapter. If the count is interrupted by a crash, tReader
does not try it again for that book until it has counted the pages of another
one. To let it try again sooner, delete the file `.adds/treader/counting`.

Every sixth page turn refreshes the whole screen, with one flash. This clears
the faint traces that earlier pages leave on it. You can choose another number
under **Settings**, **Layout**. The screen is also refreshed when you leave the
menu, the number pad, the contents, the search or a note, and the count then
starts again.

Kobo's library shows how far you are in each book, when you last read it, and
whether it is finished. tReader tells it when you open or close a book, and when
the Clara sleeps, connects over USB or switches off. A book is finished if you
leave it on its last page, and being read again when you open it.

Bookmarks are in the file `.adds/treader/bookmarks`. Kobo's reader and library
do not see them.

What tReader cannot do yet: there are no highlights and no notes.
There is no setting for the paragraph indent, the weight of the font or dark
mode, and no choice for one book alone except [its fonts](#text-and-layout). It
does not use a book's own sizes, spacing or margins. It cannot open links to web
pages. A
book that you have read in Kobo's reader opens at its start, because tReader
does not read Kobo's place. Kobo's reader does not learn tReader's place either,
only the percent.

## Which books open in tReader

Every book whose file name ends in `.epub`. Capitals do not matter. To keep one
book in Kobo's reader, put `.kobo` before `.epub`. The Clara lists a renamed
file as a new book, without the reading data of the old name.

| File name                  | Opens in |
| -------------------------- | -------- |
| `River Notes.epub`         | tReader  |
| `River Notes.treader.epub` | tReader  |
| `River Notes.kobo.epub`    | Kobo     |
| `River Notes.kepub.epub`   | Kobo     |

Kobo's reader also opens books bought from Kobo, other formats, books with copy
protection, books that tReader cannot open, and all books while tReader is
switched off or stands aside.

## Text and Layout

Tap the top third of a page to open the menu, and tap **Settings**. A panel with
the tabs **Text** and **Layout** opens at the bottom, and the page above it shows
each change at once. The minus sign lowers a number and the plus sign raises it.
**Done**, a tap on the page or a swipe closes the panel.

Under **Text**:

- **Size** is the size of the text, from 6 to 17 in steps of half a point. It is
  9 at the start. These are points, as in Kobalt.
- **Thickness** is that of the letters, from 0 to 6. It is 1 at the start.
- **Font** shows the name of the font. Tap it for the list of fonts, and tap one
  there, or **Cancel**. Swipe or use the buttons to see more of a long list.

Under **Layout**:

- **Line spacing** goes from 90 to 170 percent. It is 125 at the start. At 100
  percent and less, letters of one line often touch those of the next.
- **Margins** go from 16 to 80. It is 24 at the start. The top and the bottom get
  half of it.
- **Full refresh** says how often the screen is refreshed, from every page to
  every 20th. It is every sixth at the start.
- **Justified**, **Hyphenation** and **Progress bar** are on when they have a
  tick, and a tap changes that.

Some books carry fonts of their own. In such a book the list starts with
**Book’s fonts**. Tap it, and the text for which the book names one of its fonts
is drawn in it, often the headings or the whole text. All else stays as you have
set it. This choice holds for that book only. A tap on another font ends it, and
that font is then yours for all books.

A button does nothing at the end of its range. Tap the page above the panel to
close it. Apart from **Book’s fonts**, what you choose holds for all books. If
the pages changed, tReader
then counts them again in the background, and the menu says "Counting pages"
until that is done. As long as you only change the look, your place does not
move.

Amaron, `Literata` and `Source Serif 4` are built in. A font of your own goes in
the folder `fonts` at the top of the drive, where Kobo's reader looks for fonts
too. It needs either two variable files, upright and italic, or four static
ones: regular, italic, bold and bold italic. Files in folders inside `fonts` are
not seen. For example:

```sh
mkdir -p /Volumes/KOBOeReader/fonts
cp -X MyFont-Regular.ttf MyFont-Italic.ttf MyFont-Bold.ttf \
  MyFont-BoldItalic.ttf /Volumes/KOBOeReader/fonts/
```

It then shows in the list under the name that the font gives itself. If a font
file is broken, the panel says "Cannot read the font", the page stays as it was,
and `.adds/treader/last-error.log` says why.

Your choice is in the file `.adds/treader/settings.txt`, which you can also edit:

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

It is read when a book opens. A line that is missing or wrong means the value at
the start. To start over, delete the file. The books with **Book’s fonts** are
listed in `.adds/treader/book-fonts`.

## Light

Put a finger near the left or the right edge of the page, about 1 cm wide, and
slide it up or down. On the left, up is brighter. On the right, up is warmer. The
light starts to change after about 17 mm, twice as far as a swipe, and only if
the finger goes more than twice as far up or down as to the side. Both keep a
page swipe from changing it. From there, the height of the screen would be the
whole range, so to go from one end to the other can take two slides. The light
changes while you slide, and the Clara keeps it when you lift your finger, or
when you close the book or the Clara sleeps before that. A slide cannot start
while the menu, a list or a note is open.

A small box in the middle of the page says the value, such as **Brightness 45%**
or **Warmth 30%**, where 0% is the coldest light and 100% the warmest. It appears
when you hold still for a moment or lift your finger, and goes about 1.5 s after
you have lifted it, or at once with the next page or menu.

A slide on the right switches off Kobo's automatic colour temperature, or your
choice would not stay. You can turn it on again where Kobo has it. tReader does
not look at Kobo's setting "Swipe left edge to adjust brightness".

If the Clara crashes at a slide, reading still works as long as you do not slide
at an edge. To send all books to Kobo's reader, see
[Switch off and remove](#switch-off-and-remove).

## Dictionary

Hold a finger on a word for a moment, about a third of a second. A panel at the
bottom of the page shows its definition. A long definition comes in parts, with
a counter such as "1 / 3": swipe to see the next part or the one before. A tap
on the page above the panel closes it, turns no page, and refreshes the screen.
A tap on the panel does nothing. A hold on a link looks the word up, and a short
tap still follows the link.

The definition comes from a dictionary that you copy to the Clara yourself.
tReader does not use Kobo's dictionary window or the dictionaries of Kobo's
reader. They stay as they are for Kobo's reader.

### Add a dictionary

tReader reads one dictionary in the StarDict format from the folder
`.adds/treader/dictionary/` on the Clara. It has been tried with the English
dictionary `en-en` of the project koreader-dicts, which is WordNet 3.0 with the
English Wiktionary, under the licence CC BY-SA 4.0.

1. Download `en-en.zip` from
   <https://github.com/DanielGregorini/koreader-dicts/releases> and unzip it.
   That gives a folder `en-en` with the files `en-en.ifo`, `en-en.idx`,
   `en-en.syn` and `en-en.dict.dz`.

2. Connect the Clara, and copy the folder `en-en` so that the file
   `/Volumes/KOBOeReader/.adds/treader/dictionary/en-en/en-en.ifo` exists. In
   the folder that holds `en-en`:

   ```sh
   mkdir -p /Volumes/KOBOeReader/.adds/treader/dictionary
   cp -X -R en-en /Volumes/KOBOeReader/.adds/treader/dictionary/
   diskutil eject /Volumes/KOBOeReader
   ```

The dictionary takes about 120 MB on the Clara. macOS may leave files such as
`._en-en` and `._en-en.ifo` beside the ones that it copies. They do no harm:
tReader skips every name that starts with a dot. If there are several
dictionaries, tReader uses the first file that ends in `.ifo`, by name, in
`.adds/treader/dictionary/` or in a folder directly inside it.

**The first long press after you copied a dictionary takes longer.** tReader
then writes two files beside it, `en-en.idx.treader` and `en-en.syn.treader`,
9 MB together, which let it find a word fast. Leave them there. With the
dictionary `en-en` this takes one to two seconds on the Clara, and the Clara
answers no touch during that time. Kobo restarts a Clara whose screen does not
answer for long, after 10 or 60 seconds by reports, so with a much larger
dictionary the Clara may restart at this press. Your place is saved before the
dictionary is read. A file that was finished stays, so the next long press has
less to do.

### What the panel shows

The panel names the word that the dictionary found, in bold, and its meanings
below. For a plural or a past form it shows the base word: "geese" shows
"goose". It shows up to three words, one after the other. The word that you
held comes first if the dictionary has an entry for it, even a short one, and
then other words that the dictionary links to it, such as the base form or a
similar spelling: "feet" shows "feet" and then "foot", and "car" shows "car"
and then "cat". Among those others, the one with the longest entry comes first,
since that is most often the common word. A word with a capital letter also
shows the word in small letters. Example sentences and pronunciations are left
out, to keep the panel short. A word that the dictionary does not have shows
"No definition found."

"No dictionary." means that tReader found no dictionary that it can read. The
line below says why. `no StarDict dictionary in` and a folder means that the
folder is missing or has no `.ifo` file: check the names in step 2. A line that
starts with the name of a file, such as `en-en.idx:`, says what is wrong with
that file. Copy the dictionary again then. tReader does not repair it.

## Switch off and remove

To switch it off, delete one file. All books then open in Kobo's reader:

```sh
rm /Volumes/KOBOeReader/.adds/treader/enabled
```

To remove it, also restart the Clara. The plugin then deletes itself. What is
left is the folder `.adds/treader` with your places, bookmarks, page counts and
the dictionary, which you can delete. The dictionary is by far the largest part,
about 130 MB.

The page counts are in `.adds/treader/cache`, about 0.8 MB for 100 books, and up
to twice that if you read them in two looks, such as two sizes. Nothing removes
the files of old books. You can delete the folder `cache` at any time while the
Clara is connected: tReader then counts again.

Switch it off and restart before you update the firmware. The update keeps the
plugin. On another major version tReader stands aside, but an update within
version 4 can change what the plugin relies on, and a tap on an EPUB book can
then crash the Clara. The Clara can update by itself when it has Wi-Fi.

## If something goes wrong

- **Every book opens in Kobo's reader.** Check the firmware version under More,
  Settings, Device information. tReader stands aside on any major version but 4.
  The reason is in `.adds/treader/last-error.log`.
- **A book opens in Kobo's reader, or the page closes by itself.** The reason is
  in `.adds/treader/last-error.log`. A damaged chapter also closes the page. The
  book opens again at the page that you saw last. If the next page closes it
  each time, go past that page with **Search** in the menu: look for a word from
  a later chapter. The first tap may then only show the page again.
- **Kobo's library shows an old percent or date.** Close the book and look again.
  If it stays so, the reason is in `.adds/treader/last-error.log`. Reading is not
  affected.
- **The Clara crashes, restarts or hangs with a book.** If it hangs, hold the
  power button for 30 seconds and switch it on again. If it happens while a book
  opens, its next opening goes to Kobo's reader, also when the Clara opens it by
  itself at the start, unless you open another book in tReader first. The opening
  after that is tReader's again, so put `.kobo` before `.epub` in the name. If it
  happens at a page turn, the Clara can open the book again at your last place:
  close it from the menu before you turn. Your place since the last sleep is
  lost.
- **The Clara crashed once at the start, and now all books open in Kobo's
  reader.** The plugin did not finish starting and has disabled itself. To
  remove its files, install it again, wait until the Clara has been on for a
  minute, and then switch it off and restart.

### If the Clara does not start, or restarts again and again

None of this has been tried with tReader.

1. Hold the power button for 30 seconds, let go, and switch the Clara on again.
   After a crash in the first 3 seconds of the plugin, it stays disabled at the
   next start.
2. If the library shows and you can connect USB, delete
   `.adds/treader/enabled` and restart.
3. If it never gets that far, a manual factory reset is left. **It erases all
   books, settings and reading data.** Follow
   [Kobo's steps for a manual reset](https://help.kobo.com/hc/en-us/articles/360017605314):
   with the Clara on a charger, hold the power button until it is off, let go,
   then hold it again until the light goes out. Users report that this can take
   several tries. It is not verified that the reset also removes tReader.

## Measure a reading session

`measure.sh` notes what reading costs in battery, processor time and memory. You
do not need it to read. It runs the program `snapshot`, which is not in this
package, so you also need the
[repository](https://github.com/ThorstenRhau/treader) to build it. It is not
installed with tReader, and it needs NickelMenu. It takes a sample every
10 seconds, only while the Clara is awake, so it neither wakes it nor keeps it
awake. It runs from `/tmp`, so that it does not hold the drive when USB is
connected.

1. In the repository folder, run `scripts/build-arm`.

2. In this folder, copy both programs to the Clara. In the first line, write the
   path of your copy of the repository:

   ```sh
   repo="$HOME/treader"
   mkdir -p /Volumes/KOBOeReader/.adds/treader /Volumes/KOBOeReader/.adds/nm
   cp -X measure.sh /Volumes/KOBOeReader/.adds/treader/
   cp -X "$repo/target/armv7-unknown-linux-gnueabihf/release/snapshot" /Volumes/KOBOeReader/.adds/treader/
   ```

3. Add this line to the file `.adds/nm/treader` on the Clara, and make the file
   if it is not there:

   ```text
   menu_item :main :Measure reading  :cmd_output :9000:/bin/sh /mnt/onboard/.adds/treader/measure.sh
   ```

4. Eject. Choose "Measure reading" in NickelMenu, read, and choose it again to
   stop. If it is not there, restart the Clara.

The log is `.adds/treader/reading-<date>-<time>.log`, named after the start. It
is saved when you stop, and also after about every minute that the Clara has been
awake. While you read, it sleeps most of the time, so that can be ten minutes or
more on the clock. After two hours awake the script ends by itself, and the next
tap starts a new log.

To remove it, stop it first. Then delete the line from `.adds/nm/treader`, and
the two files:

```sh
rm /Volumes/KOBOeReader/.adds/treader/measure.sh /Volumes/KOBOeReader/.adds/treader/snapshot
```

The logs stay in `.adds/treader`. What the script put in `/tmp/treader-measure`
goes when the Clara restarts.

## Get help

Open an [issue](https://github.com/ThorstenRhau/treader/issues) and say which
reader model and firmware version you have. tReader keeps its last errors in
`.adds/treader/last-error.log`.

**Read `last-error.log` before you share it.** It can name your books and quote
them: names of files inside a book, which often have the title or the author,
words from its markup or its text, and the name of your chosen font.

## Licence

tReader is under the BSD 3-Clause licence. `LICENSES.txt` in this package has
the licence texts of everything in the programs.
