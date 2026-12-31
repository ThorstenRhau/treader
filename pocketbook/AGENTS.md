# PocketBook

Instructions for `pocketbook/`, the reader for the PocketBook Era Lite and the
PocketBook Q. It has run on the Q and the Era Lite since 2026-12-29. Read
[the root AGENTS.md](../AGENTS.md) first. The paths under Layout are relative to
`pocketbook/`. Commands and `target/` are from the repository root.

## Layout

- `src/host.rs`: the [rules of reading](../docs/design.md#pocketbook),
  events in and actions out, without InkView.
- `src/firmware.rs`: reads the version from InkView's text, and has the major
  version that each build is for.
- `src/progress.rs`: writes how far a book was read into the
  [library's database](../docs/integration.md#progress-in-the-library), without
  InkView. Works on the Q and the Era Lite.
- `src/test_library.rs`: the schema of that database, for the tests.
- `src/inkview.rs`: loads InkView when the program runs, and has all `unsafe`
  code for it. Its signatures are those of both headers in the build kit,
  except the five `hw_` functions of the light, which only `inkinternal.h` of
  the hard-float kit declares.
- `src/sqlite.rs`: the device's SQLite, loaded the same way.
- `src/bin/treader/`: the reader. `run.rs` is the thin part around InkView,
  which no test reaches. Keep decisions out of it.
- `package/`: the launcher, `treader-setup` and the user's README.
- `tests/`: run the launcher and `treader-setup` on made-up folders.

## Build

- `scripts/build-pocketbook <new folder>` builds both programs. The Q and the
  Clara share a target triple with other flags, so the Q's build is in
  `target/q`. See [scripts/AGENTS.md](../scripts/AGENTS.md) for what it writes.
