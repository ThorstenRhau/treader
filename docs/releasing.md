# Versions and releases

Read [AGENTS.md](../AGENTS.md) first. Read this file when a version, a tag or a
release is asked for.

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

A release on GitHub belongs to a tag and is made when the user says so, after
the tag's build was tried on the three devices. Its text is the lines of the
tag and a table of which file is for which reader and firmware. It holds one
zip file for each reader, made with `zip -r -X` from the packages that the two
build scripts wrote at the tag, as for `v0.3.0`:

| File                                         | Folder in it       |
| -------------------------------------------- | ------------------ |
| `treader-<version>-kobo-clara-bw.zip`        | `treader-clara-bw` |
| `treader-<version>-pocketbook-era-lite.zip`  | `era-lite-reader`  |
| `treader-<version>-pocketbook-q.zip`         | `q-reader`         |

The PocketBook guides name their folder, so keep those two names. Before the
upload, see that no archive holds a `._` file, `.DS_Store` or a path of the
home folder, and after it, that GitHub's checksums match the local ones.
