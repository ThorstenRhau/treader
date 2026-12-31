// What the engine library, written in Rust, does for the plugin. All calls come
// from Nickel's GUI thread. After a panic, a book only fails until it is closed,
// except after one in treader_prepare while a page was drawn in advance.
#pragma once
#include <stdint.h>

#define TREADER_WIDTH 1072
#define TREADER_HEIGHT 1448

enum treader_answer {
    TREADER_NOTHING = 0,
    TREADER_PAGE = 1,  // Show the new page.
    TREADER_FLASH = 2, // Show the new page with a flash of the whole screen.
    TREADER_CLOSE = 3, // The user is done, or something failed.
};

enum treader_light {
    TREADER_NO_LIGHT = 0,
    TREADER_BRIGHTNESS = 1,
    TREADER_WARMTH = 2,
};

extern "C" {
struct treader_book;

// Whether tReader runs on the firmware that Kobo's file names: 1, or 0 if all
// books go to Kobo's reader. The first call decides, until Nickel starts again,
// and writes the reason for a 0 to last-error.log in the folder.
int treader_runs(const char *version_file, const char *folder);
// Opens a book at its saved place. Returns null after any failure, and writes
// the reason to last-error.log in the folder.
treader_book *treader_open(const char *book, const char *folder);
// The current page, one byte per pixel, 0 is black. Valid until the next call.
// Null after a failure.
const uint8_t *treader_page(treader_book *);
// A finger came down and left. Returns a treader_answer. After treader_prepare
// has opened the book anew, this and treader_define do nothing but return
// TREADER_FLASH, until treader_page has given the new page.
int treader_touch(treader_book *, int from_x, int from_y, int to_x, int to_y);
// A finger has rested on the page. Shows the definition of the word under it, or
// why there is none, in a panel that treader_touch then handles. Writes the
// place first, if it has changed. Returns a treader_answer: TREADER_NOTHING if
// there is no word or a panel is open.
int treader_define(treader_book *, int x, int y);
// A finger is still down. Returns a treader_light: what it changes, if it slides
// along an edge of the page.
int treader_light(treader_book *, int from_x, int from_y, int to_x, int to_y);
// The new value of a light, in percent or Kelvin, after the finger has moved up
// by so many pixels.
int treader_level(int light, int start, int up);
// The percent that the notice shows for a value of a light.
int treader_shown(int light, int level);
// The current page with a small notice of the value of a light over it. Valid
// until the next call. Null after a failure.
const uint8_t *treader_notice(treader_book *, int light, int level);
// Draws the pages around the current one and counts the pages of the book, for
// about 20 ms. Returns 1 if there is more to do, otherwise 0. After a panic while
// a page is drawn, it opens the book anew at the same place, draws and counts
// nothing in advance from then on, and returns 0. If that fails, the book only
// fails.
int treader_prepare(treader_book *);
// Writes the place and what is known about the book, if that has changed.
void treader_save(treader_book *);
// How much of the book is read, up to the end of the current page. Only the last
// page has 100. An estimate until the pages are counted. -1 after a failure.
int treader_percent(treader_book *);
// Closes the file and frees the book. Does not save.
void treader_close(treader_book *);
}
