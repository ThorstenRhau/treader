# Devices

The Clara facts were read on the device on 2026-12-27 unless noted. The
PocketBook facts in the table come from the official firmware files, not from
the devices, except the screens, which come from the manuals
([the PocketBooks](#the-pocketbooks)), and the cores, their frequencies, the
kernels and the memory, which were read on the devices on 2026-12-30, during
[the baseline of v0.2.0](measurements.md#the-devices-during-the-runs).

|                 | Kobo Clara BW                   | PocketBook Era Lite         | PocketBook Q                     |
| --------------- | ------------------------------- | --------------------------- | -------------------------------- |
| Processor       | One Cortex-A53, 1 GHz           | B288, two Cortex-A7, 1 GHz  | RK3566, four Cortex-A55, 1.8 GHz |
| Memory          | 437 MiB                         | 1,000 MiB                   | 935 MiB                          |
| Userland        | 32-bit hard-float               | 32-bit soft-float           | 32-bit hard-float                |
| Kernel          | 4.9.77                          | 3.10.65                     | 5.10.226                         |
| glibc           | 2.19                            | 2.41                        | 2.41                             |
| Screen (pixels) | 1072x1448                       | 1264x1680                   | 788x1576                         |
| Rust target     | `armv7-unknown-linux-gnueabihf` | `arm-unknown-linux-gnueabi` | `armv7-unknown-linux-gnueabihf`  |
| `target-cpu`    | `cortex-a53`                    | `cortex-a7`                 | `cortex-a55`                     |

`scripts/build-arm` builds for all three. Both Rust targets are installed on the
Mac.

## Kobo Clara BW

- Model P365, device id ending in 395, firmware 4.46.23852.
- CPU part 0xd03, with NEON and VFPv4. The governor is `interactive`.
- 437 MiB of memory, about 280 MiB of it available beside Nickel, Kobo's own
  reader software. On 2026-12-30, 53 seconds after a start and with no book
  open, 326 MiB were available, and Nickel with the plugin held 108 MiB.
- One core is present and online, at 600 to 1,000 MHz, read on 2026-12-30.
- The battery's folder under `/sys/class/power_supply` gives the percent, the
  status, the charge and the current.
- The glibc version comes from the firmware file. Its libc file is named
  2.11.1, which is misleading.
- On the user's Clara on 2026-12-28, `.kobo/dict/` held one file,
  `dicthtml.zip` (Kobo's English dictionary, 13 MB), and `.kobo/custom-dict/`
  was empty. In that file, `words` and `prefix_exceptions` are Marisa tries,
  and the `.html` entries are encrypted.

Seen by the user on 2026-12-28:

- The loader accepts both libraries of the plugin, and the file system that
  holds `/usr/local` had 719 MB free.
- After a power off with a book open, here in tReader, the Clara opens that book
  by itself when it starts.
- A full-page illustration in tReader looks good on the panel.

Seen on 2026-12-28 while working with the drive from the Mac: ejecting it fails
while the Mac's screen is locked. `diskutil eject` then names `loginwindow` as
the process that refuses. A loop that tried every 30 seconds, and never forced,
ejected the drive on its third try, once the Mac was unlocked. Ejecting
sometimes also fails once for no visible reason, and then a second try a few
seconds later works.

### Installing from the Mac

With the Clara connected over USB, and only when the user says so:

1. `cp -X KoboRoot.tgz /Volumes/KOBOeReader/.kobo/`
2. Compare the copy with the package byte for byte, with `cmp`.
3. Delete `.kobo/._KoboRoot.tgz` if macOS made one. Seen on the mounted drive on
   2026-12-28: `cp -X` from a file with macOS attributes
   (`com.apple.provenance`) still left one. The Clara ignored it in one install.
4. `diskutil eject /Volumes/KOBOeReader`, never forced. It fails
   [while the Mac's screen is locked](#kobo-clara-bw).

The Clara takes the file in after the eject: after the first install on
2026-12-29 it was gone from `.kobo/` at the next connection, and the second
install that day showed in [what the user then saw](#treader-on-the-clara).

### tReader on the Clara

- On 2026-12-28, the package built from commit `2606ae3` was copied to the Clara
  from the Mac, and the drive was ejected.
- On 2026-12-29, a package built from commit `c96e320` was installed.
- Later on 2026-12-29, a package built from commit `33c5ac6`, which has the
  changes of `c96e320` too, was copied to the Clara, compared byte for byte, and
  the drive was ejected. The same day the user reported that underlines work,
  and that a tap opens the menu only in the upper half of the screen. So both
  work on the device **[T]**. Not reported, and so still
  untried: the light slide that starts after 200 px, opening quotes that no
  longer hang into the left margin, also in left-aligned headings, lines through
  text, the new count of each book's pages after the update, and that a tap on a
  link or a note in the lower half still works. What else to try is in the lists
  "To try on the Clara" of the
  [trial lists](trials.md#to-try-on-the-clara).
- After that on 2026-12-29 the package of commit `98dfd48` was installed, with
  the user's StarDict dictionary in `.adds/treader/dictionary/en-en/`, and then
  the package of commit `c39031e`. The user found that both
  [work](history.md#tried-on-the-clara).
- On 2026-12-30 the package of the tag `v0.2.0` (commit `3487e24`) was copied to
  the Clara, with a matching checksum, and the drive was ejected. `broken.epub`
  was not copied. The user found that all that is new in it
  [works](history.md#tried-on-the-clara).
- Later on 2026-12-30 a package with the
  [firmware check](integration.md#firmware-version) was installed, and the user
  found that it works as before. The drive then had no `last-error.log` and no
  `tReader_*.log`. After that the package of the tag `v0.3.0` was copied, with
  matching bytes, `.kobo/._KoboRoot.tgz` was deleted and the drive was ejected
  **[T]**. `broken.epub` was not copied either time. What the user saw of
  `v0.3.0` itself was not reported.
- On 2026-12-31 the package of the tag `v0.3.1` was copied, with matching bytes,
  and the drive was ejected **[T]**. `broken.epub` was not copied. The drive had
  no `last-error.log` before that. The user found that `v0.3.1` works. The drive
  was not read afterwards.
- Later on 2026-12-31 the package of the tag `v0.3.2` was copied, with matching
  bytes, and the drive was ejected **[T]**. `broken.epub` was not copied. The
  drive had no `last-error.log` and no `._KoboRoot.tgz`. The user found that
  the Clara restarted, that the Layout tab shows `v0.3.2` and that a book opens
  at its place. The drive was not read afterwards.
- Later still on 2026-12-31 the package of the tag `v0.3.3` was copied, with
  matching bytes, and the drive was ejected **[T]**. `broken.epub` was not
  copied. The drive had no `last-error.log`. It had `.kobo/._KoboRoot.tgz`,
  which by its date the copy of `v0.3.2` had left, and that update worked all
  the same. It was deleted before the copy, and the new one after it. While the
  drive was connected, macOS also made `.kobo/._KoboReader.sqlite`, which holds
  only the attribute `com.apple.provenance`. The database itself was not
  changed, and the file was left there. The user found that `v0.3.3` works. The
  drive was not read afterwards.
- On 2027-01-01 the package of the tag `v0.4.0` was copied, with matching bytes,
  and the drive was ejected **[T]**. `broken.epub` was not copied. The drive had
  no `last-error.log`, and the new `.kobo/._KoboRoot.tgz` was deleted. The
  release on GitHub was made before any trial, as the user asked. The same day
  the user found that `v0.4.0` works well, with its
  [new touch rules](trials.md#swipes-and-the-menu-to-try). The drive was not
  read afterwards.
- Later on 2027-01-01 a trial build with a log of the touches ran there, for the
  [long press after a pause](#touch). Then the package of the release `v0.4.0`
  was copied again, with matching bytes, the log and `.kobo/._KoboRoot.tgz` were
  deleted, and the drive was ejected **[T]**.
- After a clean-up of the drive on 2026-12-28, `.adds/treader`
  held exactly `enabled`, `places`, `settings.txt`, `bookmarks`, `book-fonts`
  and the folder `cache`, and `last-error.log` comes only after an error. The
  benchmark programs, the measuring script (`kobo/package/measure.sh`), the
  snapshot program and all three NickelMenu entries of tReader were removed.
  Seen by listing the mounted drive on the Mac.

### Other plugins

Seen in `.adds/nickel-mod-manager/state.json` on the mounted drive on
2026-12-28: NickelModManager lists the libraries it knows, each with a hash and
whether it is enabled. It listed `libtreader.so` as enabled, and Kobalt's
`libkobalt.so` as disabled, with a note that it may not work with this firmware.
tReader [loads beside NickelModManager](history.md#tried-on-the-clara), and
installs through `KoboRoot.tgz` worked with the manager there. The system
partition is not visible over USB, so the Mac cannot show which libraries are in
`/usr/local/Kobo/imageformats`. Removing tReader with the manager is not tried.

After Kobalt had removed itself on 2026-12-28, its folder `.adds/kobalt`, 176 MB,
was still on the mounted drive. Its [installation guide][kobalt-removal] says
that the data stays until the folder is deleted.

### Loader problem

A Rust program can die with a segmentation fault before `main`. The loader in
the firmware reads `.rel.dyn` and `.rel.plt` as one table when it binds a
program or library at load time, but the linker places `.ARM.exidx` between
them. [kobuild](https://github.com/nicoverbruggen/kobuild) documents the same
problem.

Two fixes ran on the device on 2026-12-27:

1. A linker script that puts `.rel.plt` right after `.rel.dyn`, passed with
   `-C link-arg=-Wl,-T,<file>`:

   ```text
   SECTIONS { .rel.plt : { *(.rel.plt) } } INSERT AFTER .rel.dyn;
   ```

2. Lazy binding, with `-C relro-level=off -C link-arg=-Wl,-z,lazy`.

We use the linker script, as `scripts/clara.ld`, and `scripts/build-arm` passes
it on. A plugin inside Nickel may be bound at load time whatever its own flags
say, so lazy binding is not safe there.

### Running a program

NickelMenu starts it. Put a file in `.adds/nm/` with this line:

```text
menu_item :main :<label> :cmd_spawn :/bin/sh /mnt/onboard/.adds/<folder>/<script>.sh
```

The script must send its own output to a file.

### Panel

A test program drew on the panel on 2026-12-27, at 24 °C, while Nickel was
running.

- `/dev/fb0` has the driver `hwtcon`: 1072x1448 pixels of 32 bits, 4288 bytes
  per line, rotation 3. Red, green and blue are the first three bytes of a
  pixel, and the fourth is 255.
- The numbers and structures of the driver's requests are in
  `include/linux/hwtcon_ioctl_cmd.h`, in the kernel source that Kobo publishes.
- A separate program can draw while Nickel runs. Nickel drew over it once: its
  clock at the top, 448x34 pixels at 57,63, right after the device woke. With
  the prototype, which draws its page again 1.5 s after each wake, the user saw
  the clock cover the top line now and then (2026-12-27).
- Copying a page to the framebuffer takes 5 to 20 ms. Reading it back takes
  about 0.2 s.
- A GLR16 update takes 0.34 to 0.36 s until the ink is done, equally fast in
  partial and full mode. A full GC16 update takes 0.41 s. The driver has read
  the pixels after 65 to 92 ms.
- The device slept 84 s of the 115 s that the test took. The page stayed
  visible, and the program went on afterwards. It slept only in the pauses
  without drawing, not while the program drew every two seconds.

`prototype` also turned pages on the panel until 2026-12-28, when its `turns`
command was removed. The command last was in commit `b0db040`. The rest of
`prototype`, with its code for the panel and the touch panel, was removed on
2026-12-29 and is in Git history at commit `eb45173`.

### Touch

Read in public sources on 2026-12-27, and tried with the prototype the same day
as far as it uses them. It read `cyttsp5_mt` with these largest places from
`/dev/input/event1`, and the user turned pages, changed passages and ended the
program by touch, so the axes and the report format below hold. It does not
read `BTN_TOUCH`, and nobody checked that Nickel sees no touches meanwhile.

- The touch panel is named `cyttsp5_mt`. Its X axis goes from 0 to 1447 and its
  Y axis from 0 to 1071. This is known for the P365 too
  ([Cobalt][cobalt-devices]).
- Its X axis runs along the height of the screen and its Y axis from right to
  left, so a touch is at `x = 1071 - Y`, `y = X`
  ([Cobalt][cobalt-profile], and the defaults in
  [KOReader's device list][koreader-device]).
- Each report has `ABS_MT_TRACKING_ID`, `ABS_MT_POSITION_X` and
  `ABS_MT_POSITION_Y` for each finger, then `SYN_MT_REPORT`, and `SYN_REPORT` at
  the end. A [log][koreader-log] from a Clara Colour, which has the same touch
  panel, shows this.
- A finger that has left is missing from the next report. After the last one
  comes a report without fingers, and only then does `BTN_TOUCH` become 0. This
  is from `cyttsp5_mt_common.c` and `cyttsp5_mta.c` in Kobo's published kernel
  source.
- `EVIOCGRAB` gives all events to one program. The kernel ends that when the
  program ends.

Nickel lets the device sleep by itself, by writing to `/sys/power/state`, no
sooner than three seconds after the last change on the screen
([Kobalt][kobalt-power]). A program cannot prevent it with a wake lock
([Cobalt][cobalt-devices]). A touch wakes the device from this sleep.

In the logs of the prototype from 2026-12-27, a line "awake
again after ... of sleep" appears each time the wall clock jumps. It does after
a wake, and also when a program sets it. The line appears 93 times:

- 92 times after "0.0 s", 43 in the reading log and 49 in the benchmark log.
  This can be the device going to sleep and waking at once, or a program
  setting the clock. The logs cannot tell which. The lines came about every
  4 s when nothing happened, and also during the 100 page turns of the
  benchmark, where the device slept 0.0 s in all.
- Once after 36.0 s, in a pause in reading. The first touch ended 0.2 s later,
  so we conclude that a touch woke it.

**A long press that wakes the Clara counts as a tap.** Found on 2027-01-01 on the
user's P365 **[T]**. After a pause of about a minute, a trial build logged the
release of a resting finger 103 to 120 ms after it came down, in three of three
long presses, while the finger stayed on the screen. No other touch followed
from it. So no [long press](design.md#the-dictionary) of 350 ms can happen.
Swipes after a sleep came through, and so did long presses while the Clara was
awake. Kobo's own reader does the same: it opened its menu. A
[report][p365-hold] tells of the same fault on two P365, and that owners of an
N365 did not find it **[P]**. What sends the release is not known. Keeping Nickel
from sleeping during the press did not help, because it did not try to. The user
decided not to work around it: tap once in the lower part of the page, then hold.

A touch does not wake it from the sleep with the sleep screen. For that one,
`/sys/power/state-extended` is set to 1 first
([KOReader][koreader-device]), and then `cyttsp5_core_suspend` in Kobo's
published kernel source (`drivers/input/touchscreen/cyttsp5/cyttsp5_core.c`)
turns off waking by touch. Only the power button helps. While a program holds
the touch panel, Nickel sees no touches, so its setting for automatic sleep can
run out and start this sleep. That last sentence is a conclusion.

### Sleep during a long program

On 2026-12-28 the user saw the sleep screen once during a run of the benchmark,
which took at most 9 minutes and held the touch panel. The power button woke
the device and the run went on. Messages on the screen keep Nickel from the
short sleep above, but not from this one. We conclude that the automatic sleep
ran out, because it shows the sleep screen and nobody touched the device for
minutes. The logs do not show it, and the setting was not looked up. For a long
run, a longer time in Kobo's setting for automatic sleep should avoid it, which
is not tried.

On 2026-12-30 a run of 15 minutes with the messages, for
[the baseline of v0.2.0](device-benchmark.md), did not sleep, by its clocks.
The user had been asked to set the automatic sleep to 30 minutes or more
first. Whether that was done is not recorded.

Because of the short sleep, the benchmark on the Clara showed what `bench` does
on the screen, with `prototype`. That code was removed on 2026-12-29 and is in
Git history at commit `eb45173`. Measured on 2026-12-27: while a test program
ran, the Clara [slept only in the pauses without drawing](#panel). Read in the sources
above: a touch wakes this sleep, and a program cannot prevent it with a wake
lock. We conclude that without the messages a run of `bench` would stall,
because it stands still while the Clara sleeps and would go on only for a few
seconds after each touch. A run without messages was not tried.

[kobalt-removal]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/doc/installation.md
[cobalt-devices]: https://github.com/BandarLabs/Cobalt/blob/0f54a59b93f5fa32d517bb6694cbb3584cd086c8/docs/DEVICES.md
[cobalt-profile]: https://github.com/BandarLabs/Cobalt/blob/0f54a59b93f5fa32d517bb6694cbb3584cd086c8/crates/kobo-profile/src/lib.rs
[koreader-device]: https://github.com/koreader/koreader/blob/4ca73dc234f515131825af058e4d2ec02cb4cae3/frontend/device/kobo/device.lua
[koreader-log]: https://github.com/koreader/koreader/issues/11731
[p365-hold]: https://www.mobileread.com/forums/showthread.php?nojs=1&p=4567205
[kobalt-power]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/doc/power-mechanisms.md

## The PocketBooks

tReader has run on the Q and on the
[Era Lite](#pocketbook-era-lite) since 2026-12-29. On the Q
it was installed without running the probe, which was removed on 2026-12-29
without having run on either reader. It started, and the three sessions
in its `trial.log` ended with exit 0, one of them with time asleep. The setup
script made it the default for EPUB. Which of the two programs that the package
then had ran in those sessions is not known
([what is known since](#the-executable-stack)), and the rest of the trial is not
known either. Later that day the build of commit
`efe9120` was installed, and the user found that the
[light slide](integration.md#the-light-on-pocketbook) works there. The build
of commit `5a79292` followed the same day, and with it the library shows
[how far a book was read](integration.md#progress-in-the-library). The build of
commit `32e1d46` followed the same day. With it the user tried the rule that
only a tap above the panel closes a
[definition](design.md#the-dictionary), and it works well. The user also opened
`broken.epub` with it: the page with the reason showed and stayed, and a tap
closed it without a crash. The build of commit `c39031e` followed the same day,
as its two programs only. With it the user found that the
[new order of the headwords](integration.md#the-dictionary-on-pocketbook) works,
and once saw a part of a definition turn late. By later that day the user had
not seen it again.

On 2026-12-30 the program of the tag `v0.2.0`, built with
`scripts/build-pocketbook` from a clean clone at the tag, was copied to both
readers, with matching bytes. The two launchers and `snapshot` on them were
already those of the tag. The user found that v0.2.0 works well on all three
devices **[T]**. What was tried with it was not reported.

Later on 2026-12-30 a program with the
[firmware check](integration.md#inkview) and its two launchers were copied to
both readers, and the user found that it works as before on both. Afterwards
`last-error.log` had no new line on either **[T]**. Then the three files of the
tag `v0.3.0` were copied to both, with matching bytes, and the old `trial.log`
and `snapshot` were deleted from `system/treader` on both. `broken.epub` was
not copied and `treader-setup` was not run, because tReader was already the
first program for EPUB. What the user saw of `v0.3.0` itself was not reported.

On 2026-12-31 a build of the commit that became `v0.3.1` was tried on the Q, and
the user found that all of it works. Afterwards `last-error.log` had no new
line, the bookmarks and settings were the same, and both side files of the
dictionary and the page counts of the opened books were in the new format
**[T]**. Then the program of the tag was copied to both readers, with matching
bytes. The launchers were already those of the tag, and `broken.epub` was not
copied. The user found that `v0.3.1` works on both. Their drives were not read
after that.

Later on 2026-12-31 the program of the tag `v0.3.3` was copied to both readers,
with matching bytes, `system/treader/._treader` was deleted and each drive was
ejected **[T]**. Both had the program of `v0.3.1` until then, so `v0.3.2` never
ran on them. The launchers were already those of the tag, `broken.epub` was not
copied, and `last-error.log` had no line since 2026-12-29 on either. The user
found that `v0.3.3` works on both. The drives were not read after that.

On 2027-01-01 the program of the tag `v0.4.0` was copied to the Q, with matching
bytes, and the drive was ejected **[T]**. The launchers were already those of
the tag, and `broken.epub` was not copied. `last-error.log` had no line since
2026-12-29.

Later that day the same was done on the Era Lite, with the same result **[T]**.
The user then found that `v0.4.0` works well on both readers. The drives were
not read after that.

Each copy of 2026-12-30 with `cp -X` left a `._` file beside each of the three
files, on both readers **[T]**. `treader-setup` and the commands of the
package's guide remove them. After a copy by hand, delete
`applications/._treader.app`, `system/bin/._treader.app` and
`system/treader/._treader` before the drive is ejected.

What follows was read on
2026-12-28 in manuals, in sources, in the build kit and in public reports, or
tried on the Mac, except where an older date is given. **[P]** marks what only a
public report says. What only a device can answer is listed in
[Open questions](integration.md#open-questions).

Both screens have 300 dpi, by their manuals.

### PocketBook Era Lite

- Model PB710, the model string that [Kobalt][pb-buttons] uses.
- 1264x1680, with a diagonal of 17.8 cm (7 inches) ([manual][era-manual]).
- Buttons: page forward, page back, Home and menu or power
  ([manual][era-manual]). In Kobalt the upper page button is forward and the
  lower one back.
- Firmware 6.x. Public reports show 6.11.2124 **[P]**. The version on the user's
  device is not recorded. glibc is 2.41 from firmware 6.11, and 6.10 would have
  2.39 **[P]**. Public examples of the version text that InkView gives are
  `U710.6.10.3462`, in a log in a KOReader issue, and `U710.6.11.2124`, in a
  report on MobileRead (read 2026-12-30) **[P]**.
- The kernel is 3.10.65, by `uname` on the user's device on 2026-12-30. The
  firmware file says the same, and a garbled line of the manual 4.9.56.
- Read on the device on 2026-12-30: two cores with CPU part 0xc07, a
  Cortex-A7, at 400 to 1,008 MHz with the governor `interactive`. The hardware
  is named `sun8iw10`. 1,000 MiB of memory, 600 MiB of it free when the
  benchmark started. This kernel gives no "available" figure.
- It is [the slowest of the three devices](measurements.md#the-same-work-on-each-device),
  1.3 to 2.1 times as slow as the Clara.
- That the processor is a B288 is rated "strong", not certain, by a public
  [hardware page][libinkview-hardware] **[P]**. Its 3.10 kernel has no
  `getrandom` call **[P]**. Rust should then read `/dev/urandom`, which is not
  tried.
- On 2026-12-29 the reader of commit `c39031e` was copied to the user's Era
  Lite over USB, with matching checksums, without the probe having run there.
  Its drive is named `PB710`. The setup script made tReader the default for
  EPUB: the `epub` row of `system/config/extensions.cfg` is now `treader.app`,
  `eink-reader_with_blink.app`, `eink-reader_with_epub2.app`, and there is no
  `epub3` row. No dictionary was copied.
- The user then tried six things there, in the first run of tReader on an Era
  Lite **[T]**. The dictionary was not found, and everything else worked as
  expected. The six were: a tap on a book, for whether tReader opens it and how
  the first page comes; ten page turns by swipe and ten by button, both ways; the
  menu with the contents, Text and Layout; a lock and an unlock, for the same
  page; a slide along the left and the right edge, for the light; and Home and
  the same book again, for its place. Not reported: how long the first page took,
  which button goes forward, and what the right edge changed. The dictionary
  was not found because none was there: the panel said "No dictionary." and
  named `/mnt/ext1/system/treader/dictionary`, as a photo showed. So the drive is
  `/mnt/ext1` there too.
- Seen on the drive afterwards: the sessions in `trial.log` ended with
  `exit: 0`, the launcher that ran was `/mnt/ext1/system/bin/treader.app`, and
  `last-error.log` held the reason for `broken.epub`, so the user had opened
  that too.
- The user's dictionary `en-en` was then copied to
  `system/treader/dictionary/en-en/`, seven files with matching checksums.
  The user then tried it, and the dictionary works well there **[T]**. Not
  reported: the time of the first long press, and whether "with" or "feet", the
  parts of a long definition, and a tap on the panel and one above it were
  tried.
- The first page and the first long press were reasonably fast the first time
  and quick after that, the user found **[T]**. Nobody measured it. Which button
  goes forward and what the right edge changed are still not reported.
- The progress in PocketBook's library is updated on the Era Lite too, the user
  reported **[T]**. So
  [`libsqlite3.so.0` loads](integration.md#progress-in-the-library) for tReader
  there too, and tReader's user may write the database.

Do not use the target `armv7-unknown-linux-gnueabi`. It needs glibc 2.27 and
kernel 4.15, newer than the device's kernel, and it uses software floating
point. This is from 2026-12-27 and was not checked again.

### PocketBook Q

- Model PB5084 ([manual][q-manual]).
- 788x1576 upright, with a diagonal of 14.8 cm (5.84 inches). 1576x788 is the
  order of the panel. The kernel is 5.10.226 and the firmware 7.0, version 7.0.284
  ([manual][q-manual]).
- Read on the device on 2026-12-30: `uname` gives 5.10.226 and `aarch64`, so
  the kernel is 64-bit under the 32-bit userland. Four cores with CPU part
  0xd05, a Cortex-A55, at 408 to 1,800 MHz. The governor is `performance`, and
  the first core stayed at 1,800 MHz. 935 MiB of memory, 745 MiB of it
  available when the benchmark started.
- Writing and syncing a small file on the drive takes 13.5 ms, and deleting it
  5.3 ms, more than on the [other two](measurements.md#the-same-work-on-each-device).
- The front light has a colour that can be set: the user's
  `system/config/global.cfg` has the keys `FrontLightLastColor` and
  `FrontLightLastState`, seen over USB on 2026-12-29.
- The dictionary, seen over USB on 2026-12-29. `system/config/global.cfg` has
  `dictionary=Webster's 1913 v2`, the one that PocketBook's own reader uses. The
  user's `system/dictionaries` folder (`/mnt/ext1/system/dictionaries` on the
  device) is empty. PocketBook's own reader shows definitions on this device,
  the user said on 2026-12-29. So a dictionary is installed where USB does not
  show it. That leaves `/mnt/secure/dictionaries`, the one dictionary folder
  that a program of the user's drive may not list. Such a program runs as
  `uid=101(reader) gid=101(reader) groups=3003`, as the launcher noted on
  2026-12-29. `/ebrmain/dictionaries` does not exist.
  `system/pbdicts/pbdicts.db` is a catalogue of dictionaries that can be
  downloaded. `system/morphology/en` holds
  Hunspell files, `index.aff` and `index.dic`. tReader could not open the
  dictionary on 2026-12-29, in three trials. So it reads
  [a StarDict dictionary of the user's](integration.md#the-dictionary-on-pocketbook)
  itself, from `system/treader/dictionary/`.
- Two buttons on each side. The upper pair goes back and the lower pair forward,
  and the firmware's settings can change that ([manual][q-manual]). The kernel
  codes are `KEY_F1`, `HOME`, `UP` and `DOWN` ([hardware tour][q-tour]) **[P]**,
  which a program [cannot read itself](integration.md#being-started). With
  KOReader the right pair worked and the left pair did nothing
  ([one owner][q-buttons]) **[P]**.

### The executable stack

`libinkview.so` asks for an executable stack: both copies in the build kit are
marked `GNU_STACK RWE`. glibc 2.41 refuses to `dlopen` such a library into a
process whose stack is not executable. KOReader [hit this][koreader-stack] on
firmware 6.11 **[P]**.

The refusal is in [`elf/dl-load.c`][glibc-load]. If the library needs an
executable stack and the process does not have one, `dlopen` fails with "cannot
enable executable stack as shared object requires". So the process must have it
from the start, in one of two ways:

- `GLIBC_TUNABLES=glibc.rtld.execstack=2`. The 2.41 release documents only the
  values 0 and 1. The value 2 is documented in the
  [manual of its release branch][glibc-tunables], and the loader of the
  hard-float kit has the matching error text. The soft-float kit has glibc 2.9
  and says nothing. KOReader's users confirmed the tunable on 6.11 **[P]**.
- The flag `PF_X` in the program's own `GNU_STACK` header. By the source this
  works in every glibc, unless the tunable is 0. zig's linker does not accept
  `-z execstack`, and `rustc` asks for `noexecstack` itself, so the flag is set
  in the file after the build. Tried on the Mac, where `llvm-readelf` then
  showed `GNU_STACK RWE`.

tReader's launcher [uses the first](design.md#pocketbook), the tunable. On
2026-12-29 the user installed the build of commit `6a22899` on both readers,
opened a book on each from the library, and sent the last block of each reader's
`system/treader/trial.log`, which is how this is known **[T]**:

- Era Lite: no fallback line, `exit: 0`.
- Q: no fallback line, `exit: 0`.

So the first way works on both. It is not known whether the readers need it,
since nobody ran the program without it. The second way, the copy
`treader-execstack` that the launcher ran if the first failed, was removed on
2026-12-29.

### Building

Tried on the Mac with a small program that loads InkView with `dlopen` and needs
only the `libc` crate:

- It builds for both targets with `cargo zigbuild` alone, without the build kit,
  with `.2.41` or `.2.23` after the target's name. It needs glibc 2.34 at most.
- Without `target-cpu`, the soft-float build calls library functions for
  floating point. With `cortex-a7` it uses the floating-point unit and keeps the
  soft-float way of passing arguments.

## CI and SHA-256

The repository uses Git's SHA-256 object format. Looked up on 2026-12-27:

- `actions/checkout` supports it since
  [v6.0.3](https://github.com/actions/checkout/releases). The workflow uses
  v7.
- GitHub has SHA-256 repositories as a public preview since 2026-12-03,
  according to [news reports][preview]. The format is chosen when the
  repository is created on GitHub and cannot change later. The first push on
  2026-12-27 succeeded, so the repository there uses SHA-256 too.

Seen on 2026-12-28: `gh run list --commit` finds a run only by the full hash of
64 characters, not by a short one.

[preview]: https://securityonline.info/github-sha-256-repositories-public-preview/
[pb-buttons]: https://github.com/nicoverbruggen/kobalt/blob/8fe1ec9f22a6c43fc76c897f30f24f827e156d05/src/hosts/pocketbook/services.cpp
[era-manual]: https://support.pocketbook-int.com/fw/710/u/6.10.3463/manual/User_Manual_Era_Lite_EN.pdf
[q-manual]: https://support.pocketbook-int.com/fw/5084/u/7.0.284/manual/User_Manual_Q_EN.pdf
[libinkview-hardware]: https://github.com/ssttevee/libinkview/blob/trunk/docs/hardware.md
[q-tour]: https://blog.midshipman.org/30-2026-12-13-pocketbook-q-hardware-tour
[q-buttons]: https://blog.midshipman.org/27-2026-12-13-pocketbook-q-left-buttons
[koreader-stack]: https://github.com/koreader/koreader/issues/15720
[glibc-load]: https://github.com/bminor/glibc/blob/glibc-2.41/elf/dl-load.c
[glibc-tunables]: https://github.com/bminor/glibc/blob/release/2.41/master/manual/tunables.texi
