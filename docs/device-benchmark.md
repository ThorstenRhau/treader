# The benchmark on the devices

`bench` in this repository runs on the Mac only, since 2026-12-29. For
[the baseline of v0.2.0](measurements.md#the-baseline-of-v020-on-the-three-devices-2026-12-30)
a runner for the three devices was built outside the repository on 2026-12-30,
run once on each device and removed from it again. Decided that day: the
benchmarks must not be on the devices in day to day use.

This is how to build that runner again. [device-benchmark.patch](device-benchmark.patch)
holds the part of it that is not in the Git history. Nothing here is built or
tested by `scripts/check`.

## What the runner is

- `tools/` of commit `3ae0ceb`, the last one before the benchmark's display was
  removed. That commit is not in this repository but in the owner's private
  `treader-archive` ([why](index.md)). Its `bench` shows what it does in
  messages, and its `prototype` draws them on the Clara's panel, which keeps the
  Clara [awake](devices.md#sleep-during-a-long-program).
- The patch, which adds:
  - `TREADER_WIDTH` and `TREADER_HEIGHT` for `bench`, the screen in pixels.
    Without them it uses the Clara's.
  - A fix for "Draw the next page": on a large screen the short book ended
    before 200 pages were turned, and the measure failed. It now goes on at the
    start of the book.
  - `pocketbook/src/bin/benchshow.rs`, which shows the messages on a PocketBook
    with InkView, holds it awake and shows the verdicts at the end.
  - `tools/device/start.sh` and `tools/device/nickelmenu`, the launcher and the
    NickelMenu entry for the Clara, and `tools/device/pocketbook.sh`, the
    launcher for a PocketBook.
  - `tools/device/books.txt`, the list of books.
- `search`, the engine's example, which the launchers run after `bench`.

## Build it

In a clone or worktree at the commit to measure, never in the main checkout. The
first line gets the old commit from a clone of `treader-archive`:

```sh
git fetch <the clone of treader-archive> \
  3ae0ceb652ae4fb341819d9df709655f4841eb5984f4de87d160d098e16604ca
git checkout 3ae0ceb -- tools
git apply docs/device-benchmark.patch
scripts/build-arm
remap="--remap-path-prefix=$HOME=/home"
search="cargo zigbuild --release --locked -p engine --example search"
clara="-C link-arg=-Wl,-T,$PWD/scripts/clara.ld"
RUSTFLAGS="-C target-cpu=cortex-a53 $clara $remap" \
  $search --target armv7-unknown-linux-gnueabihf.2.19
RUSTFLAGS="-C target-cpu=cortex-a7 $remap" \
  $search --target arm-unknown-linux-gnueabi.2.41
RUSTFLAGS="-C target-cpu=cortex-a55 $remap" \
  $search --target armv7-unknown-linux-gnueabihf.2.41 --target-dir target/q
```

Prefix the `cargo` lines as [AGENTS.md](../AGENTS.md#commands) says. This was
tried on 2026-12-30 at the tag `v0.2.0`: it builds, and the Mac's `bench` from
it runs to the end with each of the three screens. On a later commit the old
`tools/` may no longer fit the engine, and then needs changes. Check the
programs for a PocketBook as `scripts/build-pocketbook` checks the reader: the
float ABI, the loader, glibc 2.39 at most and no path of the Mac.

The programs are in `target/armv7-unknown-linux-gnueabihf/release` for the
Clara, `target/arm-unknown-linux-gnueabi/release` for the Era Lite and
`target/q/armv7-unknown-linux-gnueabihf/release` for the Q, and `search` in
`examples` below each.

## The books

`tools/device/books.txt` names twelve books by the letters A to L, as files
`book-a` to `book-l` without an ending. The list of the real books is not in the
repository. [The baseline](measurements.md#the-books-of-the-baseline) says what
each stands for. The first three lines are the short book, the long book and the
book with the most work. Each other line is a first opening: why, the spine
item, the position and the file. Copy each book there under that name.
`scripts/long-chapter` writes the book with one long chapter.

The four files of the user's own font came from the folder `fonts` on the
Clara's drive. Without them `bench` leaves the rows of that font out.

## The package for a PocketBook

On the drive, which the device has at `/mnt/ext1`:

| File on the drive                  | What it is                                          |
| ---------------------------------- | --------------------------------------------------- |
| `applications/treader-bench.app`   | `tools/device/pocketbook.sh`                        |
| `system/treader-bench/bench`       | The benchmark                                       |
| `system/treader-bench/benchshow`   | The display                                         |
| `system/treader-bench/snapshot`    | Battery and processor before and after              |
| `system/treader-bench/search`      | The search                                          |
| `system/treader-bench/books.txt`   | `tools/device/books.txt`                            |
| `system/treader-bench/books/`      | The twelve books                                    |
| `system/treader-bench/fonts/`      | The files of the user's font                        |
| `system/treader-bench/long-chapter`| The book with one long chapter                      |
| `system/treader-bench/screen`      | One line: `1264 1680` or `788 1576`                 |
| `system/treader-bench/commit`      | One line that names the commit, for the results     |

It takes 75 MB. Copy it with `cp -X -R`, compare the copies, remove the `._`
files that macOS adds, and eject.

The launcher runs `bench` twice, with the Clara's screen and with the device's
own, and then the searches. It writes `results-<time>-clara-screen.log`,
`-own-screen.log` and `-search.log`, `benchmark-<time>.log` and `snapshots.log`
into `system/treader-bench`. With the books named by letter, these logs name no
book.

## The package for the Clara

In `.adds/treader-bench/` on the drive: `bench`, `prototype`, `snapshot`,
`search`, `start.sh`, `long-chapter`, `commit` and the list of books, there
named `books`. `tools/device/nickelmenu` goes to `.adds/nm/treader-bench`.
`start.sh` takes the user's font from the folder `fonts` of the drive.

On 2026-12-30 the list named the books where they are in the Clara's library,
under `/mnt/onboard`, so its log names books and stays out of the repository.
Copies named by letter in `.adds/treader-bench/books/`, with those paths in the
list, would avoid that. This is not tried.

The run uses the Clara's screen only. It writes `results-<time>.log`,
`benchmark.log` and `snapshots.log` into `.adds/treader-bench`.

## Run it

The user starts it, on battery.

- **Clara:** "tReader benchmark" in NickelMenu. The screen shows what runs. At
  the end it lists the results, and a tap at the top edge closes it. It took
  15 minutes.
- **PocketBook:** `treader-bench` in the applications. The screen asks for a
  tap in the middle every 5 minutes and counts the taps. A tap at the top edge
  ends the run early. At the end the screen lists the verdicts, and any tap
  closes it. It took 13 minutes on the Q and 37 on the Era Lite.

Afterwards, with the drive connected: copy the logs to the Mac, then remove
`applications/treader-bench.app` and `system/treader-bench` from a PocketBook,
and `.adds/treader-bench` and `.adds/nm/treader-bench` from the Clara.

## What is known about it

All from the runs of 2026-12-30.

- No device slept during its run, by the clocks in `snapshots.log`. On the
  PocketBooks the display holds the device awake as tReader does, and the user
  tapped as asked. Whether a run without the taps would lock the device is not
  tried.
- InkView has `SetAutoKeylock`, which by the machine code of both libraries in
  the build kit switches a program's own lock timer off. It is not tried on a
  device and the display does not use it.
- A PocketBook's own screen is in the file `screen`, not read from the device.
  The display's log line `canvas` gave the same sizes on both.
- The Clara's log does not have `time_in_state`, which that kernel lacks.
- `bench` in the repository has no messages and no pauses. On the Mac the
  runner's values are within 5 percent of its values, except the first
  openings: the runner pauses before each one, and the Mac then takes 20 to
  40 ms longer for it, 104 ms against 65 ms for the slowest. So the Mac's
  column of the baseline is from `bench` in the repository. Whether the pause
  costs time on a device is not known.
- To choose the books again, should one be gone, the criteria are in
  [the baseline](measurements.md#the-books-of-the-baseline). They were found
  with two throwaway programs over a write-protected copy of the library,
  which are not in the repository.
