# Documentation

Instructions for the files in `docs/`. Read
[the root AGENTS.md](../AGENTS.md) first. It has the privacy rules for every
file.

- Keep `design.md` true when a decision changes.
- Record measurements in `measurements.md` and device facts in `devices.md`,
  each with the date and how you know it.
- Write about trials on the devices in a sentence: what works, on which device,
  since when. The user says when something is wrong, and no answer means that it
  works (the user, 2027-01-01). So do not record how files were copied, which
  steps were run, or what was not reported. Record a fault, a measurement or a
  fact about a device.
- Keep the README's pictures in `images/` at the full size of the Clara's
  screen, 1072 x 1448 inside the frame, and show them at most two in a row. At
  half size and three in a row the text looked grainy (the user, 2027-01-02).
- Two branches that each add a section at the end of `measurements.md` conflict
  when the second is applied. Keep that in mind when you add one.
- Times worked out from the Mac are estimates. The factors and the rule are in
  [tools/AGENTS.md](../tools/AGENTS.md).
- The rules for a version, tag or release are in [releasing.md](releasing.md).
