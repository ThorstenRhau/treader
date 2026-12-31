# Security

## Report a problem

Report a security problem in private: open the **Security** tab of the
repository on GitHub and choose **Report a vulnerability**. Say which reader
and firmware version you have, and add the book or file that shows the problem
if you may share it.

tReader is a personal project, written in spare time, so an answer can take a
while.

## What tReader does with a book

tReader reads files that you put on your reader. It has no network code, and
it starts no other program.

A book is input from outside, so a broken or hostile book must not harm the
reader. Most faults in a book end as an error in the file `last-error.log`. A
PocketBook also shows it when the book does not open, and on the Kobo such a
book opens in Kobo's reader. tReader limits how deep a file may nest, how large
a letter may be drawn, and how long and how costly a CSS selector may be. These
are the known limits:

- A book made to do so can still make tReader use much memory or time while it
  reads the book's style sheet. See [the risks](docs/design.md#12-risks).
- On the Kobo Clara BW, tReader runs inside Nickel, Kobo's own software. A
  crash of tReader that is not an ordinary error ends Nickel too. A crash while
  Nickel loads the plugin can keep the Clara from starting. See
  [the risks](docs/design.md#12-risks).
- On a PocketBook, the launcher lets the program run with an executable
  stack, because PocketBook's library InkView asks for one. See
  [the executable stack](docs/devices.md#the-executable-stack).
- The fonts that a book carries are read only if you switch them on for that
  book.

Only the newest version gets fixes.
