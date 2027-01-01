# What is still to try on the devices

These lists were part of the packages' guides until 2026-12-30. They are for
whoever tries a new build on a device.
[Still to build or try](design.md#still-to-build-or-try) in the design says what
is not built.

## To try on the Clara

Run the commands in the folder of the Clara's package, with the Clara connected
over USB.

### Text and Layout, to try

1. Open a book, turn a few pages, and open **Settings**. Tap plus for the size a
   few times and minus as many. The page must be the same as before.
2. Choose one of your own fonts, and time how long the page takes to change. Then
   change it back.
3. Set a size and a line spacing you like, close the book, and open another. It
   must look the same. Look at the page numbers in the menu after a few minutes.
4. Under **Layout**, try the margins at both ends and justified text, and under
   **Text** the thickness at 0 and 6. Note which steps you can see.
5. Turn the progress bar off. The panels must still look right, also after you
   turn it on again.
6. Set the refresh to every page and then to every 20th, read for a while, and
   see how much is left of earlier pages.
7. `.adds/treader/last-error.log` must have no line with today's date, and no
   new line without a date. Its times are in UTC.
8. Open a book with fonts of its own, open the list of fonts and tap **Book’s
   fonts**. Time how long the page takes to change, turn some pages, and look for
   letters that are thin or faint. Close the book and open it again: it must look
   the same, and another book must be in your font. Do the same with a book
   with many fonts.
9. Tap the top right corner of a few pages. The sign must show at once, with no
   flash, and go at a second tap. Look for a trace of it, and see whether the
   screen's edge hides part of it. Turn away and back, close the book and open it
   again, and go to a bookmark from the list, then **Back**.
10. Open a book that you had read before this update. It opens at your place.
    Until the pages are counted again, the menu says "Counting pages", which for
    a short book can be over before you open the menu.
11. In a book with underlined words, see that the lines are sharp and at a good
    distance from the letters. A contents page with links must have no lines.
12. With left-aligned text, find a paragraph that starts with a quote: it must be
    indented as much as the others. A later line, or a left-aligned heading, that
    starts with a quote must start at the margin.

### Search and the lower buttons, to try

Since 2026-12-30 all buttons are lower, 7.5 mm instead of 9. The search, the
lower buttons and the new look of the menu, the settings and the lists work on
the Clara, as a trial on 2026-12-30 showed. Which of these steps were run then
is not recorded, so they stay for a new version.

1. Tap **Go to page** in the menu and type a few page numbers. Note how often you
   hit a wrong digit.
2. Open **Search** in the menu and type a few words and a year. Note how often you
   hit a wrong key, and whether a letter shows quickly after each tap.
3. In your longest book, search for a phrase that is there only once. Time how
   long the screen stays still after you tap **Search**.
4. Search in that book again, and tap **Search** a second time while the screen
   stays still. The list has its **Close** at the same place, so see whether the
   second tap closes the list. If it does, **Search** in the menu shows the
   matches again.
5. Tap a match. Look whether you see the gray behind its words well, and step
   through some matches with **Next**. Then close the bar, and look for traces of
   the gray and of the bar.
6. Tap **Back** in the menu. It must show the page where you began.

### Swipes and the menu, to try

With the rules of 2027-01-01 the user found that all works well on the Clara the
same day, without going through these steps one by one. They are untried on a
PocketBook. Open a book and turn a few pages first.

1. In the bottom two thirds, swipe slanted, about halfway between sideways and
   up, both ways. Each swipe must turn the page.
2. There, make short swipes of about 5 mm to the side. Each must turn the page.
3. Tap there ten times as you would to rest or to follow a link. Note every time
   the page turns by mistake, also when a tap on a link or a note mark does.
4. Tap just above and just below a third of the way down. Only above must the
   menu open.
5. Swipe along each edge as you do while reading. Note whether the light
   changes. Then slide straight up and down: it must change.
6. Open the menu, then the contents. Tap with a finger that slips a little: it
   must count as a tap. A swipe up or down must turn a long list.

### Light, to try

The slide and the box with the value work on the Clara (2026-12-28). The steps
below check the rest. Of two changes of 2026-12-29, opening the menu from the
top half worked on the Clara (2026-12-29), and the later start of the slide is
untried there. Before the steps, write down the brightness, the colour
temperature and whether the automatic temperature is on, all from Kobo's light
popup. Open a book and close it, so that your place is saved. Then try in this
order, and stop at the first fault. The
[way back](../kobo/package/README.md#light) is in the guide.

1. Open a book, turn a page, and open the menu with a tap in each edge, in the
   top third and below the top right corner of the bookmarks. This shows that
   nothing old is broken, and calls no new function of Kobo's.
2. Left edge: slide up about 3 cm and hold still for 5 s, without lifting. The
   light must get brighter. A crash or no change here is a fault in setting the
   light, or no news of the moving finger arrives.
3. Lift the finger. Only now is the value kept. A crash here is a fault in that.
4. Close the book and open Kobo's light popup. It must show the new brightness.
   Let the Clara sleep and wake: the brightness must return.
5. Slide down to 0, in two slides if needed, and up again. The light must go off
   and come back.
6. Right edge: the same slide, hold and lift. Up must be warmer. The popup must
   show the automatic temperature off, and the new temperature. Note how many
   steps you can see, and whether lifting causes a pause.
7. Sleep and wake, then restart. Both values must stay.
8. Swipe up and down in the contents, swipe sideways from each edge, and read
   with a thumb resting on an edge. Note whether the light changes by accident,
   and whether the screen flickers during a slide.
9. In Kobo's light popup, turn the automatic colour temperature on. Open a book,
   slide on the right edge, hold for a while and lift. The light on the screen
   must not change again, and must agree with the value in Kobo's light popup.
10. Slide a thumb along an edge and keep it there. With the other hand, turn a
   page and open the menu: both must work while the thumb still changes the
   light. Then close the book with the thumb still down. After a sleep and a
   wake, the light must be as you left it.
11. Slide on each edge, hold, move on and lift. The box with the value must show
   it when you hold and when you lift, and go about 1.5 s later without a flash.
   Compare the numbers with Kobo's light popup. Note whether it slows the slide
   and whether it leaves a trace. Then slide, and within 1.5 s turn the page.
   Slide again, and put the Clara to sleep at once: the box must be gone after
   the wake.

### Dictionary, to try

The panel and the dictionary work on the PocketBook Q and on the Clara, as
trials on 2026-12-29 showed. On the Clara that was with the dictionary `en-en`.
Which of these steps were run then is not recorded, so they stay for a new
version or another dictionary. The order of the words in the panel changed
after those trials, and works on the Clara too, as a trial later that day
showed. If the Clara crashes at a step, stop there.

1. Before you copy the dictionary, hold on a word. The panel must say "No
   dictionary." and name the folder. A tap above it must close it.
2. Copy the dictionary, open a book, and hold on a common word. Time how long
   the panel takes, and do not touch the screen until it shows. If the Clara
   restarts instead, note that, and hold on a word once more. Lift the finger:
   nothing must change. The word is in bold, with a definition below and no
   stray signs or tags.
3. Hold on twenty words in a row. Note whether it gets slower, and how long it
   takes from the hold to the text.
4. Hold on a word with a long definition, such as "run". The counter must show.
   Swipe both ways: the parts must turn, and the page behind must stay.
5. Tap the panel: nothing must happen. Then tap the page above it. The panel
   must leave with a flash, and the page must be the same as before.
6. Hold on a word in a link: the panel must show, and the link must not open.
   Hold on white space, on a picture and on the numbered mark of a note: no
   panel must show, and lifting the finger does what a tap does there, so the
   mark shows its note.
7. Hold on a word of the page while a definition is open. Nothing must happen
   until you lift the finger, and then the panel closes.
8. Put the Clara to sleep with the panel open, and wake it. The panel must still
   be there, and a tap above it must close it.
9. Swipe, tap, open the menu and slide for the light: all must work as before.
10. Look at `.adds/treader/last-error.log`. It must have no line with today's
    date, and no new line without a date. Its times are in UTC.

### A lost flash, to try

Until 2026-12-31 a second touch right after one that asks for a flash could
[take the flash back](integration.md#waveforms). Since then a flash stays due
until it is painted. Nobody has seen either on the Clara.

1. Set the refresh to every 20th page, open the menu, and close it with a tap on
   the page. The page must come with a flash.
2. Open the menu again, and tap the page with two fingers that you lift at the
   same time. The menu may close and open again. Do this ten times. A flash must
   come each time, with the page or with the menu that opens again. Note how
   often none came.
3. Do the same with two quick taps of one finger.
4. Turn five pages. None may flash. Slide along an edge for the light: its value
   must come and go without a flash.

### Not tried on the Clara yet

Kobo's reader should take over with a broken book and after a crash:

1. Copy the broken book, and open "tReader broken book":

   ```sh
   cp -X broken.epub /Volumes/KOBOeReader/
   ```

   Kobo's reader must open it. It may show an error of its own.
   `.adds/treader/last-error.log` must say `text.xhtml is malformed`.

2. Build a version that always fails, and install it:

   ```sh
   (cd <the repository> && scripts/build-plugin --panic ~/Desktop/treader_panic)
   cp -X ~/Desktop/treader_panic/KoboRoot.tgz /Volumes/KOBOeReader/.kobo/
   ```

   Open any EPUB book. Kobo's reader must open it, and `last-error.log` must say
   "this test version cannot open any book". Then install the normal version
   again, from this folder.

Then try these:

1. Open a finished book, go back some pages, and close it. The library must show
   the percent, and not "Finished" or "Unread".
2. Let the Clara sleep while a book is open, wake it, close the book, and look
   at the percent in the library. Connect the Clara over USB while a book is
   open, eject it, and look again. Then do the same with switching it off and on.
3. Open a book in Kobo's reader, by its name with `.kobo`. It must behave as
   before.
4. The last line of `.adds/treader/last-error.log` must still say "this test
   version cannot open any book". A new failure would have added a line after
   it.

## To try on a PocketBook

1. Do the
   [backup](../pocketbook/package/README-treader.md#before-you-start-a-backup),
   then
   [the copy, the setup and the eject](../pocketbook/package/README-treader.md#copy-the-files).
   Then restart the reader.
2. Long press a book, choose "Open with" and tReader, which may be listed as
   `treader` or `treader.app`. Look whether the book opens, whether the first
   page appears at once, without a touch, how long it takes, and whether the
   page fills the screen and stands upright.
3. Turn ten pages by swipe and ten by button, both ways. Look whether each press
   turns one page, which button goes forward, and whether the screen flashes at
   the sixth turn. Then hold a page button for three seconds and say how far
   the book moves.
4. Tap the top third of the page for the menu. Try the contents, a note, a link
   and Back, a bookmark (a tap in the top right corner), Text and Layout. Look
   whether each opens, fits the screen and closes.
5. Leave the reader alone for two minutes, then swipe. Look whether it is the
   same page and whether the first swipe works. Then turn the reader upside
   down, wait, and turn it back. Say what the page does each time.
6. Lock it with the power button, wait, unlock. Before you touch the screen or
   press a button, look whether the same page comes back, without the lock
   picture left on it.
7. Open the light control and close it. Look whether the book is still open, and
   whether anything of the control is left on the page.
8. If tReader is not the default: go Home and tap the same book, without "Open
   with". Say which reader opens it, and go Home again. Then open that book with
   tReader again, then another one. Look whether each opens at its right place.
   If you find no way Home, use "Close book" in the menu.
9. With a book open, connect USB and choose the drive. Eject, and open the book
   again. Look whether it is at the right place.
10. Long press `broken.epub`, which the library may list as "tReader broken
    book", and open it with tReader. Look for a clear message that gives a
    reason, then tap and look whether the library comes back.
11. Type a few numbers under "Go to page" in the menu, whose buttons are lower
    since 2026-12-30. Then open Search, type a few words and a year, and note how
    often you hit a wrong key. In a long book, time how long the screen stays still
    after you tap Search. Tap a match, step through some with Next, close the
    bar, and look for traces of the gray behind the words.
12. Read a chapter, go Home, connect USB and note what `last-error.log` and
    `stderr.log` in `system/treader/` say.

**For the PocketBook Q only:**

The letters and digits of the search are narrower on the PocketBook Q than on the
other readers. In step 11, say whether you hit them well, also "q" and "p" at the
edges.

On the PocketBook Q, page buttons work in a definition (2026-12-29). Which of the
four does what is not recorded: say what each one does.

On the Q, Home in steps 8 and 12 is a swipe up from the middle of the bottom
edge, and the light control of step 7 is a swipe down from the top edge. Both
were read from the system's library and are untried. In step 7, open the light
that way and say whether the book stays.

### With a dictionary

First [add a dictionary](../pocketbook/package/README-treader.md#add-a-dictionary).

1. Long press a common word in small letters. Look whether a panel comes, with
   the word in bold and a definition below, and how long it takes the first
   time and after that. Look for stray signs, tags and empty lines, and whether
   bold and italic make sense.
2. Long press the first word of a sentence, and a name. Say which word the
   panel names.
3. Long press a plural or a past form. Say which words the panel names.
4. Long press a word with a long definition. The panel then shows a counter
   such as "1 / 3". Swipe and press the page buttons, both ways, and look
   whether the parts turn and the page behind stays. Then tap above the panel,
   and look whether it leaves with a flash and the page is the same.
5. Long press white space, a picture, and a word while the menu is open. Nothing
   should come, and lifting the finger should do what a tap does there.
6. Start a long press and move the finger away, or slide a light along an edge.
   No panel should come.

If the panel says "No dictionary.", note the line below it too.

An earlier version of tReader left `last-lookup.txt`, `dictionary-trial.log`,
`trial.log`, the program `snapshot` and the folder `firmware-libs` in
`system/treader/`. Nothing uses them now. If they are there, you may delete them.

## The firmware check, to try

Added on 2026-12-30. That day a build with the check opened books as before on
the Clara, the Q and the Era Lite **[T]**. Read over USB afterwards, the Clara
had no `last-error.log` and no `tReader_*.log`, and `last-error.log` on both
PocketBooks had no new line **[T]**. The last paragraph, standing aside, is not
tried **[U]**.

On the Clara, with tReader installed and switched on:

1. Note the last line of `.adds/treader/last-error.log`, if the file is there.
2. Open an EPUB book, a `.kepub.epub` book and a book from Kobo's shop. Each must
   open as before: the first in tReader, the others in Kobo's reader.
3. `last-error.log` must have no new line, and the drive no `tReader_*.log`.

On the Era Lite and on the Q, open a book. It must open as before. If the page
"tReader cannot open this book" comes instead, note its text, which names what
the reader says about its version.

To see tReader stand aside, make a build with another `BUILT_FOR`, in
`kobo/src/lib.rs` or `pocketbook/src/firmware.rs`, and install it. The Clara
must open every book in Kobo's reader, with one line in `last-error.log` for
each start of the Clara's software. A PocketBook must show the page with the
reason, and add it to the log at each opening. Then install the normal version
again, and do not commit the changed number.
