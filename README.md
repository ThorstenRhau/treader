# tReader

tReader is an app for reading books on three e-readers: the Kobo Clara BW, the
PocketBook Era Lite and the PocketBook Q. You pick a book in your e-reader's
library as you always do, and it opens in tReader.

| <img src="docs/images/page.png" width="380" alt="The first page of a chapter, with a thin progress bar below the text"> | <img src="docs/images/menu.png" width="380" alt="The menu over the lower part of a page"> |
| :---------------------------------------------------------------------------------------------------------------------: | :---------------------------------------------------------------------------------------: |
|                                                  The page as you read                                                   |                               The menu, when you ask for it                               |

## Why I made tReader

I read on all three of these e-readers, and I wanted the same things from each
of them.

I want to see the book and nothing else. A page in tReader shows the text and a
thin bar for how far you have come. The menu stays away until you tap for it.

I want to turn the page without surprises. I often opened a menu when I only
meant to turn the page. In tReader, a swipe turns the page, and a tap in the
lower two thirds of the screen does nothing unless you tap a link.

I want the text to look good. Much of the work on tReader went into sharp
letters and even spacing on these screens, and when good-looking text and speed
pull in different directions, the text wins.

I don't want to wait. On my Clara, the first page of a novel is ready in about
0.13 seconds.

And I want to keep the library I already have. tReader has no library of its
own, so your books stay where they are. Your e-reader's library still shows how
far you have read.

## Find your way around

| If you want to           | Do this                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| Turn the page            | Swipe, or press a page button on a PocketBook                        |
| Open the menu            | Tap the top third of the page                                        |
| Close the menu           | Tap the page above the menu, or swipe                                |
| Set or remove a bookmark | Tap the top right corner                                             |
| Change the light         | Slide a finger straight up or down the left or right edge            |
| Look up a word           | Hold a finger on it (you need to add a dictionary first)             |
| Read a footnote          | Tap its number, and the note appears over the lower part of the page |

tReader remembers your place in each book. The menu shows your page, the pages
left in the chapter and how long you have read. From there you can also:

- Go to a chapter, a bookmark or a page number.
- Search the book. tReader also finds words that are spelled almost the same.
- Change the font, the size and thickness of the letters, the line spacing and
  the margins. Three fonts are built in, and you can add your own.

| <img src="docs/images/contents.png" width="380" alt="The list of chapters">  |         <img src="docs/images/search.png" width="380" alt="The matches of a search">         |
| :--------------------------------------------------------------------------: | :------------------------------------------------------------------------------------------: |
|                                   Chapters                                   |                                            Search                                            |
| <img src="docs/images/text.png" width="380" alt="The settings for the font"> | <img src="docs/images/layout.png" width="380" alt="The settings for the layout of the page"> |
|                                     Font                                     |                                         Page layout                                          |

The book in the pictures is Lewis Carroll's *Alice's Adventures in Wonderland*.
tReader drew the screens, and the frame around them is a drawing.

## Will it work for you?

tReader works only on the three e-readers that I own. I do not plan to add
others.

| E-reader            | Software version |
| ------------------- | ---------------- |
| Kobo Clara BW       | 4                |
| PocketBook Era Lite | 6                |
| PocketBook Q        | 7                |

Look at the first number of the software version (also called firmware) that your
e-reader shows. On a Clara with another version, tReader is made to stand aside,
so that your books open in Kobo's own reader. On a PocketBook it shows a message
instead of the book. I have not been able to try either on an e-reader.

It reads books in the EPUB format, without copy protection (DRM). On the Kobo,
all other books open in Kobo's own reader as before, also those in Kobo's own
format, KEPUB. On a PocketBook, tReader tells you when it cannot open a book,
and why.

## Before you install

tReader is early software, and I have tried it on one e-reader of each model.
It is not made or supported by Rakuten Kobo or PocketBook.

- **Back up your e-reader first.** On the Kobo, tReader runs inside Kobo's own
  software, and a fault can crash the Clara. In the worst case only a factory
  reset helps, and that erases everything on it. The download has steps to
  recover a Clara that does not start, but nobody has had to try them yet.
- **You need a Mac.** The guides use the Terminal, the Mac app where you type
  commands. If that is new to you, ask someone who knows it to help.

## Install tReader

Download the package for your e-reader from the
[releases page](https://github.com/ThorstenRhau/treader/releases). Open the
file `README.md` in the package and follow it. It has every step, also for
switching tReader off and removing it. Here is what you will do.

### Kobo Clara BW

1. Connect the Clara to your computer and copy everything on it as a backup.
2. If you have NickelMenu, run the check in the package. It tests whether the
   Clara can load tReader.
3. Copy the file `KoboRoot.tgz` to the folder `.kobo` on the Clara.
4. Eject the Clara. It shows an update and restarts.

Your EPUB books now open in tReader. Switch tReader off before you update the
Clara's firmware. To do that, delete the file `.adds/treader/enabled` on the
Clara, and all books open in Kobo's own reader again.

### PocketBook Era Lite and PocketBook Q

Each of the two has its own package.

1. Connect the PocketBook to your computer and copy everything on it as a
   backup.
2. Copy what is in the package's folder `drive` to the PocketBook.
3. Run the setup command from the guide. It needs Python 3.
4. Eject the PocketBook and restart it.

To read a book in tReader, hold a finger on it in the library and choose "Open
with". The guide also shows how to open every EPUB book in tReader.

## Get help

Open an [issue](https://github.com/ThorstenRhau/treader/issues) and say which
e-reader and firmware version you have. tReader writes its last errors to the
file `last-error.log` in its folder on the e-reader. The file can name your
books, so read it before you share it.

I work on tReader in my spare time, and I fix what I can reproduce on my own
e-readers. I do not take requests for other e-readers or other firmware.

For a security problem, see [SECURITY.md](SECURITY.md).

## For developers

[tReader for developers](docs/developers.md) has the measurements, how tReader
works inside and how to build it. The [documentation](docs/index.md) has the
rest.

## Thanks

Thank you to the people behind [KOReader](https://github.com/koreader/koreader)
and [Kobalt](https://github.com/nicoverbruggen/kobalt). Both gave me the
inspiration for tReader, and both showed me what reading on these devices can
be. The bar at the bottom of the page follows the look of KOReader's, and the
font sizes count as Kobalt's do. tReader's default font, Amaron, is by the
author of Kobalt, and the way tReader shows its screen inside Kobo's software is
adapted from Kobalt.

## Licence

tReader is free to use, change and share under the
[BSD 3-Clause licence](LICENSE). The built-in fonts are under the SIL Open Font
License. [Third-party notices](THIRD_PARTY_NOTICES.md) lists the code from
others in this repository, and each package has the licence texts of everything
in its programs in `LICENSES.txt`.
