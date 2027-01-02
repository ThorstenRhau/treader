# Measurements

"The Mac" is an M4 Pro. "The Clara" is a Kobo Clara BW. All times are for one
processor core. The short book has about 500,000 characters, the long book about
2,600,000.

## The limits today

The limits are those of [the gate](history.md#the-prototype-and-the-gate), which
were set for the Clara. This is the state on 2026-12-30. All values are medians
of [the baseline of v0.2.0][baseline], measured on each device that day, with
the same books and the Clara's screen size on all three. A value in bold
misses its limit.

| Measure                      |  Limit |    Clara |        Q |   Era Lite |
| ---------------------------- | -----: | -------: | -------: | ---------: |
| First page ready, short book | 250 ms |   134 ms |    72 ms |     218 ms |
| Draw the next page           |  15 ms |   6.1 ms |   4.3 ms |     8.4 ms |
| New font size, long chapter  | 150 ms |   146 ms |    78 ms | **201 ms** |
| New font size, short book    | 150 ms |    28 ms |    15 ms |      38 ms |
| Peak memory, short book      | 25 MiB | 12.0 MiB | 12.2 MiB |    9.7 MiB |
| Lay out the long chapter     |    1 s |   630 ms |   362 ms | **1.18 s** |
| Short book, processor time   |    3 s |   1.48 s |   0.89 s |     2.97 s |
| From a tap to the page       |    1 s |     None |     None |       None |

- The Era Lite misses two limits, both for the long chapter, and meets the
  processor time by 1 percent. Decided on 2026-12-30: the two misses need no
  work. The limits may be a little too strict, the font is seldom changed, and a
  little more time for laying out a whole chapter is acceptable. The limits
  themselves are unchanged.
- On the Clara the new size in the long chapter is 4 ms under its limit, and
  its slowest run of 20 took 273 ms.
- The limit for the next page is for the median. The slowest turn took 14.5 ms
  on the Clara, 10.9 ms on the Q and 22.9 ms on the Era Lite. With its own,
  larger screen the Era Lite's median is 11.1 ms.
- The short and the long book are not those of the runs of 2026-12-28, so
  these values compare with those runs only
  [where the baseline says so](#the-books-of-the-baseline).
- `bench` runs on the Mac only since 2026-12-29.
  [The benchmark on the devices](device-benchmark.md) says how the three were
  measured.
- For the tap there are only the user's words: a book opens
  [instantly](history.md#tried-on-the-clara), and three with large covers
  [in under a second](#large-pictures-2026-12-28). The engine alone took up to
  [1.88 s](#opening-a-book-for-the-first-time) for the slowest first page of the
  library.

[baseline]: #the-baseline-of-v020-on-the-three-devices-2026-12-30

## The gate on the Clara, 2026-12-27

`bench` and `prototype` on the Clara, for 8 minutes, built from commit
`5ff0f33`, while Nickel ran (governor `interactive`, battery discharging).
Medians, with the smallest and largest run. The estimates are those made
earlier from the Mac, further down.

The row "Page turn, processor time" and the notes on it, here and in the second
run, come from the `turns` command of `prototype`. It was removed on 2026-12-28
and last was in commit `b0db040`, so the benchmark no longer measures page turns
on the panel.

| Measure                         |    Clara |        Range | Runs |  Limit |  Estimate |
| ------------------------------- | -------: | -----------: | ---: | -----: | --------: |
| First page ready, short book    |   149 ms |   141 to 381 |   20 | 250 ms |    167 ms |
| The same with stretched letters |   144 ms |   135 to 359 |   20 |        |           |
| First page ready, long book     |   194 ms |   184 to 305 |   20 |        |           |
| Draw the next page              |   4.9 ms |   0.9 to 103 |  206 |  15 ms | 6 to 9 ms |
| The same with stretched letters |   6.0 ms |   0.7 to 138 |  206 |        |           |
| New font size, short book       |    27 ms |     25 to 30 |   20 | 150 ms |           |
| New font size, long chapter     |   112 ms |   105 to 324 |   20 | 150 ms |     90 ms |
| Lay out the long chapter        |   546 ms |   513 to 817 |   20 |    1 s |    0.45 s |
| Short book, processor time      |   1.10 s | 1.04 to 1.16 |   20 |    3 s |     1.1 s |
| Long book, processor time       |   4.38 s | 4.31 to 4.40 |    3 |        |           |
| Peak memory, short book         | 10.5 MiB | 10.3 to 10.6 |   20 | 25 MiB |           |
| Peak memory, long chapter       | 10.3 MiB | 10.2 to 10.4 |    3 |        |           |
| Page turn, processor time       |    14 ms |     12 to 17 |   20 |        |           |

- All limits pass.
- The short book has about 500,000 characters, the long book about 2,600,000 and
  the long chapter 265,000 (from `scripts/long-chapter`).
- "Stretched" is the fit by one factor, which the engine had until 2026-12-28,
  see [fitting letters to pixels](#fitting-letters-to-pixels). All other rows were
  measured with skrifa's automatic hinter, which is gone. Layout does not
  depend on it, but the new font sizes, the memory and the page turns draw
  pages.
- 95 percent of the next pages took up to 8.4 ms (13.0 ms stretched). The
  slowest took 103 ms (138 ms stretched).
- Why stretched letters drew more slowly is not known. On the Mac the two take
  the same time, within 1%.
- The page turn is the average of 5 turns in each run, with the copy to the
  panel and the drawing of the next page. The whole system used 30 ms of
  processor time per turn, and did not sleep during these turns.
- In the prototype, a turn to a page drawn in advance had the update sent after
  13 to 41 ms and the ink done after 0.30 to 0.38 s. Going to another passage,
  which opens the book, lays it out up to the page and draws it, had the page
  ready after 129 to 485 ms (automatic hinter).
- The `snapshot` command ran once. The comparison of 100 page turns in Nickel
  and in Kobalt was not made.

### The Clara against the Mac

These factors are older than those of
[the second run](#the-second-run-on-the-clara-2026-12-28). `bench` on the Mac
from the same code, with copies of the same books and the same long chapter,
2026-12-27. The range is over 12 runs of `bench`, which differed by up to 10%
from one time of the evening to another.

| Work                                | Clara against the Mac |
| ----------------------------------- | --------------------: |
| Lay out a whole book or the chapter |              28 to 32 |
| First page ready                    |              24 to 27 |
| New font size, long chapter         |              27 to 29 |
| New font size, short book           |              38 to 41 |
| Draw the next page, stretched       |              76 to 82 |
| Draw the next page, hinted          |              61 to 67 |

- For layout one factor is still fair: about 30. The 29 from the experiment
  below held.
- Drawing is slower than the factor of 50 said. Use 80 for the engine as it is
  now. A new font size in the short book is between the two, because it lays
  out little and draws one page. All of this is drawing text:
  [80 does not hold for pictures](#large-pictures-2026-12-28).
- A factor says nothing about the slowest runs. The slowest next page took 0.3
  to 0.6 ms on the Mac, so 103 and 138 ms on the Clara are 170 to 420 times
  as long.

## The second run on the Clara, 2026-12-28

`bench` and `prototype` again, while Nickel ran (governor `interactive`,
battery at 100 percent and discharging). The run took at most 9 minutes. The
books are named in input files that are not in the repository, and the results
name them, so they stay out of it too. All limits pass.

They were built from commit `1f701c8`, an earlier form of the commit that added
this `bench`. Review changed it afterwards, so that id is not in the history.
The one change that touches these numbers is in the peak memory of
[opening a book](#opening-a-book-for-the-first-time).

| Measure, medians             | 2026-12-27 | 2026-12-28 |  Limit |
| ---------------------------- | ---------: | ---------: | -----: |
| First page ready, short book |     149 ms |     158 ms | 250 ms |
| First page ready, long book  |     194 ms |     214 ms |        |
| Draw the next page           |     6.0 ms |     5.5 ms |  15 ms |
| New font size, short book    |      27 ms |      32 ms | 150 ms |
| New font size, long chapter  |     112 ms |     148 ms | 150 ms |
| Lay out the long chapter     |     546 ms |     596 ms |    1 s |
| Short book, processor time   |     1.10 s |     1.21 s |    3 s |
| Long book, processor time    |     4.38 s |     4.95 s |        |
| Peak memory, short book      |   10.5 MiB |   11.2 MiB | 25 MiB |
| Peak memory, long chapter    |   10.3 MiB |   11.3 MiB |        |
| Page turn, processor time    |      14 ms |      14 ms |        |

- The next page of 2026-12-27 is the one with stretched letters. 95 percent now
  took up to 9.0 ms (13.0) and the slowest 104 ms (138).
- The whole system used 21 ms of processor time for a page turn (30).
- Drawing the first page, mostly a cover, took 192 ms in the short book and
  205 ms in the long one.

### Opening a book for the first time

Without a cache, 3 runs, each in a new process. The books are 11 of those in a
copy of the Clara, chosen on the Mac: 10 hard ones and one ordinary novel. The
letters are those of [the baseline](#the-books-of-the-baseline). The last two
columns are from [the third run](#the-third-run-on-the-clara-2026-12-28).

| Book                                     |  Total | Read and parse | Drawing | Peak memory | Total, third run | Peak, third run |
| ---------------------------------------- | -----: | -------------: | ------: | ----------: | ---------------: | --------------: |
| Slowest first page, a progressive JPEG   | 1.76 s |         209 ms |  1.55 s |    43.7 MiB |           1.88 s |        46.6 MiB |
| Book E, a progressive JPEG cover         | 957 ms |         422 ms |  534 ms |    34.1 MiB |           1.07 s |        37.1 MiB |
| Book F, a JPEG cover                     | 452 ms |          96 ms |  338 ms |     7.5 MiB |           438 ms |        10.6 MiB |
| Book G, a JPEG cover                     | 439 ms |         102 ms |  334 ms |     8.2 MiB |           438 ms |        10.3 MiB |
| A PNG cover                              | 965 ms |         381 ms |  583 ms |     9.5 MiB |           984 ms |        12.1 MiB |
| The longest book                         | 231 ms |         146 ms |   85 ms |     5.6 MiB |           225 ms |         7.5 MiB |
| The largest tables                       | 317 ms |         165 ms |  151 ms |     6.0 MiB |           319 ms |         8.8 MiB |
| The longest file                         | 604 ms |         512 ms |   91 ms |     7.0 MiB |           596 ms |         8.5 MiB |
| The most files                           | 317 ms |          42 ms |  277 ms |     6.8 MiB |           331 ms |         9.5 MiB |
| An ordinary novel                        | 309 ms |          70 ms |  239 ms |     6.1 MiB |           299 ms |         9.1 MiB |
| The slowest picture inside a book, a PNG | 1.47 s |         281 ms |  1.19 s |    18.7 MiB |           1.58 s |        21.6 MiB |

- Layout up to the page took under 1 ms, except 8 ms for the last row, which
  opens at that page.
- The first run of a book, perhaps from storage, took up to 0.13 s longer than
  the median.
- A run over 2 s would have had a message drawn during it. None took that long,
  also not in the third run.
- The peak memory of the second run is too low, so use that of the third. The
  `bench` of the second run held one page image where a reader has three, and did
  not time filling the other two. That of the third holds three and measured 1.5
  to 3.1 MiB more. Two page images are 3 MiB, and 8 of the 11 books rose by 2.6
  to 3.1 MiB. Why the other three rose less is not known.
- In the third run the medians of the slowest first page, book E and the slowest
  picture inside a book were 7 to 12 percent higher. The ranges of their runs
  overlap those of the second run. The other eight changed by 20 ms at most.

### The user's font

With the user's own font from the `fonts` folder, all limits pass, and no time
is far from Amaron's: first page 161 ms, next page 5.3 ms (95 percent up to 7.8,
the slowest 16), new size 30 ms in the short book and 146 ms in the long
chapter, and 569 ms to lay out that chapter. Finding, reading and hashing its
files, which each opening does, took 8.7 ms with the files in the system's
cache.

### Background work and the cache

| Book                    | Processor time | Longest step | Peak memory |
| ----------------------- | -------------: | -----------: | ----------: |
| Short book              |         1.08 s |        16 ms |    13.4 MiB |
| Long book               |         4.96 s |       155 ms |    16.6 MiB |
| The one with most work  |         9.95 s |       156 ms |    16.5 MiB |

- Half of the steps took up to 0.2 ms, and 95 percent up to 1.2 ms.
- With the cache, the first page of the short book was ready after 48 ms instead
  of 158, and that of the long book after 67 ms instead of 214. At its start,
  with the cover, the long book took 233 ms.
- Writing and syncing a file like `opening` or `counting` took 1.7 ms, at most
  92 ms in 20 runs, and deleting it 0.14 ms. A first opening does both twice.

### The factors measured

The Clara's time over that of the Mac, from one run of the same code and books
on the Mac. The Mac's picture times are rounded to whole milliseconds.

| Work                                  | Clara against the Mac |
| ------------------------------------- | --------------------: |
| Lay out a book or chapter, background |              28 to 30 |
| Read and parse a book                 |              14 to 24 |
| Draw a JPEG picture                   |              19 to 30 |
| Draw a PNG picture                    |              20 to 22 |
| Draw a page of text                   |              60 to 66 |
| First page ready, cache or not        |              22 to 29 |

So the factor of 80 for drawing is far too high for pictures, and somewhat high
for text.

### The new size in the long chapter

It went from 112 to 148 ms. On the Mac, the same work was timed at these commits
in turns, 5 rounds of 100 runs:

| Commit                                        |  The Mac |
| --------------------------------------------- | -------: |
| `5ff0f33`, the first run, either way to hint  |  4.39 ms |
| `da67c82`, tables and drop caps               |  4.45 ms |
| `0b074b0`, the last before the next one       |  4.43 ms |
| `19e1d0f`, overlapping strokes counted once   |  4.74 ms |
| `5bf9678`, own fonts                          |  4.68 ms |
| `688a84b`, the plugin that opens every book   |  4.74 ms |

The later commits for chapters, page counts and the cache did not make it
slower: in another series, with other programs at work, the tree with all of
them took no longer than `688a84b`.

The one step is `19e1d0f`, which makes drawing a new letter slower, as
[expected](#overlapping-contours), and a new size draws every letter anew. Its
0.3 ms would be 10 to 20 ms of the 36 on the Clara. The Mac does not show where
the rest comes from, and no commit was compared on the Clara. The first run
measured this with the automatic hinter, and stretched letters drew more slowly
there, which may be part of it.

### Sleep

The user saw the Clara's sleep screen once during the run, pressed the power
button, and the run went on. No measured run is marked as one with sleep. See
[the devices](devices.md#sleep-during-a-long-program).

## The third run on the Clara, 2026-12-28

`bench` and `prototype` again, for 8 minutes, built from commit `276e611`,
while Nickel ran (governor `interactive`, battery at 100 percent and
discharging). This code has the progress box, which is drawn with each page, and
the menu. All limits pass. The first openings are beside those of the second run
in [their table](#opening-a-book-for-the-first-time). Of the rest, these changed
or matter:

| Measure                                  | Second run | Third run |
| ---------------------------------------- | ---------: | --------: |
| Draw the next page, median               |     5.5 ms |    6.8 ms |
| The same, 95 percent up to               |     9.0 ms |    8.8 ms |
| The same, slowest                        |     104 ms |   18.7 ms |
| Draw the next page, own font, median     |     5.3 ms |    6.5 ms |
| Peak memory, long chapter                |   11.3 MiB |  11.0 MiB |
| Longest background step, long book       |     155 ms |    167 ms |
| Longest background step, most work       |     156 ms |    194 ms |

- The other medians over 2 ms and the other peaks of memory differ by 6 percent
  at most between the two runs.
- One run without a next page near 104 ms does not show that such pages are gone.
- Why the median of the next page rose by more than 1 ms is not known.

## A reading session on the Clara, 2026-12-28

The user read one chapter for 35 minutes with the version of commit
`2b65274`. Wi-Fi was off, and the light was on and unchanged.

A shell script sampled the device meanwhile. It is
[`kobo/package/measure.sh`](../kobo/package/measure.sh), and the package README
says [how to put it on a device](../kobo/package/README.md#measure-a-reading-session).
The NickelMenu entry "Measure reading" starts and stops it, and it writes
`reading-<date>-<time>.log` in `.adds/treader`. Every 10 s it notes the
processor times of the system and of Nickel, Nickel's memory (`VmRSS`, `VmHWM`)
and the free memory, and also the battery's percent, charge counter and current,
the level of the light driver (`lm3630a_led`) and the kernel's count of time
asleep. At the start, and when a tap stops it, it also notes whether a network
interface is up. It cannot run while the device sleeps, so each sample falls in
the seconds after a page turn.

Over 2,106 s of uptime there are 22 samples:

| Measure                               |                            Value |
| ------------------------------------- | -------------------------------: |
| Time asleep                           |                        About 90% |
| Busy processor time, whole device     |                       About 24 s |
| Of that, Nickel with tReader          |                       About 10 s |
| Of that, the script                   |                      About 0.2 s |
| Memory of Nickel with tReader         |              About 124 to 127 MB |
| Its peak (`VmHWM`) during the session |                           132 MB |
| Memory available                      |              About 315 to 322 MB |
| Swap used                             |                             None |
| Battery percent, all through          |                              100 |
| Charge counter                        |       1,955,000 to 1,954,000 uAh |
| Current, only while awake, mean       |                            24 mA |
| The same, range                       |                      7 to 114 mA |

The kernel's counter of time asleep rose from 104 s to 2,002 s.

- So tReader lets the Clara sleep between page turns.
- The charge counter is coarse, and fell by one step. The current is no average
  of the session.
- tReader wrote no `last-error.log`.
- Not measured: the same reading in Kobo's own reader, so there is no
  comparison
  ([issue 2](https://github.com/ThorstenRhau/treader/issues/2)), and a session
  long enough for the battery counter to say something.

## Layout experiment on the Clara, 2026-12-27

A throwaway program with shaping, hyphenation and total-fit line breaking, but
without CSS and page breaking. Medians of five runs for the short book and
averages of two runs for the long one.

| Work                             | Short book |  Long book |
| -------------------------------- | ---------: | ---------: |
| Unzip and parse                  |     108 ms |     0.51 s |
| Shape, with a word cache         |     600 ms |     1.84 s |
| Total-fit line breaking          |     131 ms |     0.76 s |
| **Together**                     | **0.84 s** |  **3.1 s** |
| Again at a new size: word lookup |      81 ms |     0.42 s |
| Again at a new size: breaking    |     122 ms |     0.72 s |
| **New size together**            | **0.20 s** | **1.13 s** |

- The Mac takes 29 ms for the short book, so the Clara is 29 times slower.
- Without the word cache, shaping takes 2.6 times as long for the short book
  and 4.7 times for the long one.
- Drawing a page of 21 lines with an empty glyph cache takes 114 ms, against
  about 2.2 ms on the Mac, a factor of about 50. The rasteriser was not
  optimised and drew 133 glyphs in oversized boxes.

## Drawing experiment on the Clara, 2026-12-27

A throwaway program drew pages with Literata, a new rasteriser and tight glyph
boxes. It kept one image for each letter and quarter position. Medians of 20
runs. The columns with 30 lines have 1,297 glyphs and 130 images on the first
page.

| Work                                    | 30 lines, 33 px | Without hinting | 21 lines, 44 px |
| --------------------------------------- | --------------: | --------------: | --------------: |
| Set up outlines and hinting             |          1.8 ms |          0.1 ms |          1.8 ms |
| Clear the page                          |          0.5 ms |          0.5 ms |          0.5 ms |
| **Page, warm cache**                    |      **5.1 ms** |      **5.3 ms** |      **5.8 ms** |
| Outlines, read for each image           |          8.0 ms |          3.9 ms |          7.1 ms |
| Outlines, read for each letter          |          2.6 ms |          1.3 ms |          2.5 ms |
| Rasterise                               |          6.0 ms |          6.3 ms |          7.6 ms |
| **Page, empty cache**                   |     **18.8 ms** |     **14.7 ms** |     **19.8 ms** |
| **Next page, with the first in memory** |     **19.5 ms** |      **8.5 ms** |      **7.4 ms** |

- The whole pages read the outline again for each image. The next page of 33 px
  needed 46 new images and missed the limit of 15 ms. The engine now reads each
  outline once.
- The engine must open a font once, which took 5 ms.
- The user saw no difference between a lighter, a neutral and a darker gray
  table.

## Drawing pages, 2026-12-27

`engine/examples/draw.rs` on the Mac, with the default settings: Amaron, 38 px,
one step of thickness. Medians of 20 runs on two consecutive pages in each of
three novels, with the automatic hinter that the engine had then. The Clara is
estimated at 65 to 80 times the Mac, which replaces an earlier 50 (see
[the Clara against the Mac](#the-clara-against-the-mac)).
Overtaken on 2026-12-28: the factor [measured](#the-factors-measured) for a page
of text is 60 to 66.

| Work                        | Plain text | With italics | With small capitals |   The Clara |
| --------------------------- | ---------: | -----------: | ------------------: | ----------: |
| Glyphs on the page          |      1,083 |          869 |                 896 |             |
| Clear the page              |   0.011 ms |     0.012 ms |            0.012 ms | 0.7 to 1 ms |
| **Page, warm cache**        |   0.066 ms |     0.056 ms |            0.056 ms |   4 to 5 ms |
| **Next page**               |   0.127 ms |     0.176 ms |            0.145 ms |  8 to 14 ms |
| Of which new glyphs         |   0.062 ms |     0.120 ms |            0.087 ms |  4 to 10 ms |
| **Page, empty cache**       |   0.345 ms |     0.394 ms |            0.558 ms | 22 to 45 ms |
| Set up the hinter for fonts |   0.107 ms |     0.183 ms |            0.182 ms |        gone |

- A new letter takes 1.3 µs for the outline with hinting, 0.2 µs for thickness
  and about 4 µs for its four images. Without hinting, as now, the outline
  takes 0.4 µs.
- Glyph images are padded to a multiple of 16 pixels in width. The compiler
  blends 16 pixels at once on the Clara, but the rest one by one. On the Mac
  the padding took blending from 0.071 to 0.055 ms.
- Coarser curves and adding up integers instead of `f32` did not make
  rasterising faster.
- The images of one page take up to about 420 KB, and those of four whole
  chapters of 36 to 168 pages 260 to 760 KB.
- The experiment above already took 4.6 ms on the Clara for 1,297 smaller
  glyphs, more than a factor of 50 gives.
- Some next pages take longer. Of 6,010 page turns in ten books, half took up to
  0.07 ms on the Mac, 95 percent up to 0.09 ms and 99 percent up to 0.19 ms,
  which is 12 to 15 ms on the Clara. About 35 took more than 0.3 ms, or 20 to
  24 ms. The slowest took 1.1 ms, or at least 70 to 90 ms. The cache was
  emptied 15 times.
- Slow pages need many new letter images, mostly because of new fonts or sizes,
  such as at a chapter opening, or because the cache was emptied. In another run
  over 16 whole books, 60 of 5,692 turns took more than 0.3 ms: 37 brought a new
  font or size, 12 came at or right after the emptying of the cache, and 11 had
  neither cause.

### Overlapping contours

In many letters of Amaron and Source Serif 4 the outline overlaps itself or
another contour. The "H" of Amaron is one contour that crosses itself, and that
of Source Serif 4 has seven contours. Pixels at the edges of such places become
too dark. This was compared with a slow reference that counts them once, for 80
common characters at 38 px in all four positions.

| Font           | Characters with a pixel over 0.15 too dark | Worst |
| -------------- | -----------------------------------------: | ----: |
| Amaron         |                                         44 |  0.39 |
| Literata       |                                          0 |  0.01 |
| Source Serif 4 |                                         60 |  0.37 |

This is with one step of thickness. Without it, Amaron has 33 such characters
and Source Serif 4 has 54. Enlarged, some joints look slightly darker. At normal
size it was not visible on a computer screen.

Since 2026-12-28 the engine drops the edges inside of a letter before it draws,
so that all places count once:

- No pixel of any glyph in the regular, italic and bold of the three fonts at
  25, 38 and 60 px, 41,658 images, is more than 0.013 from the slow reference.
- On a page of a novel at 38 px, 1.3% of the pixels with ink become lighter in
  Amaron and 2.6% in Source Serif 4, mostly by one of the 16 levels and by at
  most 4 and 7. No pixel becomes darker. Literata stays the same.
- A new letter takes 2 µs more on the Mac, on top of about 5 µs. On pages of
  two novels with tables and drop caps in the engine, old and new in turns, a
  page with an empty cache went from 0.31 to 0.38 ms to 0.45 to 0.56 ms, mostly
  0.13 to 0.23 ms more, and the next page took up to 0.05 ms more. A page whose
  letters are all in the cache takes the same time. At 80 times, that is 10 to
  18 ms more for the first page on the Clara and up to 4 ms for a next one.
  [The second run](#the-second-run-on-the-clara-2026-12-28) ran this code, but
  did not measure the difference. The factor that it
  [measured](#the-factors-measured) for a page of text is 60 to 66, not 80.

### Fitting letters to pixels

The engine fits the heights of each font to rows of pixels and does not hint.
Until 2026-12-28 it stretched all letters upwards by one factor, so that the
height of the "x" was a whole number of pixels, since
[later](#thickness-and-whole-pixels) with the edges that thickness adds. That is
"stretch" below. Now [capitals and tall letters](#capitals-and-tall-letters) are
fitted too. Before 2026-12-27 the engine could also use skrifa's automatic
hinter, "on" below, which fits each letter on its own.

The heights of letters in Amaron without thickness, in pixels above the
baseline:

| Size  | Hinting | b, h, k |    d |    l |    x |    z |
| ----- | ------- | ------: | ---: | ---: | ---: | ---: |
| 33 px | on      |    25.0 | 25.5 | 25.4 | 17.0 | 17.0 |
| 38 px | off     |    29.4 | 29.4 | 29.4 | 19.7 | 19.5 |
| 38 px | on      |    29.0 | 29.5 | 29.3 | 20.0 | 19.5 |
| 38 px | stretch |    29.9 | 29.9 | 29.9 | 20.0 | 19.8 |
| 44 px | on      |    34.0 | 34.5 | 33.9 | 23.0 | 22.9 |

- With hinting, capitals and most small letters start and end on whole pixels,
  and round letters no longer extend below the baseline. Without hinting or
  stretching, the tops of small letters are gray.
- The serifs at the top of tall letters slope a little in Amaron, and the
  hinter treats them differently in each letter. The top of a "d" is then a
  gray row above that of an "h". One can see it at four times the size. The
  tall letters of Literata stay equal.
- With stretching, all heights matched in a sample. It only fitted the "x", so
  other tops could be partly gray: the "T" of a heading in the page images, in
  Amaron and Literata, had a half gray row at the top, where the hinter had
  made it solid. The sloped serif of an "x" in Amaron at 38 px covers its top
  row only 67 to 93%. In Literata that row is full.
- For all styles of the built-in fonts from 28 to 60 px, the factor for
  stretching without thickness is between 0.967 and 1.035. It is still the
  factor up to the height of the "x", so round letters extend up to 0.7 pixels
  below the baseline at 44 px, and in italics some others do too.
- On 2026-12-27 the user compared both on the Clara, on one page shown as A and
  B without saying which was which, and chose A, which is stretching, because it
  looked clearer.

### Thickness and whole pixels

Thickness moves every edge of a letter out by 0.075 px per step. Until
2026-12-28 it did so after the "x" was fitted, so the flat edges left their rows
of pixels. Now the stretch counts the two added edges, and each letter moves up
by one of them. Measured on the Mac on 2026-12-28, on letter images from a
throwaway test. Nothing here is seen on the Clara **[U]**.

The ink in the row just outside a flat edge at 38 px, before, as a share of full
ink. Now it is 0% in all of them:

| Thickness | Below the baseline | Above the "x" and "z" |
| --------: | -----------------: | --------------------: |
|         0 |                 0% |                    0% |
|         1 |                 7% |                    7% |
|         3 |                20% |                   20% |
|         6 |                47% |                   47% |

This is so for the "x" and "z" of Amaron, Literata, Source Serif 4 and
the user's own font, except above the "z" of Amaron, with 0, 0, 7 and 27%. That
"z" is 0.16 px lower than the "x", so its top row is 87% full at every step.
Round bottoms, as of "b" and "d", still reach below the baseline, as without
thickness.

- Without thickness, all 5,125,632 letter images of those four families, in four
  styles, at 24 to 70 px, with every glyph at all four positions, are byte for
  byte as before.
- At thickness 1, the default, the "x" is now a pixel higher at some of the
  47 sizes, and lower at none: Amaron at 24, 26, 49, 51, 53 and 55 px, Literata
  at 24, 26, 28, the even sizes from 38 to 52 and 60, 62 and 64 px, Source
  Serif 4 at the odd sizes from 35 to 57 px, and the user's own font at 28, 39,
  48, 59 and 68 px.
- At 38 px and thickness 1 the "x" of Amaron stays 20 px high, and its letters
  are 0.15 to 0.22 px lower from bottom to top than before. That of Literata
  goes from 19 to 20 px, and those of Source Serif 4 and the user's own font
  stay. The "x" of Amaron at 38 px grows from 20 to 21 px between steps 5 and 6.
- Drawing takes as long as before. With `examples/draw` on a page of a novel, the
  next page took 0.14 ms before and after, and a page with an empty cache 0.42
  and 0.41 ms, medians of 9 runs.

Capitals and tall letters were not fitted yet. The ink in the highest row of "H"
and "l" at 38 px and thickness 1 is below. 100% is a crisp top, a few percent
are a faint row over a full one, and about 50% is the softest:

| Font           | "H" before | "H" after | "l" before | "l" after |
| -------------- | ---------: | --------: | ---------: | --------: |
| Amaron         |         7% |       93% |        93% |       73% |
| Literata       |        20% |       40% |        60% |      100% |
| Source Serif 4 |        53% |       40% |        93% |       73% |
| Own font       |        80% |       67% |        33% |       20% |

### Capitals and tall letters

Since 2026-12-28 the tops of "H" and "l" are on whole rows, like that of the
"x" ([the design](design.md#5-text)). Measured on the Mac on 2026-12-28, at
thickness 1, on letter outlines and images from a throwaway test. "Before" fits
the "x" alone. The sizes of 8, 8.5, 9, 9.5 and 10 pt are 33, 35, 38, 40 and
42 px.

The top of a letter above the baseline, in pixels, with the ink in its highest
row:

| Font and size    |  "H" before |     "H" now |  "l" before |     "l" now |
| ---------------- | ----------: | ----------: | ----------: | ----------: |
| Amaron, 8 pt     |  22.92, 93% | 23.00, 100% |  25.34, 27% |  25.00, 93% |
| Amaron, 8.5 pt   |  24.28, 27% | 24.00, 100% |  26.84, 80% |  27.00, 93% |
| Amaron, 9 pt     |  26.96, 93% | 27.00, 100% |  29.80, 73% |  30.00, 93% |
| Amaron, 9.5 pt   |  28.33, 33% | 28.00, 100% |  31.30, 27% |  31.00, 93% |
| Amaron, 10 pt    |  29.69, 67% | 30.00, 100% |  32.82, 73% |  33.00, 93% |
| Literata, 8 pt   | 22.98, 100% | 23.00, 100% |  25.14, 13% | 25.00, 100% |
| Literata, 8.5 pt |  24.68, 67% | 25.00, 100% |  27.00, 93% | 27.00, 100% |
| Literata, 9 pt   |  27.42, 40% | 27.00, 100% | 30.00, 100% | 30.00, 100% |
| Literata, 9.5 pt |  28.80, 80% | 29.00, 100% |  31.51, 47% |  32.00, 93% |
| Literata, 10 pt  |  30.19, 20% | 30.00, 100% | 33.01, 100% | 33.00, 100% |

The ink in the highest row of each letter, before > now, in percent. 100 is a
crisp top, a few percent are a faint row over a full one, and about 50 is the
softest. A range covers the letters of a column:

| Font and size    |   "H E T" |    "l d h b k" | "0 2 3 6 8 9" |      "1" |     "4" |     "5 7" |
| ---------------- | --------: | -------------: | ------------: | -------: | ------: | --------: |
| Amaron, 8 pt     |  93 > 100 | 27-33 > 93-100 |       27 > 27 |  100 > 7 | 27 > 27 |  93 > 100 |
| Amaron, 8.5 pt   |  27 > 100 |        80 > 93 |       60 > 40 |  40 > 13 | 67 > 40 |  27 > 100 |
| Amaron, 9 pt     |  93 > 100 | 73-80 > 93-100 |       33 > 40 |   7 > 13 | 40 > 47 |  93 > 100 |
| Amaron, 9.5 pt   |  33 > 100 |    27 > 93-100 |       73 > 40 |  47 > 13 | 73 > 40 |  33 > 100 |
| Amaron, 10 pt    |  67 > 100 | 73-80 > 93-100 |        7 > 40 |  80 > 13 | 13 > 40 |  67 > 100 |
| Literata, 8 pt   | 100 > 100 |       13 > 100 |       40 > 40 |  27 > 27 | 20 > 20 | 100 > 100 |
| Literata, 8.5 pt |  67 > 100 |       93 > 100 |       13 > 40 | 100 > 27 | 93 > 20 |  67 > 100 |
| Literata, 9 pt   |  40 > 100 |      100 > 100 |       93 > 60 |  80 > 47 | 73 > 40 |  40 > 100 |
| Literata, 9.5 pt |  80 > 100 |    47 > 93-100 |    33-40 > 60 |  13 > 40 | 13 > 40 |  80 > 100 |
| Literata, 10 pt  |  20 > 100 |      100 > 100 |    73-80 > 60 |  60 > 47 | 53 > 33 |  20 > 100 |

- "O" goes as the round digits, except from 80 to 60 in Literata at 10 pt.
- Up to the height of the "x" every point of an outline stays where it was, and
  the "x" looks as before. What is higher moves, also the round tops of letters
  as "o". A straight edge or a curve with a point above the "x" is drawn anew
  between its ends, so pixels below that height can change too, as in "A", "V"
  and italic strokes. At 9 pt they change by at most 1 of the 16 gray levels in
  upright Amaron, and by at most 3 in upright Literata.
- "b", "d", "h" and "k" move with the "l", which is as high in these fonts.
- At 24 to 70 px and thickness 1, the tops of "H" and "l" of the built-in
  upright fonts moved by at most 0.50 px.
- "5" and "7" are as high as the "H" in both fonts and are fitted with it. The
  other digits are a little higher than the "H", the round ones as "O" is, and
  are not on a row. They move with the map, and whether that makes them crisper
  or softer depends on the size. The "0" of Literata at 8.5 pt gets softer, from
  13% to 40%. In the user's own font, "1", "3" and "4" are also as high as the
  "H". In Source Serif 4 all digits are lower than it.
- At 9 pt the "f" of Amaron goes from 100% to 20% and the dot of its "i" from
  20% to 40%. In Literata the "f" stays at 60% and the dot goes from 47% to 40%.
- In the user's own font at 9 pt and thickness 1, the two rows between the dots
  of "Ö" and the "O" had at most 20% and 7% ink, and now have 40% and 27%.
- At every size from 24 to 70 px in steps of 1/8 px, at thickness 0, 1 and 6,
  the tops of "x", "H" and "l" of the built-in upright fonts are within 0.03 px
  of a row. So the fit needs no whole number of pixels as the size.
- Drawing takes as long as before. With `examples/draw` on a page of about 1,100
  letters in Amaron at 9 pt, the next page took 0.31 ms before and after, and a
  page with an empty cache 0.54 and 0.55 ms, medians of 9 runs.
- Nothing was judged better by eye. On 2026-12-28 the user compared both on the
  Clara, with a switch in a test version, and could hardly tell them apart.

For whole pages, the half-toned ink was counted on 48 text pages of four real
books, as the sum of min(ink, 255 - ink) over the pixels. Below is the median
change against the fit of the "x" alone, where less is sharper. "No fit" has no
vertical fitting at all, not even that of the "x":

| Size   | Amaron, no fit | Amaron, fit | Literata, no fit | Literata, fit |
| ------ | -------------: | ----------: | ---------------: | ------------: |
| 8 pt   |          +2.8% |       -0.6% |            +6.5% |         +0.1% |
| 8.5 pt |          +1.5% |       -0.9% |            +0.5% |         -0.7% |
| 9 pt   |          +0.8% |       -0.7% |            -1.9% |         -1.4% |
| 9.5 pt |          +0.8% |       -0.8% |            -2.0% |         -1.1% |
| 10 pt  |          +0.9% |       -1.2% |            +0.5% |         -0.3% |

- The fit was sharper on all 48 pages in Amaron at every size, and in Literata
  from 8.5 to 10 pt, but on none at 8 pt.
- This is weak evidence. In Literata at 9 and 9.5 pt no fit at all scores best,
  so the count also reacts to where the edges of serifs and crossbars happen to
  fall.

One more height, that of the digits, was tried and not taken:

- Fitting the height of "7" changed no page in Amaron, Literata and
  the user's own font, where it is as high as the "H". In Source Serif 4, whose
  digits are all lower than the "H", it changed 114 of 136 pages and made digits
  crisper.
- Fitting that of "0" changed 456 of 544 pages. In Amaron the round digits and
  "O" then become solid on the row of the capitals at all five sizes, which
  removes the overshoot that the font gives them. In Literata they end a whole
  pixel above the "H" at 9 and 10 pt. Whole pages gained no more than with the
  fit of "H" and "l" alone, and mostly less.

## Reading a library, 2026-12-27

`engine/examples/library.rs` read all books of a private library on the Mac in a
release build. It parses every spine file, applies the CSS and builds the
blocks.

- 20 s in total. The slowest book takes 0.12 s, and it is also the longest one.
  Peak memory is 21 MB.
- At a factor of 29 the average book would take about 0.2 s on the Clara, and
  the slowest 3.4 s. These estimates are high: the Clara later
  [measured](#the-factors-measured) 14 to 24 times the Mac for reading.
- Before `style` looked rules up by class, id and element name, the whole
  library took 25 s and the slowest book 0.46 s. Almost all of that book's time
  went into comparing every rule with every element, not into parsing the
  sheets. The blocks of all books are the same before and after.
- Every book opens. Of 70,730 spine files, 8 are malformed XML, in four books,
  and 1 is missing.
- 18 % of the books have no usable table of contents. In two of these the NCX is
  malformed. One book names its NCX with the wrong media type, and two name
  theirs only by media type.
- 35 % of the books have the language `und` and 23 books have none.
- 492 of 64,838 table of contents entries point to a file or an anchor that
  the reading order does not have. In 351 of them the anchor does not exist in
  the file.
- simplecss needs time in proportion to the square of the text length, so
  `style` hands it one rule at a time. Before that, the book with the largest
  style sheet (about 390 kB) took 1.9 s.

### Sizes that could end the process

A failed allocation or a stack overflow ends the whole process, so inside Nickel
it would end Nickel. Throwaway Python scripts (`zipfile` and `expat`) read all
EPUB files in the library on 2026-12-28:

- The largest file inside a book has about 10 MiB when unpacked. The engine
  refuses more than 64 MiB.
- Elements are nested at most 15 deep, in 73,802 HTML and XML files.
- `engine/examples/render.rs` on the Mac drew a test chapter with 5,000 nested
  `div` elements, and overflowed its stack with 50,000 (2026-12-27).

Since 2026-12-30 the engine also refuses a file that nests more than 256 deep,
and has [limits against hostile books](#limits-against-hostile-books-2026-12-30).

## Laying out a library, 2026-12-27

`engine/examples/layout.rs` laid out the same books on the Mac with the
default settings: Amaron, 38 px, on the Clara's screen. The books have
1.190 × 10⁹ characters without white space.

| Count                                 | Left-aligned |        |  Justified |        |
| ------------------------------------- | -----------: | -----: | ---------: | -----: |
| Pages                                 |    1,161,991 |        |  1,135,555 |        |
| Lines                                 |   31,514,971 |        | 30,748,359 |        |
| Lines with spaces over 2 times normal |            0 |        |    351,092 |  1.1 % |
| Lines with spaces over 3 times normal |            0 |        |     15,434 | 0.05 % |
| Lines that are too wide               |            0 |        |          1 |        |
| Lines that end with a hyphen          |      824,156 |  2.6 % |  2,884,610 |  9.4 % |
| Lines with a hyphen after another one |          565 | 0.00 % |    118,206 |  0.4 % |

- The line that is too wide belongs to a word that fills several lines. It
  extends 1.6 px beyond its width.
- Only 1.6% of the left-aligned lines leave more than an eighth of the width
  free, not counting the last lines of paragraphs.
- At the width of the PocketBook Q, 788 px, 7.1% of the left-aligned lines end
  with a hyphen. 8.7% of the justified ones have spaces over 2 times normal.
- Reading and laying out took 97 s in total and 0.30 s for the slowest book.

The gate, with the times of the Mac multiplied by 29. These estimates were made
before [the run on the Clara](#the-gate-on-the-clara-2026-12-27), which has the
measured times. Drawing is not included:

| Work, left-aligned                                          | Books or chapters | The Mac | The Clara |  Limit |
| ----------------------------------------------------------- | ----------------: | ------: | --------: | -----: |
| Open a novel and prepare the first page of its longest file | 11 % of the books |  5.8 ms |    167 ms | 250 ms |
| Read and lay out a novel                                    | 11 % of the books |   37 ms |     1.1 s |    3 s |
| The same novel at a new size                                | 11 % of the books |  6.3 ms |    0.18 s |        |
| Read and lay out a long chapter                             |       90 chapters | 15.7 ms |    0.45 s |    1 s |
| The same chapter at a new size                              |       90 chapters |  3.1 ms |     90 ms | 150 ms |

These are medians. A novel has 400,000 to 500,000 characters without white
space, and a long chapter 200,000 to 240,000, which is about 265,000 with it.
Justified text takes the same time, and 0.3 to 0.5 ms less at a new size.

- Peak memory on the Mac was 8 to 11 MiB for four novels laid out file by file,
  12 MiB for the longest book, and 24 MiB for the book with the longest file in
  the library (about 520,000 characters). Page images and glyph bitmaps come on
  top. On the Clara, [the second run](#background-work-and-the-cache) measured
  up to 17 MiB with the background work of long books.
- Two changes made shaping faster. A variable font computes the width of a
  glyph each time, so `text` now keeps the widths of each face. The widths of
  the two parts of a hyphenated word now come from the shaped word, unless the
  break divides a ligature. A novel went from about 58 to 36 ms.
- The first page needs the main text style. Finding it in the five largest
  files instead of one took the first page from 2.8 to 5.8 ms. The number of
  books that show most of their text more than 1 px off the user's size fell
  from 21 to 8. With all files it would be 1, but that takes as long as reading
  the whole book.
- On 2026-12-28 it fell from 8 to 2. Six books had most of their text at 25 to
  43 px instead of 38, because their largest files are chapters or letters in
  another size, or because the text is divided over several paragraph styles.
  Now the most common size counts first, and 15 more files are read if less than
  75% of the text in the five has it. That happens in 19 books. No other book
  gets another main style. In the two that remain, two sizes have half of the
  text each, or about 340 small files hide the main size. In the books with more
  files to read, finding the style takes about 5 ms more on the Mac, and 14 ms in
  the slowest. By a factor of 25 that is 0.13 and 0.35 s on the Clara at each
  opening. In the others it takes 0.05 ms more.
- A left-aligned chapter took 5.0 ms at a new size until the breaker stopped
  considering lines that leave more than 19% of the width free. The share of
  lines that end with a hyphen went from 2.55% to 2.62%.
- A font with an axis for optical size needs new shapes when the size crosses 8,
  14 or 24 points. A long chapter then takes about 17 ms on the Mac, or 0.5 s on
  the Clara. Amaron has no such axis.

### Tight word spaces

Justified lines could shrink their word spaces by a third, and words then
seemed to run together. These are the shares of lines in the whole library, for
the largest part that a space may lose. "Tight" lines have spaces that are over
20% narrower than normal.

| Font, size and text width | Limit   | Tight | Over 2 times | Over 3 times | Hyphens | After another |
| ------------------------- | ------- | ----: | -----------: | -----------: | ------: | ------------: |
| Amaron, 38 px, 1024 px    | third   | 7.3 % |        0.8 % |       0.04 % |   8.7 % |         0.3 % |
|                           | quarter | 2.7 % |        1.1 % |       0.05 % |   9.4 % |         0.4 % |
|                           | fifth   | 0.1 % |        1.5 % |       0.06 % |   9.8 % |         0.5 % |
|                           | sixth   | 0.0 % |        1.7 % |       0.07 % |  10.1 % |         0.6 % |
| Literata, 40 px, 960 px   | third   | 6.1 % |        4.5 % |        0.4 % |  12.1 % |         1.2 % |
|                           | quarter | 2.3 % |        6.0 % |        0.5 % |  12.7 % |         1.4 % |
|                           | fifth   | 0.1 % |        7.2 % |        0.6 % |  13.0 % |         1.5 % |
|                           | sixth   | 0.0 % |        8.1 % |        0.6 % |  13.2 % |         1.6 % |

No line was too wide in either font, except one or none with Amaron. We chose a
quarter after looking at the pages with the most tight lines:

- With a third, words in Literata nearly touch, since its space is only 0.2 of
  the text size.
- With a quarter, the tightest lines in Literata are close but every space is
  clear. In Amaron the narrowest space is still 0.21 of the text size, as wide
  as a normal one in Literata.
- With a fifth or a sixth, the pages gain little there, and more lines become
  loose.

### Loose lines

Measured on every 20th book with Literata at 40 px and a limit of a third:

- In 85% of the lines with spaces over 3 times normal, the next word has no
  place for a hyphen. About 1% precede numbers or web addresses, and 14% a word
  that could be hyphenated. The breaker then avoids a worse line or a second
  hyphen nearby.
- The text size matters most. At 44 px instead of 40 px, 7.7% of the lines have
  spaces over 2 times normal, instead of 4.5%.
- At the width of the PocketBook Q it is 22% of the lines.
- Greater demerits for hyphens lowered consecutive hyphens from 2.3% to 1.2% of
  the lines, and barely changed the number of loose lines.
- Deeply nested lists used to leave no width at all on the Q, so insets now
  take at most half of the text width.

### Kerning with a hyphen, 2026-12-28

The breaker measured a hyphenated part without the kerning between its last
letter and the hyphen, and one that ends at a soft hyphen with a space too much.
In Amaron 27% of the places for a hyphen were up to 0.1 of the text size too
wide, or 3.6 px at 38 px. In Source Serif 4, 18% were too narrow, by up to 1 px.
Now both agree with what is drawn, for 254,701 places in the words of 119 books,
in the regular, italic and bold of the three fonts. The whole library, before
and after:

| Font, size and alignment |     Pages | Pages that change | Share of the books | Too wide before | After |
| ------------------------ | --------: | ----------------: | -----------------: | --------------: | ----: |
| Amaron, 38 px, left      | 1,159,481 |             2,084 |               29 % |               0 |     0 |
| Amaron, 50 px, left      | 1,935,600 |            17,718 |               69 % |               0 |     0 |
| Amaron, 38 px, justified | 1,133,033 |            14,022 |               72 % |               1 |     1 |
| Source Serif 4, 38 px    | 1,140,391 |             3,832 |               42 % |             298 |     1 |

Reading and laying out 9 % of the books took 10.05 to 10.09 s before and 10.11
to 10.21 s after, in three runs each. All of this was measured before tables and
drop caps. A hyphen between two styles in a word, and one at a soft hyphen
after a letter that is kerned with it, are now measured as drawn too.

## Letters from other fonts, 2026-12-28

A word with a letter that Amaron lacks and another built-in font has is now set
in [that font](fonts.md#missing-letters). The code before and after was run in
turns on the Mac.

| Whole library, default settings |        Before |         After |
| ------------------------------- | ------------: | ------------: |
| Pages                           |     1,161,991 |     1,161,993 |
| Lines that are too wide         |             0 |             0 |
| Read and lay out, two runs      |  96.7, 96.4 s |  96.8, 97.2 s |
| First layout of a novel         | 37.2, 36.9 ms | 37.1, 37.3 ms |

- 56 books have a word from another font. The glyphs and their places on every
  page of all other books are the same as before.
- `bench`, medians of five runs, changed by 1.6 ms at most. That is the
  processor time for the long book, which has Greek: 154.1 to 155.7 ms (1.1%).
  The first page took as long as before, and so did `engine/examples/draw.rs`.
- Peak memory of a program that opens a book as the plugin does, draws three
  pages and lays out the rest of the file: 0.25 MiB more for the short book
  (8.4 to 8.7 MiB) and 0.3 MiB more for a book with Greek (9.6 to 9.9 MiB).

The programs for the devices now hold the files of Literata and Source Serif 4,
3.9 MB together:

| File for the Clara BW            | Before, bytes | After, bytes |
| -------------------------------- | ------------: | -----------: |
| `bench`                          |     4,717,128 |    8,642,384 |
| `prototype`                      |     4,694,880 |    8,620,392 |
| `libtreader_engine.so`, stripped |     4,576,676 |    8,502,204 |

The Clara ran this code later. How long the first word from another font takes
there is not measured.

## An own font, 2026-12-28

The user's own font, version 3.001, from the `fonts` folder, as its two
variable files and as four static files derived from them with fontTools. All on
the Mac. The Clara's times are in [the second run](#the-users-font).

| Whole library, left-aligned | Amaron, 38 px |     Own font, 38 px |     Own font, 50 px |
| --------------------------- | ------------: | ------------------: | ------------------: |
| Pages                       |     1,159,485 |           1,173,528 |           1,960,246 |
| Lines that are too wide     |             0 |                   0 |                   0 |
| Empty boxes                 |        52,279 |              43,962 |              43,962 |

This section was measured before tables, drop caps and the
[counting of overlapping contours](#overlapping-contours). With all three, the
whole library has 1,159,512 pages in Amaron at 38 px, 1,935,920 at 50 px and
1,173,549 in the user's own font at 38 px, and no line is too wide.

- With Amaron, every glyph is where it was before this code, on all pages.
- The static files give the same counts as the variable ones. Turned into
  OpenType files with CFF outlines by fontTools, they draw a test page with no
  pixel more than one of the 16 gray steps away.
- With the user's own font, 4,626 glyphs still come from a built-in family, in
  28 books (Amaron), 12 (Literata) and 4 (Source Serif 4). That font has no
  U+2010 or U+2011, so a word with one of these hyphens would move too. No book
  in the library has them.
- 200 word and style cases are shaped exactly as `hb-shape` shapes them.
- Letter images at 38 and 50 px were compared with FreeType without hinting.
  Where contours overlap, as they do in these variable fonts, single pixels
  were too dark by up to 0.33, as in [Amaron](#overlapping-contours). With the
  overlaps removed by fontTools, no pixel differed by more than 0.07. Since
  overlaps are counted once, 900 of 1,264 glyph images of the user's font (four
  styles at 38 and 50 px, Latin letters and signs) have overlaps, and no pixel
  is more than 0.01 from a reference that counts each place once.
- The "x" of the italic of the user's font is higher than its other small
  letters. Fitting it left their tops 45 to 60% gray. The engine now fits the "v"
  there, see [the design](design.md#5-text).

| Peak memory                      |   Book 1 |   Book 2 |
| -------------------------------- | -------: | -------: |
| Amaron                           | 13.4 MiB | 14.2 MiB |
| Own font, two variable files     | 14.7 MiB | 15.4 MiB |
| Own font, four static files      | 14.2 MiB | 14.7 MiB |

- This is a program that opens a book as the plugin does and turns 30 pages.
- Choosing the user's font takes 0.3 ms from a folder with its two files, and
  3 ms if the folder also has 100 other fonts and their `._` files. The files
  were in the system's cache. On the Clara a first search of a full folder reads
  from storage, and that is not measured. With the files in the cache it took
  [8.7 ms](#the-users-font) there.
- `libtreader_engine.so`, stripped, grew from 8,999,620 to 9,033,588 bytes.

## Pictures, 2026-12-28

All on the Mac, in a release build. **None of these figures is measured on the
Clara,** whose times for pictures came
[later](#opening-a-book-for-the-first-time). A throwaway program drew every
picture on every page of the library once through the engine's code, at the size
the default settings give it.

| Picture |  Drawn |  Median | 95th percentile | 99th percentile | Largest | Most memory |
| ------- | -----: | ------: | --------------: | --------------: | ------: | ----------: |
| JPEG    | 15,073 | 0.64 ms |          5.1 ms |           11 ms |   36 ms |       51 MB |
| PNG     |  6,491 | 0.05 ms |          5.3 ms |           12 ms |   55 ms |       12 MB |
| GIF     |    697 | 0.79 ms |          2.5 ms |          2.7 ms |  3.3 ms |      0.8 MB |

- The times and memory include reading the file from the book. The memory comes
  on top of the page image.
- 434 pictures were not drawn: 379 SVG files, 52 that are not in the book and 3
  empty ones. 4 of the 52 are written into their address (`data:`). Nothing
  crashed.
- At 30 to 80 times the time of the Mac, the slowest picture was estimated at
  1.5 to 4 s on the Clara, and an ordinary one at some tens of milliseconds.
  These estimates were too high: pictures take
  [19 to 30 times](#the-factors-measured) as long there.
- The most memory is for one large progressive JPEG.
- The size of a picture is in the first 4 KB of 94 of 100 different files, and
  in the first 64 KB of all but 12.

### Against the code before pictures

The code before drew a box of a third of the text height for each picture. Old
and new ran in turns.

| Work, on the Mac                                  |     Boxes |       Pictures |
| ------------------------------------------------- | --------: | -------------: |
| Lay out the whole library, total                  |      97 s |           97 s |
| The same, pages                                   | 1,161,993 |      1,159,892 |
| The same, peak memory                             |     44 MB |          60 MB |
| Open at the page of the slowest PNG               |     12 ms |          66 ms |
| Open at the cover with the largest JPEG file      |      5 ms |          49 ms |
| Open at the progressive cover that takes most RAM |      3 ms |          28 ms |
| Open at a file with about 340 pictures            |      2 ms |          10 ms |
| `bench`, what it measured before                  |      same |           same |
| `bench`, draw the first page, short and long book |           | 6.2 and 6.6 ms |
| `libtreader_engine.so`, stripped, bytes           | 8,502,204 |      8,966,100 |

- Drawing pages of text takes the same time as before, and so does opening a
  book at a page of text.
- Most of the 16 MB more at the peak is for one JPEG of about 11 MB whose size is
  more than 1 MB into its file. To find the size, layout reads the whole file,
  which takes 14 MB. Drawing it takes 30 MB.
- "Open" is from opening the book until its page is drawn.

### Damaged and huge pictures

The decoders were given a damaged file, a file cut at two thirds and a file that
claims 60,000 x 60,000 pixels. The first two gave an error, except that a
progressive JPEG was drawn despite the damage.

| Claims 60,000 x 60,000 | The decoder on its own                             |
| ---------------------- | -------------------------------------------------- |
| zune-jpeg              | Refuses more than 16,384 pixels on a side          |
| png                    | Fails at the first row, as the data does not match |
| png, interlaced        | Accepts it and asks for a buffer of 900 MB         |
| gif                    | Accepts a frame of 3.6 GB                          |

A picture need not lie about its size to take much memory. Files of 4,096 x
4,096 pixels and at most 0.6 MB made the engine take 214 MB for a progressive
JPEG, 202 MB for one with its colours one after another and 180 MB for a CMYK
one that it then could not draw. The decoder keeps all of such a picture. At
the engine's limit for these, a progressive JPEG takes 107 MB. The largest
picture in the library has 6.5 million pixels.

So the engine refuses large pictures before a decoder sees them
([the design](design.md#4-style)). 400,000 randomly changed copies of 66
pictures, a quarter of them with overflow checks off, caused no panic. The
slowest took 40 ms and the most memory was 53 MB.

## Lists, preformatted lines, superscripts and padding, 2026-12-28

On the Mac, in release builds, against the code just before them. Old and new
ran in turns, twice for the whole library and five times for `bench`. Nothing
is measured on the Clara.

| Work, on the Mac                             |    Before |     After |
| -------------------------------------------- | --------: | --------: |
| Read the whole library (`library`), total    |    21.5 s |    22.0 s |
| Lay out the whole library (`layout`), total  |    98.7 s |    99.1 s |
| The same, peak memory                        |   60.4 MB |   60.1 MB |
| Novels: first layout, new size               | 37.8, 6.4 | 37.8, 6.3 |
| `bench`: first page ready, short, long book  |  5.5, 7.7 |  5.5, 7.7 |
| `bench`: lay out the long chapter            |   19.4 ms |   19.3 ms |
| `bench`: processor time, short and long book |   37, 158 |   38, 160 |
| `libtreader_engine.so`, stripped, bytes      | 8,966,100 | 8,999,620 |

Times without a unit are in ms. What changes on the pages, with the default
settings and at 50 px:

| All pages of the library    |     38 px |     50 px |
| --------------------------- | --------: | --------: |
| Pages before                | 1,159,892 | 1,935,398 |
| Pages after                 | 1,159,485 | 1,935,618 |
| Pages that changed          |    77,570 |   111,821 |
| Lines that are too wide     |         0 |         0 |
| Glyphs that leave the sides |         0 |         0 |

- 6,228 of 70,708 files change, in about 48 % of the books. A throwaway program
  hashed every glyph, picture and rule of every page to find them.
- Most of the books are changed only by the padding of a page about the book: 54
  of them get one page more at 38 px.
- A book that hides text in an `@media` block that now applies, or shows it
  there, has another count of characters. That is 10 files in 4 books, by at
  most 103 characters.

## Tables and drop caps, 2026-12-28

On the Mac, in release builds, against commit `a4f1169`. Old and new ran in
turns, twice for the whole library and five times for `bench`. Nothing is
measured on the Clara.

| Work, on the Mac                             |    Before |     After |
| -------------------------------------------- | --------: | --------: |
| Read the whole library (`library`), total    |    22.5 s |    22.5 s |
| Lay out the whole library (`layout`), total  |   102.9 s |   102.5 s |
| The same, peak memory                        |   63.9 MB |   62.0 MB |
| Novels: first layout, new size               | 38.9, 6.4 | 39.0, 6.7 |
| `bench`: first page ready, short, long book  |  5.8, 8.1 |  5.8, 8.2 |
| `bench`: new size, long chapter              |   4.17 ms |   4.25 ms |
| `bench`: processor time, short and long book |   39, 165 |   39, 166 |
| `libtreader_engine.so`, stripped, bytes      | 8,999,620 | 9,030,084 |

Times without a unit are in ms. A new size takes 2 to 7 percent longer, also in
books without tables and drop caps. That would be about 10 ms for a novel on the
Clara.

A throwaway program hashed every glyph, picture and rule of every page, before
and after:

| All pages of the library     |   24 px |     38 px |     50 px |     70 px |
| ---------------------------- | ------: | --------: | --------: | --------: |
| Pages before                 | 508,535 | 1,159,485 | 1,935,618 | 3,649,572 |
| Pages after                  | 508,301 | 1,159,178 | 1,935,385 | 3,649,344 |
| Files that changed           |   1,880 |     1,870 |     1,847 |     1,807 |
| Tables that stand in columns |     307 |       278 |       244 |       190 |

- Every changed file has a drop cap or a table. No line became too wide and no
  glyph left the screen, also with justified text and on a screen of 758 x 1024
  pixels.
- The library has 1,267 tables, 1,060 of them with text in two or more columns.
  At 38 px, 584 of these stay paragraphs because they would be hard to read,
  196 because of a picture or a list, and 2 because a word would be cut.
- 1,668 paragraphs in 33 books start with a drop cap.
- A whole table is one step of the layout. The slowest file with a table that
  changed has a step of about 2 ms, or 60 ms on the Clara. The slowest step of
  all files is still about 73 ms, in a file without either. The 60 ms are an
  estimate, at 30 times the Mac.

## Opening every book, 2026-12-28

Every EPUB now opens in tReader on the Clara, so a throwaway program opened every
book of the library with the engine as the plugin does, drew the page and the
pages beside it, and did the same at the end of the longest file. All on the
Mac, in a release build. No book failed to open. **The times for the Clara are
estimates:** 30 times the Mac's time for layout and 80 times for drawing.
Loading the engine, the plugin and the panel are not in them.

**The estimates that rest on drawing pictures are far too high:** later that day
the Clara measured them at [19 to 30 times](#the-factors-measured) the Mac, not
80. Do not take the seconds or the counts of first openings below as facts,
above all not 7.74 s and 177 books over 1 s. The slowest first page took 1.76
and 1.88 s in two runs there.

| Estimate for the Clara         | First opening | At the end of the longest file |
| ------------------------------ | ------------: | -----------------------------: |
| Median                         |        0.33 s |                         0.28 s |
| 95th percentile                |        1.04 s |                         0.97 s |
| 99th percentile                |        2.03 s |                         1.68 s |
| Slowest                        |        7.74 s |                         8.36 s |
| Books over the goal of 1 s     |           177 |                            133 |

- The slowest first opening is nearly all drawing: 96 ms on the Mac, against
  2 ms of layout.
- The slowest opening at the end of a file is nearly all layout: 253 ms on the
  Mac. Its 8.36 s rests on the factor for layout, which was measured on the
  Clara, but that book has not been tried there.

## Large pictures, 2026-12-28

**On the Clara,** the user opened three books then expected to have the slowest
or largest covers (books F, E and G of [the baseline](#the-books-of-the-baseline))
for the first time, with commit `688a84b`. All opened in under a second, with no
delay that the user noticed. Nobody timed them.

**So the factor of 80 does not hold for pictures.** Book F was estimated at
several seconds. Its page takes about 4 ms to lay out and 39 ms or more to draw
on the Mac, so by what the user saw, drawing it on the Clara takes less than
about 25 times as long. [The second run](#opening-a-book-for-the-first-time)
later timed these three, at 452, 957 and 439 ms, and measured the factor.
[The third run](#the-third-run-on-the-clara-2026-12-28) took 438 ms, 1.07 s and
438 ms.

### Where the time goes on the Mac

The first pages of the 30 books that open most slowly there, in total, the
median of five runs in a release build at commit `5bf9678`. 28 of them are slow
because of their cover: color JPEG files, 4 of them progressive, most with about
1,200 x 1,800 to 1,600 x 2,500 pixels, drawn smaller. The other 2 spend
their time in layout.

| Stage                         |   Time |
| ----------------------------- | -----: |
| Read the file from the book   |  87 ms |
| Decode to gray                | 376 ms |
| Scale                         |  89 ms |
| Dither and copy onto the page |  16 ms |

- In a sample of the processor, about 90% of decoding is Huffman decoding and 7%
  the inverse transform (IDCT). About a third goes into the two colors, which
  have to be decoded and are then thrown away.
- zune-jpeg has no NEON code for 32-bit ARM. On the Mac, decoding these covers
  without any intrinsics takes 5% longer.

### Tried and rejected

- **Decoding at a reduced size** (zune-jpeg's feature `scaled`, n/8 of the
  size): without intrinsics, 389 ms against 387 ms at full size. It also keeps
  all three colors of the whole picture in memory. No cover here is twice the
  size of the page or more, so 1/2 and 1/4 never apply.
- **One codegen unit and full link-time optimization:** the same time for
  decoding on the Mac. Taken on 2027-01-02 for
  [layout and size](#link-time-optimization-2027-01-02).
- **Faster scaling and dithering,** with windows of a fixed width and 16 pixels
  dithered at a time: the same pages pixel for pixel, scaling from 89 to 36 ms
  and dithering from 16 to 3 ms in the table above, and drawing the first pages
  of the whole library from 10.7 to 7.4 s on the Mac. Dropped, because large
  covers open fast enough on the Clara and the code should stay small.

## Pages and chapters of the whole book, 2026-12-28

On the Mac, in release builds. The Clara's times here are estimates, at 30 times
those of the Mac, which [the second run](#background-work-and-the-cache)
confirmed for the background work. Times over all books are from one
run with the default settings. The times and the memory were measured before
hyphens, overlapping strokes and own fonts were added.

| Work, once per book and look, over all books |  Median | 95th percentile | Largest | Clara, median and largest |
| -------------------------------------------- | ------: | --------------: | ------: | ------------------------: |
| All background work after the first page     | 28.4 ms |           94 ms |  365 ms |           0.85 s and 11 s |
| Its longest step                             |  1.0 ms |          4.8 ms |   77 ms |           30 ms and 2.3 s |

- The longest step is a single paragraph of about 360,000 characters, with its
  spaces. In 1 of 100 books a step takes over 9.5 ms, or 15 ms in a second run.
  In that run other programs were at work, and one step took 105 ms instead of 42.
- Drawing the page after the cover is not in these numbers. Its longest took
  51 ms, for a large picture. At the measured 19 to 30 times for pictures, that
  is 1 to 1.5 s on the Clara.

| Open at the middle file and draw the page, all books | Median | 95th percentile | Largest |
| ---------------------------------------------------- | -----: | --------------: | ------: |
| Without a cache                                      | 4.6 ms |         14.2 ms |   86 ms |
| With a cache                                         | 1.3 ms |          3.6 ms |   36 ms |

- In all these books, the page, its neighbors, the page numbers and the chapters
  were the same with the cache as without it. A later run with everything on this
  page gave the same result, in Amaron and in the user's own font. Other
  programs were at work then: the median was 6.0 ms without and 1.8 ms with the
  cache, and in that font 7.2 and 3.6 ms.
- The cache file of a book took 6 KB on average. With the pictures before each
  page start and chapter, which jumps need, it takes 8 KB.
- To notice a changed font, the files of an own font are hashed at each opening.
  That takes 0.33 ms for 1.8 MB. On the Clara, finding, reading and hashing
  those of the user's own font took 8.7 ms.
- The first estimate of the number of pages, right after opening at the cover,
  is off by 91 percent in the median book. It gets better with the first long
  file.
- `bench`, medians of three runs, for a book of about 500,000 characters: 5.0 ms
  until the first page without a cache, 2.0 ms with it, and 44 ms for the
  background work. For one of about 2,700,000 characters: 6.8, 2.8 and 250 ms. On
  the Clara, the short book later [opened](#background-work-and-the-cache) in 48 ms
  instead of 158.
- What `bench` measured before did not change by more than the runs differ, and
  neither did `layout`. `library` took 23 s before and 24 to 28 s now, because
  it also looks for the chapters.
- `libtreader_engine.so`, stripped, went from 9,116,124 to 9,167,900 bytes.
- All 1,159,512 pages of the library at 38 px have the same glyphs, pictures and
  rules as before. So had all pages at 50 px in the earlier run.

| Peak memory on the Mac, open at the longest file | Next pages | All background work |
| ------------------------------------------------ | ---------: | ------------------: |
| Book of about 500,000 characters                 |     8.8 MB |             15.4 MB |
| Book of about 2,700,000 characters               |    10.3 MB |             19.3 MB |
| The book with the most memory of five            |    16.2 MB |             33.6 MB |

## Links and notes, 2026-12-28

On the Mac, in release builds, against commit `da67c82`. Old and new ran in
turns, four times for `library` and three times for `layout`, and the table has
the medians. Other work ran on the Mac, so single runs differ by up to half.
Nothing is measured on the Clara.

| Work, on the Mac                            |    Before |     After |
| ------------------------------------------- | --------: | --------: |
| Read the whole library (`library`), total   |    24.3 s |    25.1 s |
| The same, peak memory                       |   25.4 MB |   52.1 MB |
| Lay out the whole library (`layout`), total |   118.7 s |   112.3 s |
| The same, peak memory                       |   52.1 MB |   53.7 MB |
| Novels: first layout, new size              | 41.4, 7.1 | 41.3, 7.1 |
| `libtreader_engine.so`, stripped, bytes     | 9,030,084 | 9,034,892 |

Times without a unit are in ms.

- All 1,159,178 pages at 38 px are as before. A throwaway program hashed every
  glyph, picture and rule of every page.
- `library` now holds all files of a book at once, to find where its links lead.
  The reader does not.
- The peak memory of `layout` differs by up to 9 MB between runs of the same
  program. A copy of `layout` that counted its own bytes in use had a peak of
  19.8 MB, before and after. In the file with the most added by links, they take
  0.6 MB.

## Jumping, 2026-12-28

On the Mac, in release builds. In each of 200 books, the reader jumped to the end
of every file from another one, and drew the page: 4,496 jumps, run twice. The
Mac was busy with other work. Nothing is measured on the Clara.

| A jump, on the Mac            |  Median |    95% |    99% |     Slowest |
| ----------------------------- | ------: | -----: | -----: | ----------: |
| Before the pages are counted  |  0.9 ms |   8 ms |  14 ms | 37 to 80 ms |
| With the page starts of files |  0.3 ms |   2 ms |   6 ms | 20 to 43 ms |

In 14 % of the books, a throwaway program read in the XML what comes first after
the target of a link or chapter. All of 3,548 followed links with text first
showed a page with that text, and so did all of 2,651 chapters. The page numbers
of 10,223 chapters and of 32,994 pages that were jumped to were right. In the
whole library, each of 1,787 link targets right before a picture opened the page
with it, also where the picture is at the bottom of a page of text.
`libtreader_engine.so` grows from 9,167,868 to 9,172,036 bytes. The jumps
themselves are not in it, as nothing in the plugin called them then. Each of the
5,986 notes of the library can be laid out on its own, and takes at most two
pages of the whole screen.

## Progress box, menu and panels, 2026-12-28

On the Mac with the default settings, from release builds and throwaway programs.
Medians of 21 runs, from the touch to the finished image, except the rows with
"first", which are one run. The Clara is estimated at 60 to 66 times the Mac, as
[measured](#the-factors-measured) for a page of text. The first note is partly
reading, at 14 to 24 times. Nothing here is measured on the Clara.

| Work                                             |      Mac | Clara, estimated |
| ------------------------------------------------ | -------: | ---------------: |
| Progress box with about 3,200 chapters           | 0.003 ms |           0.2 ms |
| First menu in a book                             |   0.7 ms |            45 ms |
| Menu again                                       |  0.06 ms |             4 ms |
| Number pad, first                                |   0.4 ms |            25 ms |
| One more digit                                   |  0.05 ms |             3 ms |
| Contents of about 3,200 chapters, first          |  0.34 ms |            20 ms |
| Contents of about 3,200 chapters, another screen |  0.06 ms |             4 ms |
| First note, with the reading of its file         |   1.7 ms |     25 to 110 ms |
| Menu with a title of about 62,000 characters     |  0.06 ms |             4 ms |

- Most of the time of a menu that is drawn again is the copy of the page below.
- The longest title of a contents entry in the library has about 62,000
  characters. The longest in the next two books have about 18,000 and 1,000. Only
  the first 250 are shaped. With all of them, the menu took 3.0 ms on the Mac.
- Against the commit before the box, in turns, three times over 119 books: opening
  with the first page 6.9 to 7.0 ms (before 6.9 to 7.1), preparing the pages
  beside the current one 0.17 ms (0.17), and a turn to a prepared page under
  0.0001 ms in both. The peak memory of the program was 49 to 58 MB (51 to 60).
- The marks are worked out once per count. In the book with about 3,200 chapters,
  the first turn after the count, which does this, took 1.7 to 1.8 ms (before 1.6
  to 1.8).
- 256 notes on every twelfth page of half of the books were all shown and
  closed, and 46 of them needed the button. The slowest took 68 ms on the
  busy Mac, because the whole file with the notes is read first, as it is for a
  jump there. At 14 to 24 times for reading, that is 1.0 to 1.6 s on the Clara.
- `libtreader_engine.so`, stripped, is 9,215,220 bytes. It was 9,172,036 before
  the box.
- A program tapped and swiped at random in 20 % of the books, 200 times in each,
  with sleep, closing and reopening. After each step it compared the saved
  place, the page, the panel and the progress box with what they should be, and
  found no fault. Another run in the same books, 300 touches each without sleep,
  found a flash at every sixth turn or jump and at nothing else.
- In all books, the contents give the page that a jump to the chapter shows,
  for each of 80,247 chapters.
- The strip for the box makes the 1,159,512 pages of the library 1,161,933, which
  is 0.2 percent more. On all of them, the box and the 10 px above it are free of
  ink before the box is drawn. With `strip` 0, all pages have the same glyphs,
  pictures and rules as before, and every seventh page the same pixels.
- The box has no rule that leaves out inner levels of chapters when there are
  many, because the outer level can be front matter only: with a limit of 150
  marks, one book got 2 marks instead of 105.

## The Text panel, 2026-12-28

On the Mac, an Apple M4 Pro, from a release build and a throwaway program that
opens a book as the plugin does, at the Clara's screen size. The time is from
the touch to the finished image, on a page in the middle of a chapter, after
the pages were counted. Medians of three taps, with other work on the Mac.
Nothing here is measured on the Clara.

The Clara estimate is 30 to 60 times the Mac: laying out the long chapter is
about [30 times](#the-factors-measured), and drawing a page of text about 60.

| Tap                               | Long chapter of the benchmark |      Clara, estimated | Longest chapter of a book, 82 pages |
| --------------------------------- | ----------------------------: | --------------------: | ----------------------------------: |
| Larger                            |                        7.7 ms |          0.2 to 0.5 s |                              5.8 ms |
| Smaller, back to the counted size |                        5.1 ms |          0.2 to 0.3 s |                              5.1 ms |
| Another family                    |                   15 to 17 ms |          0.5 to 1.0 s |                         10 to 11 ms |
| Back to Amaron                    |                        6.6 ms |          0.2 to 0.4 s |                              5.8 ms |
| Open the list of fonts            |                        0.5 ms |           15 to 30 ms |                              0.4 ms |

- The families were Literata, four static files made from Amaron under another
  name, and the two variable files of the user's own font. All files were in the
  system's cache. On the Clara an own family is first read from storage, which is
  not included.
- The page is laid out from the start of the chapter's counted pages or of the
  chapter, so a new size costs more late in a long chapter than near its start.
- Listing the families of a folder with 40 font files, ten families of four,
  took 0.7 ms, with the files in the system's cache. The names and styles come
  from two tables of each file.
- `libtreader_engine.so`, stripped, is 9,256,140 bytes and `libtreader.so`
  37,640.

## The names in the list of fonts, 2027-01-02

The list of fonts now draws each name in its own font, so the time to open it
above, from 2026-12-28, no longer holds. On the Mac, an Apple M4 Pro, from a
release build and a throwaway test, at the Clara's screen size. Medians of 300
runs.

| One screen of 13 own families          |       The Mac |     Clara, estimated |
| -------------------------------------- | ------------: | -------------------: |
| Search the folder and prepare the list |        1.8 ms |         50 to 120 ms |
| The same screen again                  | under 0.01 ms |         not measured |

- The families were made up for the test, from fonts of macOS and renamed
  built-in ones. Preparing the screen reads one file of each, 10.4 MB together,
  and 0.2 MB of tables in the search.
- All files were in the system's cache. The first read from storage is not
  measured, and on a device it may well be the larger part.
- The estimate is the Mac's time by the
  [factors measured](#the-factors-measured), 28 to 66. Nothing here is measured
  on a device.
- The list works on all three devices since 2027-01-02. On the Clara the user
  finds it fast enough, also when it first opens after a restart.

## Line spacing, 2026-12-28

The range of the line spacing in the [Layout panel](design.md#the-layout-panel),
from the boxes of the glyphs: a page counts if the boxes of two letters on
different lines overlap by more than half a pixel. Amaron at 38 px with the
default margins, left-aligned.

| Line spacing | Sample, pages that touch |          All books |
| -----------: | -----------------------: | -----------------: |
|          90% |         43,949 of 44,815 |                    |
|          95% |         46,034 of 47,046 |                    |
|         100% |         48,167 of 49,431 |                    |
|         105% |          1,160 of 52,124 |                    |
|         110% |             91 of 53,702 | 1,284 of 1,026,918 |
|         115% |              4 of 56,828 |                    |
|         120% |              0 of 58,748 |   180 of 1,123,934 |
|         125% |              0 of 60,739 |    16 of 1,161,933 |
|         170% |              0 of 82,811 |     0 of 1,584,183 |

- The sample is every 20th book. At 110% its pages that touch are 983 of 23,819
  at 24 px and 799 of 170,354 at 70 px. The user's own font had 10 such pages at
  38 px and Literata 54. At 115% and more neither had one, and Amaron at 120% and
  125% had none at 24 px or 70 px either.
- At 110% the commonest are the tail of a "p", "g" or "y" meeting an accented
  capital, a bracket or a raised note mark of the line below. In a smaller sample
  of 30 books at 38 px, 161 of 165 pairs of letters that touched overlapped by
  less than a pixel, and the deepest by 3 px. Drawn pages of prose look clean. A
  made page with accented capitals under tails shows them meeting, and headings
  of several lines are tight.
- At 120% on the whole library, nearly all are a tail over the raised square
  bracket of a note mark such as "[12]". The default of 125% does the same on 16
  pages.
- The range starts at 90%, which the user decided. Lines touch there, and the
  page above the panel shows it. They do on 96% of the pages or more at 90%
  and 95% at 24, 38 and 70 px, and at 100% on 40% at 24 px and 97% or more at
  the other two. At 105% it is under 5%.
- At 90% and 70 px, tails of the last line reached up to 7 px below the text
  area, a note panel cut up to 6 px of them off, and a 96 px bracket at the top
  of one page of 140,003 lost half a row of pixels. So below 110% both ends of
  the text area keep [that room free](design.md#line-spacing).
- With that room, at 90, 95, 100 and 105% and at 24, 38 and 70 px, no ink of the
  sample leaves the screen, goes below where the text area ends at 110% or is cut
  off in a note panel, no line is too wide and no picture leaves the text area.
  For the note panel, every file of a book was laid out as if it were a note.
- At 110%, 115% and 170% no line of the sample is too wide and no page goes
  below the text area, and the same holds at 120% and 170% for the whole
  library.
- A made book with headings of several lines, a table, a picture with a caption,
  a drop cap and a note was drawn at 90% at 24, 38 and 70 px and at 170%, and at
  110% also in the user's own font and Georgia. At 90% everything is in its
  place, but tails and accented capitals of the made lines run into each other
  and headings are very tight. At 170% the text still reads as one.

## Margins and the other Layout settings, 2026-12-28

On the Mac, an Apple M4 Pro, from a release build and throwaway programs.
Nothing here is measured on the Clara.

**Taps.** As for the [Text panel](#the-text-panel-2026-12-28), but with another
program and other pages, so compare the rows with each other and with "Larger"
here, not with that table. The pages are in the middle of the long chapter of
the benchmark (192 pages) and of the longest file in every 20th book (about 360
pages). Medians of three taps, with other work on the Mac. "Back" is the opposite
tap right after, to the counted look or, for the switches, the same
button again. The Clara estimate is 30 to 60 times the Mac.

| Tap              | Long chapter |  Longest file | Back          | Clara, estimated |
| ---------------- | -----------: | ------------: | ------------- | ---------------: |
| Wider            |       2.3 ms |        4.1 ms | 0.2 ms        |    0.07 to 0.3 s |
| Justified        |       2.2 ms |        3.8 ms | 0.2 ms        |    0.07 to 0.3 s |
| Hyphenation off  |       1.6 ms | 2.7 to 3.7 ms | 0.2 ms        |    0.05 to 0.2 s |
| Progress box off |       2.2 ms |        3.9 ms | 0.2 ms        |    0.07 to 0.3 s |
| Thicker          |       1.0 ms |        0.9 ms | 0.1 ms        |      30 to 60 ms |
| More often       |       0.1 ms |        0.1 ms | 0.1 ms        |      under 10 ms |
| Larger           |       2.7 ms |        4.5 ms | 0.1 to 0.2 ms |    0.08 to 0.3 s |

**Page turns** are as fast as before these settings. At the defaults, the median
of 200 turns in those two places was 0.08 to 0.10 ms, both at `dfafbc1` and
with the settings, in three runs of each.

**The defaults** draw as before: all 60,739 pages of the sample, every 20th
book, are the same pixel for pixel as at `dfafbc1`.

**The ends of the ranges.** All pages of the sample were drawn on an image
larger than the screen, at 18 mixes of margins 16, 24 and 80, size 24, 38, 50
and 70, line spacing 90 to 170, thickness 0 to 6, justified or not, with and
without hyphenation and the progress box.

- No ink left the screen or lay on its edge, no picture left the screen, and
  nothing crashed.
- At 70 px and 90% spacing, with the box, a tail reached 1 px below the text
  area on 12 to 130 pages. The box starts 10 px below it.
- At 70 px and justified, one or two lines of about three million were wider
  than the text, by up to 2.8 px. They are long words without spaces that are
  cut in the middle. The part of such a word is shaped on its own, and can be
  wider than the line breaker measured. It happens with the default margins
  too.
- Margins of 8 px, which were tried, let ink past the screen's edge: on 1,499 of
  135,584 pages at 70 px, 90% spacing, thickness 6, justified without
  hyphenation and box, by 1 px at the left and top and up to 4 px at the right.
- At 16 px, punctuation that hangs the whole margin let an italic quote reach up
  to 4 px past the right edge, on 169 of 137,734 pages of the same kind. In
  margins under 24 px it therefore hangs only [half the way](design.md#5-text).

## The fonts of a book, 2026-12-28

On the Mac, an Apple M4 Pro, from a release build and throwaway programs, with
the default settings. Nothing here is measured on the Clara.
[Book's fonts](design.md#the-fonts-of-a-book) is off unless said otherwise.

**With the choice off** a book opens as before. `Book::open` of the 79 books with
font files, against `38b7a25`, took a median of 0.018 ms more and at most
0.062 ms more, medians of 31 runs. With the first page, the difference is within
the noise. On the Clara that is at most 1.5 ms by the
[factor for reading](#the-factors-measured). A book without font files opens in
0.05 ms before and after.

**With the choice on**, "ordinary" is an ordinary book with fonts, and "most
fonts" the book with the most font bytes, 9.6 MB in 6 families. The last three
rows are over the 73 books that have the choice. The Clara estimate is 22 to 29
times the Mac, as for the first page.

| Book or share   | Read the fonts | Open and first page | Switch on |  Switch off | Clara, open and first page |
| --------------- | -------------: | ------------------: | --------: | ----------: | -------------------------: |
| Ordinary, off   |                |              5.0 ms |           |             |             0.11 to 0.15 s |
| Ordinary, on    |         3.3 ms |             10.0 ms |    6.2 ms |      1.4 ms |             0.22 to 0.29 s |
| Most fonts, off |                |              7.6 ms |           |             |             0.17 to 0.22 s |
| Most fonts, on  |          21 ms |               29 ms |     23 ms |      1.9 ms |             0.64 to 0.84 s |
| Median, on      |         1.7 ms |              7.8 ms |    4.0 ms |      0.9 ms |             0.17 to 0.23 s |
| 95th percentile |          16 ms |               23 ms |     18 ms |      2.0 ms |             0.50 to 0.67 s |
| Largest         |          20 ms |               52 ms |     23 ms |      4.6 ms |               1.1 to 1.5 s |

The largest time to open is that of a book whose first page takes 35 ms also
without its fonts.

**Peak memory** of the program that turns 30 pages, from `/usr/bin/time`, three
runs: 12.9 MiB without and 15.8 MiB with the fonts for the ordinary book, and
13.6 and 22.2 MiB for the one with the most fonts.

**The engine library** of the plugin grew by 42,912 bytes, to 9,303,908, and
`KoboRoot.tgz` by 23,407 bytes.

**Pages.**

- With the choice off, every 20th book and all books with font files, 110,788
  pages, have the same page starts and pixels as at `38b7a25`.
- With the choice on, all 49,179 pages of the 73 books were drawn: no crash, no
  line wider than the text, and no ink off the screen.
- Letters that no font has: 163 with the fonts of the books, and 8,606 without
  them.

## Dashes, page ends and the language, 2026-12-28

Three changes to the text, measured on the Mac before and after, with the
default settings unless a size is named. None of them has been seen on the Clara
**[U]**.

### Kerning after a dash or an ellipsis

A line may break there, so the two sides were shaped apart and lost their
kerning. The distance from the dash or ellipsis to the next letter, at 38 px, in
px:

| Pair              | Amaron before | After | As one word | Literata before | After | As one word |
| ----------------- | ------------: | ----: | ----------: | --------------: | ----: | ----------: |
| Ellipsis, then T  |         26.67 | 23.94 |       23.94 |           34.42 | 30.62 |       30.63 |
| Ellipsis, then y  |         26.67 | 24.05 |       24.05 |           34.42 | 31.08 |       31.08 |
| Em dash, then T   |         32.84 | 30.53 |       30.51 |           38.00 | 35.42 |       35.42 |
| Em dash, then v   |         32.84 | 32.61 |       32.60 |           38.00 | 37.20 |       37.20 |

### Page ends

A page no longer ends in an added hyphen. `engine/examples/layout.rs` counted the
pages and lines, and a temporary copy of the engine how the pages end, on every
20th book of the library at 38 px and on every 60th at 50 and 70 px. "Short"
counts the rows that would still have fitted on a page that ended for lack of
room.

| Count                            | 38 px before |  After | 50 px before |  After | 70 px before |  After |
| -------------------------------- | -----------: | -----: | -----------: | -----: | -----------: | -----: |
| Pages                            |       60,739 | 60,783 |       32,723 | 32,809 |       65,329 | 65,865 |
| Pages that end in a hyphen       |          919 |      0 |        1,730 |      0 |        6,529 |      0 |
| Mean lines short                 |         0.31 |   0.33 |         0.27 |   0.33 |         0.21 |   0.33 |
| Pages 2 or more lines short      |        1,767 |  2,192 |          637 |  1,136 |          881 |  2,532 |
| The same, the new rule a cause   |              |    439 |              |    528 |              |  1,653 |
| Lines that are too wide          |            0 |      0 |            0 |      0 |            0 |      0 |
| Share of lines that are hyphened |        2.6 % |  2.6 % |        6.4 % |  6.4 % |       11.4 % | 11.4 % |

- The rule takes one line from a page in most cases, at most 3 at 38 and 50 px
  and 5 at 70 px, where hyphenated lines follow each other.
- It costs most on small pages. A test with pages of five lines, of 352 px
  width, has 120 pages of its made-up text instead of 102.
- Reading and laying out every 20th book took 1 to 3% more, 5.67 s instead of
  5.61 s as medians of 12 runs in turns. It is the one more shaping for each
  dash, ellipsis or hyphen of the text where a line may break.

### The language

The shaper is now told the book's language. The built-in fonts draw some letters
differently for Turkish, Azerbaijani, Crimean Tatar, Tatar, Bashkir, Kazakh,
Chuvash, Romanian and Moldovan, Polish, Serbian and Serbo-Croatian, Macedonian,
Bulgarian, Catalan and Dutch, not all of them in each font, and none for English
or Swedish **[T]** (every language code of two letters and a few longer ones).
With only this change, no page differs in every 20th book. The languages of these
books are `en` (64 %), `und` (34 %), `en-us` (2 %) and none (under 1 %). Among
all books there is no language of the list.

## The sign of a bookmark, 2026-12-28

On the Mac, with throwaway programs on three books of a real library. Nothing
here is measured or seen on the Clara.

Each form of the sign was laid over every page, about 1,600 at each setting, and
the pixels darker than gray 200 under it were counted. The table has the pages on
which a form would hide any ink, with left-aligned and justified text.

| Form, at the top right          |  16 px margins |     24 px | 32 px |
| ------------------------------- | -------------: | --------: | ----: |
| Ribbon 16 x 44 px, 4 px inwards |   24 and 1,327 | 4 and 315 |     0 |
| Ribbon 14 x 40 px, 2 px inwards |      5 and 435 |         0 |     0 |
| Ribbon 12 x 40 px, 2 px inwards |      1 and 408 |         0 |     0 |
| Folded corner, sides of 40 px   |     13 and 218 |  1 and 18 |     0 |
| Folded corner, sides of 36 px   |      5 and 194 |  0 and 16 |     0 |
| Folded corner, sides of 32 px   |       3 and 43 |         0 |     0 |

The corner of 32 px was taken. At 16 px margins it hides 39 pixels in all of the
left-aligned pages and 718 in all of the justified ones.

Page turns, in release builds over the 1,649 turns of the three books, nine runs
in turns with the code before bookmarks, while other work ran on the Mac.
Medians:

| Work                                 |  Before |   After | On a page with a bookmark |
| ------------------------------------ | ------: | ------: | ------------------------: |
| A turn to a prepared page            | 0.04 µs | 0.04 µs |                     20 µs |
| Preparing the pages beside the shown |  124 µs |  124 µs |                    130 µs |

A page with a bookmark is copied to draw the sign on it. At 60 to 66 times the
Mac, that is about 1.3 ms on the Clara, as an estimate.

## Speed and size on the Mac since e43cffd, 2026-12-28

Commit `28d0ca8` against `e43cffd`, on the Mac, in release builds. These are Mac
numbers. Nothing of this comparison is measured on the Clara, also not the
programs built for it, of which only the sizes are compared.

The baseline was measured on the evening of 2026-12-27. The control is the same
code, `e43cffd`, built and timed again on 2026-12-28. Its programs for the
devices have the baseline's sizes to the byte, and `layout` counts the same
pages. The Mac measured 2 to 9% slower on 2026-12-28 than at the baseline for
the same code, so compare with the control column. The one-minute load, read
between runs, was 2.1 to 4.4, against 1.8 to 2.5 at the baseline.

Times are in ms unless noted, as medians of 5 runs of `bench` with the smallest
and largest median. The control ran in turns with the new code. `layout` ran
once for the baseline and twice for each of the others.

| Measure                         |               Baseline, and range | Control, and range        | Now, and range            | Now against control |
| ------------------------------- | --------------------------------: | ------------------------- | ------------------------- | ------------------: |
| First page, short book          |               5.41 (5.39 to 5.43) | 5.91 (5.78 to 6.15)       | 6.28 (6.23 to 6.39)       |                 +6% |
| First page, long book           |               7.46 (7.43 to 7.62) | 8.11 (7.97 to 8.40)       | 8.87 (8.77 to 8.96)       |                 +9% |
| Draw the next page              |               0.08 (0.08 to 0.08) | 0.08 (0.08 to 0.08)       | 0.09 (0.09 to 0.09)       | at the 0.01 ms step |
| New font size, short book       |               0.62 (0.61 to 0.63) | 0.64 (0.64 to 0.65)       | 0.89 (0.89 to 0.90)       |                +39% |
| New font size, long chapter     |               4.01 (4.00 to 4.02) | 4.18 (4.15 to 4.19)       | 4.62 (4.59 to 4.76)       |                +11% |
| Lay out the long chapter        |            19.01 (18.91 to 19.06) | 19.84 (19.76 to 20.60)    | 21.09 (21.03 to 21.15)    |                 +6% |
| Short book, processor time      |            36.69 (36.56 to 36.95) | 38.40 (38.28 to 39.93)    | 40.89 (40.77 to 42.34)    |                 +6% |
| Long book, processor time       |         153.07 (152.18 to 153.33) | 160.16 (159.87 to 166.13) | 181.49 (174.67 to 182.29) |                +13% |
| `layout` of the library         |                            97.3 s | 99.0 and 99.7 s           | 108.4 and 109.3 s         |                +10% |
| `bench` for the Clara, in bytes |                         4,733,648 | 4,733,648                 | 9,421,344                 |                +99% |

Not strictly comparable:

- All `bench` rows. `bench` now takes a file that names the books, the long
  chapter, a fonts folder and the results. The file named the short book, the
  long book and the short book again as the one with the most work, with no books
  to open, and the folder was empty. The books, the font (Amaron), the size
  (38 px) and the places in the books are as before.
- All times. The default settings now keep a strip for the progress box, so the
  pages differ.
- The library. The baseline read the user's library, and the control and the new
  code a write-protected copy with the same books. `layout` now counts
  1,190,090,592 characters without white space, 1,162,786 pages, 31,497,038 lines
  and no line that is too wide, against 1,190,090,571, 1,161,991 and 31,514,971.
- The `library` example. It now also counts chapters and links, so its time
  (21.9 s at the baseline, 21.6 s in the control, 24.7 s now) and its peak
  footprint (23.1, 23.9 and 60.2 MB) do not compare.

### Causes

Found by timing commits in between.

- New font size, short book: `19e1d0f`, which counts overlapping strokes of a
  letter only once. Very sure: `0b074b0` before it takes 0.64 ms and `19e1d0f`
  0.83 ms, over 5 rounds. Later commits add about 0.05 ms.
- New font size, long chapter: about half is `19e1d0f` (4.20 to 4.39 ms), the
  rest small steps later. Fairly sure.
- Drawing with an empty glyph cache: `19e1d0f`, from 0.43 to 0.62 ms on the
  page `short 5 3` of the [table below](#drawing-a-page). Very sure for that
  page.
- Long book, processor time: probably `05b22a2`, pictures and covers, which adds
  the measuring of pictures to layout. Low to moderate confidence, as this row
  swings from 166 to 190 ms between rounds.
- Size of `bench`: `3469fd0`, which puts all three built-in fonts into the
  programs (4,717,128 to 8,642,384 bytes), and `05b22a2`, which adds 0.46 MB.
  Certain.
- Peak memory of the `layout` run: the footprint went from 44.4 MB (44.7 and
  45.3 MB in the control) to about 65 MB (66.3 and 64.1 MB), and the maximum
  resident set from 58.6 MB to 70.2 and 70.6 MB. The step is at `05b22a2`: on
  every eighth book (see [Commands](#commands)) the footprint is 43.7 to 44.6 MB
  at `e43cffd`, 43.6 to 44.4 MB at `3469fd0`, the commit before it, and 58.8 and
  59.4 MB at `05b22a2`. The step of the footprint is one large picture file that
  layout reads whole to find its size, as
  [Against the code before pictures](#against-the-code-before-pictures) had
  found. [The memory for pictures](#the-memory-for-pictures-2026-12-28) shows it
  by removing that read. Very sure for the step and its cause. Without the read,
  `bf82fda` is still about 8 MB above the build before pictures, which is not
  explained, and neither is most of the rise of the resident set.
- `layout` of the library: a gradual rise with no single cause. Low to medium
  confidence. On every eighth book, medians of 5 runs, and of 3 at
  `cd1ba01`: 13.00 s at `e43cffd`, 13.29 s at `da67c82`, 13.38 s at `5bf9678`,
  13.45 s at `cd1ba01`, 13.72 s at `2ad7ea7` and 14.04 s at `28d0ca8`.
- First page, long book: also gradual, with small steps around `05b22a2`,
  `a4f1169`, `19e1d0f` and `2ad7ea7`. Low confidence.
- First page of the short book: gradual, in small steps, with no single cause.
  Low confidence.
- Laying out the long chapter: about half is `3407a98`, which kerns after dashes
  and keeps words whole at page ends, the rest gradual. Fairly sure. `647c9cd`
  before it takes 20.35 ms and `3407a98` 21.03 ms over 3 rounds, and 20.80 and
  21.32 ms over 7 later rounds at a load of 4.2 to 4.9.
- Short book, processor time: no cause found. The commits in between go up and
  down.
- Drawing the next page of `short 5 3`: 0.087 ms up to `da67c82`, 0.099 ms at
  `19e1d0f` and 0.106 ms at `c9417c9`, which puts the progress box on every page.
  Low confidence.
- Not looked for: the next page of `bench`, which moves by one step of its last
  digit, the next page of the other four pages of the
  [table below](#drawing-a-page), and the
  [peak memory for each book](#peak-memory-for-each-book).

### Drawing a page

The `draw` example, medians of 3 runs of 20, control to now, in ms. Pages are
given as book, spine item and page.

| Page              |     Warm cache |      Next page |    Empty cache |
| ----------------- | -------------: | -------------: | -------------: |
| short 8 3         | 0.065 to 0.064 | 0.143 to 0.176 | 0.324 to 0.457 |
| short 5 3         | 0.066 to 0.064 | 0.086 to 0.107 | 0.441 to 0.614 |
| long 39 3         | 0.057 to 0.058 | 0.114 to 0.142 | 0.327 to 0.461 |
| long 55 3         | 0.064 to 0.068 | 0.125 to 0.195 | 0.285 to 0.394 |
| long chapter 0 10 | 0.070 to 0.070 | 0.082 to 0.088 | 0.341 to 0.480 |

### Peak memory for each book

`bench memory` from the start of the book, which turns 50 pages and changes the
size, under `/usr/bin/time -l`. Medians of 3 runs, control to now, in MB.

| Book         | Maximum resident set |    Footprint |
| ------------ | -------------------: | -----------: |
| short        |         13.9 to 15.5 | 11.0 to 11.9 |
| long         |         14.0 to 15.8 | 11.3 to 12.5 |
| long chapter |         12.7 to 14.1 | 10.4 to 11.3 |

### Sizes

In bytes. The plugin did not exist at `e43cffd`.

| File                                       | `e43cffd` | `28d0ca8` |
| ------------------------------------------ | --------: | --------: |
| `bench` for the Clara BW                   | 4,733,648 | 9,421,344 |
| `prototype` for the Clara BW               | 4,711,376 | 4,359,752 |
| `snapshot` for the Clara BW                |   396,772 |   396,740 |
| `bench` for the Era Lite                   | 4,822,952 | 9,532,504 |
| `prototype` for the Era Lite               | 4,800,872 | 4,435,872 |
| `snapshot` for the Era Lite                |   406,284 |   406,252 |
| `libtreader_engine.so`, stripped           |           | 9,366,156 |
| `libtreader.so`, stripped                  |           |    43,788 |
| `KoboRoot.tgz`                             |           | 4,877,606 |

### Commands

Both commits are built in their own clones. `BOOKS` is a folder outside them
with `short.epub`, `long.epub`, the book from `scripts/long-chapter` as
`long-chapter`, a copy of it as `a.epub`, an empty folder `fonts` and
`books.txt`. That file has three lines, the full paths of `short.epub`,
`long.epub` and `short.epub`.

```sh
export PATH="$(brew --prefix rustup)/bin:$PATH"
cargo build --release --locked -p engine --examples
cargo build --release --locked -p tools --bin bench

# At e43cffd, 5 times, in turns with the next one.
target/release/bench "$BOOKS"/{short.epub,long.epub,long-chapter} results.log
# At 28d0ca8.
target/release/bench "$BOOKS"/{books.txt,long-chapter,fonts} results.log

# At both, 3 times.
for page in "short 8 3" "short 5 3" "long 39 3" "long 55 3"; do
  read -r book item number <<<"$page"
  target/release/examples/draw "$BOOKS/$book.epub" "$item" "$number"
done
target/release/examples/draw "$BOOKS/a.epub" 0 10
for book in short.epub long.epub long-chapter; do
  /usr/bin/time -l target/release/bench memory "$BOOKS/$book" 0 0
done

# At both. LIBRARY is a write-protected copy. Every eighth book is every eighth
# line of its sorted *.epub paths, from the first, as links in a folder.
TREADER_LIBRARY="$LIBRARY" /usr/bin/time -l target/release/examples/library
TREADER_LIBRARY="$LIBRARY" /usr/bin/time -l target/release/examples/layout

scripts/build-arm
stat -f "%z %N" \
  target/{armv7-unknown-linux-gnueabihf,arm-unknown-linux-gnueabi}/release/{bench,prototype,snapshot}
# At 28d0ca8. The libraries are in KoboRoot.tgz.
scripts/build-plugin plugin
```

On the Mac, `bench` reported that it could not read its peak memory, until its
rows for it were removed on 2026-12-31. `bench memory` ended with that message
after its work, and `/usr/bin/time` gave the numbers. It now ends without one.

## The memory for pictures, 2026-12-28

All of these are Mac numbers, in release builds, of a write-protected copy of the
library. Nothing here is measured on the Clara.

### One file read

[Against the code before pictures](#against-the-code-before-pictures) already
names this cause. Here it is shown by removing the read, with what reading a
book takes.

To lay out a page, `Section::measure_pictures` in `engine/src/blocks.rs` needs
the width and height of each picture. Its `picture_size` reads the first 4 KiB
of the file, then the first 64 KiB, and then, for a JPEG whose size header lies
further in, all of it. For a deflated entry, `Archive::read_start` in
`engine/src/epub/archive.rs` then holds the compressed and the inflated bytes at
once.

One JPEG in the library has its header about 10 MB into a file of about 11 MB,
behind its XMP metadata (one segment and 150 extended ones). Layout then holds
about 14.3 MB. Both buffers are freed once the size is found, and only the
width and height are kept.

The whole-library run of the `layout` example, one run of each, in MB. "Without
the last step" is a build that stops after 64 KiB, so no picture with a later
header gets a size.

| Build                                  | Footprint | Maximum resident set |
| -------------------------------------- | --------: | -------------------: |
| `e43cffd`                              |      44.2 |                 60.2 |
| `3469fd0`, before pictures             |      45.3 |                 61.9 |
| `05b22a2`, pictures                    |      59.7 |                 63.2 |
| `05b22a2` without the last step        |      44.5 |                 58.7 |
| `bf82fda`                              |      65.9 |                 70.9 |
| `bf82fda` without the last step        |      53.1 |                 68.3 |
| `bf82fda` without the book of the JPEG |      52.2 |                 69.7 |

So the rise of the footprint at `05b22a2` is this read. Without it, `bf82fda`
is still about 8 MB above the build before pictures (53.1 against 45.3), and
that is not attributed.

### One book, not many

The most that each book holds on the heap while it is laid out, at two text
sizes, over all books:

| Live heap for each book | `3469fd0` | `bf82fda` |
| ----------------------- | --------: | --------: |
| Median, MB              |       3.9 |       4.1 |
| 99th percentile, MB     |       8.6 |       9.7 |

The median of the increases of the books is 0.12 MB. 59 books rose by more than
1 MB, and 2 by more than 5 MB.

A scan of all 16,142 JPEG, PNG and GIF files in the books found 12 with the size
header beyond 64 KiB. Only the one above is large. The next largest of them has
1.3 MB.

Some books, chosen by their largest picture file or their most pixels, and the
one with the highest peak. Their letters are for this section only. The last
column is the layout peak from `3469fd0` to `bf82fda`.

| Book | Largest picture file, about                    | Layout peak, MB |
| ---- | ---------------------------------------------- | --------------: |
| A    | progressive JPEG, 500x750, 11 MB (see above)   |     5.6 to 14.3 |
| B    | PNG, 3100x2100, 6.2 MB                         |      6.4 to 6.9 |
| C    | JPEG, 1600x2500, 5.4 MB                        |      5.6 to 5.8 |
| D    | progressive JPEG, 1600x2400, 2.1 MB            |      1.9 to 2.0 |
| E    | PNG, 2500x1800, 0.33 MB                        |      0.6 to 0.6 |
| F    | PNG, 490x800, 0.83 MB                          |    18.9 to 19.4 |

- E also has a JPEG of about 1700x2700 in 0.18 MB.
- D has the most pixels of any progressive JPEG or interlaced PNG that is within
  the engine's [limit](design.md#4-style).
- F's peak comes from its text.

### Reading as the plugin does

The plugin takes the same path as layout above: `Reader::layout_of` in
`engine/src/reader.rs` measures the pictures of the file that is open and of
every file that is counted in the background, and `Reader::note` those of a
note. A file that is read again is measured again.

A program opened each book with `Session` at `bf82fda`, drew the first page and
those beside it, counted the pages, went to the page with the largest picture
file, turned on and closed the book. In A, C and D that picture is on the first
page, which the program drew again. One run of each book. Live heap in MB, with
the three page images and 0.9 MB that the program held before it opened the
book. The footprint is that of the whole run, which ends with a second opening.

| Book | Open and first page | Highest later | Counting the pages | Held after the turns | Footprint |
| ---- | ------------------: | ------------: | -----------------: | -------------------: | --------: |
| A    |                35.9 |          40.9 |               11.3 |                 10.9 |      51.8 |
| B    |                 6.2 |          23.1 |               12.5 |                 10.8 |      30.8 |
| C    |                16.2 |          19.2 |               11.3 |                  8.8 |      29.9 |
| D    |                56.6 |          58.2 |                7.5 |                  7.4 |      65.1 |
| E    |                 6.2 |           6.8 |                6.2 |                  6.0 |      10.5 |
| F    |                 6.6 |          24.8 |               24.7 |                  8.6 |      29.3 |

- The memory for a picture is held only while its file is read and drawn. After
  closing, the heap is back at 0.9 MB.
- The highest, 58 MB in D, has nothing to do with the read for the size. The
  decoder holds a progressive JPEG whole while it is drawn.
- In A, drawing needs more than the 14.3 MB of layout's read, so the read does
  not set the peak of that book.
- Tried and not taken: having the JPEG decoder skip the metadata in a file, one
  to three lines, lowered the peak of A's first page from 36 to 21 MB. It was
  seen to matter in that one book only.

Against the Clara: in the
[reading session](#a-reading-session-on-the-clara-2026-12-28) 315 to 322 MB were
available, and the slowest progressive cover
[peaked at 46.6 MiB](#opening-a-book-for-the-first-time) there.

### How this was measured

- Footprint and maximum resident set: `/usr/bin/time -l` on the program, with
  `TREADER_LIBRARY` for `layout` as under [Commands](#commands).
- Live heap: scratch examples that are not in the repository, with a global
  allocator that adds up the sizes of the allocations in use and keeps the
  highest sum. One ran `layout`'s work for each book, at the default text size
  and 4 px larger, and counted from what was in use before the book. The other
  drove `Session` as above and counted from the start of the program.
- Scan: a script that opens each EPUB as a zip file and reads the size from the
  header of every file whose name ends in `.jpg`, `.jpeg`, `.png` or `.gif`,
  also those that no page shows.

Not measured, only inferred:

- The footprint of a whole-library run is far above the live heap of any one
  book, probably because the allocator of macOS keeps freed blocks.
- On the Clara, the 32-bit glibc should give large allocations back when they
  are freed.
- The 30 MB that drawing A's picture takes (measured) are probably the file, the
  XMP segments of which `zune-jpeg` 0.5.19 keeps a copy (read in its source),
  and the putting of them together.
- Drawing D's picture takes about 51 MB (measured), its file included, in line
  with the 107 MB for 8.4 million pixels of [the design](design.md#4-style). That
  is about twice one set of its coefficients, and why is not known.

## A study of the text rendering, 2026-12-28

Figures from a study of the engine's pages on the Mac at commit `38b7a25`, not
measured again.

- Against Core Text, a line of 770 px in Amaron at 38 px starts and ends on the
  same pixel columns, and the centre of the ink in each eighth of the line
  differs by at most 0.13 px (0.4 px in the user's own font).
- In 34 English books with the default settings, left-aligned, the 265,298 lines
  inside paragraphs are on average 94.3% full, with a standard deviation of 3.6%.
- The x-height is a whole number of pixels, so about one size step in twelve
  makes it grow by 2 px instead of 1, as from 26 to 28 px in Amaron.

## Words on the Q's screen, 2026-12-28

The menu, the panels and the lists, as they were drawn for the Clara, drawn on
the Mac at 788x1576, the PocketBook Q's screen. Their text does not follow the
size of the book. A button was 209 px wide with 8 px of it kept free at each
end, and 149 px in a list with four of them. A line of words had 692 px between
the side margins. The words that did not fit, in px:

| Words                                                 | Wide |  Room | Over |
| ----------------------------------------------------- | ---: | ----: | ---: |
| "Change font", a button                               |  205 |   193 |   12 |
| "Left-aligned", a button                              |  206 |   193 |   13 |
| "Go to the note", a button                            |  240 |   193 |   47 |
| "Hyphenation on" and "off", a button                  |  275 |   193 |   82 |
| "Progress box on" and "off", a button                 |  272 |   193 |   79 |
| "Previous", a button of four                          |  146 |   133 |   13 |
| "Contents", a button of four                          |  151 |   133 |   18 |
| "Bookmarks", a button of four                         |  190 |   133 |   57 |
| "There is no page 9000. The last page is 4168."       |  739 |   692 |   47 |
| "Tap the top right corner of a page to set one."      |  750 |   692 |   58 |

The values between two buttons of a panel, "Line spacing 90%" to "170%" (293 to
304 px) and "Refresh: 6" and "20 pages" (275 and 295 px), ran into both buttons.
In the menu, "Read for 10 h 59 min" ran into the percent, and so did "Pages not
counted". "Not yet: the pages are being counted." and "Not possible: the pages
are not counted." were cut.

With 24 px at the sides and 16 px between buttons, a button of three is 236 px
wide, and "Change font" and "Left-aligned" fit as they are. The
[shorter words](design.md#3-position-page-numbers-chapters) are for the others.
The user accepted them on 2026-12-29, after reading on the Q.

## The new menu on the Q's screen, 2026-12-30

Two choices in the menu of 2026-12-30 are ours, because the words of the mock-ups
have no room at 788 px. The widths are those that the engine gives the words in
Amaron, printed on the Mac by a temporary test with the styles of the menu.
Nothing is tried on the Q **[U]**.

- **"Marks" for "Bookmarks"** below the icon, at 30 px. A cell of the bar is 157
  px wide, so with 8 px free at each end a word has 141 px. "Bookmarks" is 168 px
  wide and "Marks" 91. "Contents", 133 px, fits.
- **The page number in two lines** from 10,000 pages on. The four numbers stand
  between the side margins, in 740 px. With these values they take 762 px,
  without any space between them:

| Number                             | Value, 34 px bold | Words, 28 px | Takes |
| ---------------------------------- | ----------------: | -----------: | ----: |
| "20000 of 20000" over "page"       |               265 |           67 |   265 |
| "100%" over "of book"              |                88 |          104 |   104 |
| "47 pages" over "left in chapter"  |               148 |          198 |   198 |
| "10 h 59 min" over "read"          |               195 |           63 |   195 |

"20000" over "of 20000" takes 123 px, which leaves 120 px for the three spaces.
"9999 of 9999" takes 214 px in one line, which leaves 29 px.

## Underlines and the left margin, 2026-12-29

The code before and after [underlines and the new hanging of opening
quotes](design.md#the-text-flow), from commit `5dd3168`, on the Mac in release
builds. Nothing is measured on the Clara. The one-minute load was 2.9 to 11.6,
as other work ran on the Mac.

Medians of 5 runs of `bench` in turns, with the smallest and largest, in ms. The
books are a novel as the short one, one of 6 MB as the long one, and the long
chapter.

| Measure                      |                 Before |                  After |
| ---------------------------- | ---------------------: | ---------------------: |
| First page, short book       |    6.97 (6.90 to 7.41) |    7.04 (6.99 to 7.59) |
| First page, long book        |    7.20 (7.16 to 7.60) |    7.27 (7.19 to 7.85) |
| Draw the next page           |    0.09 (0.09 to 0.10) |    0.09 (0.09 to 0.10) |
| New font size, short book    |    0.83 (0.82 to 0.88) |    0.84 (0.82 to 0.89) |
| New font size, long chapter  |    4.64 (4.58 to 4.69) |    4.57 (4.54 to 4.82) |
| Lay out the long chapter     | 21.22 (21.05 to 21.71) | 21.06 (20.96 to 22.68) |
| Short book, processor time   | 78.10 (76.50 to 85.12) | 76.93 (76.53 to 82.09) |

The peak footprint of `bench memory`, medians of 3 runs, changed by less than
1%. `bench` grew by about 14 kB.

`layout` of a write-protected copy of the library, once for each:

| Count                                   |     Before |      After |
| --------------------------------------- | ---------: | ---------: |
| Lines                                   | 31,497,038 | 31,521,552 |
| Lines that are too wide                 |          0 |          0 |
| Lines that end with a hyphen            |    826,008 |    826,618 |
| The same after another one              |        579 |        597 |
| Time in total, s                        |      110.7 |      110.1 |

There are 0.08% more lines, because a left-aligned line that starts with a quote
now has less room.

## The text flow, 2026-12-29

A check of line breaks, hyphenation and page ends at commit `c82965d`, on the
Mac, because the user found the text flow unfamiliar. Nothing was run on a
device. Its counts are from before `33c5ac6`.

### What the Clara was set to

From `settings.txt` in a copy of the drive made on 2026-12-28: the user's own
font (a sans-serif, not monospaced), 9 points (38 px), thickness 1, line spacing
125 (48 px from line to line), margins 24, left-aligned, hyphenation on,
progress box on, and **Book's fonts** for one novel.

For comparison, Kobalt was set to left-aligned, 38 px, 125% and hyphenation
"Auto", with its default font.

### Lines and hyphens

Chapter 1 of three novels in English, from a write-protected copy of a library,
on a screen of 1072x1448 with the settings above. Novel A had its own fonts
switched on. All three ask for justified text. A temporary line dump in a scratch
copy of the engine counted the lines. "Short" is the share of lines that leave
more than 10% or 20% of the width empty, without last lines, headings and tables.
"Would fit" are such lines where the next word, or part of one, would have
fitted. "Line at a time" replaced the line breaker with first fit at natural
spaces (justified: spaces shrunk by at most a quarter). It is not KOReader or
Kobalt, whose shaping and spacing differ.

| Novel and variant               | Lines | Hyphen ends | Longest run | Over 10% short | Over 20% short | Would fit | Pages |
| ------------------------------- | ----: | ----------: | ----------: | -------------: | -------------: | --------: | ----: |
| A, left, on                     |   635 |          12 |           1 |          16.5% |           0.0% |    47/480 |    23 |
| A, left, off                    |   636 |           0 |           0 |          18.5% |           0.6% |    52/481 |    23 |
| A, justified, on                |   618 |          52 |           2 |           1.1% |           0.0% |    13/463 |    23 |
| A, justified, off               |   619 |           0 |           0 |           8.6% |           0.0% |    28/464 |    23 |
| A, line at a time, left, on     |   631 |          71 |           3 |           8.8% |           0.0% |     0/476 |    23 |
| A, line at a time, left, off    |   636 |           0 |           0 |          18.5% |           1.7% |     0/481 |    23 |
| B, left, on                     |   241 |          10 |           1 |          10.2% |           0.0% |    19/205 |     9 |
| B, left, off                    |   244 |           0 |           0 |          20.7% |           0.5% |    28/208 |     9 |
| B, justified, on                |   237 |          35 |           2 |           0.5% |           0.0% |     4/201 |     9 |
| B, justified, off               |   239 |           0 |           0 |           7.9% |           0.5% |    16/203 |     9 |
| B, line at a time, left, on     |   241 |          33 |           2 |           5.4% |           0.0% |     0/205 |     9 |
| B, line at a time, left, off    |   243 |           0 |           0 |          19.3% |           2.4% |     0/207 |     9 |
| C, left, on                     |   910 |          24 |           1 |          12.1% |           0.0% |   105/759 |    33 |
| C, left, off                    |   916 |           0 |           0 |          17.9% |           0.3% |   129/765 |    33 |
| C, justified, on                |   884 |          87 |           3 |           0.7% |           0.0% |    24/733 |    32 |
| C, justified, off               |   895 |           0 |           0 |           7.7% |           0.1% |    57/744 |    32 |
| C, line at a time, left, on     |   903 |         120 |           3 |           7.4% |           0.0% |     0/752 |    33 |
| C, line at a time, left, off    |   915 |           0 |           0 |          19.8% |           1.4% |     0/764 |    33 |

- By the constants of the line breaker, not tested: in left-aligned text one
  hyphen pays off when the line would otherwise end about 15% of the width short.
- Hyphenation changes little in left-aligned text. In novel A, of pages 3, 4, 7
  and 12, only page 7 differed between on and off.
- With hyphenation on and left-aligned, 8 of 22 pages of A, 1 of 8 of B and 7 of
  32 of C had room for at least one more line of 48 px, not counting the last
  page of the chapter. The count does not tell which rule ended each.

### Widths of the fonts

From the advance widths of the font files, without kerning, over one English
sample sentence, at 38 px on a line of 1024 px:

| Font         | Word space | Mean character | Characters per line |
| ------------ | ---------: | -------------: | ------------------: |
| Own font     |   0.289 em |       0.522 em |          about 51.5 |
| Amaron       |   0.278 em |       0.504 em |          about 53.5 |
| Libron       |   0.239 em |       0.485 em |          about 55.5 |

### Languages of the books

The `dc:language` of the library's books: `en` or a region of it 64 % (61 %
plain `en`), `und` 35 %, none or empty 23 books, `eng` 2, `fr` 5, `de`, `sv`,
`pt`, `it` and `es` 1 each, and one free text, which gets
[no hyphenation](design.md#5-text).

### What the check found

- **Changed in `33c5ac6`** ([The text flow](design.md#the-text-flow)):
  underlines and lines through text were not drawn, and an opening quote hung
  into a first-line indent, so that such paragraphs looked less indented.
- **Remains:** the patterns divide "atmosphere" as at-mos-phere, and
  [Merriam-Webster](https://www.merriam-webster.com/dictionary/atmosphere) as
  at-mo-sphere. It was the one clearly wrong break noticed in the three
  chapters, whose hyphens were not looked up one by one. Proper names are split
  too.
- **Remains:** some tags [get no hyphenation](design.md#5-text).
- The likely reasons that the flow felt unfamiliar, none of them a fault:
  breaking a whole paragraph leaves lines short where the next word would fit
  and hyphenates far less than breaking line by line, and the user's font has
  wider word spaces than Libron, which is Kobalt's default font.
- Also offered were breaking line by line, single lines at the ends of pages, no
  hanging punctuation, and the book's indent or a wider one.
  [The text flow](design.md#the-text-flow) has what was decided. Nothing was
  decided about the indent.

The `render` example does not draw the progress box, but with it switched on
lays the page out with its room, so its page breaks are the device's.

## The dictionary on the Mac, 2026-12-29

The [StarDict reader](integration.md#the-dictionary-on-pocketbook) with the
user's dictionary, `en-en` of koreader-dicts v1.2.0: 815 066 headwords in an
`.idx` of 16.3 MB, 1 523 450 forms in a `.syn` of 26.4 MB, and a `.dict.dz` of
76.4 MB. Measured on the Mac, in a release build, with a program that was not
kept: it opened a copy of the dictionary in the temporary folder as the reader
does, and timed each call with `Instant`. The files were in the cache of the
system.

These are Mac numbers. Nothing of this has run on a device, whose processor is
far slower and whose drive is a FAT file system on flash, so they say nothing
certain about the first long press there. No factor for the device is known for
this work. Overtaken later on 2026-12-29: the dictionary
[has run on all three devices](design.md#the-dictionary), where nobody measured
it.

- **The first lookup, which writes both side files:** 114 to 116 ms in three
  runs, and 137 ms in the run right after the copy. Each index is read once as
  a stream, the order of its words is checked, and the side file is synced to
  the drive before it gets its name. Before the check of the order and the
  sync it took 68 to 70 ms.
- **The side files:** 3 260 264 bytes for `.idx` and 6 093 800 for `.syn`,
  four bytes for each entry.
- **A lookup after that:** 0.14 to 0.45 ms for each of 19 words in two warm
  runs, 0.32 ms in the middle, with the text of the panel made. The words were
  "was", "were", "feet", "men", "ran", "went", "left", "made", "Rose", "Will",
  "Aids", "The", "leaves", "don’t", "river", "table", "house", "window" and
  "garden". The five that are only a headword took 0.14 to 0.17 ms. The others
  ask for two forms or find several headwords.
- **The text of the panel:** 785 to 3061 bytes of XHTML. "left" has the most,
  with three headwords.
- **A made-up definition of 1 MiB that is full of `<` or `&`** takes 13 s to
  turn into the text of the panel, as a review measured, because each such
  sign is looked at with all the text after it. So a definition has at most
  64 KiB. The longest one in the user's dictionary has 10 150 bytes.

## The units and breaks of CSS, 2026-12-29

`layout` of a write-protected copy of the library, on the Mac in a
release build, before and after the engine read lengths in `in`, `cm`, `mm`,
`pc` and `ex`, `break-before` and `break-after`, and `align` on table cells.
[What real books need](library.md#what-the-epub-standards-ask-for) has the
counts of books that use them.

|                                 |        Before |         After |
| ------------------------------- | ------------: | ------------: |
| Characters without white space  | 1,194,339,059 | 1,194,339,059 |
| Pages                           |     1,167,589 |     1,167,690 |
| Lines                           |    31,632,370 |    31,634,878 |
| Lines that are too wide         |             0 |             0 |
| Lines that end with a hyphen    |       828,580 |       829,042 |
| The same after another one      |           598 |           601 |
| Time in total, one run each     |      114.3 s  |      111.8 s  |

Pages of three books were drawn with both and compared, 40 pages of one file
each. A book with margins in inches now insets its verse, and a contents table
with `align` on its cells has its numbers at the right and its volume titles in
the middle. In three books with indents in inches, no page of the file changed.

## The touched word's own entry first, 2026-12-29

On the Mac, in the user's dictionary, `en-en` of koreader-dicts v1.2.0, with the
order in which the three longest definitions of all headwords were shown.

A hand-picked list of 654 common words and irregular forms was looked up. The
list was not kept, so these numbers show the kind of fault and not how often a
reader meets it.

- 599 of the 654 have an entry of their own, and for 182 of those another
  headword was shown first.
- In 105 of the 182 the own entry has more than 250 characters of shown text. In
  32 it has at most 100, such as "feet", "ran" and "went", whose own entry is a
  rare sense.

After the [touched word's own entries](design.md#the-dictionary) were put first,
22 words were looked up with both orders, in a release build and as a touched
word is (`dictionary::ask`), with a program that was not kept. The headwords
shown, in their order:

| Touched word        | Longest first          | Own entry first        |
| ------------------- | ---------------------- | ---------------------- |
| with                | withe, with            | with, withe            |
| their               | there, their           | their, there           |
| car                 | cat, car               | car, cat               |
| girl                | grill, girl            | girl, grill            |
| number              | numb, number           | number, numb           |
| year                | here, hear, year       | year, here, hear       |
| wall                | well, wall             | wall, well             |
| spring              | strain, spring, sprain | spring, strain, sprain |
| weir                | wear, weir             | weir, wear             |
| feet                | foot, fut, feet        | feet, foot, fut        |
| ran                 | run, rin, ran          | ran, run, rin          |
| went                | go, ween, wend         | went, go, ween         |
| was                 | be, wa, was            | was, be, wa            |
| is                  | us, I, be              | is, us, I              |
| Rose                | rise, rose, Rose       | rose, Rose, rise       |
| Will                | will, Will             | will, Will             |
| blew                | blue, blow             | blue, blow             |
| wore                | ware, wear             | ware, wear             |
| don't               | done, don't            | don't, done            |
| don’t (typographic) | done, don't            | don't, done            |
| run                 | run, rin               | run, rin               |
| the                 | the, they, thee        | the, they, thee        |

An own entry takes one of the three places. "is" has six headwords, and "be" is
the third longest of the five that are not its own: the old order showed it as
the third word, and the new one does not show it. "went" loses "wend" the same
way.

## Style sheets and thin spaces, 2026-12-29

Counts in a write-protected copy of the library, and times on the
Mac. Both were made for a [decision](design.md#decisions).

**Style sheets,** counted with the `library` example, which added up the style
sheets of each book until 2026-12-31:

- 112 books have over 20,000 bytes of CSS, and 5 have over 90,000. The most in
  one book is about 390,000 bytes.
- A review measured 30 made-up files on the Mac. Reading them all took 12.9 ms
  with a style sheet of 17 kB, and 5.6 ms with one of 0.2 kB.
- The same example found no spine file that is not UTF-8, among 70,874.

**Thin and similar spaces** (U+2002 to U+2006 and U+2008 to U+200A), counted with
a Python script that is not kept in the repository. It searched the text of the
spine files, after it had replaced the entities of these spaces and removed the
tags:

| Where                | Books | Places |
| -------------------- | ----: | -----: |
| Anywhere             |    42 |  7,142 |
| Beside a dash        |     1 |     16 |
| Between two letters  |     1 |     85 |
| Between two digits   |     0 |      0 |

In a made-up sample of 117 justified lines, with dashes set with such spaces, 15
lines were loose. With a line break allowed after such a space it was 13.

## Search, 2026-12-30

`engine/examples/search.rs` searched the book of `scripts/long-chapter`, one
chapter with 276 kB of XHTML, on the Mac in a release build. Each time is the
median of 21 whole searches, and the ranges are over three runs. The same pass
finds the exact and the similar matches.

| Search                      | Matches     | Read and parse only |    Exact only |  With similar |
| --------------------------- | ----------- | ------------------: | ------------: | ------------: |
| A phrase that is there once | 1 exact     |       2.0 to 2.1 ms |        2.9 ms |        3.3 ms |
| Two misspelt names          | 100 similar |       2.0 to 2.1 ms |        2.9 ms | 3.2 to 3.3 ms |
| A word without similar ones | none        |              2.1 ms | 2.9 to 3.0 ms | 3.4 to 3.5 ms |
| "the", which stops at 100   | 100 exact   |       2.0 to 2.1 ms | 2.2 to 2.3 ms |        2.2 ms |

- **Similar matches cost 0.3 to 0.5 ms**, 10 to 18 percent of a search, and
  nothing once there is an exact match. So they are built in.
- The table is from before the search passed over U+2018, U+02BC and the characters
  without a width. A run after that was up to 0.3 ms slower throughout, also for
  reading alone, and similar matches cost 0.2 to 0.4 ms in it.
- 100 matches take 18 kB of memory. During the search there are at most 100 exact
  and 100 similar ones, and one spine file at a time.
- A search that goes through the whole book takes about 1.6 times as long as
  reading it. This book would take 45 to 85 ms on the Clara, at the
  [factor](#the-factors-measured) of 14 to 24 for reading. That is an estimate.
- In [a real library](#reading-a-library-2026-12-27) the average book reads in
  under 10 ms and the slowest in 0.12 s on the Mac. With the same 1.6 times, a
  search through the average book would take about 0.2 to 0.3 s on the Clara,
  and one through the slowest 3 to 5 s. That is an estimate too.
- Measured on the Clara later that day, in
  [the baseline](#search-on-the-devices): 80 ms for the long chapter and 4.4 s
  for the largest book of the library.

## The baseline of v0.2.0 on the three devices, 2026-12-30

The engine of v0.2.0, measured on the Clara, the Q and the Era Lite, each on
battery and started by the user. The programs were built from commit `0999a03`,
which differs from the tag `v0.2.0` only in documents, with a runner that is
not in the repository. [The benchmark on the devices](device-benchmark.md) says
how to build it again. The Clara's log names books, so none of the logs is in the
repository.

Before the runs the user took the Clara to be the slowest of the three, with
one core and the least memory. It is not: the Era Lite is.

### The books of the baseline

The books are named by the letters A to L. The list of the real books is not in
the repository. The list of 2026-12-28 was lost, so this one was made again from
what the sections above say about it, with scans of a write-protected copy of the
Clara's library.

| Book                                                   | Letter | Characters, about | Files, about |
| ------------------------------------------------------ | :----: | ----------------: | -----------: |
| The short book, also opened as "an ordinary novel"     |   A    |           500,000 |           41 |
| The long book                                          |   B    |         2,600,000 |          520 |
| The book with the most work, the longest book          |   C    |         4,300,000 |          390 |
| The slowest first page, a progressive JPEG of 3.7 MB   |   D    |           460,000 |            5 |
| A progressive JPEG cover of about 11 MB                |   E    |           830,000 |           51 |
| A JPEG cover                                           |   F    |         1,000,000 |           63 |
| A JPEG cover                                           |   G    |           550,000 |           27 |
| A PNG cover                                            |   H    |           540,000 |           21 |
| The largest tables, about 2,300 cells                  |   I    |         2,300,000 |          290 |
| The longest file, about 520,000 characters             |   J    |         1,900,000 |           24 |
| The most files                                         |   K    |         1,100,000 |          590 |
| The slowest picture inside a book, a PNG, spine item 3 |   L    |           670,000 |            7 |

The long chapter is the book of `scripts/long-chapter`. The font is Amaron at
38 px.

The short and the long book are not those of 2026-12-28. Rows that use them
differ from that day's by up to 48 percent. The benchmark of that day's commit
`276e611`, run on the Mac with today's books, gives the same values as v0.2.0
does, so the difference is the books and not the engine. Where the input is
surely the same, the Clara is as it was: nine of the eleven first openings are
within 4 percent in their drawing time, and the long chapter is laid out in
630 ms against 596 ms.

### The same work on each device

All with the Clara's screen, 1072x1448. Medians, in ms. The Mac's column is
from `bench` of the repository at the same commit, with the same books.

| Measure                                      |  Mac |     Q |  Clara | Era Lite |
| -------------------------------------------- | ---: | ----: | -----: | -------: |
| First page ready, short book                 |  4.8 |    72 |    134 |      218 |
| The same with a cache                        |  2.1 |    33 |     59 |       98 |
| First page ready, long book                  |  3.7 |    59 |    110 |      175 |
| Draw the next page                           | 0.08 |   4.3 |    6.1 |      8.4 |
| The same, 95 percent of the turns up to      |  0.2 |   5.4 |    8.7 |     13.4 |
| The same, the slowest turn                   |  0.3 |  10.9 |   14.5 |     22.9 |
| Draw the first page, a cover, short book     |  8.0 |   156 |    270 |      412 |
| New font size, short book                    | 0.67 |    15 |     28 |       38 |
| New font size, long chapter                  |  4.1 |    78 |    146 |      201 |
| Lay out the long chapter                     | 19.0 |   362 |    630 |    1,184 |
| Short book, processor time                   |   40 |   890 |  1,477 |    2,971 |
| Long book, processor time                    |  175 | 3,139 |  5,328 |    9,060 |
| Background work, the book with the most work |  304 | 5,945 | 10,143 |   19,215 |
| The slowest first opening, book D            |   65 |   910 |  1,760 |    2,245 |
| The slowest picture inside a book, book L    |   65 |   768 |  1,486 |    2,561 |
| Write and sync a guard file                  |  4.0 |  13.5 |    1.8 |      8.7 |
| Delete a guard file                          | 0.07 |   5.3 |   0.13 |      1.3 |

- **The Q is the fastest.** The Clara takes 1.4 to 2.0 times as long as the Q
  for what the engine computes.
- **The Era Lite is the slowest.** It takes 1.3 to 2.1 times as long as the
  Clara, and misses [two limits](#the-limits-today).
- **Files are another matter.** The Q takes longest to write and sync a small
  file, 13.5 ms, and the Clara 1.8 ms.
- **The Clara against the Mac:** 28 to 36 times for the first page, layout and
  processor time, about 70 times for drawing a page of text, and 23 to 27 times
  for the two slow pictures. That fits
  [the factors measured before](#the-factors-measured).
- The longest step of the background work took 160 ms on the Clara, 114 ms on
  the Q and 202 ms on the Era Lite, each in the long book.
- With the user's own font, each row is within 15 percent of the same row with
  Amaron, on every device.
- No device slept during its run, by the clocks in its log.
- For scale: the Clara's panel takes [0.34 to 0.36 s](devices.md#panel) to show
  a page, so drawing is 2 percent of a page turn there. The panels of the
  PocketBooks were not timed.

Peak memory of the process, in MiB:

| Measure                                  |    Q | Clara | Era Lite |
| ---------------------------------------- | ---: | ----: | -------: |
| Short book                               | 12.2 |  12.0 |      9.7 |
| Long chapter                             | 11.4 |  11.3 |      9.2 |
| With the background work, long book      | 16.0 |  15.9 |     13.7 |
| With the background work, the most work  | 17.0 |  16.8 |     14.4 |
| The slowest first opening, book D        | 48.0 |  47.0 |     45.9 |
| A progressive JPEG cover, book E         | 37.7 |  37.3 |     35.4 |
| The slowest picture inside a book        | 22.9 |  21.7 |     20.7 |

On the Clara, Nickel with the plugin loaded held 108 MiB, 53 seconds after the
device started and with no book open. tReader's memory while a book is read
was not measured on any device.

### Search on the devices

`engine/examples/search.rs`, 21 searches each, in ms. A word that is nowhere
goes through the whole book, with exact and similar matching.

| Book                        |     Q | Clara | Era Lite |
| --------------------------- | ----: | ----: | -------: |
| The long chapter            |    39 |    80 |      107 |
| The short book              |   193 |   390 |      592 |
| The long book               |   615 | 1,311 |    1,901 |
| The book with the most work | 2,138 | 4,357 |    6,425 |

A search for "the", which stops at 100 matches, took 110 ms at most, on the
Era Lite in the book with the most work. On the Clara a message was drawn each
second during the searches, which takes some of its time.

### Each PocketBook with its own screen

The same run again, with 788x1576 on the Q and 1264x1680 on the Era Lite.
Medians, in ms.

| Measure                                  |    Q | Era Lite |
| ---------------------------------------- | ---: | -------: |
| First page ready, short book             |   69 |      220 |
| Draw the next page                       |  3.3 |     11.1 |
| The same, 95 percent of the turns up to  |  4.3 |     22.8 |
| Draw the first page, a cover, short book |  137 |      445 |
| New font size, short book                |   14 |       54 |
| New font size, long chapter              |   74 |      192 |
| Lay out the long chapter                 |  361 |    1,187 |
| Short book, processor time               |  886 |    2,967 |
| The slowest first opening, book D        |  892 |    2,306 |
| Peak memory, short book, in MiB          | 10.9 |     11.4 |

- With its larger screen the Era Lite is within 9 percent of its other pass in
  most rows, but takes 32 percent longer for a page turn and 41 percent longer
  for a new size in the short book.
- The Era Lite's page turns are from a second run of that measure alone. In
  the first run it failed: it turns 200 pages from the middle of the short
  book, which ends sooner on a larger screen. It now goes on at the start of
  the book. So these turns include the cover, which took 443 ms, and other
  pages of the book's start.
- On the Q three rows of this pass were 20 to 28 percent slower than with the
  Clara's screen: the background work for the short book, 1,063 ms against
  831 ms, that for the book with the most work, 7,384 ms against 5,945 ms, and
  the layout of the long chapter in the user's font, 410 ms against 342 ms. One
  of the three runs for the book with the most work took 6,049 ms. On the Mac the
  Q's screen makes none of them slower. The cause was not found.

### The devices during the runs

| Device   | Cores and frequency                | Memory, available  | The run    | Battery     |
| -------- | ---------------------------------- | ------------------ | ---------- | ----------- |
| Clara    | 1, 600 to 1,000 MHz, `interactive` | 437 MiB, 326 MiB   | 15 minutes | 100 to 99 % |
| Q        | 4, at 1,800 MHz, `performance`     | 935 MiB, 745 MiB   | 13 minutes | 98 to 95 %  |
| Era Lite | 2, 400 to 1,008 MHz, `interactive` | 1,000 MiB, 600 MiB | 37 minutes | 99 to 93 %  |

- The Era Lite's kernel has no "available" figure, so its 600 MiB is the free
  memory.
- The Clara's charge went from 1,955 to 1,949 mAh, and the processor was busy
  for 84 percent of the run.
- The engine uses one core, so the Q's four and the Era Lite's two do not make
  it faster.

### Not in the baseline

- The time from a tap to the page, on any device.
- Memory and processor use of a reading session, inside Nickel or on a
  PocketBook. `kobo/package/measure.sh` was not run.

Asked on 2026-12-30 whether to measure either, the user said no.

## Other readers

Published figures, checked on 2026-12-27. We measured none of them.

### Kobalt on a Clara BW

From [Kobalt's device benchmarks][kobalt-bench] at commit 288a2bd: medians of two
runs on firmware 4.46.23852, with runs dated 2026-10-31. The engine's share is
from the [result files][kobalt-runs] of the same commit.

| Work          |    Time | Of which in the engine |
| ------------- | ------: | ---------------------: |
| Open a book   | 2632 ms |                 467 ms |
| Turn the page | 29.4 ms |            17 to 19 ms |
| New font size |  567 ms |                 435 ms |
| Close         |  819 ms |                        |

Kobalt used 71 MiB while reading and 116 MiB at its peak.

### KOReader

Single reports by others.

- About 12 ms to draw a page on a Clara BW
  ([koreader-bionic-overlay][bionic]).
- 0.33 to 0.37 s from a turn until the panel is done on a Tolino Shine 5, which
  has the Clara BW's hardware, at 1 GHz. The stock reader took 0.60 to 0.63 s.
  These are frame counts from a 30 fps video ([MobileRead, 2024-08-30][tolino]).
- About 5 s for a new font size in a book of about 600 pages on a Kobo Libra, in
  2022, and 2 to 3 s for an average book ([issue 9087][koreader-9087]).
- About 120 MB with a big book, reported in 2023 in the
  [same issue][koreader-9087].

### Defaults for the text flow

Looked up on 2026-12-29. "Documented" is a statement of the maker or a
maintainer, "reports" are users on forums. No source code of KOReader or
CREngine is a basis here.

| Reader   | Topic                                      | Default                                                                       | Basis                                                                                 |
| -------- | ------------------------------------------ | ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| KOReader | Alignment                                  | Justified unless the book says otherwise                                      | Documented: [user guide][ko-guide]                                                    |
| KOReader | Indent                                     | Its base style indents, and the book's style can change it                    | Documented: [user guide][ko-guide]                                                    |
| KOReader | Paragraph spacing                          | Not found                                                                     | **[U]**                                                                               |
| KOReader | Hyphenation                                | On, and the book's `hyphens: none` is respected                               | [Maintainer][ko-6326] and users, not official documentation                           |
| KOReader | Line breaking                              | One line at a time, then hyphenates the word that did not fit                 | Maintainer, [2019][cre-307] and [2026][cre-753]                                       |
| KOReader | Widows and orphans                         | Allowed, unless the book's rules forbid                                       | [Maintainer, 2019][ko-4484]                                                           |
| KOReader | Hanging punctuation                        | A switch exists, its default not found outside the code                       | **[U]**                                                                               |
| KOReader | The book's style                           | Kept, with switches and style tweaks that turn it off                         | [User guide][ko-guide], which does not say their default state                        |
| KOReader | Scope of settings                          | Per book, and new books take the saved defaults                               | Documented: [user guide][ko-guide]                                                    |
| Kobalt   | A new book                                 | The last book's style, else Libron 11 pt, 150%, left, no hyphens              | Documented: [typography][kt-typography]                                               |
| Kobalt   | Hyphenation                                | Off, On or Auto (the book decides)                                            | Documented, [typography][kt-typography], and code                                     |
| Kobalt   | Indent and spacing                         | The book's, with its two rules that change them off                           | Documented: [book styles][kt-styles]                                                  |
| Kobalt   | The book's style                           | Kept, but body size and margins normalised, and chapter-start spacing reduced | Documented: [book styles][kt-styles]                                                  |
| Kobalt   | Widows and orphans                         | "Publisher": the book's rules, else single lines allowed                      | Documented: [typography][kt-typography]                                               |
| Kobalt   | Hanging punctuation                        | Off                                                                           | Code (MIT): [styling_page.cpp][kt-page]                                               |
| Kobalt   | Filling the page to its foot               | Off                                                                           | Documented: [typography][kt-typography]                                               |
| Kobalt   | Line breaking                              | Probably one line at a time, as it uses CREngine                              | Inferred, unverified for its fork **[U]**                                             |
| Kobo     | Alignment                                  | The book's, justified or left                                                 | [Old user guide][kobo-guide]; the [help page][kobo-help] names no default             |
| Kobo     | Hyphenation in `.epub`                     | Only when justified                                                           | Reports, [2014][mr-2014] and [2023][mr-2023], unverified for current firmware **[P]** |
| Kobo     | Hyphenation in `kepub`                     | The book's, and justified turns it on                                         | Reports, [2014][mr-2014] and on a [Clara BW][mr-clara] **[P]**                        |
| Kobo     | Indent, spacing, style                     | Mostly the book's                                                             | Inferred from reports **[U]**                                                         |
| Kobo     | Line breaking, widows, hanging punctuation | Not found                                                                     | **[U]**                                                                               |

[ko-guide]: https://koreader.rocks/user_guide/
[ko-6326]: https://github.com/koreader/koreader/issues/6326
[ko-4484]: https://github.com/koreader/koreader/issues/4484
[cre-307]: https://github.com/koreader/crengine/issues/307
[cre-753]: https://github.com/koreader/crengine/issues/753
[kt-typography]: https://github.com/nicoverbruggen/kobalt/blob/HEAD/doc/reader/typography.md
[kt-styles]: https://github.com/nicoverbruggen/kobalt/blob/HEAD/doc/reader/book-styles.md
[kt-page]: https://github.com/nicoverbruggen/kobalt/blob/HEAD/src/app/reader/settings/pages/styling_page.cpp
[kobo-guide]: https://merch.kobobooks.com/userguides/en/touch_user_guide_111222.pdf
[kobo-help]: https://help.kobo.com/hc/en-us/articles/360017639913
[mr-2014]: https://www.mobileread.com/forums/showthread.php?t=252014
[mr-2023]: https://www.mobileread.com/forums/showthread.php?t=355676
[mr-clara]: https://www.mobileread.com/forums/showthread.php?p=4620280
[kobalt-bench]: https://github.com/nicoverbruggen/kobalt/blob/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/doc/device-benchmarks.md
[kobalt-runs]: https://github.com/nicoverbruggen/kobalt/tree/288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc/tools/eval/devices/clara-bw
[bionic]: https://github.com/jljean1/koreader-bionic-overlay/tree/ae1cbf11ae35c58dd2e15f5c63b0ad18082c97f6
[tolino]: https://www.mobileread.com/forums/showthread.php?t=363332
[koreader-9087]: https://github.com/koreader/koreader/issues/9087

## Limits against hostile books, 2026-12-30

Measured on the Mac on 2026-12-30 with made-up files and books, except where a
table names a real one **[T]**. Nothing ran on a device. The
[risks](design.md#12-risks) in the design say what the limits are.

The `layout` example then laid out every book of a real library, once with the
engine before the limits and once with them **[T]**. Both runs give the same
counts of books, characters, pages, lines, lines that are too wide and lines
that end with a hyphen, so no book is refused and no line moved. The whole run
took 111.2 s before and 111.7 s after, and the slowest book 343 and 345 ms.

Both runs read the library itself, not a copy, under a sandbox of macOS that
refuses every write below its folder. A write, a new file and a delete below a
folder were each refused with "Operation not permitted" when tried **[T]**:

```sh
sandbox-exec -p \
  '(version 1)(allow default)(deny file-write* (subpath "<folder>"))' \
  <command>
```

### Nesting depth

Measured by raising the depth of a made-up file, before the limit: the largest
depth that reading a section passed, and one where its stack overflowed.

| Build and stack               | Elements        | Passed | Overflowed |
| ----------------------------- | --------------- | -----: | ---------: |
| Debug, a test thread of 2 MiB | `div`           |    700 |        850 |
| Debug, a test thread of 2 MiB | `ul` and `li`   |    600 |        800 |
| Debug, a test thread of 2 MiB | `span` or `a`   |  1,000 |      1,500 |
| Release, the `render` example | nested elements |  5,000 |     20,000 |

roxmltree 0.21.3 parses nested elements in a loop and has no depth limit of its
own **[S]**. The engine calls itself for each level in `blocks` and `epub/toc`.

### Memory for a huge letter

Peak memory of the `render` example, release, for a made-up book with one "M",
read with `/usr/bin/time -l`.

| `font-size` |     Before |  After |
| ----------- | ---------: | -----: |
| `1em`       |     4.0 MB | 3.9 MB |
| `100em`     |    68.6 MB | 3.7 MB |
| `400em`     | 1,035.4 MB | 3.6 MB |

At `100em` the part of the letter on the screen used to show. Now nothing does.

### Selector length

Made-up books with one selector of `+` parts, opened before there was a limit of
64 parts. The one with 50,000 parts was an EPUB of 1.4 kB.

| Build and stack               | Parts that passed | Parts that overflowed |
| ----------------------------- | ----------------: | --------------------: |
| Release, the `render` example |            20,000 |                50,000 |
| Debug, a thread of 2 MiB      |                   |                 8,000 |

### Matching time

One selector `p div ... div` that never matches, over 250 nested `div`, timed
with the release `render` example. The number of parts includes the `p`. With 3
parts it took 0.04 s before the change.

| Parts     |              Before |  After |
| --------- | ------------------: | -----: |
| 4         |              2.15 s | 0.01 s |
| 5         | did not end in 60 s | 0.01 s |
| 8, 16, 64 |                     | 0.01 s |

A test compares 16,000 generated selectors on 400 trees with simplecss alone. A
review compared 141 million further cases and found no difference.

### Layout time

The `layout` example, to see that ordinary layout is not slower. For the 50
copies, two rounds of 25 runs each.

| Input                                         |      Before |       After |
| --------------------------------------------- | ----------: | ----------: |
| Project Gutenberg's book 11                   |       14 ms |       14 ms |
| 50 copies of it                               | 919, 926 ms | 927, 929 ms |
| A made-up file: 3,000 paragraphs, 2,000 rules |      248 ms |      222 ms |

Book 11 has the same number of pages, lines and hyphens before and after.

### Open risks

Not fixed. The time or peak memory with made-up input on the Mac, in release
builds unless the row says otherwise.

| Case                                                                      | Figure                   |
| ------------------------------------------------------------------------- | ------------------------ |
| 5,000 selectors in one list and 5,000 declarations, about 60 kB           | 1.08 GB and 1.4 s        |
| 20,000 by 20,000, about 240 kB                                            | 16.1 GB and 22 s         |
| 1,000 rules that do not match, over 2,000 elements 250 deep               | 6.3 s                    |
| An ancestor with a class value of 1 MB, one rule `.b p`, 3,000 paragraphs | 12.2 s                   |
| 200,000 comments before siblings, a rule that asks for an earlier sibling | 5.5 s for the first page |
| A made-up outline with 400, 800 and 1,600 crossing edges                  | 0.12, 0.53 and 1.6 s     |
| One word of 65,535, 65,536 or 66,000 letters                              | drawn                    |
| One word of 67,000 letters or more                                        | layout panics            |
| A selector with 100,000 comments, debug build                             | stack overflow           |
| A `font-size` of a 1 with 30 zeros, in `em`, debug build                  | panic                    |

A review on 2026-12-31 found more, with made-up input in release builds on the
Mac:

| Case                                                                 | Figure                   |
| -------------------------------------------------------------------- | ------------------------ |
| One word of 66,000 bytes of Chinese letters                          | drawing panics           |
| One word of 80,000 Latin letters                                     | 10 to 13 s               |
| "official" repeated to 60,000 bytes, one word                        | 24 s                     |
| 14,000 tables that each start a page, reopened, 8 MiB of stack       | stack overflow           |
| An entity made of other entities, an EPUB of 1.1 kB                  | 807 MB                   |
| 63 MB of `<a/>`                                                      | 1.39 GB                  |
| One CSS rule or `style` attribute of 160 kB                          | 2 to 6 s                 |
| 300 copies of a large JPEG on one page, each 1 px wide               | 5.5 to 11 s              |
| A table cell with 1,000 and 3,000 paragraphs, for each page          | 5.7 and 52 to 62 ms      |

The layout of one word in a paragraph of its own, in ms on the Mac, the slowest
of the three built-in fonts:

| Bytes                               |  100 |  300 | 1,000 | 3,000 |
| ----------------------------------- | ---: | ---: | ----: | ----: |
| Plain letters                       | 0.03 | 0.07 |  0.26 |  1.01 |
| A web address                       | 0.01 | 0.04 |  0.13 |  0.56 |
| A web address with many ligatures   | 0.05 | 0.39 |  4.06 |  35.5 |
| "official" repeated                 | 0.12 | 0.80 |  6.77 |  59.8 |

With the factor of 30 for layout, only the last two reach 15 ms on the Clara
below 1,000 bytes **[U]**.

- simplecss copies all declarations of a rule for each selector of a comma list.
- Styling costs about 12 ns for each rule, element and level of depth. Halving
  any one of the three halves the time of the third case. With the usual factor
  of about 30 that is minutes on the Clara **[U]**.
- The crossing edges cost their time in `Outline::unite`, before the size check.
  Only a font of the book can bring such a glyph.
- The panic of a long word is in `engine/src/layout/mod.rs` ("byte range starts
  at ... but ends at ..."). A glyph's place in its word is kept in 16 bits
  (`Glyph.offset`, the cast in `engine/src/text/mod.rs`).
- The panic at the huge `font-size` is a multiplication in
  `engine/src/layout/paragraph.rs`. The number has to be written out with its
  zeros. The engine does not read the form `1e30em` and leaves that declaration
  out, so a book with it is drawn as if it had none. Tried again on 2026-12-31
  with the `render` example: the debug build panics, the release build draws
  the page **[T]**.
- In the release build for the Clara's target, simplecss's tokenizer has a loop
  where the debug build calls itself for comments **[S]**, read in the assembly.

## Speed and size on the Mac since v0.3.0, 2026-12-31

Commit `26a2231` against the tag `v0.3.0`, the first public release, on the Mac
in release builds. `26a2231` is the tag `v0.3.3` and one commit of documents.
These are Mac numbers. Nothing of this comparison is measured on a device, and
of the programs for the devices only the sizes are compared.

Nothing changed that matters: no time by more than 2 percent, no peak memory by
more than 0.2 MB, and no program for a device by more than 6 kB.

Each commit was built in its own folder, from `git archive`. The two ran in
turns, `v0.3.0` first in the odd rounds and `26a2231` first in the even ones.
The books are those of [the baseline](#the-books-of-the-baseline), the long
chapter is the book of `scripts/long-chapter`, and the fonts folder holds the
user's font. The one-minute load, read before each run of `bench`, fell from
3.9 to 1.5 during the 20 runs.

Times are in ms, as medians of 10 runs of `bench` with the smallest and largest
median.

| Measure                                      |       `v0.3.0`, and range |      `26a2231`, and range |              Change |
| -------------------------------------------- | ------------------------: | ------------------------: | ------------------: |
| First page ready, short book                 |       4.80 (4.76 to 4.89) |       4.79 (4.77 to 4.82) |               -0.1% |
| The same with a cache                        |       2.12 (2.07 to 2.14) |       2.10 (2.09 to 2.23) |               -0.7% |
| First page ready, long book                  |       3.71 (3.70 to 3.77) |       3.72 (3.70 to 3.75) |               +0.1% |
| Draw the next page                           |       0.09 (0.09 to 0.09) |       0.09 (0.09 to 0.09) |                none |
| Draw the first page, a cover, short book     |       8.41 (8.27 to 8.44) |       8.38 (8.27 to 8.49) |               -0.3% |
| New font size, short book                    |       0.68 (0.67 to 0.70) |       0.69 (0.68 to 0.70) | at the 0.01 ms step |
| New font size, long chapter                  |       4.26 (4.18 to 4.28) |       4.29 (4.25 to 4.32) |               +0.7% |
| Lay out the long chapter                     |    20.05 (19.60 to 20.26) |    20.25 (19.81 to 20.42) |               +0.9% |
| Short book, processor time                   |    42.80 (42.12 to 43.13) |    43.07 (42.53 to 43.31) |               +0.6% |
| Long book, processor time                    | 184.16 (180.79 to 185.22) | 184.84 (183.79 to 186.60) |               +0.4% |
| Background work, the book with the most work | 318.13 (315.31 to 346.54) | 317.57 (315.18 to 320.92) |               -0.2% |
| The slowest first opening, book D            |    67.39 (66.35 to 67.92) |    67.50 (66.49 to 68.47) |               +0.2% |
| The slowest picture inside a book, book L    |    66.94 (65.46 to 67.45) |    67.04 (66.01 to 67.78) |               +0.1% |
| Write and sync a guard file                  |       4.44 (3.92 to 4.95) |       4.06 (3.94 to 4.95) |    inside its range |

- The other nine first openings and the rows with the user's own font are
  within 1 percent. Finding, reading and hashing the font's files went from
  0.27 to 0.28 ms, one step of its last digit.
- The `bench` of `v0.3.0` ends each of its rows for the peak memory with "not
  on this system" on the Mac. `26a2231` has no such rows. What the other rows
  time is the same code in both.

### Drawing since v0.3.0

The `draw` example, medians of 3 runs of 20, `v0.3.0` to `26a2231`, in ms.
Pages are given as book, spine item and page.

| Page              |     Warm cache |      Next page |    Empty cache |
| ----------------- | -------------: | -------------: | -------------: |
| A 10 3            | 0.055 to 0.055 | 0.287 to 0.291 | 0.720 to 0.731 |
| A 20 3            | 0.070 to 0.070 | 0.246 to 0.246 | 0.786 to 0.795 |
| B 60 3            | 0.073 to 0.073 | 0.153 to 0.156 | 0.446 to 0.452 |
| B 200 3           | 0.074 to 0.074 | 0.130 to 0.131 | 0.455 to 0.464 |
| long chapter 0 10 | 0.070 to 0.070 | 0.089 to 0.090 | 0.473 to 0.479 |

A page with an empty glyph cache is 1.2 to 2.0 percent slower on all five
pages, 0.006 to 0.011 ms. On two of the five, the slowest run of `v0.3.0` is
faster than the fastest of `26a2231`. The cause was not looked for.

### Peak memory since v0.3.0

Under `/usr/bin/time -l`, medians of 3 runs, `v0.3.0` to `26a2231`, in MB of
1,000,000 bytes. `bench memory` starts at the start of the book, turns 50 pages
and changes the size. `bench open` opens a book for the first time and draws
its page.

| Run                          | Maximum resident set |    Footprint |
| ---------------------------- | -------------------: | -----------: |
| `bench memory`, short book   |         15.8 to 15.7 | 12.3 to 12.2 |
| `bench memory`, long book    |         15.9 to 16.1 | 12.8 to 13.0 |
| `bench memory`, long chapter |         13.9 to 14.0 | 11.2 to 11.4 |
| `bench open`, book D         |         55.7 to 55.8 | 53.7 to 53.8 |
| `bench open`, book E         |         44.4 to 44.4 | 42.4 to 42.5 |
| `bench open`, book H         |         16.2 to 16.4 | 14.4 to 14.5 |
| `bench open`, book I         |         10.9 to 10.8 |   8.9 to 8.8 |
| `bench open`, book L         |         25.6 to 25.4 | 22.7 to 22.5 |

- `/usr/bin/time -l` also counts the instructions of a run. For `bench memory`
  they differ by less than 0.1 percent between runs of the same program, far
  less than the times do, and `26a2231` takes 0.2 to 0.6 percent more of them:
  565.9 to 566.9 million for the short book, 567.8 to 569.5 for the long book
  and 360.5 to 362.4 for the long chapter. For `bench open` they differ by up
  to 0.3 percent between runs, and by no more between the two commits.
- The peak memory with the background work was not compared. Only `v0.3.0` has
  a command for it, which fails on the Mac.

### Search and the dictionary since v0.3.0

The `search` example, medians of 3 runs of 21 searches, `v0.3.0` to `26a2231`,
in ms, with exact and similar matching.

| Book             | A word that is nowhere | "the", which stops at 100 |
| ---------------- | ---------------------: | ------------------------: |
| The long chapter |           3.36 to 3.35 |              2.43 to 2.32 |
| A                |         13.20 to 13.28 |              1.37 to 1.40 |
| B                |         52.20 to 51.99 |              0.89 to 0.80 |
| C                |       151.41 to 152.14 |              2.24 to 2.21 |

The dictionary, as in [The dictionary on the Mac](#the-dictionary-on-the-mac-2026-12-29):
the same dictionary and the same 19 words, with a program that was not kept, 3
runs of each commit on a new copy.

- **The first lookup, which writes both side files:** 123.6 ms in both, with
  122.5 to 148.0 ms at `v0.3.0` and 122.4 to 137.1 ms at `26a2231`.
- **The first lookup of a process when the side files are there:** 0.49 ms
  (0.49 to 0.51) at `v0.3.0` and 0.51 ms (0.50 to 0.53) at `26a2231`.
- **A lookup after that:** 0.31 to 0.33 ms as the median of the 19 words in a
  warm pass, in both.
- **The side files:** 4 bytes more each, 3,260,268 and 6,093,804 bytes.

### The library since v0.3.0

`layout` and `library` on a write-protected copy of the library, two runs of
each commit under `/usr/bin/time -l`.

| Measure                        |          `v0.3.0` |         `26a2231` |
| ------------------------------ | ----------------: | ----------------: |
| `layout`, time in total        | 104.6 and 104.3 s | 103.0 and 103.0 s |
| `layout`, instructions         |   2,360.9 billion |   2,357.8 billion |
| `layout`, footprint            |  54.9 and 53.9 MB |  55.2 and 54.3 MB |
| `layout`, maximum resident set |  71.3 and 74.3 MB |  75.6 and 72.9 MB |
| `library`, time in total       |   28.8 and 27.2 s |   27.1 and 27.2 s |
| `library`, footprint           |  54.5 and 49.6 MB |  50.5 and 54.6 MB |

- `layout` counts the same characters, pages, lines and hyphens at both, those
  of the column "After" in
  [The units and breaks of CSS](#the-units-and-breaks-of-css-2026-12-29).
- `library` finds 0.3 percent more chapters at `26a2231`. Its times do not
  strictly compare: at `v0.3.0` it also counted the CSS of each book.

### The packages since v0.3.0

In bytes, from the packages of the releases `v0.3.0` and `v0.3.3` on GitHub.

| File                                    |  `v0.3.0` |  `v0.3.3` |
| --------------------------------------- | --------: | --------: |
| `libtreader_engine.so` for the Clara BW | 9,503,980 | 9,509,276 |
| `libtreader.so` for the Clara BW        |    40,636 |    40,652 |
| `KoboRoot.tgz`                          | 4,949,108 | 4,951,690 |
| `treader` for the Era Lite              | 9,719,096 | 9,721,664 |
| `treader` for the Q                     | 9,597,640 | 9,600,016 |
| The package for the Clara BW            | 9,966,945 | 9,975,308 |
| The package for the Era Lite            | 5,129,145 | 5,127,390 |
| The package for the Q                   | 5,064,336 | 5,062,519 |

`Cargo.lock` names the same crates at both. simplecss is no longer from
crates.io but from `vendor/simplecss/`.

### The commands since v0.3.0

`BOOKS` is a folder outside both builds with the twelve books as `book-a.epub`
to `book-l.epub`, without write permission, the book of `scripts/long-chapter`
as `long-chapter.epub`, the folder `fonts` with the files of the user's font,
and `books.txt`. That file is
[the list of the device benchmark](device-benchmark.md#the-books) with these
paths.

```sh
export PATH="$(brew --prefix rustup)/bin:$PATH"
cargo build --release --locked -p engine --examples
cargo build --release --locked -p tools --bin bench

# At both, 10 times, in turns.
target/release/bench "$BOOKS"/{books.txt,long-chapter.epub,fonts} results.log

# At both, 3 times, in turns.
for page in "book-a 10 3" "book-a 20 3" "book-b 60 3" "book-b 200 3" \
  "long-chapter 0 10"; do
  read -r book item number <<<"$page"
  target/release/examples/draw "$BOOKS/$book.epub" "$item" "$number"
done
for book in book-a book-b long-chapter; do
  /usr/bin/time -l target/release/bench memory "$BOOKS/$book.epub" 0 0
done
for place in "book-d 0" "book-e 0" "book-h 0" "book-i 0" "book-l 3"; do
  read -r book item <<<"$place"
  /usr/bin/time -l target/release/bench open "$BOOKS/$book.epub" "$item" 0
done
for book in long-chapter book-a book-b book-c; do
  for words in qzxvk the; do
    target/release/examples/search "$BOOKS/$book.epub" "$words"
  done
done

# At both, twice, in turns. LIBRARY is a write-protected copy.
TREADER_LIBRARY="$LIBRARY" /usr/bin/time -l target/release/examples/library
TREADER_LIBRARY="$LIBRARY" /usr/bin/time -l target/release/examples/layout
```

## The dictionary and a real library, 2027-01-01

How much of the English books of the user's library two releases of
[the dictionary](dictionary.md) cover, counted on the Mac with a script that was
not kept. The library was read under
[a sandbox that refuses writes](#limits-against-hostile-books-2026-12-30)
**[T]**. A word counts as found if it is a headword or a form, with the case of
ASCII folded, as tReader looks it up. Words of one letter are not counted.

| Of the running words in small letters | v1.2.0 | v1.5.0 |
| ------------------------------------- | -----: | -----: |
| Not found                             | 0.264% | 0.257% |

What v1.5.0 does not find:

- Words that authors made up, mostly in science fiction and fantasy. Common
  words of these genres are there: of 60 chosen by hand, 59 were found.
- Names. Of the running words that are only ever written with a capital, 28%
  are not found. That count includes some errors of the books.
- Speech with a dropped "g", such as "lookin": 5% of the missing words in small
  letters.
- One word of a phrase that is a headword only as a whole, such as "versa" of
  "vice versa": 5% of the missing words in small letters.
- Halves of words that a scan divided, such as "tive", and foreign words. These
  need no entry.

## Link-time optimization, 2027-01-02

Full link-time optimization with one codegen unit, in the `Cargo.toml` of the
workspace since that day. On the Mac, at `a9af636`, with the book of
`scripts/long-chapter` in its text of that day. Medians of 259 rounds in turns
for layout, and of every third round for drawing, which runs the `draw` example
at spine item 0, page 10:

| Work                   |  Without |     Full | Change | Thin, 16 units |
| ---------------------- | -------: | -------: | -----: | -------------: |
| First layout           | 18.41 ms | 17.76 ms |  -3.5% |          -0.9% |
| New text size          |  3.90 ms |  3.84 ms |  -1.5% |          -0.3% |
| Page, warm cache       | 0.071 ms | 0.070 ms |  -1.4% |           0.0% |
| Page, empty cache      | 0.485 ms | 0.475 ms |  -2.0% |          -1.6% |

- `libtreader_engine.so` for the Clara has 9,219,428 bytes, against 9,511,004 in
  the package of `v0.4.0`. `libtreader.so` is the same, byte for byte.
- A clean build of the engine's examples takes 30 s instead of 12 s.
- The times are not measured on a device.
- The Era Lite is built without it since later that day, because its text size
  [came out as `+0`](devices.md#building).

`target-cpu` also switches NEON on, although the target
`armv7-unknown-linux-gnueabihf` has it off: a loop over bytes became NEON code
with each of the three CPUs that the build scripts name, and not with `generic`.
So `-C target-feature=+neon` adds nothing. The standard library comes compiled
without it.

## Inflate, 2027-01-02

`zune-inflate` 0.2.56 against `miniz_oxide` 0.9.1, both with full link-time
optimization, on the Mac. Medians, from a program outside the repository that
inflates the same data with both in turns. The text is from the book of
`scripts/long-chapter`, and the JPEG is one of the README's pictures, enlarged
to 1800 x 2400 pixels. A trial build used the crate's `StreamingDecoder`:

| Data          | `miniz_oxide` | `StreamingDecoder` | Times as fast | `DeflateDecoder` |
| ------------- | ------------: | -----------------: | ------------: | ---------------: |
| Text, 4 KB    |      0.008 ms |           0.009 ms |          0.86 |         0.007 ms |
| Text, 40 KB   |      0.046 ms |           0.034 ms |          1.36 |         0.035 ms |
| Text, 270 KB  |       0.44 ms |            0.21 ms |           2.1 |          0.28 ms |
| JPEG, 0.83 MB |       1.55 ms |            1.31 ms |           1.2 |          1.59 ms |

- All 5,367 chunks of the user's `en-en.dict.dz`, 313 MB, are the same bytes
  with both. They took 0.30 s instead of 0.51 s.
- Small data is slower: 1,000 bytes took 7.1 µs instead of 3.7 µs, and 16,000
  bytes 14.5 µs instead of 18.6 µs, in another run with the text of this
  repository's documents.
- On a write-protected copy of the user's library, the examples `library` and
  `layout` gave the same counts as at `a9af636`. With link-time optimization and
  the new crates, they took 4 and 5 percent less time, in one run side by side.
- A chapter takes well under a millisecond with either, so a book opens hardly
  faster.

On the Clara the same day, with the same program built for it, the gain is small
and a cover is slower. The decoder keeps its bits in a `u64`, which may be why.
So tReader keeps `miniz_oxide`:

| Data          | `miniz_oxide` | `StreamingDecoder` | Times as fast |
| ------------- | ------------: | -----------------: | ------------: |
| Text, 4 KB    |      0.166 ms |           0.211 ms |          0.79 |
| Text, 40 KB   |       1.09 ms |            0.91 ms |          1.19 |
| Text, 270 KB  |       7.29 ms |            6.09 ms |          1.20 |
| JPEG, 0.83 MB |      21.99 ms |           23.35 ms |          0.94 |

The trial also showed that `zune-inflate` reads about 2 percent of the damaged
streams that `miniz_oxide` refuses, as wrong text, and that after an error it
copies what it inflated once more for a moment.
