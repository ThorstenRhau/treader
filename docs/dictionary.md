# The dictionary

Where the user's dictionary comes from, how to update it, how it is built from
its sources, and what tReader needs from a changed one. What a long press does
is in [the design](design.md#the-dictionary), and the file format is in
[how the readers hand over a book](integration.md#the-dictionary-on-pocketbook).

The dictionary is not part of tReader and is not in this repository or in a
package.

## What is installed

All three devices have `en-en` of [koreader-dicts][kdicts], release v1.5.0
since 2027-01-01 and v1.2.0 before: Princeton WordNet 3.0 with the English
Wiktionary, under CC BY-SA 4.0. It is the download of that release, unchanged.
Nothing of it was made here.

| Release | `en-en.zip`, SHA-256                                               | Headwords | `.syn` entries |
| ------- | ------------------------------------------------------------------ | --------: | -------------: |
| v1.2.0  | `142327769b0f4e2cd0e442a826bc6e561e5246a7796934ff23618c1c6984ab3c` |   815 066 |      1 523 450 |
| v1.5.0  | `0a5c90d80902124585a530ea17bb372e5e3da5e204ada3680be782eb61c073a9` |   867 372 |      1 647 988 |

Both were downloaded and surveyed on the Mac on 2027-01-01 **[T]**. v1.5.0 has
every headword of v1.2.0 and 52 306 more, and 811 060 of the old definitions
are the same byte for byte. It has the same tags, the same longest definition
(10 150 bytes) and the same order of the files, and at most 55 forms that are
equal when the case is folded. So it keeps to what
[a changed dictionary needs](#what-a-changed-dictionary-needs). tReader's own
reader opened both on the Mac that day: "weir", "geese", "ran", "Rose" and
"don't" gave the same headwords in both, and "shockwaves", "forcefields" and
"medtech" are found only in v1.5.0. The first lookup, which writes the side
files, took 143 ms with v1.2.0 and 133 ms with v1.5.0.

## Update it

This is the way to a newer dictionary. Building it is needed only for a change
that no release has.

1. Download `en-en.zip` of the release and compare its SHA-256 with the one that
   GitHub shows for the file:

   ```sh
   v=v1.5.0
   curl -fLO "https://github.com/DanielGregorini/koreader-dicts/releases/download/$v/en-en.zip"
   shasum -a 256 en-en.zip
   unzip en-en.zip
   ```

2. Delete the old folder `dictionary/en-en/` in tReader's folder on the device,
   with the two side files `en-en.idx.treader` and `en-en.syn.treader` in it.
   They belong to the old files.

3. Copy the new folder as the README of the package says, for
   [the Clara](../kobo/package/README.md#add-a-dictionary) or
   [a PocketBook](../pocketbook/package/README-treader.md#add-a-dictionary).
   The next long press writes the side files again.

## Build it from the sources

koreader-dicts has its build program, under the MIT licence, in its repository.
It needs Python 3.11 or later and no packages. These steps are from its
documentation and source at commit `707f734` **[S]**. They have not been run
here **[U]**.

```sh
git clone https://github.com/DanielGregorini/koreader-dicts.git
cd koreader-dicts
export PYTHONPATH=tooling
python3 -m kdicts.cli fetch --pair en-en
python3 -m kdicts.cli build en-en --out out
```

- `fetch` downloads two sources into `data/`: WordNet 3.0 from Princeton, and
  the English Wiktionary as data from [kaikki.org][kaikki], which had 534 MB on
  2027-01-01. `configs/sources.toml` has their addresses, and a checksum for
  WordNet only. Princeton's address gave no answer that day to one request
  for its headers.
- The Wiktionary data changes, so a build is not the same as a release.
- `configs/pairs/en-en.toml` says what goes in. WordNet gives synonyms and
  definitions, Wiktionary adds its own definitions and headwords, and the word
  forms come from WordNet's list of irregular forms, from Wiktionary and from
  rules.
- The build also measures the coverage against a list of common words, reads
  its own files back and looks up a sample of words.
- Its [build process][kdicts-build] explains each step.

## What a changed dictionary needs

tReader uses [one dictionary](design.md#the-dictionary), the first `.ifo` file
by path. So more words must go into the files of `en-en`, and a second
dictionary beside it is not read. A program that writes the files must keep to
these points, from `engine/src/dictionary/stardict.rs`:

- `.ifo` has `version` `2.4.2` or `3.0.0`, `sametypesequence=h`, and the right
  `wordcount`, `synwordcount` and `idxfilesize`.
- `.idx` and `.syn` are in StarDict's order. A wrong order gives no error, only
  words that are not found.
- The definitions are in `.dict.dz`, as `dictzip` writes it. A plain `.dict` is
  not read.
- A headword or form has at most 255 bytes, a definition at most 64 KiB, and
  tReader reads at most 64 entries that are equal when the case is folded.
- A definition uses the tags that
  [the survey](integration.md#the-dictionary-on-pocketbook) lists.
- On the Clara the first long press writes the side files on Nickel's GUI
  thread, in 1 to 2 s for v1.2.0. Kobo restarts a device that does not answer
  for 10 or 60 s, so do not let the number of entries grow many times over.
- CC BY-SA 4.0 holds for a changed dictionary that is passed on: name the
  sources, say that it was changed, and keep the licence.

## Combine it with others

Tried on the Mac on 2027-01-01 and dropped: the user decided that dictionaries
of fan wikis give too little for the work. `en-en` already finds
[more than 99.7% of the running words in small letters](measurements.md#the-dictionary-and-a-real-library-2027-01-01).
If it comes up again:

- Fan wikis publish no StarDict files. Other people have made some from them,
  for a few series, and [starwiki][starwiki] has one of the English Wikipedia.
- Many wikis of Fandom have a text dump, linked from their page
  `Special:Statistics`. Several old ones could not be downloaded, because they
  are in Amazon's deep archive.
- tReader looks up one word, so an entry such as "Kuala Lumpur" also needs each
  of its words as a form in `.syn`.
- Without a filter most matches of names are wrong, such as another person with
  the same first name. It helped to take an entry of several words only if the
  books write these words beside each other.
- With the fan dictionaries and Wikipedia together, 15% of the missing words,
  names among them, got an entry.

[starwiki]: https://github.com/oneorseveralcats/starwiki

[kdicts]: https://github.com/DanielGregorini/koreader-dicts
[kdicts-build]: https://github.com/DanielGregorini/koreader-dicts/blob/main/docs/build-process.md
[kaikki]: https://kaikki.org/dictionary/English/
