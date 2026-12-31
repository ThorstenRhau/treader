# Tools

Instructions for `tools/`, the measuring programs: `bench`, for the Mac, and
`snapshot`, for the devices. Neither uses Qt or Nickel. Read
[the root AGENTS.md](../AGENTS.md) first. Paths that start with `src/` are
relative to `tools/`, all others to the repository root.

- `src/`: what they share.
- `src/bin/bench/`: measures the [limits](../docs/measurements.md#the-limits-today),
  the first opening of chosen books, the user's font and the background work.
  It runs on the Mac only. It takes a file that names the user's books, so keep
  that file out of the repository, like the results. `src/bin/bench/books.rs`
  describes it. It does not measure the peak memory itself:
  `/usr/bin/time -l bench memory <book> <spine item> <position>` does.
  `scripts/long-chapter` writes the book with one long chapter for the
  benchmark.
- `src/bin/snapshot.rs`: notes battery and processor use in a file.

## Measuring on the devices

- Only a run on the device settles a limit. Times for the Clara that are worked
  out from the Mac are estimates: about 30 times for layout, 60 for drawing text
  and 20 to 30 for pictures, as
  [measured](../docs/measurements.md#the-factors-measured).
- On a device, `snapshot` and, on the Clara, `kobo/package/measure.sh` measure
  battery, processor time and sleep.
- [docs/device-benchmark.md](../docs/device-benchmark.md) says how to build the
  runner that measured the limits on all three devices. It stays out of the
  repository, and it is removed from a device after its run (the user,
  2026-12-30).
