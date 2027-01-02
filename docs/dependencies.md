# Dependencies

Everything that tReader takes from others, how to see whether there is a newer
version, and what else changes with an update. Read this when someone asks
about a dependency or an update. All checks below ran on the Mac on 2027-01-02.

## Contents

- [How to update](#how-to-update)
- [What there is](#what-there-is)
- [Crates](#crates)
- [Copied code](#copied-code)
- [Built-in fonts](#built-in-fonts)
- [The dictionary](#the-dictionary)
- [Tools on the Mac](#tools-on-the-mac)
- [The build kit](#the-build-kit)
- [CI](#ci)
- [Firmware](#firmware)

## How to update

1. Run the checks of every section. They change no file of the repository and
   nothing on a device.
2. Report a numbered list: what is used, what is newer, what the update brings
   and what it costs. Update what the user picks.
3. Do what the section says, then run `scripts/check`, and
   `scripts/build-plugin` and `scripts/build-pocketbook` with new folders.

Installing or upgrading a tool, adding a crate and copying to a device each
need the user's yes ([AGENTS.md](../AGENTS.md#code)). Keep the date and the
versions in this file true.

The commands show how each check worked on 2027-01-02. If one fails, prints
nothing or gives an answer that makes no sense, find the information another
way and fix the command here. Report a check that you could not do as unknown,
never as up to date.

The commands are for the root of the repository and work in zsh. Those with
`gh` need a login. The first line of a block that uses `cargo` or `rustup`
puts the right Rust first on `PATH`.

## What there is

| What                                        | Where its version is set                                               |
| ------------------------------------------- | ---------------------------------------------------------------------- |
| Crates                                      | `*/Cargo.toml`, `Cargo.lock`                                           |
| simplecss, NickelHook, one class of Kobalt  | `vendor/`, `kobo/nickelhook/`, `kobo/plugin/nickel.h`                  |
| Hyphenation patterns                        | Inside the crate hypher                                                |
| Amaron, Literata, Source Serif 4            | `fonts/`, [Built-in fonts](fonts.md)                                   |
| The dictionary (not in the repository)      | [The dictionary](dictionary.md)                                        |
| Rust, its standard library                  | Not pinned: `stable` in `rust-toolchain.toml`                          |
| Other tools on the Mac                      | Not pinned: Homebrew                                                   |
| kobuild, with Clang, Qt 5.2.1 and InkView   | `~/.local/share/kobuild`, [Building](integration.md#building)          |
| Actions, `cargo-nextest`, `rumdl`, runner   | `.github/workflows/check.yml`                                          |
| Firmware, with glibc, Qt, InkView, SQLite   | On each device                                                         |

## Crates

The direct ones and why each is there are in
[the design](design.md#7-crates). `simplecss` is a [copy](#copied-code).

```sh
PATH="$(brew --prefix rustup)/bin:$PATH"

# What `cargo update` would change within the versions that Cargo.toml allows.
cargo update --dry-run --verbose

# The newest release of each direct crate, also a new major or 0.x version.
cargo metadata --format-version=1 --locked |
  jq -r '[.packages[] | select(.source == null) | .dependencies[]
    | select(.path == null) | "\(.name) \(.req)"] | unique[]' |
  while read -r name req; do
    case ${#name} in
      3) at="3/${name[1,1]}/$name" ;;
      *) at="${name[1,2]}/${name[3,4]}/$name" ;;
    esac
    newest=$(curl -fsS -A treader-dependency-check \
      "https://index.crates.io/$at" |
      jq -r 'select(.yanked | not) | .vers | select(test("-") | not)' |
      sort -V | tail -1)
    echo "$name: Cargo.toml $req, newest $newest"
  done

# Known security faults of every crate in Cargo.lock. `{}` for each is none.
cargo metadata --format-version=1 --locked |
  jq -c '{queries: [.packages[] | select(.source) |
    {package: {ecosystem: "crates.io", name: .name}, version: .version}]}' |
  curl -fsS -d @- https://api.osv.dev/v1/querybatch |
  jq -c '.results[]' | sort | uniq -c
```

The list of releases also shows `log`, which only `simplecss` asks for. The
check of security faults leaves the copy of `simplecss` out, so look it up by
name at [OSV](https://osv.dev/list?q=simplecss&ecosystem=crates.io).

With an update:

- `miniz_oxide` is in three manifests and `libc` in two.
- A transitive update can bring new crates (`flate2` 1.2.0 brings two). Name
  them to the user, since [crates come from a list](../AGENTS.md#code).
- `scripts/licenses` fails for a licence that it does not know.
- `harfrust`, `skrifa`, `hypher` and `roxmltree` can move page starts. Then raise
  `VERSION` in `engine/src/cache.rs`. A test there notices most changes.
- The tests in `engine/src/draw/page_images.rs` can fail after a change in
  drawing. Look at the new pages and let the user approve them.
- For `hypher`, make `licenses/hypher-patterns.txt` again as its head says, and
  check the licence of each language again, see
  [the note on the Slovak patterns](design.md#7-crates).
- Update the table and its dates in [the design](design.md#7-crates).

## Copied code

**simplecss**, in `vendor/simplecss/`, is 0.2.2 with one changed line. It goes
when a release has the change, see its `Cargo.toml`. A newer release shows in
the [crate check](#crates) only as a number, so look at the line: the fault is
still there while it says `> 237`.

```sh
gh api repos/linebender/simplecss/contents/src/stream.rs --jq .content |
  base64 -d | grep -A2 'fn is_non_ascii'
```

**NickelHook**, in `kobo/nickelhook/`, is commit `bcd90ba`. This prints the
number of newer commits and their subjects:

```sh
base=bcd90ba94d90d22562fb64ef2920ed3323c1dae5
gh api "repos/pgaskin/NickelHook/compare/$base...HEAD" \
  --jq '.ahead_by, .commits[].commit.message'
```

To update, copy `nh.c`, `NickelHook.h`, `nhplugin.h` and `LICENSE`, keep our
`nhplugin.json`, and change the commit in
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md). The links to it in
[integration.md](integration.md) say what was read, so they stay.

**Kobalt's `AbstractController`**, adapted in `kobo/plugin/nickel.h` from commit
`288a2bd`. Two equal lines mean that the file is unchanged. An error for `HEAD`
means that it moved.

```sh
file=repos/nicoverbruggen/kobalt/contents/src/hosts/kobo/common/nickel_controller.h
for ref in 288a2bdb7bb4019a6ee005e9c461b4933c4aa8cc HEAD; do
  gh api "$file?ref=$ref" --jq .sha
done
```

Either change in `kobo/` needs `scripts/build-plugin` and a trial on the Clara,
since a fault there can keep the device from starting.

## Built-in fonts

Where each file comes from and its checksum are in [Built-in fonts](fonts.md).

Amaron has releases. The one used is v0.26:

```sh
gh api repos/nicoverbruggen/amaron/releases/latest --jq .tag_name
```

Literata and Source Serif 4 come from `google/fonts`, which has no releases.
Compare the files themselves. Each line of the first list must be in the second.
The second has the names with `[opsz,wght]`.

```sh
for f in fonts/literata/*.ttf fonts/literata/OFL.txt \
  fonts/source-serif-4/*.ttf fonts/source-serif-4/OFL.txt; do
  echo "$(git -C /tmp hash-object "$PWD/$f") ${f#fonts/}"
done
for family in literata sourceserif4; do
  gh api "repos/google/fonts/contents/ofl/$family" \
    --jq '.[] | select(.name | test("ttf|OFL")) | "\(.sha) \(.name)"'
done
```

With an update: replace the files and `OFL.txt` unchanged, update
[fonts.md](fonts.md), raise `VERSION` in `engine/src/cache.rs`, look at the
page images, and measure what [fonts.md](fonts.md) says about missing letters
again if it may have changed. Do not modify Amaron: "Amaron" is a Reserved Font
Name.

## The dictionary

`en-en` of koreader-dicts, installed on the devices and not part of tReader. The
release in use is in [The dictionary](dictionary.md#what-is-installed).

```sh
gh api repos/DanielGregorini/koreader-dicts/releases/latest \
  --jq '.tag_name, (.assets[] | select(.name == "en-en.zip") | .digest)'
```

To update, follow [Update it](dictionary.md#update-it). Before it goes on a
device, survey it on the Mac against
[what tReader needs](dictionary.md#what-a-changed-dictionary-needs).

## Tools on the Mac

| Tool             | From Homebrew    | Needed for                                          |
| ---------------- | ---------------- | --------------------------------------------------- |
| Rust and targets | `rustup`         | Every build. `stable`, which moves by itself in CI  |
| zig              | `zig`            | The linker of `cargo zigbuild`                      |
| cargo-zigbuild   | `cargo-zigbuild` | `scripts/build-arm`, `scripts/build-pocketbook`     |
| cargo-nextest    | `cargo-nextest`  | `scripts/check`                                     |
| rumdl            | `rumdl`          | `scripts/check`                                     |
| cargo-llvm-cov   | `cargo-llvm-cov` | `scripts/coverage`                                  |
| LLVM             | `llvm`           | `scripts/coverage`, same major as `rustc -vV` shows |
| Python 3         | `python@3.15`    | `scripts/licenses`, `treader-setup`                 |
| GitHub CLI       | `gh`             | Releases and the checks here                        |

Homebrew also has a `rust`, which the scripts avoid
([AGENTS.md](../AGENTS.md#commands)). `git` needs SHA-256 support.

```sh
PATH="$(brew --prefix rustup)/bin:$PATH"
rustup check

for f in rustup zig cargo-zigbuild cargo-nextest rumdl cargo-llvm-cov \
  llvm python@3.15 gh; do
  newest=$(curl -fsS "https://formulae.brew.sh/api/formula/$f.json" | jq -r .versions.stable)
  echo "$f: installed $(brew list --versions "$f" | cut -d' ' -f2-), newest $newest"
done
```

Do not use `brew livecheck` for this: its first run installs Ruby gems into
Homebrew.

After a new Rust, `scripts/check` can fail on new clippy lints, and
`scripts/licenses` reads the licences of the standard library from the new
toolchain. After a new zig or cargo-zigbuild, both build scripts must still pass
their checks of the programs.

## The build kit

[kobuild](integration.md#building) gives `scripts/build-plugin` its compilers,
`moc` and Qt 5.2.1, and `scripts/build-pocketbook` its check of the programs.
Installed is 1.0.0-rc, with Clang 20.1.8. On 2027-01-02 there was a 1.0.0-rc.2,
which is not installed. Its releases are pre-releases so far, so `latest` does
not find them.

```sh
cat ~/.local/share/kobuild/sdk/current/version
gh api repos/nicoverbruggen/kobuild/releases --jq '.[0] | .tag_name, .body'
```

To update, follow the release notes and verify the tar against its
`SHA256SUMS`. Then check that `scripts/build-plugin` still finds
`tools-5.2.1`, run it and `scripts/build-pocketbook`, and update
[Building](integration.md#building). A new compiler changes `libtreader.so`, so
[its checksum](../kobo/AGENTS.md#build-and-check) no longer matches older
releases and the Clara needs a new trial.

## CI

`.github/workflows/check.yml` pins `actions/checkout` by commit,
`cargo-nextest` with a checksum, `rumdl` and the runner image. Rust there is
the newest stable. Since 2027-01-02 CI has `rumdl` 0.5.0 and `cargo-nextest`
0.9.155, the versions of the Mac.

```sh
grep -nE 'uses:|runs-on|nextest-[0-9]|rumdl==' .github/workflows/check.yml
gh api repos/actions/checkout/releases/latest --jq .tag_name
gh api repos/nextest-rs/nextest/releases --jq \
  '[.[].tag_name | select(startswith("cargo-nextest-"))][0]'
gh api repos/rvben/rumdl/releases/latest --jq .tag_name
gh api repos/actions/runner-images/contents/README.md --jq .content |
  base64 -d | grep -o '`ubuntu-[0-9.]*`' | sort -u
```

To update:

- `actions/checkout`: the commit of the new tag, with the tag in the comment.
  `gh api repos/actions/checkout/commits/<tag> --jq .sha` gives it.

- `cargo-nextest`: the URL, and the digest of the Linux x86_64 file as
  `NEXTEST_SHA256`. With the version in `v`, this lists the digests:

  ```sh
  v=0.9.155
  gh api "repos/nextest-rs/nextest/releases/tags/cargo-nextest-$v" \
    --jq '.assets[] | "\(.digest) \(.name)"'
  ```

- `rumdl`: keep it at the version of the Mac.

Only a push shows whether CI still passes.

## Firmware

The devices bring the libraries that tReader does not carry: glibc, Qt 5.2.1
and `libnickel` on the Clara, InkView and SQLite on the PocketBooks. Read on
2027-01-02, the newest firmware was:

| Device   | Newest     | The version that tReader was made with                          |
| -------- | ---------- | --------------------------------------------------------------- |
| Clara BW | 4.46.23852 | 4.46.23852. Runs on major 4 only                                |
| Era Lite | 6.11.2124  | Runs on major 6 only. The installed version is not recorded     |
| Q        | 7.0.284    | Runs on major 7 only. 7.0.284 is from its manual                |

```sh
# Clara BW
api=https://api.kobobooks.com/1.0/UpgradeCheck/Device
id=00000000-0000-0000-0000-000000000395
curl -fsS -A treader-dependency-check "$api/$id/kobo/0.0/N0000000000" |
  jq -r .UpgradeURL

# Era Lite (2578) and Q (2637)
for id in 2578 2637; do
  curl -fsS -A treader-dependency-check \
    "https://pocketbook.ch/front-api/api/en-ch/product?product_id=$id" | jq -r '.data[0].title'
done
```

Neither address is documented by its maker. A firmware can also reach one
device later than the address shows it. The user decides about a firmware
update on a device. Before or after one:

- A new 4.x on the Clara: a function that keeps its name and changes can crash
  Nickel ([what can go wrong](integration.md#what-can-still-go-wrong)). Check
  the symbols in `kobo/firmware-symbols` and the [hook](integration.md#hook)
  against the new firmware file.
- Firmware 5 and 6 for the Clara BW are optional betas, which the address above
  does not show. [Kobo's page][kobo-beta] named 6.1.286258 of 2026-12-10 as the
  newest on 2027-01-02, and says that earlier ones lost books and notes. One
  developer [reports][clara-fw6] that a Clara BW updated itself to 6.0. The user
  stays on 4 for now (2027-01-02). NickelHook has an [open change][nh-qt6] for
  Qt 6.
- A new major version: tReader stands aside. Supporting it is new work:
  `BUILT_FOR` in `kobo/src/lib.rs` or `pocketbook/src/firmware.rs`, and much
  more for Qt 6 on Kobo.
- The glibc versions after the targets in `scripts/build-arm` and
  `scripts/build-pocketbook` come from the [devices](devices.md).

NickelMenu is not needed to read. The package's check before an install and
`measure.sh` are started through it. `gh api
repos/pgaskin/NickelMenu/releases/latest --jq .tag_name` gave v0.6.0 on
2027-01-02. The version on the Clara is not recorded.

[kobo-beta]: https://help.kobo.com/hc/en-us/articles/43753873356055-Missing-books-reading-stats-or-notes-after-Kobo-software-update
[clara-fw6]: https://github.com/dkuester/NickelInkSync/blob/HEAD/SCOPE.md
[nh-qt6]: https://github.com/pgaskin/NickelHook/pull/15
