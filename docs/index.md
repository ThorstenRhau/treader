# Documentation

- [tReader for developers](developers.md): the speed on the three readers, how
  the engine and its hosts work, and how to build from source.
- [Design](design.md): what tReader does and how, on the Clara and the
  PocketBooks, the approved decisions, and what is still to build or try.
- [History](history.md): the gate for the prototype, the steps after it, the plan
  for PocketBook and the logs of the trials on the devices.
- [What real books need](library.md): what a survey of a private library found,
  what the engine supports and which step covers the rest.
- [How the readers hand over a book](integration.md): how our plugin works
  inside Nickel, Kobo, PocketBook and Calibre, the licences, the build kit and
  the open questions.
- [Devices](devices.md): hardware, firmware, build targets, the loader problem
  on the Clara, how to run a program, draw on the panel and read the touch
  panel there, the PocketBooks, and the state of CI.
- [The dictionary](dictionary.md): where it comes from, how to update or build it,
  what tReader needs from a changed one, and why it is not combined with others.
- [Built-in fonts](fonts.md): where they come from, with checksums.
- [Dependencies](dependencies.md): everything that tReader takes from others,
  how to check for newer versions and what else changes with an update.
- [Measurements](measurements.md): the limits as they stand, speed on the Clara
  and the Mac, the speed and text flow defaults of other readers, checks of the
  text flow, and what the engine finds in a real library.
- [The benchmark on the devices](device-benchmark.md): how the runner for the
  baseline of v0.2.0 on the three devices is built again, with its patch. It
  is not in the repository and does not stay on a device.
- [What is still to try on the devices](trials.md): the steps for whoever tries
  a new build on the Clara or a PocketBook.
- [Versions and releases](releasing.md): how a version is tagged, how a build
  gets it, and how a release on GitHub is made.

[AGENTS.md](../AGENTS.md) holds the rules for contributors and names the
`AGENTS.md` of each folder, which holds its commands and details.

The public repository starts with one commit, which holds the state of the
work until then. The commit ids and the tags `v0.1.0` and `v0.2.0` that these
documents name belong to that earlier history, which is not published. The
owner keeps it in the private repository `treader-archive`.
