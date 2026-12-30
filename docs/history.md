# History

How tReader got to what it is: the gate, the steps after it, the plan for
PocketBook and the logs of the trials on the devices, in the order of their
dates. It was moved here on 2026-12-29 from [the design](design.md) and from
[How the readers hand over a book](integration.md), which say what holds today.
The text is as it was written then, except its links, the lines that introduce a
section, the notes that begin with "Overtaken", what it says about the version of
SQLite, and what it says about the probe, the prototype and the words for the Q,
which was brought up to date on 2026-12-29. What the user reported is retold,
not quoted. [Devices](devices.md) has which build was installed when.

Marks: **[T]** tested, **[C]** seen by the user on the Clara, **[S]** read in a
source or in the firmware, **[P]** only a public report says so, **[U]**
unverified.

## The prototype and the gate

This was section 10 of the design.
[The limits today](measurements.md#the-limits-today) has the latest value of
each limit.

This is the prototype and the gate as they were. The test of the screen, the
`turns` command of `prototype`, was removed on 2026-12-28 and last was in commit
`b0db040`. The rest of `prototype` was removed on 2026-12-29 and is in Git
history at commit `eb45173`. `bench` now runs on the Mac only.

**Scope.** A standalone program started from NickelMenu. It opens an EPUB,
handles paragraphs, headings, italics and basic CSS, and draws pages directly
to the Clara's panel while Nickel sits idle. No images, menus or database. It
does not need kobuild. It takes the touch panel away from Nickel while it runs,
and draws its page again 1.5 s after each wake, because Nickel may have drawn
its clock.

**Content.** The short book, the long book, and one long chapter of about
265,000 characters, the library's 95th percentile.

**Pass limits,** as the median of 20 runs on the Clara BW:

| Measure                               |      Kobalt |                 Limit | Same thing?                                                                                                             |
| ------------------------------------- | ----------: | --------------------: | ----------------------------------------------------------------------------------------------------------------------- |
| First page ready                      |      467 ms |                250 ms | Partly. Kobalt's figure is the engine stage of 2632 ms when reopening a book. Ours starts a new process without a cache |
| Draw the next page                    | 17 to 19 ms |                 15 ms | Close. This is the engine part of 29.4 ms. Panel refresh is in neither                                                  |
| New font size, same chapter           |      435 ms |                150 ms | Close. This is the engine part of 567 ms                                                                                |
| Peak memory                           |     116 MiB |                25 MiB | No. Kobalt's includes its interface                                                                                     |
| Lay out the 265,000-character chapter |        none |                   1 s | Our own requirement                                                                                                     |
| Lay out the short book                |        none | 3 s of processor time | Our own requirement                                                                                                     |

The 15 ms applies to a warm glyph cache. The first page after opening pays for
the empty cache within its 250 ms. The benchmark has read the book before, so
the system has the book and the program in memory, and the time to read them
from storage is not part of the 250 ms.

The remaining 2.2 s of Kobalt's opening is Nickel, Qt and waiting, which the
prototype cannot measure. The target for the finished plugin is **1 s from tap
to page**, checked at step 2 below.

**Quality.** The user compares five passages on the Clara, drawn by the
prototype, Kobalt and Nickel. All use the same book, font and size, at the
defaults in section 4. The prototype passes if it is rated at least equal to
Kobalt on all five and better on three. The user also chooses how letters are
fitted to pixels, between two versions of a page that are named only A and B.

**Battery.** The prototype reports processor time per page turn, for itself and
for the whole system. A small `snapshot` command records battery percent, busy
processor time and time suspended for the whole system. It runs before and
after 100 normal page turns in Nickel and in Kobalt as a baseline; tReader
joins when the plugin works. Awake seconds per turn is the quick signal.
Battery percent is coarse and needs days of reading.

**Outcome.** All limits and the quality test must pass. A miss of up to 25%
gets one more round. Otherwise we fall back to CREngine, and the licence may
then change to a GPL one.

**Result, 2026-12-27: passed.** tReader keeps its own engine.

- All limits pass, see
  [Measurements](measurements.md#the-gate-on-the-clara-2026-12-27).
- The user rated the text about the same as in the other readers, not better
  on three passages, and decided that this is a pass.
- The five passages were drawn with skrifa's automatic hinter, so the rating is
  about that. From the A and B page the user then chose stretched letters,
  which have not been compared with the other readers.
- A page turn took 14 ms of processor time, and 30 ms for the whole system.
  The baseline for the battery, 100 turns in Nickel and in Kobalt, was not
  measured.

## The steps after the gate

This was section 11 of the design. What is left of it is in
[Still to build or try](design.md#still-to-build-or-try).

1. Turn the prototype into the tested `engine`, with CI and page images.
2. Nickel plugin: tap a book, read, turn pages, close, own saved position.
   **First real reading on the Clara.** Needs
   [kobuild](integration.md#building), which is installed. Done: on 2026-12-28
   the user read with it on the Clara. Saving at sleep and USB is part of it.
3. Sleep, wake and USB, then Nickel progress and session time. Sleep, wake and
   USB work on the Clara (2026-12-28). The menu shows the session time.
   [Progress in Kobo's library](integration.md#reading-progress) was built on
   2026-12-28, and the user saw its percent and finished books on the Clara that
   day **[T]**. Updates at sleep, USB and power off are not confirmed one by one
   **[U]**. The session time does not go there.
4. Cache, background layout, percent, page numbers and the progress box. Built
   and checked on the Mac on 2026-12-28. The cache and the counting of pages
   also [worked on the Clara](#tried-on-the-clara) that day, and
   the user saw the progress box with its marks there **[T]**. The menu showed
   the page number and the percent that day **[T]**. That counting goes on after
   a short sleep is not confirmed **[U]**.
5. Images and covers. The user saw on the Clara that a full-page illustration
   loads quickly and looks good (2026-12-28). In two runs there, the engine took
   1.76 and 1.88 s for the slowest cover, and 1.47 and 1.58 s for the slowest
   picture inside a book **[T]**.
6. Settings panel and the user's fonts. One own family at a time was built and
   checked on the Mac on 2026-12-28, and `bench` ran it on the Clara **[T]**.
   The [Text panel](design.md#the-text-panel) and the
   [Layout panel](design.md#the-layout-panel)
   were built and checked on the Mac on 2026-12-28. The same day the user
   changed the text size on the Clara from 38 to 36 px, before sizes were in
   points. The rest of the panels is not reported on **[U]**.
   The paragraph indent, the font weight and dark mode are not in a panel. The
   only setting per book is **Book's fonts**, see step 9.
7. The menu, contents, links, going to a page and back, and footnotes in a panel
   at the bottom. Built and checked on the Mac on 2026-12-28. On the Clara that
   day the menu opened and worked, typing on the number pad felt good, and a
   footnote showed in its panel **[T]**. The contents, links and going back were
   not reported one by one.
   [Bookmarks](design.md#bookmarks) were built and checked on the Mac on
   2026-12-28, and the user found that they work on the Clara **[T]**.
   The [dictionary](design.md#the-dictionary) was built that day with Nickel's
   window, and the user found that it works on the Clara **[T]**. On 2026-12-29
   tReader's own panel took its place, and the user found that this works there
   too **[T]**.
8. Lists, tables, drop caps, small caps, superscripts, padding, capitals and the
   joining of preformatted lines. Built and checked on the Mac on 2026-12-28,
   but not tried on the Clara.
9. Publisher mode with embedded fonts. Of this, the
   [fonts of a book](design.md#the-fonts-of-a-book) were built and checked on the
   Mac on 2026-12-28. The same day the user tried them on the Clara in a real
   book with one font of its own, and found that it looks ok in tReader
   **[T]**. The rest of publisher mode is not built.
10. Battery and speed comparison on the Clara; fix what it shows.

The PocketBooks follow as these jobs, planned on 2026-12-28. The table is as of
that day, before anything had run on a device, except for jobs 8, 10 and 11. A
job that needs a trial is done when the user has tried it.

| Job | Goal                                                                                                   | Waits for                                                       | State on 2026-12-28            |
| --- | ------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------- | ------------------------------ |
| 1   | The facts and the planned decisions in `docs/`                                                         | Nothing                                                         | Done                           |
| 2   | A probe that only reads and reports, its build script and package                                      | Nothing to build it. Trial 1, both devices, needs the user's go | Removed on 2026-12-29, not run |
| 3   | Menu, panels and lists that fit the Q's 788 px                                                         | The user's choice of words and gaps, from pictures              | Built, words open, untried     |
| 4   | The rules of reading in `pocketbook`, events in and actions out, and `Session::press` for page buttons | Job 2's code. Decision 3 holds unless the user objects before   | Built, tested on the Mac       |
| 5   | Reading on the Era Lite, opened with "Open with"                                                       | Job 4 and the report of trial 1. Then trial 2                   | Built, not tried on a device   |
| 6   | The probe's answers in `docs/`                                                                         | The report of trial 1                                           | Dropped with the probe         |
| 7   | tReader as the default for EPUB, and the way back                                                      | Job 5, a good trial 2 and decision 5. Then trial 3              | Setup script only              |
| 8   | Progress in the library                                                                                | Job 5, P6, P7 and decision 6. Then trial 4                      | Works on the Q, 2026-12-29     |
| 9   | The Q, then speed and battery on both (trials 5 and 6)                                                 | Jobs 3, 7 and 8                                                 | Waits for a device             |
| 10  | The light slide and its notice                                                                         | Job 5. Then trial 7 on the Q                                    | Works on the Q, 2026-12-29     |
| 11  | The dictionary                                                                                         | The user's dictionary on the drive. Then trial 8                | Works on the Q                 |

Overtaken on 2026-12-29: the user accepted the words of job 3 after reading on
the Q, and jobs 5, 8, 10 and 11 also work on the
[Era Lite](devices.md#pocketbook-era-lite). Of job 7, tReader is the default on
both readers, and no trial of the way back is recorded. The speed and battery of
job 9 are not measured.

The probe of job 2 was removed on 2026-12-29 without having run, and with it
trial 1 and the items such as P6 that the table names.

Jobs 1, 2 and 3 need no device and touch different files. Jobs 5 and 8 go one
after the other. The first version is job 5: pages, place, page numbers,
progress box, menu, contents, going to a page, links, notes, bookmarks, the two
panels, fonts, page buttons, saving, sleep and a clear error. The jobs follow
[the plan](#the-plan-for-pocketbook), with seven decisions, of which the user has
answered the sixth and the seventh.

On 2026-12-29 the user had tReader installed on the Q in place of Kobalt and
made it the default, without the probe or a trial 2 first. It starts and was
used; see [the PocketBooks](devices.md#the-pocketbooks). The same day the user
asked for job 10, the light slide. It was built without the probe and ahead of
the order in decision 7, and the user found the same day that it
[works on the Q](#the-light-on-the-q) **[T]**. Also that
day the user asked for job 11, the [dictionary](design.md#the-dictionary), on
the Q. It was built without the probe. On the Q its panel came, but
PocketBook's own dictionary did not open for tReader **[T]**. So the user
decided that day that tReader reads a StarDict dictionary of the user's
itself. That was built the same day, and the user found that it works on the
Q **[T]**. The user also missed the progress in the Q's library that day and
asked for job 8. It was built without the probe, from a copy of the Q's
database, and tested on the Mac **[T]**. The same day the user found on the Q
that the library shows the progress **[T]**. The rest of
[trial 4](#progress-in-pocketbooks-library) is not reported. The Era Lite
has nothing of tReader. Nothing is
written to a PocketBook without the user's word in that session. The packages
for a trial are built from the current `main` with `scripts/build-pocketbook`
right before it.

Overtaken later on 2026-12-29: tReader was installed on the Era Lite too, and
[works there](devices.md#pocketbook-era-lite).

## Tried on the Clara

This was in "The plugin" of `integration.md`.

On 2026-12-28, unless a date is given.

With the version of commit `da67c82` or older, which opened only books named
`.treader.epub` **[C]**:

- The plugin installs and loads beside NickelMenu, NickelHome, NickelTypeFix,
  NickelDissolve and NickelModManager.
- A book opens instantly, page turns are quick, and a full-page illustration
  loads quickly and looks good. Nobody measured the times.
- The Clara falls asleep as usual, wakes on the same page, and the first swipe
  works at once.
- The place is kept over USB, and over power off with a book open. After that
  power off, the Clara opened the book by itself when it started.

With `688a84b`, which opens every EPUB book **[C]**:

- At power on, the book that was open opened by itself in tReader.
- Three books picked for slow or large covers
  [open in under a second](measurements.md#large-pictures-2026-12-28).

With `af1635d`, which counts the pages, keeps them in a cache and flashes at
every sixth page turn **[C]**:

- The screen refresh works as intended.
- A book opens again at the right place, also after a restart.
- Power off and on with a large book works, and nothing feels slow. The book
  then opens in tReader, not in Kobo's reader.

The drive, read afterwards on the Mac, had a file in `.adds/treader/cache` for
each of the two books that were opened. Such a file is written only when all
pages of a book are counted. There was no `last-error.log`, and no `opening` or
`counting` file was left. The `places` file had lines from the older version
beside new ones, and was read correctly.

Later that day, as reported by the user **[C]**:

- The [light slide](integration.md#light) of `4aabf85` works, all of it. So
  Nickel delivers touch updates to tReader's page while a finger is down, and
  the optional symbols of the light resolve on this firmware.
- [Bookmarks](design.md#bookmarks) (`98cb79e`) and the
  [size in points](design.md#the-text-size) (`b08b0cd`) work.
- The notice box of the light (`60a0a9e`) looks and works well, with no
  ghosting that the user could see. So it shows and goes as built, and removing
  it with a normal update leaves no visible ghost.

With `276e611`, which has the progress box and the menu **[C]**:

- The menu opens and works. Typing on the number pad feels good. The user did
  not report on the contents, **Back** or links one by one.
- A tap on a raised note number, on the first line of a page, showed its note in
  the panel at the bottom.
- The menu showed the chapter, the page number, the percent and the session
  time.
- A long book was opened, and the Clara was put to sleep before the chapter
  marks had appeared in the progress box. Woken about 30 s later, it showed the
  right page, and the marks appeared after a very short while. By the code, marks
  appear only when the page is drawn again, after a touch, also if the count
  finished earlier. Whether there was a touch is not known, so neither is whether
  the count was still running at sleep.

With `5110d2a`, which flashes when the menu is left and tells Kobo's library the
[progress](integration.md#reading-progress) **[C]**:

- After a book is closed, Kobo's library shows the same percent as the menu did.
- A book closed on its last page is finished in the library.
- The page is fully refreshed when the menu is closed.
- Asked whether opening, closing and sleep feel as quick as before, now that
  tReader writes to Kobo's database, the user found everything snappy and quick.
- Kobo Utilities in Calibre reads the percent and the last read time.

The drive, read after this, had no `last-error.log`, `opening` or `counting`
file.

With the version of `2b65274`, the user read one chapter while the device was
[sampled](measurements.md#a-reading-session-on-the-clara-2026-12-28).

With a test build of `3407a98`, which had two switches in the menu that were
never committed **[C]**:

- On whether page turns, opening a book, sleep and wake were as before, the user
  found that everything still felt good.

With the package of `28d0ca8`, which adds [Kobo's dictionary](#kobos-dictionary),
and Kobo's English `dicthtml.zip` on the device **[C]**:

- Without a hold, the user turned pages, slid for the light and set a bookmark,
  and found nothing broken.
- A hold on a common word in the middle of a page opens the window at the top or
  the bottom, with the definition, a black line under the word and no buttons for
  Wikipedia or web search. Lifting the finger changes nothing.
- A tap beside the window closes it with a full refresh, and the next swipe turns
  one page.
- Inside the window, a swipe for more text, a hold on a word of the definition,
  the list of dictionaries from the title, and the full screen and back work.
- A hold on a word in a link shows the window. A word that the dictionary does
  not have shows it with Kobo's not-found state. White space and a picture show
  no window, and the hold acts as a tap. With the menu open there is no window.
- After sleep with the window open, the window is gone, which the user accepts.
- Asked how long the text takes, and whether the window shows empty first, the
  user found it snappy, with no problems of speed or screen drawing. Nobody
  measured the time.
- The Clara did not restart at any step.

On 2026-12-29, with the package of `98dfd48`, which shows
[tReader's own panel](design.md#the-dictionary) at a long press, and the user's
StarDict dictionary `en-en` in `.adds/treader/dictionary/` **[C]**:

- The package and the dictionary were copied from the Mac, with matching
  checksums.
- The user then tested the dictionary on the Clara and found that it works well.
- Asked about the first long press, which writes the two side files, the user
  answered that it took 1 to 2 s, and that it was quick after that. Nobody
  measured the times.
- Which steps of the package's README were run was not reported. The user
  mentioned no restart.

Later on 2026-12-29, with the package of `c39031e` **[C]**. It shows the
[touched word's own entry first](design.md#the-dictionary), closes a definition
only at a tap above its panel, opens a new book
[where it says that reading starts](design.md#3-position-page-numbers-chapters),
and counts each book's pages again.

- The package was copied from the Mac with a matching checksum.
- The user was asked to try six things: a long press on a word that showed
  another word first before, such as "with"; on "feet" or "ran"; a tap on the
  panel and one above it; swipes through a long definition; a book that was
  read in, for its place; and a book that tReader had never opened, for where
  it starts.
- The user then tested tReader on the Clara BW and found that everything works
  well. Which of the six were run was not reported.

On 2026-12-30, with the package of the tag `v0.2.0` (commit `3487e24`) **[C]**.
New on the Clara with it are the [look](design.md#3-position-page-numbers-chapters)
of the menu, the settings and the lists, the [search](design.md#search), the
lower buttons and the version in the Layout tab.

- The package was built from the tag without changes and copied from the Mac
  with a matching checksum.
- The user then tested all the new capabilities by hand on the Clara and found
  that everything works as expected and looks good.
- Which steps of the package's README were run was not reported, nor how long a
  search takes in a long book. The user mentioned no restart.

[The plugin](integration.md#tried-on-the-clara) has what is not tried or not
confirmed.

## Kobo's dictionary

This was in "The plugin" of `integration.md`.

**The plugin does not call any of this since 2026-12-29.** A
[long press](design.md#the-dictionary) now shows tReader's own panel, with the
text of [a StarDict dictionary](integration.md#the-dictionary-on-pocketbook), and
that needs no function of Nickel's. This section keeps what was read and tried,
for whoever wants Nickel's window again. The code is in commit `28d0ca8`.

From 2026-12-28 until then, a long press showed Nickel's own dictionary window
as a child of tReader's page, and the user
[tried it on the Clara](#tried-on-the-clara) on the first day. What follows was
read that day in the machine code of `libnickel.so.1.0.0` of firmware 4.46.23852
**[S]**, with its addresses. Only what is marked **[C]** was seen on the Clara.

**The way of Kobo's reader.** A tap gesture held for `LongPressInterval`, by
default 350 ms, starts a selection (`ReadingView::processTap`, `fa5424`), and
the release asks for the definition (`SelectionController::getDefinition`,
`fd8bdc`). It makes an `InlineDictionaryView`, if none is alive, and calls its
`showWord` (`d4c9c4`). Constructor and `showWord` run on the GUI thread and need
no `ReadingView`, only a book record, its settings and a parent widget.

**The calls.** All are exported. `Device::getCurrentDevice` and `getDbName`,
which the plugin has for the progress, give the name of the database. The window
worked on the Clara, so all six symbols below resolve on this firmware **[C]**.

| Symbol                                                              | Address  | Arguments and owner                                                                                                     |
| ------------------------------------------------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------- |
| `_ZN13VolumeManager7getByIdERK7QStringS2_`                          | `a96fbc` | Static. Memory for the result in `r0`, then the id of the book and the name of the database. A `Volume`, ours           |
| `_ZN6VolumeD1Ev`                                                    | `a8e720` | The object only. Drops the counted data                                                                                 |
| `_ZN21ContentSettingManager8retrieveERK7QStringRK11ContentTypeS2_`  | `981320` | Static. Memory for the result, the id, the type as an `int` by reference, a database. `ContentSettings`, ours. Reads it |
| `_ZN15ContentSettingsD1Ev`                                          | `73abdc` | The object only. A weak symbol, exported                                                                                |
| `_ZN20InlineDictionaryViewC1ERK6VolumeRK15ContentSettingsP7QWidget` | `d4af54` | The object, both records, the parent widget                                                                             |
| `_ZN20InlineDictionaryView8showWordERK7QString`                     | `d4c9c4` | The object and the word                                                                                                 |

- A `Volume` is 8 bytes: a table and a counted pointer. `getById` writes nothing
  else.
- The constructor of `ContentSettings` (`982d38`) writes up to byte 65, so it has
  at most 72 bytes. The plugin gave it 128.
- `openForVolume` (`d4614c`) and `onDictionarySelected` (`d4c404`), both of the
  dictionary, pass the type 6 to `retrieve` whatever the book, and an empty name
  of a database. So did the plugin. `DatabaseAdapter::dbConnection` (`6daf68`)
  replaces an empty name with `Device::getDbName()`, so it selects the same
  database.
- `InlineDictionaryView` is a `QFrame` with the frame at its start. Nickel
  allocates `0xc4` (196) bytes for it (`fd8d86`), and the constructor writes up
  to byte 192. It copies the `Volume`, and reads the settings only to choose the
  dictionary, so both records can be destroyed after it. Its parent owns it, and
  its deleting destructor (`d49cd8`) calls `operator delete`.
- `showWord` normalizes the word (NFKC). Without a dictionary it shows that
  state.
- [Kobalt][native-dictionary], on firmware 4.46.23836, calls `getById` and
  `retrieve` with the name of the device's database. It gives `retrieve` the
  book's `ContentType` (from `Volume::getDbValues`) and 72 bytes aligned to 8,
  and checks before that `QMetaType::sizeOf("Volume")` is 8. It does not use
  Nickel's window but `DictionaryParser` and `DictionaryProvider`. So it is a
  second witness for `getById`, `~Volume`, `retrieve` and `~ContentSettings`,
  not for the window.

**The window.**

- The definition comes back within `showWord`, by the signal `gotDefinition`.
  That first sends `inlineDefinitionResults`, on which the reader sets the
  size, moves the window and calls `show`, and then it fills in the text.
- The reader gives it margins of 2.5% of the screen's width on all sides and 40%
  of the remaining height, about 1020 x 557 pixels on the Clara, at the top or
  the bottom, wherever it covers less of the word.
- A swipe turns its pages, a hold looks up a word of the definition, and a tap
  opens the full screen after 300 ms, from which Nickel's back button leads
  back.
- The buttons `wikipediaLookup` and `webLookup` only send signals to
  `SelectionController`, so without Kobo's reader they lead nowhere. The plugin
  found them by these names and hid them, and they stayed hidden on the Clara
  **[C]**. The third button opens the full screen by itself
  (`showDefinitionInFullView`, `d4a1b8`).
- The plugin showed the window before `showWord` and did not connect
  `inlineDefinitionResults`, so it kept the size and place that the plugin gave
  it. Its style comes from `:/qss/InlineDictionaryView.qss` in Nickel.
- The window can write on its own: a dictionary chosen in it is saved for the
  book, and it has "Add to My Words".
- Without a definition it says "No definition found. Try another dictionary.",
  without naming the word, or that no dictionary is installed.
- Its own way to close is `hide()` and then `deleteLater()` (`onSettings`), and
  the plugin did the same. It holds a WebKit view, by an earlier reading of the
  firmware that was not checked again **[U]**.
- Nickel hands touches to Qt by `qt_handleTouchEvent`. A page that accepts every
  touch, as ours does, would get what the window does not accept, because Qt
  offers it to the parent. That Qt step is from knowledge of Qt 5, not read
  again **[U]**. So the page ignored a touch that began on the window, and with
  that, swipes, holds and taps inside the window worked on the Clara **[C]**.
- The full screen of the window is a Nickel screen over the page. It and the way
  back worked on the Clara **[C]**.

**The full screen instead**, as a fallback: `dictionaryForVolume`, then
`_ZN16DictionaryOpener4openERK10DictionaryRK7QString` (static, `d45fc8`). It
pushes `SearchAutoCompleteController`, a Nickel screen with a search field, over
the page. It starts with the same three calls as the window.

`DictionaryActivityController`, also a full screen, was rejected: it is made for
"My Words" and wants a list of words, and it has no advantage here. This was not
checked in the firmware again **[U]**.

**Dictionary and word forms.**

- The window takes the dictionary chosen for this book, else one for the
  language of the book and of Kobo's menus, else a default (`bestDictionary`).
  Its title opens the list, and a choice is saved for the book.
- `htmlForWord` also tries the entries that
  `MarisaTrieAdapter::lookupExceptions` gives, and searches both `<a name=` and
  `<variant name=`. So word forms come from the dictionary's data.
- `.kobo/custom-dict` is searched first, for files `dicthtml*`
  (`DictionaryFileManager::sourceSearchPaths`, `787eb0`). So a Swedish
  dictionary needs only a file there, and no code. Whether Nickel then picks it
  for a Swedish book is **[U]**.

Never tried or measured **[U]**: the memory of the window, the time from the hold
to the text, USB with the window open, its buttons that lead to Kobo's settings,
a language other than English, and any other firmware.

**Another reader's long press.** [Kobalt][hold-timer] looks up a word after
[500 ms, with 40 px of movement allowed][kobalt-metrics], read on 2026-12-28 at
commit `8fe1ec9` **[S]**.

## The plan for PocketBook

This was in "PocketBook, planned" of the design. These are the parts of the plan
of 2026-12-28 that were overtaken, or that nobody needed or tried. What was built
and holds is in [the design](design.md#pocketbook).

Planned on 2026-12-28 from what was read and tried on the Mac
([Devices](devices.md#the-pocketbooks),
[PocketBook](integration.md#pocketbook)). Nothing has run on either device. The
planned probe was removed on 2026-12-29 without having run.

Overtaken on 2026-12-29: tReader runs on both devices.

**The user has answered only 6, 7 and the words of 2 yet.** The others are the
plan's choices:

1. A probe was to go on both devices first, after a copy of each drive. It was
   removed on 2026-12-29 without having run.
2. The words and gaps on the Q's narrow screen are chosen from pictures. The
   plan's choice is
   [shorter words](design.md#3-position-page-numbers-chapters) there.
   The user accepted them on 2026-12-29, after reading on the Q.
3. tReader ends when the user goes Home, and stays open at a lock. This is built
   unless the user objects before job 4.
4. No reopening of the last book at power on, at first.
5. Kobalt stays the default reader until trial 2 is good. Without an answer,
   trial 3 does not start. Overtaken on 2026-12-29: tReader was made the default
   on [the Q](devices.md#the-pocketbooks), in place of Kobalt, and on the
   [Era Lite](devices.md#pocketbook-era-lite), where Kobalt was removed at the
   user's wish, both without a trial 2 first.
6. tReader writes percent, finished and last read into PocketBook's database,
   and no position. Answered with yes: the user asked for it on 2026-12-29.
7. The light slide comes after the Q, and the dictionary last. On 2026-12-29 the
   user asked for the slide, so it was built first. The same day the user asked
   for the dictionary on the Q, so it was built without the probe. On the Q
   PocketBook's own dictionary did not open for tReader, and the user decided
   that day that tReader reads a
   [StarDict dictionary of the user's](design.md#the-dictionary) itself.

**Loading InkView.** The probe was to try plain, tunable and patched, and was
removed on 2026-12-29 without having run. If the tunable fails on one device,
both get the patched file, so that there is one way. If all fail, InkView is
linked as a needed library, as Kobalt does, through a stub that `zig cc` makes.

**Saving.** If a lock sends no event, the fallback is to save at the end of the
background work if ten pages were turned since the last save. That needs the
user's yes first.

**Home and lock.** If only one of `EVT_HIDE` and `EVT_BACKGROUND` means Home,
tReader acts on that one. If the events cannot be told apart, tReader stays alive
when hidden, and a new start asks the old process to end. The fallback, planned
and untried: the running program holds a lock on a file that has its process
number, and a new start sends that process `SIGTERM`, which
[reaches it as an exit](integration.md#inkview), and waits for the lock. It
needs no socket.

**Light and dictionary.** The plan put the light slide after progress and the Q,
because PocketBook has its own light control. The user asked for it on
2026-12-29, and it was [built that day](design.md#light-at-the-edges) and works
on the Q. The dictionary was last in the plan, to be decided later. The user
asked for it on the Q on 2026-12-29. It was built without the probe
that day as [our own panel](design.md#the-dictionary) with the text of
`LookupWord`, the same code for both devices. On the Q the panel came, but
PocketBook's dictionary is where tReader's user
[may not read](#pocketbooks-own-dictionary). So the user
decided the same day that tReader reads a StarDict dictionary from
`system/treader/dictionary/` itself, as Kobalt does. That is built, the same
code for both devices, and it works on the Q and on the Era Lite, as the user
found that day **[T]**.

**The reader program** was built on 2026-12-28 for job 5, without the probe. It
was to be installed on a reader only after the probe had run there. The probe was
removed on 2026-12-29 without having run.

## The light on the Q

This was in "The light on PocketBook" of `integration.md`.

Trial 7 on the Q, 2026-12-29, with the build of commit `efe9120`. The user
answered yes to each of these **[T]**:

1. A slide starts on each edge.
2. Up on the right edge makes the light warmer, so 100 is the warm end of
   InkView's colour.
3. The value is still there after a lock, and after a restart.
4. The notice shows, and leaves 1.5 s after the finger.

Not tried, by the user's choice: a lock during a slide, which the user does not
see as a realistic case. tReader stores the value then, and that may switch on a
light that is off.

Later that day the user added that when the light is switched off, using the
sliders turns it on **[T]**. Whether that is during the slide or when the finger
leaves, and what the right edge alone does, was not said. tReader only calls
`SetFrontlightEnabled` for the brightness.

## PocketBook's own dictionary

This was in "The dictionary on PocketBook" of `integration.md`.

The first version of the [dictionary](integration.md#the-dictionary-on-pocketbook)
for PocketBook, of 2026-12-29 (commit `5605175`), asked PocketBook's own
dictionary through InkView. Three trials on the Q showed that this gives tReader
nothing, so it was replaced.

- Both kit libraries export `EnumDictionaries`, `OpenDictionary`,
  `CloseDictionary` and `LookupWord` **[S]**. The key `dictionary` of the
  global settings names the dictionary that PocketBook's own reader uses,
  [on the user's Q](devices.md#pocketbook-q) `Webster's 1913 v2` **[T]**.
- In the hard-float `libinkview.so` of the build kit, each of these functions
  loads `/ebrmain/lib/libdictionary.so` with `dlopen` and jumps to
  `pb_dictionary_list_all`, `pb_dictionary_open`, `pb_dictionary_close` or
  `pb_dictionary_lookup_word` there. Read by disassembly on 2026-12-29 **[S]**.
  That library is from SDK 6.12, and the Q has firmware 7.0, whose InkView may
  differ **[U]**.

**The three trials on the Q**, on 2026-12-29, on firmware 7.0.284 **[T]**:

1. With the build of commit `5605175`. The hold works and the panel comes, but
   it says "No dictionary.": `EnumDictionaries` lists no dictionary, and
   `OpenDictionary` fails for the name in the settings. PocketBook's own reader
   shows definitions on the same device, the user says, and the user's
   `system/dictionaries` is [empty](devices.md#pocketbook-q).
2. With the build of commit `7e256fa`, which noted more about the device.
   `/ebrmain/lib/libdictionary.so` loads in tReader's process and has all four
   functions, so the library is not the cause. tReader runs as
   `uid=101(reader) gid=101(reader) groups=3003`. `/ebrmain/dictionaries` and
   `/mnt/ext2/system/dictionaries` do not exist, `/mnt/ext1/system/dictionaries`
   is empty, and `/mnt/secure/dictionaries` answers `Permission denied`. The
   Q's `libdictionary.so` holds exactly these four folder names, and the
   messages "secure storage not exixts" and "is not in secure storage" **[S]**.
3. With the same build. A free `WordNet2.0.dic` (10 MB, from the release v4.4
   of `catusf/tudien`, a file of PocketBook's format with the mark `SDIC` and
   version 1.1) was copied to `system/dictionaries`, which is PocketBook's own
   [way][pb-dict-install] to add a dictionary **[P]**. The device lists it in
   `/mnt/ext1/system/dictionaries`, readable by all. `EnumDictionaries` still
   lists no dictionary for tReader. Why is **[U]**: the Q's library may refuse
   this file, or its list may fail as a whole for a user who may not read
   `/mnt/secure/dictionaries`. Whether PocketBook's own reader lists the file
   was not checked.

So the dictionary that the firmware downloads is in `/mnt/secure/dictionaries`,
which a program of the user's drive cannot read, and a file of the user's is
not listed either. This fits a [report][pb-secure] that official dictionaries
are under `/mnt/secure`, which only root and the user `sreader` can read
**[P]**, and [CoolReader's port][cr3-fw514] met the same on firmware 5.14
**[P]**. That PocketBook's own reader runs as `sreader` is **[U]**. tReader can
do nothing about it from inside.

Kobalt, at commit `d6fd46ae`, has the same limit and does not call PocketBook's
dictionary at all. Its PocketBook host gives the reader `FolderDictionaries`
(`src/hosts/pocketbook/services.cpp`), a StarDict reader of its own
([`src/dictionaries/stardict.cpp`][kobalt-stardict], MIT) **[S]**. The user
decided on 2026-12-29 that tReader does the same. tReader's reader is its own
code. Only facts are taken from Kobalt's.

The version that asked PocketBook's dictionary wrote `last-lookup.txt`,
`dictionary-trial.log` and the folder `firmware-libs` into `system/treader/`,
for the trials. Nothing writes or reads them now, and they may be deleted. The
two files in `firmware-libs` are PocketBook's: they stay out of the repository
and are not shared.

## The dictionary on the Q

This was in "The dictionary on PocketBook" of `integration.md`.

**Trial 8 on the Q**, on 2026-12-29, with the build of commit `9738a1e` and
the user's dictionary `en-en` in `system/treader/dictionary/en-en/` **[T]**.
The user tried these and found each of them right, without more words:

- The first long press, which writes the side files, was quick, and so was the
  second.
- An ordinary noun: its panel with the headword and short senses.
- A plural or a past form, a word at the start of a sentence, and a word with
  an apostrophe.
- A long entry in parts, with swipes, page buttons and a tap to close.
- Taps, swipes, the menu and the light slide as before.

Not tried: a word that no dictionary has, a dictionary that is missing or
damaged, and the time in numbers. On the Mac a word with a typographic
apostrophe showed "done" before "don't"; the user did not say what the Q
showed for it. Since the [order of the headwords](design.md#the-dictionary)
changed, later on 2026-12-29, the Mac shows "don't" first. On the
[Era Lite](devices.md#pocketbook-era-lite) the user found later that day that
the dictionary works well, but the steps below were not gone through one by
one.

**The new order on the Q**, later on 2026-12-29, with the build of commit
`c39031e`, which also has the rule that only a tap above the panel closes it
**[T]**. The user was asked to long press these, tested all of them and found
that they all work as expected.

- A common word that showed another word first before, such as "with", "their"
  or "car": the word itself comes first.
- "feet" or "ran": the short entry of its own first, and the base word below.
- A plural or a past form without an entry of its own: the base word.
- A word at the start of a sentence: the small letters and the name before any
  other word.
- "went" or "was": the word itself, then "go" or "be".
- "blew": still "blue" before "blow", which the rule does not fix.
- A tap on the panel does nothing, and a tap above it closes it.
- A long definition: swipes and page buttons turn its parts.

Which word of each kind the user pressed was not reported. One thing stood out:
the user saw one hesitation when turning from page 1 to 2 of a definition of 3
pages. It happened only once and could have been bad input. Nobody looked for a
cause. Asked about it later that day, the user had not seen it again.

The steps of trial 8, for the Era Lite. With the user's dictionary in
`system/treader/dictionary/`, long press each of these:

1. A common word in small letters. Does a panel come, with the word in bold and
   a definition below, and how long does the first one take? Are bold and
   italic right, and are there stray signs, tags or empty lines?
2. A word at the start of a sentence, and a name. Which headwords are shown,
   and in which order?
3. A plural or a past form, such as "ran". Which headwords are shown? "ran"
   has an entry of its own, so it comes first, and then "run".
4. A word with a long definition. Do swipes and page buttons turn its parts,
   and does a tap above the panel close it with a flash?
5. A made-up word, if a book has one. Does the panel say "No definition found."?
6. How long is it from the 350 ms to the panel, after the first time?

## Progress in PocketBook's library

This was in "Progress in the library" of `integration.md`, which still has
[how it works](integration.md#progress-in-the-library).

**Tried on the Q** on 2026-12-29, with the build of commit `5a79292` **[T]**.
After reading in tReader, the user saw the new progress in the bar under the
book's cover in PocketBook's library. So on the Q's firmware `libsqlite3.so.0`
loads for tReader, and tReader's user may write the database. We conclude that it
is 3.24 or later, since the insert needs that. Nobody read the version. Not
reported: whether the bar changes at once, whether a lock takes
longer, a finished book, a book that the library does not list, what
`last-error.log` has, and a sync with Calibre. Whether the library needs the
`EVT_FSCHANGED` to show the progress is not known.

**On the Era Lite** later on 2026-12-29, with the build of commit `c39031e`
**[T]**: asked whether the library shows the progress there, the user answered
that the progress is updated. The same things as on the Q were not reported.

The steps of trial 4, for what is left on both readers. Before it, look in
`last-error.log` and move it away if it is there, because it has kept its old
lines since 2026-12-29:

1. Open a book that the library lists with tReader, read some pages, and note
   the page that the menu shows. Go Home and look at the book in the library.
   Does it show the new progress, at once or only later?
2. Open it again, turn some pages, lock, unlock, and go on reading. Is the page
   right, and does the lock take longer than before? Go Home and look again.
3. Finish a book: go to its last page, then Home. Does the library show it as
   finished? Open it, turn back a few pages and go Home. Is it no longer
   finished?
4. Copy a new book over USB, eject, and open it with tReader before the library
   lists it, if there is a way. Reading must work. The library gets no progress
   for it until it lists the book and tReader saves again.
5. Connect USB and read `last-error.log`. A line that starts with
   `no progress in the library:` has the reason. After step 4 it may say
   `the library does not list the book`. No file after step 3 means that no
   write failed. If the library still shows nothing then, look at the row in a
   copy of the database.
6. Sync with Calibre. Does it show the progress and leave the position?

[native-dictionary]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/nickel-qt5/native_dictionary.cpp
[hold-timer]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/ui/input/hold_timer.h
[kobalt-metrics]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/ui/style/metrics.h
[pb-secure]: https://www.mobileread.com/forums/showthread.php?page=24&t=325203
[cr3-fw514]: https://github.com/blchinezu/pocketbook-coolreader/issues/189
[pb-dict-install]: https://support.pocketbook-int.com/dictionaries/u/Dictionary%20instalation%20Guide%20EN.pdf
[kobalt-stardict]: https://github.com/nicoverbruggen/kobalt/blob/d6fd46ae/src/dictionaries/stardict.cpp
