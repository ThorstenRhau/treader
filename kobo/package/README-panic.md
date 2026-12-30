# tReader test version that always fails

This version cannot open any book. It is only for one test: whether Kobo's own
reader opens a book when tReader fails inside.

1. Copy `KoboRoot.tgz` to `.kobo/` on the Clara and eject.
2. Open an EPUB book. It must open in Kobo's reader, and
   `.adds/treader/last-error.log` must say "this test version cannot open any
   book".
3. Install the normal version again.

The README of the normal package tells how to switch it off, and what to do if
the Clara does not start. `LICENSES.txt` has the licence texts of everything in
the programs.
