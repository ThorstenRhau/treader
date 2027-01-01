# Versions and releases

Read [AGENTS.md](../AGENTS.md) first. Read this file when a version, a tag or a
release is asked for.

## Contents

- [Versions](#versions)
- [The release procedure](#the-release-procedure)
- [If a test fails](#if-a-test-fails)
- [Continue a release](#continue-a-release)
- [The packages on GitHub](#the-packages-on-github)

## Versions

A version is a signed, annotated tag `vMAJOR.MINOR.PATCH` on `main`, as in the
user's other repositories. Its text is `Release vMAJOR.MINOR.PATCH`, an empty
line, and one line starting with `-` for each thing that the user will notice.
The user approves the number and the text before the tag is made.

`scripts/version` prints the version of a checkout from the newest such tag,
and the three build scripts give it to the build as `TREADER_VERSION`, which
[the Layout tab shows](design.md#the-layout-panel). Nothing
else holds a version: the `version` in each `Cargo.toml` stays `0.1.0`. Build
what goes on a device for longer than a trial from the commit of a tag, without
changes, so that the tab shows the tag alone.

A tag is never moved or used again, so that a version on a device always means
one build.

## The release procedure

It starts when the user asks for a release. The user approved it on 2027-01-01,
with two stops: the proposal, and the trial on the devices.

### Prepare

1. Check that the checkout is on `main` and level with `origin/main`, and that
   every uncommitted change belongs in the release. Ask about any that does not.
2. Run `scripts/check`, and `scripts/build-plugin` too if `kobo/` changed.
3. Propose the number, the text of the tag, the files to commit, and the steps of
   the trial. A fix or a change that nobody notices raises PATCH, and a change in
   behavior that the user will notice raises MINOR.

**Stop 1.** The user approves the proposal. That covers the commit, the tag, the
pushes and the copies to the three devices.

### Tag and build

1. Commit and push `main`, and wait until CI passes. If it fails, fix that first.

2. Make the tag on that commit and push it.

3. Build once, from the tag without changes. Both scripts need a new folder:

   ```sh
   v=$(scripts/version)
   mkdir -p "target/packages/$v"
   scripts/build-plugin "target/packages/$v/treader-clara-bw"
   scripts/build-pocketbook "target/packages/$v/pocketbook"
   ```

   The devices and the release get these same files. Do not build them again
   after the trial.

### Install

The user connects the readers one at a time, in any order. The name of the
volume tells which one it is: `KOBOeReader` is the Clara, `PB710` the Era Lite
and `PB5084` the Q. For each:

1. Read `last-error.log`, in `.adds/treader/` or `system/treader/`, and report
   lines that are new since the last install.
2. Copy the package without `broken.epub`. For the Clara, follow
   [Installing from the Mac](devices.md#installing-from-the-mac). On a PocketBook
   that has tReader, copy the program, and a launcher only if it differs.
   `treader-setup` is only for a first install.
3. Compare each copy with the package, byte for byte.
4. Delete the `._` files that the copy left beside the copied files, and eject.

**Stop 2.** The user tries each reader and says how it went:

- The Layout tab shows the tag alone.
- A book opens at its place, pages turn and the menu opens.
- After a sleep and a wake, the same page is there.
- The steps of the proposal for what changed work.

Wait for all three readers, unless the user says to go on without one. The text
of the release then names the reader that was not tried. When the user says that
the version works, that also allows the rest of the procedure, with the release
on GitHub.

### Record and publish

1. Record the installs and what the user found in [devices.md](devices.md),
   update [trials.md](trials.md), and the marks **[U]** in
   [design.md](design.md). Record only what the user reported as tried. Run
   `scripts/check`, commit all of it as one commit, push, and wait for CI.
2. Make [the zip files](#the-packages-on-github) and check them.
3. Make the release with `gh release create --draft --verify-tag`, and compare
   GitHub's checksums with the local ones. Publish it when they match.

### Clean up

Only after the release is published and its checksums matched, because until
then `target/packages` holds the only copy of the tested files:

1. Delete `target/packages`, with the zip files and the packages of any version
   that was skipped. The rest of `target/` stays, as it makes the next build
   faster.
2. Remove the worktrees whose changes are in the release, and the temporary
   files that the procedure made.
3. Check that `git status` is clean, that `main` is level with `origin/main` and
   that no draft is left on GitHub. Report this with the link to the release.

Tags and earlier releases stay. On the devices, delete nothing but the `._`
files of the copy.

## If a test fails

Make no release on GitHub. The tag stays, and the failure is recorded in
[devices.md](devices.md). The fix gets the next PATCH and goes through the whole
procedure. Keep the packages of the failed version until the clean-up of the next
release, since they help to find the fault.

## Continue a release

A trial can take days. When the user asks to continue a release, the newest tag
without a release on GitHub is the one in progress, and
[devices.md](devices.md) and the user say which readers have it. If its folder in
`target/packages` is gone, tell the user: a new build is not the one that was
tried.

## The packages on GitHub

A release on GitHub belongs to a tag and is made when the user says so, after
the tag's build was tried on the three devices. Its text is the lines of the
tag and a table of which file is for which reader and firmware. If versions since
the last release have none, their lines follow under "Also new since" with the
version of that release, as in `v0.3.3`. It holds one zip file for each reader,
made with `zip -r -X` from the packages that the two build scripts wrote at the
tag, as for `v0.3.0`:

| File                                         | Folder in it       |
| -------------------------------------------- | ------------------ |
| `treader-<version>-kobo-clara-bw.zip`        | `treader-clara-bw` |
| `treader-<version>-pocketbook-era-lite.zip`  | `era-lite-reader`  |
| `treader-<version>-pocketbook-q.zip`         | `q-reader`         |

The PocketBook guides name their folder, so keep those two names. Before the
upload, see that no archive holds a `._` file, `.DS_Store` or a path of the
home folder, and after it, that GitHub's checksums match the local ones.
