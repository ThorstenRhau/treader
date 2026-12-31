# Kobo

Instructions for `kobo/`, the Nickel plugin for the Clara BW. Read
[the root AGENTS.md](../AGENTS.md) first. The paths under Layout are relative to
`kobo/`. Commands are from the repository root.

The plugin opens the EPUB books of Kobo's library. It has run on the user's
Clara since 2026-12-28. [How it works](../docs/integration.md#the-plugin).

## Layout

- `src/lib.rs`: the C interface to `engine`, in the engine library. It also
  looks a word up in the user's dictionary and shows the definition.
- `plugin/`: the C++ part that Nickel loads at its start. It times a long
  press and passes touches on. Keep it small and without decisions that Rust
  can make, because it has no tests and a fault in it can keep the device from
  starting. `treader.h` is the C interface.
- `nickelhook/`: NickelHook, unchanged, except that `nhplugin.json` is ours.
- `firmware-symbols`: the symbols of the firmware that the plugin may use.
- `package/`: the user's README, the check that runs before installing, and
  `measure.sh`, which samples a reading session on the device.

## Build and check

- `scripts/build-plugin <new folder>` builds the Nickel plugin with kobuild,
  checks both libraries and writes the package for the user. With `--panic`
  first, it builds a version that fails at every book.
- `scripts/check` covers the Rust part but not the C++ part. Run
  `scripts/build-plugin` after every change in `kobo/`.
- `scripts/build-arm` links the Clara with `scripts/clara.ld`, because of the
  [loader problem](../docs/devices.md#loader-problem).
- `libtreader.so`, the C++ part, builds byte for byte the same while `plugin/`
  and `nickelhook/` are unchanged. On 2026-12-31 the one built at `d2666f7` had
  the SHA-256 of the one in the released v0.3.1 package. So its checksum tells
  whether a device has the C++ part of a checkout, which matters before a trial
  of a change in `plugin.cpp`. `libtreader_engine.so` holds the version and
  differs between any two commits.
- The tests in `src/lib.rs` call `treader_open`, which gives the whole process a
  panic hook that writes into the test's folder. A failed assertion there prints
  only `FAILED`. To read its message, put `let _ = panic::take_hook();` before
  the failing line for a moment and run that test alone (met twice on
  2026-12-31, while the tests of `ffa5ad9` were written and reviewed).

## Rules

- Before the first trial on the Clara of new calls into Nickel, compare them
  with how Kobalt does the same thing (its `src/hosts/kobo/nickel-qt5/`, MIT). It
  is a second witness beside the firmware's machine code.
