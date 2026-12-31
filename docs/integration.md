# How the readers hand over a book

How tReader's own [plugin](#the-plugin) for the Kobo works, and how another
reader, [Kobalt][kobalt], gets a book from the device's own library and gives
the reading position back. Kobalt was read on 2026-12-27 at commit 288a2bd,
unless noted. What it says about other readers was not tried by us on a device,
unless marked. Its PocketBook code was read again on 2026-12-28, at commit
8fe1ec9, for [PocketBook](#pocketbook). Kobalt's opening time is in
[Measurements](measurements.md#other-readers).

## Licences

Read on 2026-12-27, and PocketBook Utilities on 2026-12-28.

| Code                                               | Licence                   |
| -------------------------------------------------- | ------------------------- |
| Kobalt's own code                                  | [MIT][licence]            |
| [NickelHook][nickelhook], [NickelMenu][nickelmenu] | MIT                       |
| Kobalt's engine Blaze, and CREngine                | [GPL v2 or later][readme] |
| [KOReader][koreader]                               | AGPL v3                   |
| [PocketBook Utilities][pb-utilities]               | GPL v3                    |

## Kobo

- The plugin runs inside Nickel. It is installed to
  `/usr/local/Kobo/imageformats`, on firmware 4 through `.kobo/KoboRoot.tgz`
  and on firmware 5 and 6 through `.kobo/Kobo.tgz` ([packaging][package]).
- Through NickelHook it hooks `AbstractReadingViewMixin::showReader`
  ([hooks.cpp][hooks]). Books it does not take go on to Nickel's own function
  ([reader_controller.cpp][controller]), among them previews and protected books
  ([opening][opening]).
- Firmware 4 has Qt 5.2.1.
- Kobalt keeps its own position after every page. It writes to Nickel's database
  only when a book opens (the reading status, not the position), and at sleep,
  USB connection, power-off and close (position and progress). It uses Nickel's
  own functions inside Nickel's transaction and stops if another writer changed
  the row ([sync data][sync], [native_progress.cpp][progress]).
- The database can be busy just after opening. On a Clara BW, a close 0.6 s
  after a long book opened found it locked by the events of the session start
  ([sync data][sync]).
- A crash in the plugin takes Nickel down with it, since they share a process.
  NickelHook's failsafe only covers startup: it renames the library while it
  loads and restores the name 3 s later ([nh.c][nh], [hooks.cpp][hooks]).

Why tReader also uses a plugin and not a separate process: it can take part in
standby (Kobalt [hooks `PowerManager::canSuspend`][power]), progress goes
through Nickel's functions and keeps its database cache right, the screen and
input are not handed over between programs, and it needs less memory. This is
our conclusion. No source states it as a whole.

## The plugin

`kobo/` has tReader's plugin for firmware 4, built and tried on 4.46.23852.
Marks: **[S]** read in a
source or in the files of the [firmware][firmware], **[T]** tried on the Mac,
**[C]** seen by the user on the Clara, **[U]** unverified. All from 2026-12-27
unless noted.

### Tried on the Clara

The plugin has run on the user's Clara since 2026-12-28, the last time with the
package of the tag `v0.2.0` on 2026-12-30. The user then tested all the new
capabilities by hand and found that everything works as expected and looks good
**[C]**. It loads beside NickelMenu, NickelHome, NickelTypeFix, NickelDissolve
and NickelModManager **[C]**.
[History](history.md#tried-on-the-clara) has each trial.

Not tried: a broken book, the panic version, a crash inside tReader and the
[firmware check](#firmware-version) of 2026-12-30. Not tried
or not reported either: the light slide that starts after 200 px, opening quotes
that no longer hang into the left margin, lines through text, and how lists,
tables, drop caps, small caps, superscripts and joined preformatted lines look.
The battery was only sampled in that one session. Not confirmed: that counting goes
on after a short sleep, the library after sleep, USB and power off one by one, a
`.kobo.epub` book, a finished book that is opened again, the contents, **Back**
and links, the refresh after a note, and traces that panels leave.

### Which books

The plugin takes a book if its id starts with `file:///` and ends in `.epub`, in
any case. It leaves `.kepub.epub`, Kobo's own format, and `.kobo.epub`, by which
the user keeps one book in Kobo's reader. All other books go to Nickel, as do
all books without the switch file or on
[another major firmware version](#firmware-version), and those that tReader
cannot open. Among these are books with copy protection, which the engine knows
by `META-INF/rights.xml` or by an `encryption.xml` that names text files. Fonts
that are only obfuscated do not count.

### Firmware version

Since 2026-12-30 the plugin runs only on firmware major version 4. The engine's
`treader_runs` reads the third comma separated field of
`/mnt/onboard/.kobo/version`. A version is three numbers with points, and only
the first must be 4. It decides once per start of Nickel and, if the answer is
no, writes the reason once to `last-error.log`. The first field of that file is
the serial number, so the log never quotes the file. On the Clara the build of
2026-12-30 opened books as before, so the version is read and accepted **[T]**.
Standing aside is not tried on a device **[U]**.

- On another major version, or if the version cannot be read, the plugin passes
  every book on to Nickel's own function and calls nothing else of Nickel's.
- The format of the file is from Kobalt's `device_version.h` (MIT) **[S]** and
  public reports **[P]**. The file on the user's Clara, read over USB on
  2026-12-30, has six fields, and the third is `4.46.23852` **[T]**.
- By public reports, firmware 5 and 6 run Qt 6 **[P]**. The plugin is linked
  against Qt 5, so there it is most likely never loaded at all, and writes
  nothing. That is inferred, not tried **[U]**.

### Loading

There are two libraries, so that a fault in the large one cannot keep Nickel
from starting:

| File                                               | Content                                                        | Loaded                                                     |
| -------------------------------------------------- | -------------------------------------------------------------- | ---------------------------------------------------------- |
| `/usr/local/Kobo/imageformats/libtreader.so`       | NickelHook, the hook, the widget and the controller, in C++    | By Qt, at its first use of images                          |
| `/usr/local/treader/libtreader_engine.so`          | `engine` with the C interface of `kobo/plugin/treader.h`, Rust | By the hook, at the first book opened, never unloaded      |
| `/mnt/onboard/.adds/treader/enabled`, on the drive | The switch                                                     | Its absence sends all books to Nickel                      |

The engine also reads `.adds/treader/settings.txt` and the `fonts` folder of the
drive when a book opens, and writes that file after a change in the
[Text panel](design.md#the-text-panel) or the
[Layout panel](design.md#the-layout-panel). The C interface has nothing for
either: the panels are part of the engine's image, and the engine says when a
turn of a page needs a flash. The same folder has its `places`, `bookmarks` and
`book-fonts` files and the cache, and in `dictionary` the user's
[dictionary](#the-dictionary-on-pocketbook), beside which tReader writes two
files. tReader writes nothing into Kobo's own bookmarks.

- The first book opened while the switch file is there loads the engine, whatever
  its kind, also a KEPUB or a book from Kobo's shop, because the
  [firmware](#firmware-version) is checked before the book's name is asked for.
  If a [symbol](#hook) that a book needs is missing, the engine is loaded already
  at Nickel's start, for that check.
- The plugin has 44 KB and the engine 9.4 MB, mostly fonts **[T]**
  (2026-12-28, commit `28d0ca8`).
  [All sizes](measurements.md#speed-and-size-on-the-mac-since-e43cffd-2026-12-28).
- The engine is not on the drive, because a library in use there would keep the
  drive busy when USB connects.
- Qt loads an image plugin only if its number is below the count of all plugin
  keys ([`qimagereader.cpp`][qimagereader], [`qfactoryloader.cpp`][qloader])
  **[S]**. So `nhplugin.json` must give our plugin a key of its own, as
  [NickelHook's makefile][nh-mk] does. An empty one can keep it from loading.
- NickelHook renames `libtreader.so` while it starts and back after 3 seconds.
  After a crash in between, Nickel finds only `libtreader.so.failsafe`, and
  NickelHook does nothing in a file with that name ([`nh.c`][nh-c]) **[S]**. In
  this state it does not look at the switch either, so its files stay until the
  plugin is installed again.
- Without the switch file, NickelHook deletes `libtreader.so` at the next start
  and calls our function that deletes the engine **[S]**.
- The failsafe does not cover a crash in the loader itself. The check in
  `kobo/package/check.sh` lets the loader of the device resolve both libraries
  before anything is installed. It also refuses if the file system that holds
  `/usr/local` has less than 20 MB free, because a full one could disturb
  Nickel **[U]**.
- Only what Qt and NickelHook look up is exported. Every NickelHook plugin has
  the same names inside, and Kobalt reports that Nickel crashes if one plugin
  sees those of another ([Kobalt][kobo-ota]) **[S]**.

`scripts/build-plugin` checks the libraries **[T]**: `.rel.plt` right after
`.rel.dyn`, all versioned symbols against a system with glibc 2.19, and all
other symbols against `kobo/firmware-symbols`. That list was compared with the
exports of the firmware's own C, C++ and Qt libraries. Weak symbols may be
missing, and Rust looks before it uses them (`statx`, `getrandom`, `gettid`).

### Hook

The hook is on `AbstractReadingViewMixin::showReader` with four arguments, in
the table of `libnickel.so.1.0.0`. The plugin also looks up
`MainWindowController::sharedInstance`, `push` and `pop`, and `Content::getId`.
All five are in firmware 4.46.23852 **[S]**. For NickelHook they are optional,
and the plugin's `checkNickel` looks for them. It fails only if one is missing
and the [firmware](#firmware-version) is ours: then NickelHook takes the hook
back and writes `tReader_<date>.log` to the drive. On another firmware there is
no such log and no uninstall. Three more are only for the
[progress](#reading-progress), and eleven for the [light](#light). Books open
without these.

`getId` gives `file://` and the plain path, without percent encoding
([Kobalt][book-path]) **[S]**. The hook opens the book before it returns,
because the arguments live only that long. After any failure it passes the same
arguments to Nickel's function.

### Page and callbacks

The page is one Qt widget with a controller, pushed as Nickel pushes its own
reader ([Kobalt][views]) **[S]**. Nickel owns both and deletes them after `pop`.
Touches can still arrive until then.

| Event                          | What Nickel calls                                                 | What we do                                                 |
| ------------------------------ | ----------------------------------------------------------------- | ---------------------------------------------------------- |
| Opening, wake                  | `viewWillAppear`                                                  | Flash with the next drawing, start the timer               |
| Sleep                          | `viewWillDisappear`                                               | Stop the timer, save the place, the cache and the progress |
| Close, and USB after "Connect" | `viewWillDisappear`, then `viewWillBeDestroyed`                   | Save, then close the book file                             |
| Power off, empty battery       | It pushes its own screen, so probably `viewWillDisappear` **[U]** | Save, as at sleep                                          |

Between these calls, a timer lets the engine draw the next pages and count those
of the book, for about 20 ms at a time. It starts 50 ms after a new page, so
that the panel gets the page first, and runs only while there is work. Kobo's
program `sickel` restarts the device when Nickel does not answer for some time.
Reports say 10 s for firmware 4.5 and 4.7, or 60 s ([patch notes][sickel]). What
firmware 4.46 does is **[U]**.

`pop` always calls `viewWillBeDestroyed`, and before it `viewWillDisappear` if
the page is on top. This was read in the firmware's machine code. Kobalt's
document says that it is one or the other.

If Qt has no active window, touches go to a hidden window of Nickel's
([Kobalt][views]) **[S]**, so the page then activates its own.

### Reading progress

Built on 2026-12-28 and [tried on the Clara](history.md#tried-on-the-clara) that day
**[C]**. The plugin tells Kobo's library that a book is being read or finished,
how far, and when. It writes to the book's row in the table `content` of
`KoboReader.sqlite`:

| Column             | At opening          | At sleep, close, USB and power off  |
| ------------------ | ------------------- | ----------------------------------- |
| `ReadStatus`       | 1, being read       | 2, finished, on the last page, or 1 |
| `___PercentRead`   | Kept                | The percent that the menu shows     |
| `DateLastRead`     | Now, in UTC         | Now, in UTC                         |
| `FirstTimeReading` | false               | false                               |
| `HideFromHomePage` | false               | false                               |

`FirstTimeReading` matters: Kobo's library shows a book with status 1 as unread
while it is true, and otherwise with its percent (`BookWidget::getReadStatus`)
**[S]**. In the database of the Clara, the books opened in tReader before this
had status 0 and `FirstTimeReading` true **[C]**.

**How.** One function does it, `VolumeManager::updateFields`. It is static and
takes the id of the book, the columns, the condition for the row, and the name of
the database, which comes from `Device::getCurrentDevice` and
`Device::getDbName`. It changes the row in a single statement, puts the new
values into Nickel's cache, and tells the rest of Nickel. It copies what it is
given. Nickel's own `updateReadingStatus` and `updateBookmark` end in it too. The
first writes the status, and the second the percent and the date, in the same
format as the plugin. All this was read in the firmware's machine code **[S]**.

**Not written:**

- `ChapterIDBookmarked`, Kobo's own bookmark, so Kobo's reader opens a book where
  it was last left there. Nickel's ready-made functions for a finished book,
  `markAsFinished` and `updateBookmarkAndStatus`, always write it, and so they
  are not used **[S]**.
- `TimeSpentReading`. It is a total, so the plugin would have to read the old
  value with two more functions and keep count of what it has added.
- `ReadStateSynced`, which is for books from Kobo's cloud.
- Kobo's list of recent books and its reading statistics.

**What Nickel's reader does [S],** and tReader after it:

- When a book is loaded, any status but 1 becomes 1
  (`ReadingView::readerIsDoneLoading`). So a finished book that is opened again
  is being read, and never unread. It keeps its 100 percent until the next save.
  In tReader it opens on its last page, and if it is closed there, it is finished
  again.
- After the last page comes a view for the end of the book. If the reader is
  closed or sleeps there, the book is finished. If the user goes back into the
  book first, it is not (`ReadingController::onShowEndOfBookView` and
  `onReturnToBook`, `KepubBookReaderBase::saveBookmark`). tReader has no such
  view, so its last page takes the place of it. A jump to the end and back
  therefore does not finish a book, but neither does reading the last page and
  turning back before closing. The user decided on 2026-12-28 to keep it so.
- A book that Nickel saved as finished stays so until it is opened again. In
  tReader a later save on another page makes it one that is being read.

**When the database is busy.** Nickel gives its connection a handler of its own
(`DatabaseAdapter::dbConnection`), which waits up to 20 s for another writer
(`BusyHandler::handle`). Then `updateFields` returns false. Nickel's thread
stands still for that time, as with its own reader, and Nickel switches
`sickel` off during each statement (`DatabaseAdapter::executeDbQuery`) **[S]**.
The write at opening waits until the first page is on the panel. The writers that
held up [Kobalt](#kobo) were the events of a reading session, which tReader does
not start. How long a write takes on the Clara is **[U]**.

If a function is missing or a write fails, the reason is in `last-error.log` and
reading goes on. Nothing is tried again before the next save, which writes all
columns. After a panic of the engine that closes the book, nothing is written to
the library.

### Light

A slide along an edge of the page changes the
[light of the screen](design.md#light-at-the-edges). Built on 2026-12-28, and the
user saw it work on the Clara that day **[C]**. What the user did not report on
is marked **[U]** below. Addresses are those of `libnickel.so.1.0.0` in firmware
4.46.23852.

**How.** While the finger moves, the plugin calls Nickel's `FrontLight`, which
changes the light and keeps nothing. When the finger leaves, it stores the value
once through Nickel's `PowerSettings`, and nothing if the value is that of the
start. It does not write to the driver itself, because Nickel would not know the
new value and would set its own at the next wake. Before each set it cancels an
animation of Nickel's, and when it stores it first cancels and sets once more.
All eleven symbols are looked up as optional. If one is missing, there is no
gesture and reading works as before. All eleven are exported by the firmware
**[S]**, and the plugin that uses them builds **[T]**.

The page also stores a slide that is still going on when Nickel calls
`viewWillDisappear`, at a close or sleep. Qt 5.2.1 drops the events of a finger
whose widget is deleted (`translateRawTouchEvent`), so the release may never
come **[S]**. If the finger moves on after a sleep, its release stores once
more. After a close it changes nothing.

| Function             | Symbol                                         | Address   | Arguments              |
| -------------------- | ---------------------------------------------- | --------- | ---------------------- |
| Read brightness      | `_ZNK10FrontLight10brightnessEv`               | `ec66dc`  | None, returns 0 to 100 |
| Set brightness       | `_ZNK10FrontLight13setBrightnessEii`           | `ec66c0`  | Percent, ms            |
| Cancel brightness    | `_ZN10FrontLight24cancelBrightnessChangingEv`  | `ec67e4`  | None                   |
| Read temperature     | `_ZNK10FrontLight11temperatureEv`              | `ec673c`  | None, returns Kelvin   |
| Set temperature      | `_ZN10FrontLight14setTemperatureEibi`          | `ec6718`  | Kelvin, bool, ms       |
| Cancel temperature   | `_ZN10FrontLight25cancelTemperatureChangingEv` | `ec67f8`  | None                   |
| Make settings        | `_ZN8SettingsC2ERK6Deviceb`                    | `a27c58`  | Object, device, false  |
| Table of the class   | `_ZTV13PowerSettings`                          | `16977f0` | Data, not a function   |
| Store brightness     | `_ZN13PowerSettings18setFrontLightLevelEi`     | `a3a338`  | Percent                |
| Store temperature    | `_ZN13PowerSettings15setColorSettingEi`        | `a3b514`  | Kelvin                 |
| Store automatic mode | `_ZN13PowerSettings19setAutoColorEnabledEb`    | `a3b784`  | Bool                   |

The arguments are passed as usual on 32-bit ARM, the object in `r0` **[S]**.

**The calls**, all **[S]**:

- The six functions of `FrontLight` replace `r0` with
  `ChannelMixer::sharedInstance()` before they use it, so the plugin passes a
  null object. On a firmware that used the object, this would crash. The two
  that cancel go on to the functions of the same names of `ChannelMixer`.
- Nickel makes and owns the mixer (`ec2ad4`), an object of the GUI thread, on
  which touches and calls to the engine happen too.
- A time of 0 ms sets the value at once (`ec42fc`, `ec3028`) and starts no
  animation of its own, during which Nickel would not sleep (`ec48c0`). It does
  not stop one that runs (`ec30d2`, `ec43b6`). Nickel animates the temperature
  when its automatic mode adjusts it, for up to about a minute with a write for
  each 100 K, and the brightness for 1.5 s after a wake. Such an animation would
  write over a slide while the finger rests.
- `setAutoColorEnabled(false)` only posts an event, and Nickel cancels its
  animation when it handles that, after the last set of a slide. So without a
  cancel the screen would keep the value of the animation, and not the stored
  one, until the next wake.
- Brightness is 0 to 100. Other values are ignored, an unchanged one is skipped
  (`ed02fc`), and each other change is one `ioctl` to `/dev/ntx_io` (`ed0452`).
  0 is off and is allowed, because `MTK::hasLightButton` returns 0 (`726930`).
  1 becomes 2 only if a byte of the channel, at `+0x2c`, is 0 (`ed0488` to
  `ed0490`). The byte depends on the hardware configuration of the device, so
  what the user's Clara does is **[U]**.
- Temperature is 1500 K, the warmest (`ec26a4`), to 6400 K (`ec2694`).
  `setTemperature` does not limit it, so tReader does. The bool is not used on
  this path (`ecfc20`), and Nickel's slider passes true (`ecab3e`).
- The driver is `lm3630a_led`, and its file `color` is written only when the
  hardware step changes (`ecfc4a`). KOReader's
  [device list][koreader-device] gives 0 to 10 for this model, so a step would
  be about 145 px of a slide. The number of steps on the user's Clara is **[U]**.
- A device without the colour channel reports 0 K and ignores changes
  (`ec2664`, `ec26d4`). The plugin does not handle this, because every Clara BW
  should have the channel **[U]**.
- `PowerSettings` has 28 bytes and is `Settings` with another table. Nickel's own
  inlined constructor makes it this way, and so does
  [NickelMenu][nickelmenu-cc] (MIT). Nickel's `BedtimeManager` keeps one for its
  whole life, and the plugin keeps one too.

**What must be stored**, all **[S]**:

- A wake goes to the stored brightness within 1500 ms (`ec468e`), and Nickel's
  light popup reads the stored values (`ec866e`, `ec867a`). A value that is not
  stored is gone after sleep.
- Each store syncs all file systems (`a28990` to `a289e8`) on the GUI thread. So
  there is one for each slide, and none while the finger moves. How long it takes
  on the Clara is **[U]**.
- The automatic temperature (`AutoColorEnabled`, on by default) sets the
  temperature at a wake and by a timer. While it is on, storing a temperature
  makes it set its own value again (`ec2358`). So the plugin switches it off
  first and then stores, as Nickel's own slider does (`ec8cc8` to `ec8ce6`).
  These are two stores.
- Sleep turns the light off by itself. A brightness slide in the first 1.5 s
  after a wake stops the animation of the wake, at the value of the slide. A
  temperature slide leaves it running (`ec2cc4`, `ec469c`), which does no harm,
  as that animation changes the brightness.

**What Kobalt does [S],** read at commit 8fe1ec9 in
[`native_light.cpp`][kobalt-light], its own code under the MIT licence.

- The same: the four calls of `FrontLight` that read and set, with the same
  arguments, a `cancelBrightnessChanging` before each step of the brightness, a
  hand-built `PowerSettings`, `setColorSetting` for the temperature, and edges of
  13 percent of the width ([`brightness_gesture.h`][kobalt-gesture]).
- Different: it makes a real `FrontLight` of 32 bytes, and a `PowerSettings` for
  each use that it destroys again. It switches the automatic temperature off
  before its first set of a slide, not at the end. It stores the brightness
  through Nickel's `BrightnessEventFilter`, reads the limits of the temperature
  from `FrontLight`, and on a device with a light sensor switches Nickel's
  automatic brightness off. The Clara BW has none:
  `Device::hasAmbientLightSensor` (`98b240`) is true for the Aura ONE only. A
  slide starts after 32 px ([`light_gesture_controller.cpp`][kobalt-controller]
  has the steps and limits of its own).
- Its page takes `TouchBegin`, `TouchUpdate` and `TouchEnd` with
  `WA_AcceptTouchEvents` and no gesture recognizer
  ([`reading_page.cpp`][kobalt-page]). That is evidence from code, not from a
  device, that updates of a moving finger will arrive.

**What Kobo's reader does [S].** It has only the left edge, for brightness. No
swipe in Nickel 4.46 changes the temperature: `setTemperature` is called only by
the bedtime manager, the demo mode, the power manager and the light popup.
[Kobo's help][kobo-reading] names only the left edge too.
`ReadingView::setupReader` makes a `BrightnessEventFilter` (`fa2456`, `d6f2d0`)
whose edge is 13 percent of the width (`d6f490`), and for which the whole height
is the whole range, up brighter (`d6f37c` to `d6f39a`). It also obeys the
setting `swipeBrightness` (`d6ee62`), sets the light while the finger moves and
stores once (`d6e6b2`). The plugin does not use this filter: it needs Nickel's
drag recognizer and a delegate object with its own table of functions, covers
brightness only, and draws text in the header at each step.

**The notice** of the value
([design](design.md#light-at-the-edges)) is the page image with a box drawn on
it, sent with the same update as a menu, GLR16 without a flash. It is removed by
sending the page again. It looks and works well, and leaves no ghost that the
user could see (2026-12-28) **[C]**. How long it takes to show while a finger
moves, and whether a slide feels slower with it, were not measured **[U]**. Nor
has the user reported whether a stored value survives sleep and a restart, or
whether a change of light makes Nickel update the screen **[U]**.

Nickel delivers touch updates to tReader's page while a finger is down **[C]**.
A crash in one of these calls would take Nickel down, and the places since the
last sleep would be lost. NickelHook's failsafe covers only the start. It cannot
repeat by itself, because it needs a slide. What to try is in
[the trial lists](trials.md#light-to-try).

### Waveforms

Kobo's Qt passes widget attributes to its screen plugin `libkobo.so`, which
turns them into the numbers of the driver **[S: firmware, and
[Kobalt][refresh]]**:

| Attribute                             | Driver              | Used for                                             |
| ------------------------------------- | ------------------- | ---------------------------------------------------- |
| `WA_KoboEpdWfModeGLR32` (138)         | Waveform 4, GLR16   | Page turns, with `WA_KoboEpdUpdateModePartial` (130) |
| `WA_KoboEpdWfModeGC16` (134)          | Waveform 2, GC16    | Flashes, with `WA_KoboEpdUpdateModeFull` (131)       |

A menu, a number pad, a list or a note is an image of the whole screen for the
plugin. It opens and changes like a page turn, without a flash and with all of
the screen sent to the panel. On 2026-12-28 the menu opened and worked this way
on the Clara, typing on the number pad felt good, and a note showed **[C]**.
Nobody has reported on traces that these updates leave, or on the list on the
panel **[U]**. The page comes with a flash when one of them leaves the screen
([design](design.md#6-battery)). The user saw the whole page refreshed when the
menu closed **[C]**. The flash after the pad or the list has not been reported,
and the one after a note is not tried **[U]**. The sign of a
[bookmark](design.md#bookmarks) comes and goes with the same update. Bookmarks
work on the Clara (2026-12-28) **[C]**, and the user has not reported on a trace
of a removed sign **[U]**. Updating without a flash is a choice:

- GLR16 has the 16 grays that text needs. The next flash clears the traces that
  it leaves.
- A typed digit changes only the number, but sending only that part would
  probably not be faster: GLR16 takes the same 0.34 to 0.36 s in partial and full
  mode ([Devices](devices.md)), so the waveform decides the time and not the
  number of pixels. The plugin would also need to know the area.
- DU, a faster waveform with only black and white, would leave the edges of the
  digits rough. It is the thing to try if typing gets slow.

So we need no hook on `QBackingStore::flush`, which Kobalt has. If the panel
does not follow the attributes, that hook is the next thing to try. The SDK's
header has another version of that function than the firmware, so do not call it
directly **[S]**.

Whether Qt reads the attributes at `update()` or only at the paint is not known
**[U]**. If only at the paint, a second update before it took back a flash that
the engine had already counted, as two fingers that leave the screen in one
touch event can cause. Since 2026-12-31 the page notes that a flash is due,
`flash(false)` leaves it alone, and the paint clears the note. This was read in
the code and never seen on the Clara, and the user chose the change without
the [trial](trials.md#a-lost-flash-to-try), which now shows whether it holds
**[U]**. If Qt reads the attributes at `update()`, the second update asks for
the flash too, which shows only if the panel then refreshes twice.

Page turns are partial on purpose, although others pair GLR16 with a full
update. A comment in the header of the drawing tool [FBInk][fbink-mtk] says that
the software of newer Kobo devices, except the Elipsa 2E, always does, and the
reader [KOReader][koreader-mxcfb] forces it in almost all cases **[S]**, read on
2026-12-29. A partial update skips the pixels that keep their value, among them
the white ones beside old letters that this waveform is meant to clean. So a
study of 2026-12-28 expected more traces between flashes with it, which is its
own conclusion **[U]**. The user compared the two on the Clara **[C]** and
[preferred partial](design.md#6-battery), so this is not a fault to fix.

### Kobo's dictionary

The plugin does not use Nickel's dictionary since 2026-12-29 (commit `98dfd48`).
A [long press](design.md#the-dictionary) shows tReader's own panel, with the text
of [a StarDict dictionary](#the-dictionary-on-pocketbook), and that needs no
function of Nickel's. Before, it showed Nickel's own window, which worked on the
Clara **[C]**. [History](history.md#kobos-dictionary) has the symbols and what
was read and tried, for whoever wants that window again.

### Together with Kobalt

Qt loads `libkobalt.so` before `libtreader.so`. NickelHook looks up Nickel's own
function and does not see a hook that is already there, so our hook would
replace Kobalt's: other books would open in Nickel, while Kobalt's hooks for
sleep, USB and power stay **[S]**. Nobody has tried it. Kobalt must be removed
first, by deleting `.adds/kobalt/releases/uninstall` and restarting
([Kobalt][kobalt-install]). Switching off "Open books in Kobalt" keeps its
hooks.

NickelMenu can stay. It hooks other functions **[S]**. On 2026-12-28 Kobalt
removed itself at the restart after its `uninstall` file was deleted **[C]**.

### A book that crashes or hangs tReader

Any EPUB book can now be the one, and Nickel opens the book that was open again
when it starts after a power off **[C]**. Whether it also does after a crash is
**[U]**. NickelHook's failsafe does not settle this: its 3 seconds count from the
loading of the plugin, at Nickel's first image, not from the opening of a book,
and a thread of its own renames the plugin back also while Nickel hangs
**[S]**. When Nickel opens the book, compared with that, is not measured. The
switch file can only be deleted over USB, which needs a Nickel that runs. So a
crash at opening could have repeated at every start.

The engine therefore writes the path of a book to `.adds/treader/opening`
before it opens it, and deletes the file when the first page and the pages
beside it are drawn, when the book fails to open, or when it is closed **[T]**.
After a Rust panic between the opening and the drawing of those pages, the file
stays, also when the book is closed **[T]**. Otherwise a book whose first page
makes the engine panic would close itself after every opening, and Kobo's reader
would never get it. Since 2026-12-31 a panic while the pages beside it are drawn
[keeps the book open](design.md#a-panic-on-the-clara), and the file is deleted
**[T]**.
If the file still names the book at the next opening, Kobo's reader gets it that
once. It costs a write and a delete for each opening, and nothing at a page
turn. So a book that crashes tReader at opening does not end Nickel twice in a
row. The file names only the last book, so opening another one in between
forgets the first. Unlike `counting` below, the file stays at sleep. If the power
goes off then, before the pages beside the first one are drawn, Kobo's reader
gets the book once and the book loses Book's fonts **[T]**, on the Mac. That
takes a sleep within about a second of the opening, so it is left as it is
(2026-12-31). It does not cover a crash while the engine library itself loads,
which is the same for every book.

The file `.adds/treader/last-error.log` keeps the last 20 reasons of failures,
each with its time in UTC. Lines that the C++ part writes have no time, and it
removes none: the engine cuts the file back at its next line.

A book whose path is still in `opening`, or that made the engine panic at the
opening or while a page was drawn in advance, also loses
[Book's fonts](design.md#the-fonts-of-a-book). Those fonts are the one choice
that holds for this book alone, so they would otherwise be read again at each
opening. A book that did not open because of an ordinary error, such as a
malformed file, keeps the choice.

After that, the timer counts the pages of all chapters, also of those far from
the reader's place. A second file, `counting`, names the book during this work.
It is deleted when the work is done, at sleep or power off, when the place is
saved, and when the book is closed **[T]**. The timer rests from sleep until the
page appears again, and then the work and the file start again. If it still
names the book at the next opening, tReader opens the book as usual but does not
count its pages, and it leaves the file there. So a chapter that crashes or
hangs tReader ends Nickel once, some seconds after an opening, and not again
until the user turns to that chapter. A Rust panic there closes the book at the
next touch, also only once. The price is that the book has no page numbers and no
chapters: its progress box goes by an estimate, and the menu says that the pages
are not counted. The same happens to a good book if the power is cut in
those seconds, or if Nickel does not call `viewWillDisappear` at a power off. It
seems to, because the place was kept over one **[C]**. Counting another book, or
deleting the file, ends it. The file
is written once for each opening of a book that is not counted yet, once more
after a sleep in between, and never when the cache has the pages.

A crash at a later page turn cannot repeat by itself. At sleep and close, the
place is normally saved after the page there and the pages beside it were drawn,
and drawing them is what an opening does. The user has to turn to the same page
again. Since 2026-12-31 a Rust panic also writes the place, that of the last page
that was shown. The pages beside it may not have been drawn then, and one of
them may be the page that panics. That does not close the book at the next
opening, because a panic while they are drawn
[keeps the book open](design.md#a-panic-on-the-clara) **[T]**.

### What can still go wrong

- A stack overflow or a failed allocation ends Nickel, because no Rust code can
  catch them. The engine refuses files over 64 MB inside a book. No book in a
  real library comes near either limit **[T]**, see
  [Measurements](measurements.md#sizes-that-could-end-the-process). Since
  2026-12-30 it also refuses a file that nests more than 256 deep, and limits
  the size of a letter and the length and cost of a CSS selector. A made-up book
  can still end or freeze Nickel, see [the risks](design.md#12-risks).
- A firmware update keeps our files. On another major version the plugin
  [stands aside](#firmware-version). Within version 4, if a function keeps its
  name and changes, a tap on an EPUB book can crash Nickel.
- If Nickel does not start, USB never comes up, and only a factory reset is
  left. That it also removes our files is **[U]**.

## Building

[kobuild v1.0.0-rc][kobuild], released 2026-12-25, is a release candidate by one
maintainer. On 2026-12-27 there was no final version. It is installed on the Mac,
in `~/.local/share/kobuild`:

- `release-1.0.0-rc` has the launcher, and `sdk/current` the tools for Kobo and
  PocketBook. `KOBUILD_HOME` is the `sdk` folder.
- It has Clang and LLD 20.1.8, and builds for Kobo and PocketBook (and Kindle),
  with the Qt 5.2.1 code generators (`moc`) for Kobo and InkView for
  PocketBook.
- A small Qt 5 image plugin was built with it on the Mac, with
  `qt5/toolchain.cmake`. Ninja is not installed, so CMake needs
  `-G "Unix Makefiles"`. The plugin was not loaded on a device.
  `scripts/build-plugin` calls the compilers directly and needs no CMake.
- The file from `moc` includes `nhplugin.h` by a path relative to the folder
  that it is in. `scripts/build-plugin` gives `moc` that folder without links,
  because macOS has its temporary folders behind the link `/var`, and the path
  did not resolve through it. Before, only a checkout close to `/` built
  (2026-12-28).
- The PocketBook compilers need `KOBUILD_ARM_SDK` set to `sdk/current/host`.
- `kobuild build` builds only Kobalt itself, so tReader uses the tools in the
  SDK.

Each package of `scripts/build-plugin` and `scripts/build-pocketbook` has
`LICENSES.txt` at its top, the licence texts of everything in its programs, which
`scripts/licenses` writes (since 2026-12-30).

What its PocketBook part holds, read in the kit on 2026-12-28:

- Two folders, soft-float and hard-float, with different versions of InkView.
  The hard-float one comes from `SDK-RK-6.12` by the kit's NOTICE, and nothing
  else says so, because the library has no version string. The soft-float one is
  a 6.5 build (`6.5.2752`).
- Neither has a `libsqlite3.so`. The hard-float folder has SQLite's headers,
  version 3.48.0.
- The soft-float system root has glibc 2.9, which says nothing about the
  device. The hard-float one has 2.41.
- Each InkView has functions that the other lacks, and some structures differ.
  Much of the gap is the age of the SDK. So look up as optional whatever depends
  on the version.
- Both copies of `libinkview.so`
  [ask for an executable stack](devices.md#the-executable-stack).
- A Rust program with the engine needs `libm.so.6` and at most `GLIBC_2.35` on
  both targets, as built on the Mac on 2026-12-28 **[T]**. The soft-float
  system root is glibc 2.9, so the kit cannot check that. The build for the Era
  Lite [runs there](devices.md#pocketbook-era-lite) since 2026-12-29 **[T]**.

Where it comes from and what we may share:

- `kobuild-Darwin-arm64.tar`, 136 MB, SHA-256
  `da5ea587e7e5b17661088fbb7b1c8323e23dc6d4b3e7ef7a9c21f70512865df4`.
- Its [NOTICE][notice] says that no explicit licence to redistribute InkView was
  found. So the SDK stays out of this repository.

## PocketBook

The [reader](design.md#pocketbook) has run on the
[Q](devices.md#the-pocketbooks) and the
[Era Lite](devices.md#pocketbook-era-lite) since 2026-12-29, and is the default
for EPUB on both. A probe for the PocketBooks
was removed on 2026-12-29 without having run, and is in Git history at commit
`eb45173`. Its assembly, which read the registers d8 to d15 across a screen
update, is where a guard would start, if one is ever needed.

What follows was read on 2026-12-28, with Kobalt at commit 8fe1ec9, unless
noted. Marks: **[S]** read in a source or in the build kit, **[T]** tried on a
device or on the Mac, **[P]** only a public report or document says so, **[D]**
from earlier notes on the two PocketBooks, not checked again, **[U]** only a
device can say, see [Open questions](#open-questions). What
tReader does with all this is in [the design](design.md#pocketbook).

### Being started

- A program has two places: `applications/<name>.app` for the applications
  screen, and `system/bin/<name>.app` for the file that names readers. A script
  only in `applications` [did not run][pb-handlers] as a reader **[P]**.
- `extensions.cfg` names the readers. The system's file is in `/ebrmain/config`,
  and the user's, in `/mnt/ext1/system/config`, overrides it and may hold only
  some rows. A row has five fields: extension, type name, a number, programs
  separated by commas, of which the first is the default, and icon, such as
  `epub:@EPUB_file:1:treader.app,eink-reader.app:ICON_EPUB`. Some models have an
  `epub3:` row too.
- Kobalt requires the number to be 1 ([associations.cpp][assoc]) **[S]**. A
  forum member wrote in 2015 that he believes the number says what arguments the
  program gets, and that 1 means only the full path of the file
  ([thread][pb-extensions]) **[P]**.
- The firmware caches which program opens a type of file, says the README of
  [one PocketBook app][better-stats] **[P]**.
- InkView reads 127 bytes of a row at a time and splits at the first four colons
  ([associations.cpp][assoc]) **[S]**. On an emulated InkPad Color 3, a fourth
  colon past byte 127 gave the default ([validation record][checks]) **[P]**.
  By the same record, the first row of an extension counts, in any case of
  letters **[P]**. Lines end with LF.
- "Open with" keeps its choice for one book in `handlers.cfg` beside it, one
  `path:app` on a line, and that [beats the default][pb-handlers] **[P]**. On
  the Q, such a line for `treader.app` was there after its first use
  (2026-12-29, read on the drive).
- The book's path is an argument ([main.cpp][main]) **[S]**. The working folder
  is `/`, and standard output and error
  [go nowhere][libinkview-building] **[P]**. A tap on a book starts a new
  process also while the program runs, so one that stays alive must hand the
  path over **[S]**.
- Kobalt takes the first argument that ends in `.epub` or `.epub3`, and also
  accepts a `file://` URL ([main.cpp][main]) **[S]**. tReader's reader takes the
  first argument with such an ending and reads it as a path
  (`pocketbook/src/bin/treader/open.rs`), so a URL would not open. Whether
  PocketBook ever passes one is **[U]**.
- Programs run as the user `reader`, not as root: seen by others on an
  [InkPad Color 3][inkpad-report] and on the [Q][q-report] **[P]**. That the Era
  Lite does the same is our inference **[U]**. On the Q, `reader` cannot read
  the raw input devices **[P]**.
- Kobalt's [launcher script][launcher] picks the hard-float program if only the
  hard-float ARM loader exists. If both loaders exist, it asks which one
  `/bin/sh` uses **[S]**.
- To become the default, Kobalt puts itself first in the user's file, copies a
  missing row from the system's, records the previous reader, and writes the file
  in one step without touching the icon ([associations.cpp][assoc]) **[S]**.
- tReader's [setup script](../pocketbook/package/treader-setup) does this from a
  computer with the drive mounted: `open-with`, `default`, `restore`, `remove`
  and `show`. On 2026-12-29 `open-with` and `default` ran on the Q's drive,
  which has no `epub3` row, and tReader is the default there. It changes only
  the program list of the `epub` and `epub3` rows of the user's file, and
  remembers the previous reader in `extensions.cfg.treader` beside it. It does
  not touch `handlers.cfg`, so a book with a choice from "Open with" keeps it.
  Its rules, and why:
  - It makes up no row, since it cannot read the system's file, and stops
    without an `epub` row. Without an `epub3` row it changes only `epub`, and
    `.epub3` books may keep their reader, by the system's row.
  - `open-with` and `default` want both of tReader's launchers on the drive,
    because a row that names a missing program could leave EPUB books without a
    reader.
  - It stops at CR line ends, and at a changed row of more than 127 bytes with
    its line end. Only a late fourth colon is known to fail, but what a second
    read does to a longer row is not known.
  - `restore` and `remove` put the remembered reader first only if the row still
    lists it. Else the next program in the row becomes the default, and the
    script says so: the user removes readers, and a default that is not there
    could leave EPUB books without a reader. Where tReader is the default, they
    stop if no reader is remembered or the row has no other program. The script
    looks only at the row, not at whether a program is on the device.
  - It stops at two rows for one extension, since it could edit the one that
    the reader does not use, and at an empty or padded program name, which
    could end up as the default.
  - It copies the file once to `extensions.cfg.before-treader`, the way back if
    all else fails. It writes each file whole under another name, syncs it and
    renames it, so that no half row is left. It does not read the file back:
    the computer would answer from its cache, so this could not notice a bad
    write on the drive.
  - It removes the `._` files of the names that it wrote.
- Firmware updates have deleted `applications/koreader.app` and left the one in
  `system/bin`, on several models
  ([report][koreader-update], [and another][koreader-stack]) **[P]**. The system
  can also [drop unknown programs][koreader-rows] from `extensions.cfg` **[P]**.
- Files named `._*`, which macOS writes when copying, show up as extra programs
  ([validation record][checks]) **[P]**. PocketBook lists `.txt` files under
  `applications` as books ([packaging][pb-package]) **[S]**.
- A program's icons are `applications/icons/<name>.bmp` and, for the focused
  tile, `<name>_f.bmp`, both at most 128x128. A tile with a name needs a
  `U_<name>` entry in `system/config/desktop/view.json`
  ([MobileRead's wiki][pb-config] **[P]**). Kobalt's two icons are 106x110, and
  its [validation record][checks] tells of its `U_kobalt` entry on an Era Lite
  **[P]**.
- The drive is FAT32, core dumps written there are empty, and a program that
  crashes just returns to Home **[D]**. One owner of a Q saw files
  [not written cleanly][q-koreader] **[P]**.

### InkView

InkView gives screen, input and sleep.

- It [asks for an executable stack](devices.md#the-executable-stack). Kobalt
  names it as a needed library, so it is loaded at the start and needs no
  workaround **[S]**.

- Kobalt opens the screen, sets orientation 0, turns the status panel off, goes
  full screen, draws into `GetTaskFramebuffer`, registers with `PrepareForLoop`
  and calls `SetActiveTask` at `EVT_INIT`
  ([pocketbook.cpp][qpa], [input.cpp][input]) **[S]**.

- Kobalt runs InkView beside Qt: a quick step of the loop every 10 ms, and the
  full step in between ([input.cpp][input]) **[S]**. A full step that returns 1
  means exit, which a reboot can cause without `EVT_EXIT` **[S]**. A program
  without a loop of its own calls `InkViewMain`.

- The handler is `int (*)(int type, int par1, int par2)`. A touch has x in
  `par1` and y in `par2`, and a key has its code in `par1` **[S]**.

- Events, with the numbers that both headers give **[S]**:

  | For          | Events                                                             |
  | ------------ | ------------------------------------------------------------------ |
  | Shown        | `EVT_SHOW` 23, `EVT_FOREGROUND` 151                                |
  | Hidden       | `EVT_HIDE` 24, `EVT_BACKGROUND` 152                                |
  | Touch, down  | `EVT_POINTERDOWN` 30                                               |
  | Touch, move  | `EVT_POINTERMOVE` 31, `EVT_POINTERDRAG` 44                         |
  | Touch, end   | `EVT_POINTERUP` 29, `EVT_POINTERCANCEL` 45                         |
  | Key          | `EVT_KEYPRESS` 25                                                  |
  | USB          | `EVT_USBSTORE_IN` 163, `EVT_USBSTORE_OUT` 164                      |
  | End and save | `EVT_EXIT` 22, `EVT_SUBTASKCLOSE` 153, `EVT_SAVESTATE` 155         |

  Show and foreground can arrive separately ([input.cpp][input]) **[S]**.
  Neither header has an event for suspend, wake or the screensaver **[S]**.

- `GetSoftwareVersion()` returns a model name, a point and the version of the
  firmware. Public examples for the Era Lite are `U710.6.10.3462`, in a log in a
  KOReader issue, and `U710.6.11.2124`, in a report on MobileRead **[P]**. For
  the Q there is no public example. By the machine code of both kits' InkView the
  text is built from the model and the content of `/ebrmain/.version` **[S]**.
  Since 2026-12-30 tReader looks the function up as optional and
  [runs only on its major version](design.md#pocketbook). On 2026-12-30 both
  readers opened books as before with it, so the text has this form on the Q and
  on the user's Era Lite as well **[T]**. The text itself was not noted.

- Read in both headers on 2026-12-28 **[S]**: besides `EVT_KEYPRESS` there are
  `EVT_KEYPRESS_EXT` 40, `EVT_KEYRELEASE_EXT` 41 and `EVT_KEYREPEAT_EXT` 42,
  with no comment on whether one press arrives as both **[U]**.
  `Message(icon, title, text, timeout)` returns nothing and takes no function to
  call, and no comment says whether it returns before the user has seen it or
  what dismisses it **[U]**.

- Kobalt ends at `EVT_EXIT`, at USB, after which the process is gone anyway,
  and when its task is closed. Hidden, it stays alive. Hidden while
  `get_keylock()` is above 0 it takes as the lock ([main.cpp][main]) **[S]**.

- With sleep mode on (`iv_sleepmode(1)`) and no input for about 2 s, the device
  suspends inside the call that processes events, also with work queued, and
  `CLOCK_MONOTONIC` stops ([Kobalt][main], [KOReader][koreader-input]) **[S]**
  **[P]**. By the kit libraries it does not while a screen update is pending
  **[S]**. `iv_sleepmode(0)` holds it awake. Kobalt does that while it works and
  for 2 s after each touch or key. Its [validation record][checks] tells of a
  redraw on an Era Lite that came only at the next tap **[P]**. The hard-float
  kit also has sleep preventors, `iv_sleep_preventor_lock`,
  `iv_sleep_preventor_lock_for` and `iv_sleep_preventor_unlock` in
  `inkview/sleep_preventor.h`, which the soft-float kit does not have **[S]**.

- A program's timers stall while the device is suspended (KOReader
  [6545][koreader-6545], [9493][koreader-9493] and [3561][koreader-3561])
  **[P]**. The headers do not say what sets weak and hard timers apart. In the
  kit libraries they differ only in a flag: a weak one is not counted when the
  loop chooses how long to suspend. A suspend does not drop it. It fires once
  **[S]**.

- While a book is open, Kobalt writes its path to InkView's `CURRENTBOOK` and
  registers it for its task with `SetSubtaskInfo` ([main.cpp][main]) **[S]**. By
  Kobalt's [validation record][checks] for InkPad Color 3 firmware 6.10.2854,
  the shutdown monitor saves the registered path of the last active task to
  `/mnt/ext1/system/state/current`, which both headers call `CURRENTBOOK_SAVE`.
  The next start takes it from there and looks at the setting to open at
  startup, and `CURRENTBOOK` itself can disappear while a book is open **[P]**.
  So [reopening at power on](design.md#pocketbook), if ever built, needs
  the registered path. Whether the firmware registers a launched book by itself
  is **[U]**.

- Both headers declare `OpenBook(path, parameters, flags)`,
  `OpenBook2(path, argc, argv, flags)` and `BookReady(path)` **[S]**. tReader
  calls none of them, and what they do on a device is **[U]**.

- Read in both kit libraries by disassembly on 2026-12-28, not seen on a device
  **[S]**:
  - `CloseApp` only sets a flag. The loop of `InkViewMain` sees it and runs
    `ClearOnExit`, which calls the handler with `EVT_HIDE` and `EVT_EXIT`,
    closes the hardware and ends the process with `_exit(0)`. So `InkViewMain`
    most likely never returns, and no destructor of the program runs.
  - `OpenScreen` installs a handler for SIGHUP, SIGINT, SIGQUIT and SIGTERM
    that only sets the same flag, to another value. The loop then sends
    `EVT_EXIT` alone, without `EVT_HIDE`, from outside the signal handler.
  - So a program that saves at `EVT_EXIT` covers both, and nothing can be saved
    after the loop.
  - `OpenScreen` also registers with `atexit` a function that closes the
    hardware and calls `_exit(0)`. So once the screen is open, `exit()` and a
    return from `main` give exit status 0, whatever the program asked for. This
    function first sends `EVT_EXIT` if it has not been sent yet, so a program
    that calls `exit()` itself in the loop still gets the event.
  - InkView identifies a timer by its function and parameter, not by its name.
    The loop waits about 20 ms in each pass, so a timer of 1 ms comes after
    about 20 ms.

- More from the same libraries, read by disassembly on 2026-12-28 **[S]**. The
  soft-float one is InkView 6.5 and the hard-float one 6.12, and both devices
  run newer firmware, so none of this is a fact about the devices:
  - Each `GetTaskFramebuffer` attaches the task's shared memory anew and makes a
    new `icanvas`, and only `ReleaseTaskFramebuffer` detaches it. So a program
    asks once and keeps the canvas, as Kobalt does ([pocketbook.cpp][qpa]).
  - `FullUpdate`, `PartialUpdate` and `UpdateEx` return without drawing while
    another task is the active one, and nothing in the library activates a new
    program's task. Whether the task manager does it for a program that it
    launched is open **[U]**. So the reader calls `SetActiveTask` at
    `EVT_INIT`.
  - A return to the foreground neither redraws nor sends `EVT_SHOW`, and the
    library never sends `EVT_BACKGROUND` itself: that and `EVT_FOREGROUND` come
    from the task manager.
  - The sleep mode is a word in the program's own process, on at the start.
    `iv_sleepmode` only stores it, and only the active task's own loop suspends
    the device. So a program that has ended holds nothing.
  - An up without a down is dropped, and an up follows a long press, a hold and
    a drag too. Nothing in either library sends `EVT_POINTERCANCEL` or
    `EVT_SAVESTATE`.
  - A held key gives one press, then a repeat after 1000 ms and then every
    500 ms. What the handler returns matters only for panel events.
  - Nothing in the library stops a second start of a program. What the task
    manager does about one is open **[U]**.
  - The control panel, with the light, is a task of its own,
    `control_panel_mgr.app`. If the task manager sends `EVT_BACKGROUND` while
    it is open, with a key lock of 0, a program that ends when hidden closes
    the book, saved. The same if a lock's hide comes before the key lock is
    set. Both are [open](#open-questions), as are the order of the events and
    the key lock at a lock, at the light and at Home.
  - On the Q (device 50 in the hard-float library) InkView has gestures of its
    own: a swipe down from the top edge opens the control panel, and a swipe up
    from the middle of the bottom edge opens the main menu, which is the way
    Home. A touch that a gesture takes does not reach the program.
  - The hard-float library sends `EVT_REPAINT` after a turn by 180 degrees, on
    a list of device numbers in its code that has the Era Lite's too. The Era
    Lite uses the soft-float build, so what its own firmware does is open
    **[U]**.

### Screen, touch, keys, light and dictionary

- The framebuffer says its width, height, bytes per line and depth. Depth 8 is
  gray and 24 is colour **[S]**. [Logs from other PocketBooks][koreader-log-pb]
  show 8 **[P]**. `GetTaskFramebuffer` gives an `icanvas`: the `int` fields
  `width`, `height`, `scanline`, `depth`, `clipx1`, `clipx2`, `clipy1` and
  `clipy2`, then the pointer `addr`, 36 bytes in both kits **[S]**.
- Kobalt uses `FullUpdate` for the first page and to clean up, and
  `PartialUpdate` for page turns ([pocketbook.cpp][qpa]) **[S]**. The headers do
  not say which waveform each update uses **[U]**.
- InkView widens each update to multiples of 4 pixels, says a comment in Kobalt,
  which therefore ends the strips of its page turn on multiples of 8
  ([strip_sweep.h][pb-strips]) **[S]**.
- `DynamicUpdateA2` returns before the panel has finished, and another update of
  the same area in that time may leave artefacts, by both headers **[S]**.
- KOReader says that update routines of some firmware
  [do not preserve the registers d8 to d15][koreader-fb] **[P]**. By the ARM
  calling convention that can hit a Rust program of either build.
- More fingers come through `EVT_MTSYNC` and `GetTouchInfoI` **[S]**, whose
  structure differs between versions.
- Page keys: `PREV` 0x18, `NEXT` 0x19, `PREV2` 0x1c and `NEXT2` 0x1d **[S]**.
  tReader's reader takes these four only. Kobalt also turns pages with `LEFT`
  and `UP` (back) and `RIGHT` and `DOWN` (forward), and maps `OK`, `MENU` and
  `BACK`, but not `HOME` ([input.cpp][input], [main.cpp][main]) **[S]**. Its
  table of [button layouts][pb-services] does not list model 5084, the Q **[S]**.
- Brightness and colour of the light go from 0 to 100, through
  `GetFrontlightState`, `SetFrontlightStateEx`, `GetFrontlightColor` and
  `SetFrontlightColor`. Which end of the colour is warm is not stated. Both
  headers call its range "day-night", and 100 is the warm end on the Q, as the
  user saw on 2026-12-29 **[T]**. By the comments in both headers **[S]**:
  - `GetFrontlightState` and `GetFrontlightColor` return `INT_MIN` where the
    value cannot be read or is not supported.
  - In `SetFrontlightStateEx(value, temporary)` a negative value is off, and
    `temporary` is for a value that should not be stored, as just before a lock.
  - `OpenFrontLightConfig` opens PocketBook's own light program, where there is
    one. `SetFrontlightEnabled` switches the light on and off.
- Kobalt's slide switches automatic brightness off first, sets each step with
  `temporary` 1, and at the end sets the chosen value with `temporary` 0 and
  then `SetFrontlightEnabled`. A cancelled slide goes back to the old value, and
  switches automatic brightness on again if the slide switched it off. Before it
  sets the colour, it switches automatic warmth off
  ([frontlight.cpp][pb-light]) **[S]**.
- The automatic modes are in neither `inkview.h`. Kobalt looks up
  `hw_is_frontlight_auto_supported`, `hw_is_frontlight_auto`,
  `hw_set_frontlight_auto_enabled`, `hw_is_frontlight_color_auto` and
  `hw_set_frontlight_color_auto_enabled` with `dlsym`, and works without the
  ones that are missing ([frontlight.cpp][pb-light]) **[S]**. Both kit
  libraries export all five, and `inkinternal.h` of the hard-float kit declares
  them. By its comment, `hw_is_frontlight_auto_supported` gives 0 for none, 1
  for a light sensor and 2 for brightness by the time of day **[S]**.
- How tReader sets the light: [below](#the-light-on-pocketbook).
- `EnumDictionaries`, `OpenDictionary` and `LookupWord` are in both kits. The
  system's dictionary window, `OpenDictionaryView`, is only in the soft-float
  one **[S]**.
- `OpenDictionary` returns `int` in the soft-float header and `bool` in the
  hard-float one, read on 2026-12-28 **[S]**.
- On the soft-float library, the list of `EnumDictionaries` ends with a null
  pointer and has at most 255 entries. On the hard-float one, these functions
  forward to a library that is not in the kit. Read by disassembly on
  2026-12-28, not seen on a device **[S]**.
- `LookupWordExact` returns 2 for an exact find, 1 for a similar word and 0 for
  none, by the hard-float header. That header marks the dictionary calls as
  deprecated, for `pb/dictionary/dictionary.h`, which is not in the kit **[S]**.
- Kobalt calls none of them and looks words up in
  [StarDict files of its own][pb-dictionaries] **[S]**.
- tReader calls none of them either, since 2026-12-29:
  [below](#the-dictionary-on-pocketbook).

### The light on PocketBook

The [slide along an edge](design.md#light-at-the-edges) was built on 2026-12-29
from the headers and Kobalt's order of calls above. It works on the Q, as the
user found the same day with the build of commit `efe9120`
([the trial](history.md#the-light-on-the-q)) **[T]**. On the
[Era Lite](devices.md#pocketbook-era-lite) the user slid along both edges that
day, with the build of `c39031e`, and found that it works as expected **[T]**.
Which light the right edge changed there was not reported.

- A finger that moves arrives as `EVT_POINTERMOVE` (31) or `EVT_POINTERDRAG`
  (44), with x and y as for down and up **[S]**. By both headers a drag is "like
  EVT_POINTERMOVE, but has non sensitive zone", and InkView makes one from a
  move that is farther from the place of `EVT_POINTERDOWN` than
  `TOUCHDRAGDEADZONE` allows **[S]**. So both may come for one movement. The Q
  sends at least one of them, since a slide starts there **[T]**. Which one, and
  how often, is **[U]**, so tReader takes both. A second event at the same place
  changes no percent.
- The brightness is `GetFrontlightState`, or 0 if `GetFrontlightEnabled` says 0.
  The warmth is `GetFrontlightColor`. A light whose functions are missing or
  whose value is negative starts no slide.
- Each new percent of brightness goes to `SetFrontlightStateEx` with `temporary`
  1. The last one goes there with 0, which stores it, and then
  `SetFrontlightEnabled` gets 1, or 0 for a brightness of 0.
- Each new percent of warmth goes to `SetFrontlightColor`, which stores it. The
  last one goes there twice.
- Before each of these, the automatic mode of that light is switched off if it
  is on. tReader does not switch it on again, not even after a slide that ends
  where it began.
- The notice has a weak timer of its own, `treader-notice`, beside the one that
  prepares pages.

Still open **[U]**:

1. What do the automatic brightness and warmth do after a slide, and are they
   off in the settings then? With automatic brightness on, slide up and back to
   where the light was, then lock and unlock: tReader stores nothing for such a
   slide, so the light may go to the value that was stored before.
2. On the Era Lite, what does the right edge change, which end is warm, and is
   the value still there after a lock and after a restart?

### The dictionary on PocketBook

A [long press](design.md#the-dictionary) shows a definition in a panel that
tReader draws. Since 2026-12-29 the definition comes from a StarDict dictionary
of the user's, which tReader reads itself from `system/treader/dictionary/`.
The StarDict reader is tested on the Mac, also with the user's dictionary, and
it [works on the Q](history.md#the-dictionary-on-the-q) **[T]**. It works on the
[Era Lite](devices.md#pocketbook-era-lite) too, as the user found on 2026-12-29
**[T]**.

Later that day the same code moved into the engine for the Clara too, where the
folder is `.adds/treader/dictionary/` and no function of Nickel's is called. What
follows about the format and the lookup holds for all devices. The user
[tried it on the Clara](history.md#tried-on-the-clara) that day and found that it
works **[T]**.

**PocketBook's own dictionary** gives tReader nothing, as
[three trials on the Q](history.md#pocketbooks-own-dictionary) showed on
2026-12-29 **[T]**. The dictionary that the firmware downloads is in
`/mnt/secure/dictionaries`, which a program of the user's drive cannot read, and
a file of the user's in `system/dictionaries` is not listed for tReader either.
Kobalt has the same limit and reads StarDict files itself, and the user decided
that day that tReader does the same. tReader's reader is its own code. Only facts
are taken from Kobalt's.

**The StarDict format**, as Kobalt's [`stardict.cpp`][kobalt-stardict] reads it
at commit `d6fd46ae` **[S]**. The format's own
[description][stardict-format], read on 2026-12-29, says the same about `.ifo`,
`.idx`, `.syn` and the order **[S]**. About `.dict.dz` it says only that
`dictzip` writes a gzip file with a table for reading a part of it, so the
layout of that table is from Kobalt's source alone, and the user's file has it.
A dictionary is these files, with the same name before the ending:

- `.ifo`: the first line is `StarDict's dict ifo file`, then come lines of
  `key=value`. tReader needs `wordcount`, `idxfilesize`, `sametypesequence=h`,
  which says that every definition is a piece of HTML, `version` `2.4.2` or
  `3.0.0`, and `idxoffsetbits` absent or `32`. `synwordcount` says that there
  is a `.syn` file.
- `.idx`: the headwords in StarDict's order. Each entry is the headword in
  UTF-8, a zero byte, and two big-endian `u32`: the offset and the size of its
  definition in the uncompressed `.dict`. A headword has at most 255 bytes.
- StarDict's order compares the bytes with the letters of ASCII folded to one
  case, and the bytes as they are when that is equal. Kobalt folds to small
  letters, and so does tReader.
- `.syn`: other forms of the words, in the same order. Each entry is a form, a
  zero byte and one big-endian `u32`: the number of the `.idx` entry that it
  stands for, counted from 0. Several entries may have the same form.
- `.dict.dz`: the definitions, one after the other, in the format of the
  program `dictzip`. It is a gzip file (the bytes 31 and 139, method 8) with
  the flag FEXTRA (4). Its extra field has a part named `RA`, with these as
  little-endian `u16`: its length, the version 1, the length of a chunk before
  compression, the number of chunks, and the compressed size of each chunk. The
  flags FNAME (8) and FCOMMENT (16) each add a text that ends with a zero byte.
  Then the chunks follow each other. Each chunk is raw deflate data that was
  flushed, so it inflates on its own.

**The user's dictionary** is `en-en` of the project
[koreader-dicts][kdicts-releases], release v1.2.0: WordNet 3.0 with the English
Wiktionary, under CC BY-SA 4.0. Its files were surveyed on the Mac on
2026-12-29, which is the source of all of this **[T]**:

- It has 815 066 headwords, none twice, and 1 523 450 entries in `.syn` for
  1 494 986 different forms. Both files are in StarDict's order, with small
  letters for the fold. The longest headword has 115 bytes.
- `.idx` has 16.3 MB, `.syn` 26.4 MB and `.dict.dz` 76.4 MB. The definitions
  are 298.9 MB before compression, in 5126 chunks of 58 315 bytes. A definition
  has 204 bytes in the middle and at most 10 150.
- A chunk has no end of its own. The last chunk is like the others, only
  shorter (57 221 bytes), and the block that ends the stream follows it as two
  bytes, before gzip's checksum and length. Kobalt also reads files whose last
  chunk ends the stream, and so does tReader.
- The only tags are `div`, `span`, `i`, `b` and `br`, the only attribute is
  `style="color:#666666"`, and the entities are `&ldquo;`, `&rdquo;`,
  `&mdash;`, `&quot;`, `&amp;`, `&lt;`, `&gt;` and `&#x27;`.
- An entry starts with a gray `div` that holds the pronunciation. Then comes a
  `div` for each part of speech, with its senses divided by `br`. A sense has a
  gray number, sometimes gray italic labels in brackets, and sometimes bold
  synonyms with a gray dash and the meaning after them. An example is a line of
  its own after its sense: gray, italic, and from `&ldquo;` to `&rdquo;`.
- The text has 32 818 new lines and no other control characters. Those that
  were looked at stand inside examples, such as verse. So a new line is a space
  for tReader, as in HTML, and such an example stays one line.
- All 523 095 examples are lines that tReader's rule for examples leaves out.
- Of the 90 566 gray blocks at the start of an entry, 89 989 are between
  slashes, such as `/wɪə/`. Of the others, 530 are in square brackets and 17
  start with a slash and end with a bracket. tReader's rule for pronunciations
  leaves all these 90 536 out, and no other line of the 1 805 235 in the
  dictionary: no line outside a gray block starts with `/` or `[` and ends
  with `/` or `]`. The 30 gray blocks that stay have no sign at their end.
- 69 480 forms in `.syn` are headwords too, such as "was", "were", "feet",
  "men", "ran", "went" and "said". Their own entry is often a rare sense, and
  not the past of "run". So tReader takes the own entry and the headwords that
  `.syn` names, "ran" and "run".
- `.syn` also names rare and dialect words, in StarDict's order: for "ran" it
  names "rin" and "run", for "went" it names "gan", "go", "ween" and "wend",
  and for "house" it names "housefire", "housekey" and "houss".
- A common word has a long definition, and these rare words have short ones:
  "run" has 5509 bytes, "rin" 774 and "ran" 189, and "go" has 4642 bytes
  against 1586 for "ween". So of the headwords that only `.syn` names, tReader
  shows those with the longest definitions first.
- `.syn` also links spelling variants and dialect words, such as "with" to
  "withe" and "car" to "cat", and some have a longer definition than the
  touched word. So the touched word's own entries come first, whatever their
  length.
- At most 54 entries of `.syn` have the same form, those of "a.", and 55 when
  the letters of ASCII are folded. 124 forms have more than 8 entries, and 2
  have more than 32, "a." and "AA".
- 18 243 headwords with a capital first letter have a twin in small letters,
  such as "Weir", "Rose" and "Will", which are names. So tReader asks for the
  small letters too: at the start of a sentence "Rose" shows "rose", "Rose" and
  "rise".

**What tReader does** (`engine/src/dictionary/stardict.rs` for the files,
`engine/src/dictionary.rs` for the forms and the text).

- The dictionary is the first `.ifo` file, by path, in
  `system/treader/dictionary/` or in a folder directly inside it. Names that
  start with a dot are skipped. On 2026-12-29 the dictionary was copied from
  the Mac to the Q with `cp -X`, and a file `._<name>` appeared beside each
  file and beside the folder, as the listing of the drive showed **[T]**.
  `._en-en.ifo` comes before `en-en.ifo`. No build had read the folder yet.
- It is opened at the first long press of a session and stays open until the
  book closes. A dictionary that is not there, or not as described above,
  gives the panel "No dictionary." with a reason that names the file, such as
  `en-en.ifo: sametypesequence is "m", and tReader reads only h`. So does a
  read error in a lookup. tReader repairs nothing.
- Binary search needs the place of entry number n, which the files do not
  give. So at the first use tReader writes two side files beside the
  dictionary, `<name>.idx.treader` and `<name>.syn.treader`: the offset of each
  entry and of the end of the index, each as a big-endian `u32`. It reads the
  index as a stream, writes to a name that ends in `.new`, syncs that file to
  the drive and renames it, so a side file that is there is whole. A side file
  is written again when it does not have one number more than the `.ifo` counts,
  or its last number is not the size of the index, as after a new edition of the
  dictionary. The end is in it since 2026-12-31, so older side files are written
  again once. Kobalt keeps such files too, as `.kobalt` **[S]**.
- In the same pass tReader checks the index. An index whose count differs from
  the `.ifo`, or whose words are not in StarDict's order, is a reason that
  names the file, such as `en-en.idx: entry 7 is not in StarDict's order`. A
  search in such an index would not find words that are there. It gets no
  side file: what was written under the name with `.new` is removed, as after
  any write that fails.
- The devices have little memory, so nothing holds a whole file or side file.
  Each step of a search reads one offset and at most 264 bytes of an entry, and
  a definition inflates only the chunks that hold it.
- `miniz_oxide` gets room for one byte more than a chunk has. With room for
  exactly a chunk it stops when the room is full, before it has read the
  chunk's end. With the byte it says that it wants more input when the chunk is
  used up, which is the good end if the output has the chunk's length. Kobalt
  gives zlib the same byte.
- For one form of a word: the headword with exactly these bytes, and the
  headwords that the entries of `.syn` with exactly these bytes name. If there
  is neither, the same two with the letters of ASCII folded, where headwords
  that differ only in case, such as "Polish" and "polish", are both found. At
  most 64 entries with the same word are read from an index, which is more
  than any form has in the user's dictionary.
- For a touched word (`dictionary::forms`, the one place for the forms, and
  `dictionary::ask`): the word in small letters, by Unicode, and as it stands,
  if that differs. Both go to `StarDict::look_up` together. The word comes from
  `Layout::word`, which has already made the apostrophe U+2019 straight and
  removed soft hyphens. For both forms, `forms` writes joined letters and
  letters with an accent that stands apart as a dictionary spells them
  ([rule 1](design.md#the-dictionary)).
- Of the headwords that these forms give, each once,
  `StarDict::look_up` returns three. First come the forms' own headwords,
  those that a search in `.idx` gave for one of them, then those that only
  `.syn` names. In each group the longest definition comes first, because a
  common word has a long definition in this dictionary and the rare words that
  share a form with it have short ones. So "Aids" shows its own "aids", and
  then "aid" and "AIDS", which `.syn` names. The length is the size in the
  `.idx` entry, so only these three are inflated. Those of the same group and
  size keep the order in which they were found.
  [The design](design.md#the-dictionary) has who chose these rules, and what is
  left out of a definition. This order works
  [on the Q](history.md#the-dictionary-on-the-q) and
  [on the Clara](history.md#tried-on-the-clara) **[T]**. On the
  [Era Lite](devices.md#pocketbook-era-lite) the user found that the dictionary
  works well, without a word on the order **[T]**.
- A definition of more than 64 KiB, or outside the chunks, is taken as damage.
  The longest one in the user's dictionary has 10 150 bytes, and a much larger
  one that is full of `<` or `&` would take seconds to turn into the text of
  the panel.
- [On the Mac](measurements.md#the-dictionary-on-the-mac-2026-12-29), with the
  user's dictionary, writing both side files takes 115 ms, and a lookup after
  that 0.14 to 0.45 ms **[T]**. On the Q the user found the first long press,
  which writes the side files, and the ones after it quick. Nobody measured
  them there.
- On a PocketBook the hold has a weak timer of its own, `treader-hold`, and the
  device is held awake while it runs. The lookup runs inside the handling of
  that timer. On the Clara it runs inside that of the plugin's timer.

Not tried on a PocketBook: a word that no dictionary has, a damaged dictionary,
and the time in numbers. [History](history.md#the-dictionary-on-the-q) has the
trials on the Q and steps that can be used again.

### Progress in the library

It is in SQLite, `/mnt/ext1/system/explorer-3/explorer-3.db`, which has a
write-ahead log. Both of the user's readers have schema version 39 **[D]**.
InkView has no call that reports a position or percent to the library **[S]**. A
read flag, `SetReadMarker`, was named while the reader was planned, but neither
kit's headers declare it and neither `libinkview.so` exports it **[S]**, so
nothing has tried it.

| Column of `books_settings` | What Kobalt writes                                                           |
| -------------------------- | ---------------------------------------------------------------------------- |
| `cpage`                    | The page, counted from 0                                                     |
| `npage`                    | All pages                                                                    |
| `completed`                | 1 if finished                                                                |
| `completed_ts`             | The time, when `completed` changes. A firmware trigger may write it, **[P]** |
| `opentime`                 | The time, which is when the book was last read                               |
| `position`                 | `pbr:/webkit?##epubcfi(...)`, only if exact and changed                      |
| `position_ts`              | The time, only when `position` changes                                       |

- The three times are Unix seconds ([home_progress.cpp][home]) **[S]**.
- A public source for this table on the Era Lite is the
  [plugin of one author][pbposition], who reports it with firmware 6.11
  **[P]**.
- The row is found through `files`, joined to `folders` on `folder_id` and
  `storageid`, by folder and file name. The profile is that of
  `GetCurrentProfile()`, else `default`, by name in `profiles`. The row of
  `books_settings` has `bookid` = `files.book_id` and `profileid`, which are also
  the keys of an insert's conflict. A book that the library has not listed has no
  row in `files` ([home_progress.cpp][home]) **[S]**.
- Kobalt writes with `BEGIN IMMEDIATE`, a timeout of 750 ms and an insert that
  updates on conflict, never `REPLACE`, and gives up if the row changed since it
  read it ([home_progress.cpp][home]) **[S]**.
- Then it sends `EVT_FSCHANGED` to the library, `bookshelf.app`, so that Home
  redraws ([main.cpp][main]) **[S]**.
- A tap on a cover can change `opentime` before the program has the screen, and
  a rescanned book can get a new id **[S]**.
- A forum report has PocketBook's own reader at `cpage = npage` at the end
  **[P]**. What it writes at the start and end is **[U]**.
- SQLite itself: the [kit](#building) has no library. The firmware probably has
  one: an older SDK [contains it][pb-sqlite] and the firmware has an `sqlite3` program
  ([report][pb-sqlite-program]) **[P]**. On the Q and the Era Lite,
  `libsqlite3.so.0` loads for tReader, as the
  [trials](history.md#progress-in-pocketbooks-library) of 2026-12-29 show
  **[T]**. That Kobalt writes progress shows nothing about it, because Kobalt's
  Qt 6 driver has its own SQLite 3.49.1 inside **[S]**.

**The Q's database.** Read on the Mac on 2026-12-29, from a copy of the file and
its `-wal` file taken over USB **[S]**:

- The table `version` has 39, `PRAGMA user_version` is 0, and the journal mode
  is `wal`. There is one profile, number 1, `default`, and one storage, number
  1, `InternalStorage`.
- `folders.name` is the full path of the folder as the device has it, such as
  `/mnt/ext1/Books`, and `files.filename` is the name of the file. All files
  have a `book_id`. `books_settings` has 12 rows, with the primary key
  `(bookid, profileid)`.
- Two triggers write the real time into `completed_ts`: one after every insert,
  and one after an update that changes `completed` from one value to another, but
  not from NULL.
- What PocketBook's reader left: a book in the middle has `cpage` 33 of `npage`
  747 and a `position` that starts with `pbr:/webkit?##epubcfi(`. A finished one
  has 721 of 721 and `completed` 1. One at its start has `cpage` 1 of 230,
  another 0 of 2,204. A row that no reader wrote has NULL in `cpage`, `npage` and
  `completed`.
- The row of the book that the user had read in tReader that day still had the
  values of PocketBook's reader, and an `opentime` from before tReader's
  sessions. So the library had not set `opentime` when it started tReader.

**What tReader writes.** Built on 2026-12-29 and tested on the Mac with this
schema **[T]**. The
[design](design.md#pocketbook) has the values and the reasons. tReader
finds the row as Kobalt does and writes it at a lock, at Home, at USB and at
each other save, if a page was drawn since the last time. It opens the database
for each write and closes it again. Then it sends `EVT_FSCHANGED` (73) to
the task that `FindTaskByAppName` gives for `/ebrmain/bin/bookshelf.app`. Both
kits declare the two functions **[S]**. The insert that updates on conflict
needs SQLite 3.24 or later.

On 2026-12-29 the user saw the new progress in the library of the Q and of the
Era Lite **[T]**. So on both readers `libsqlite3.so.0` loads and tReader's user
may write the database. We conclude that it is 3.24 or later, since the insert
needs that. Nobody read the version. Not reported on either: whether the library
changes at once, whether a lock takes longer, a finished book, a book that the
library does not list, and a sync with Calibre. Whether the library needs the
`EVT_FSCHANGED` to show the progress is not known.
[History](history.md#progress-in-pocketbooks-library) has the trials and the
steps for what is left.

## Calibre

The user reads progress from the stock databases into Calibre columns, with
Kobo Utilities and PocketBook Utilities. So tReader must write its progress to
those databases. On the Kobo it [does](#reading-progress), except for the
position. On the PocketBooks it [does too](#progress-in-the-library), also
without the position, and a sync with Calibre is not tried there.
[Kobo Utilities][kobo-utilities] stores the position, percent read and last read
time, and on 2026-12-28 it read the last two
correctly for the user **[C]**.

The user's PocketBook plugin is [PocketBook Utilities][pb-utilities] 0.0.7
by Mattie112, set to sync progress, last read and position **[D]**. From its
source, read on 2026-12-28 **[S]**:

- It reads `cpage`, `npage`, `opentime`, `position`, `position_ts`, `completed`,
  `completed_ts`, `favorite` and `favorite_ts` of `books_settings`.
- Progress is `min(100, 100 * cpage / npage)`, and empty if `npage` is 0.
- If both sides changed, `position_ts` decides who wins for the progress and the
  position together, and `opentime` for last read. Times within 90 s of each
  other count as equally new.
- The position syncs both ways.
- It takes the profile that `system/profiles/.current.lnk` names, else the only
  one, else number 1. tReader asks `GetCurrentProfile()`, so the two could
  differ.
- It finds books through the tables `files`, `folders` and `books_impl`.

Its README also warns that pulling the cable without an eject can lose what was
written over USB, because the firmware then saves its own copy of the database
over it **[P]**. It names no source, and nobody here has checked it.

## Open questions

Only a device can answer these.

1. Answered on 2026-12-28: the [plugin](#the-plugin) loads and works inside
   Nickel on the Clara.
2. Answered on 2026-12-29: InkView works on the Q's [firmware 7.0][q-manual],
   since the reader runs there **[T]**. KOReader's hard-float build loads it on
   7.0.284 too, by [one owner][q-koreader] **[P]**. The hard-float InkView of
   kobuild is from SDK 6.12 by its NOTICE.
3. Does the Q suspend while our thread is busy? See
   [section 6 of the design](design.md#6-battery). Partly answered on
   2026-12-28: InkView suspends inside its event call after about 2 s without
   input, also with work queued ([InkView](#inkview)). Our own case is not
   known.
4. Answered on 2026-12-28: the user says a book opens
   [instantly](history.md#tried-on-the-clara), and three with large covers in under 1 s.
   No time from tap to page was ever measured.

For the PocketBooks, as of 2026-12-29:

- Does PocketBook's own light control close the book, and what are its events
  and the key lock then?
- Which events come, in which order, at a lock and an unlock, at Home and at
  USB, and is a line written at USB kept?
- What do a second start and the way back to a running tReader do?
- After "Open with", does a tap on the same book open tReader?
- What does each of the Q's four page buttons do, and does one press turn one page
  of a book? In a definition, page buttons work.
- On the Era Lite, which page button goes forward, what does the right edge
  change (which end is warm), and which firmware version does it have?
- Does the device suspend as it should, what does a weak timer do then, and how
  long does it sleep?
- After a turn by 180 degrees, is the page still right, since `EVT_REPAINT` is
  ignored?
- What are the framebuffer's depth and bytes per line, and the DPI that InkView
  reports?
- How long do opening, drawing, copying and updating a page take, and the first
  long press?
- Do the update calls keep the registers d8 to d15?
- Does `SoftUpdate` look cleaner than `PartialUpdate`?
- What do the automatic [light](#the-light-on-pocketbook) modes do after a
  slide?
- When does the library show tReader's [progress](#progress-in-the-library),
  and does a Calibre sync show it and leave the position?
- Can the launcher start PocketBook's reader for a book that tReader cannot
  open? This is not built.
- What does the next firmware update keep of the launchers and the
  `extensions.cfg` rows?

[kobalt]: https://github.com/nicoverbruggen/kobalt/tree/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc
[licence]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/LICENSE
[readme]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/README.md
[package]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/cmake/kobo/package.cmake
[hooks]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/nickel-qt5/hooks.cpp
[controller]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/nickel-qt5/reader_controller.cpp
[opening]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/reader/opening.md
[sync]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/sync-data.md
[progress]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/nickel-qt5/native_progress.cpp
[nh]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/cmake/kobo/toolchains/nickelhook-qt6/nh.c
[power]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/power-mechanisms.md
[firmware]: https://ereaderfiles.kobo.com/firmwares/kobo14/Oct2026/kobo-update-4.46.23852.zip
[qimagereader]: https://github.com/qt/qtbase/blob/v5.2.1/src/gui/image/qimagereader.cpp
[qloader]: https://github.com/qt/qtbase/blob/v5.2.1/src/corelib/plugin/qfactoryloader.cpp
[nh-mk]: https://github.com/pgaskin/NickelHook/blob/bcd90ba94d90d22562fb64ef2920ed3323c1dae5/NickelHook.mk
[nh-c]: https://github.com/pgaskin/NickelHook/blob/bcd90ba94d90d22562fb64ef2920ed3323c1dae5/nh.c
[kobo-ota]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/reader/kobo-ota.md
[book-path]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/common/local_book_path.h
[views]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/nickel-views.md
[refresh]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/src/hosts/kobo/nickel-qt5/refresh.cpp
[kobalt-install]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/installation.md
[assoc]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/associations.cpp
[launcher]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/kobalt.app
[input]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/qpa/input.cpp
[qpa]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/qpa/pocketbook.cpp
[home]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/home_progress.cpp
[main]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/main.cpp
[checks]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/doc/validation/pocketbook.md
[pb-package]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/cmake/pocketbook/package.cmake
[libinkview-building]: https://github.com/ssttevee/libinkview/blob/trunk/docs/building.md
[pb-handlers]: https://www.mobileread.com/forums/showthread.php?t=364421
[inkpad-report]: https://www.redguard.ch/blog/2025/03/04/security-advisory-pocketbook-inkpad-color-3/
[koreader-update]: https://github.com/koreader/koreader/issues/12143
[koreader-stack]: https://github.com/koreader/koreader/issues/15720
[koreader-rows]: https://github.com/koreader/koreader/pull/8729
[koreader-log-pb]: https://github.com/koreader/koreader/issues/14474
[koreader-6545]: https://github.com/koreader/koreader/issues/6545
[koreader-9493]: https://github.com/koreader/koreader/issues/9493
[koreader-3561]: https://github.com/koreader/koreader/issues/3561
[koreader-input]: https://github.com/koreader/koreader-base/blob/master/ffi/input_pocketbook.lua
[koreader-fb]: https://github.com/koreader/koreader-base/blob/master/ffi/framebuffer_pocketbook.lua
[q-koreader]: https://blog.midshipman.org/21-2026-12-12-koreader-on-pocketbook-q-pb5084
[pb-sqlite]: https://www.mobileread.com/forums/showthread.php?t=266457
[pb-sqlite-program]: https://yous.dev/blog/ai-agent-inside-an-e-ink-reader
[kobuild]: https://github.com/nicoverbruggen/kobuild/releases/tag/v1.0.0-rc
[notice]: https://github.com/nicoverbruggen/kobuild/blob/5e8904a3e7db260b8ba96949491fea70702308a0/NOTICE
[q-report]: https://blog.midshipman.org/30-2026-12-13-pocketbook-q-hardware-tour
[q-manual]: https://support.pocketbook-int.com/fw/5084/u/7.0.284/manual/User_Manual_Q_EN.pdf
[kobo-utilities]: https://www.mobileread.com/forums/showthread.php?t=366110
[pb-utilities]: https://github.com/Mattie112/PocketBookUtilities/tree/84255adbc241a4ec8ecc73b37e6255407a250f0a
[fbink-mtk]: https://github.com/NiLuJe/FBInk/blob/master/eink/mtk-kobo.h
[koreader-mxcfb]: https://github.com/koreader/koreader-base/blob/master/ffi/framebuffer_mxcfb.lua
[pb-extensions]: https://www.mobileread.com/forums/showthread.php?t=256204
[better-stats]: https://github.com/nikljuel/better-stats
[pb-config]: https://wiki.mobileread.com/wiki/Pocketbook_Configuration
[pb-strips]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/qpa/strip_sweep.h
[pb-services]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/services.cpp
[pb-light]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/frontlight.cpp
[pb-dictionaries]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/doc/reader/dictionaries.md
[kobalt-stardict]: https://github.com/nicoverbruggen/kobalt/blob/d6fd46ae/src/dictionaries/stardict.cpp
[stardict-format]: https://github.com/huzheng001/stardict-3/blob/master/dict/doc/StarDictFileFormat
[kdicts-releases]: https://github.com/DanielGregorini/koreader-dicts/releases
[pbposition]: https://github.com/glaucon1984/pbposition.koplugin
[kobalt-light]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/kobo/nickel-qt5/native_light.cpp
[kobalt-gesture]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/ui/input/brightness_gesture.h
[kobalt-controller]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/app/reader/light/light_gesture_controller.cpp
[kobalt-page]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/app/reader/views/reading_page.cpp
[sickel]: https://www.mobileread.com/forums/showpost.php?p=3565316&postcount=45
[koreader-device]: https://github.com/koreader/koreader/blob/4ca73dc234f515131825af058e4d2ec02cb4cae3/frontend/device/kobo/device.lua
[nickelmenu-cc]: https://github.com/pgaskin/NickelMenu/blob/bc799ebe95a413a4857aa97a88e2b16557e6427f/src/action_cc.cc
[kobo-reading]: https://help.kobo.com/hc/en-us/articles/360017640153-Kobo-eReader-basics-Reading-eBooks
[nickelhook]: https://github.com/pgaskin/NickelHook/tree/bcd90ba94d90d22562fb64ef2920ed3323c1dae5
[nickelmenu]: https://github.com/pgaskin/NickelMenu/tree/bc799ebe95a413a4857aa97a88e2b16557e6427f
[koreader]: https://github.com/koreader/koreader/tree/4ca73dc234f515131825af058e4d2ec02cb4cae3
