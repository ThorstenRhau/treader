# Scripts

Instructions for `scripts/`, the commands for checks, builds, packages and
sample books. Read [the root AGENTS.md](../AGENTS.md) first. Commands here are
run from the repository root.

## Contents

- [Check and licences](#check-and-licences)
- [Builds and packages](#builds-and-packages)
- [Sample books](#sample-books)
- [Version](#version)

## Check and licences

- `scripts/check` runs formatting, clippy, the tests, `scripts/licenses` and
  rumdl. Run it before you finish. CI runs the same script.
- `scripts/licenses <file>` writes the licence texts of everything in the device
  programs, which the build scripts put into each package as `LICENSES.txt`. It,
  and so `scripts/check`, fails for a crate without a licence file that it knows,
  or if `licenses/hypher-patterns.txt` is for another hypher version than
  `Cargo.lock`: the head of that file says how to make it again.
- `scripts/coverage` prints test coverage per file.

## Builds and packages

- `scripts/build-arm` builds for the Clara BW, the Era Lite and the Q. For the
  Clara it links with `scripts/clara.ld`, see
  [kobo/AGENTS.md](../kobo/AGENTS.md).
- `scripts/build-pocketbook <new folder>` builds the reader for both
  PocketBooks and writes the folders `era-lite-reader` and `q-reader`. Each has
  `drive/`, which holds the files as they go on the reader, a README with the
  steps, `LICENSES.txt`, and `treader-setup`, which the Mac runs. With the build
  kit it also checks each program's ABI, loader and glibc needs.
- `scripts/build-plugin <new folder>` builds the Nickel plugin. See
  [kobo/AGENTS.md](../kobo/AGENTS.md).

## Sample books

- `scripts/broken-epub <new file>` writes a book that tReader cannot read, for
  the trials. `scripts/build-plugin` and `scripts/build-pocketbook` put one in
  their packages.
- `scripts/long-chapter <new file>` writes the book with one long chapter for
  the benchmark. See [tools/AGENTS.md](../tools/AGENTS.md).

## Version

- `scripts/version` prints the version of this checkout, such as `v0.1.0` or
  `v0.1.0-3-g1a2b3c4-dirty`. The rules are in [docs/releasing.md](../docs/releasing.md).
