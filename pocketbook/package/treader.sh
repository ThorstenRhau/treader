#!/bin/sh
# Starts tReader. It is applications/treader.app, the tile, and
# system/bin/treader.app, which the library's "Open with" names, on the reader.
root=${0%/applications/*}
root=${root%/system/bin/*}
dir=$root/system/treader
# What the program and InkView print can name books. It stays in /tmp unless the
# program fails.
output=/tmp/treader-$$.log

# One way to load InkView: the variable lets a newer glibc load a library that
# asks for an executable stack. It stays because it worked on both readers on
# 2026-12-29, and whether they need it is not known.
export GLIBC_TUNABLES=glibc.rtld.execstack=2
"$dir/treader" "$dir" "$@" >"$output" 2>&1
code=$?
[ "$code" = 0 ] || cp "$output" "$dir/stderr.log"
rm -f "$output"
