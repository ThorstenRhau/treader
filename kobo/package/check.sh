#!/bin/sh
# Asks the loader of the Kobo whether it can load tReader's two libraries, and
# looks whether the file system they go to has room. None of their code runs,
# and nothing is installed. NickelMenu shows the output, but only its first 500
# characters and only if this ends with status 0.
folder=/mnt/onboard/.adds/treader/check
log=$folder/result.log
needed=20480 # KB

: >"$log"
loader="GOOD: the loader accepts both files."
for file in libtreader.so libtreader_engine.so; do
  output=$(
    LD_LIBRARY_PATH=/usr/local/Kobo:/usr/local/Qt-5.2.1-arm/lib \
      LD_TRACE_LOADED_OBJECTS=1 LD_WARN=1 LD_BIND_NOW=1 \
      /lib/ld-linux-armhf.so.3 "$folder/$file" 2>&1
  )
  status=$?
  printf '%s\nstatus %s\n%s\n\n' "$file" "$status" "$output" >>"$log"
  # A good answer lists the C library and has no complaint.
  if [ "$status" != 0 ] || ! echo "$output" | grep -q 'libc\.so\.6 =>' ||
    echo "$output" | grep -qi 'not found\|undefined\|error'; then
    loader="BAD: do not install. The loader does not accept the files."
  fi
done

output=$(df -k /usr/local 2>&1)
status=$?
printf 'df -k /usr/local\nstatus %s\n%s\n\n' "$status" "$output" >>"$log"
# BusyBox puts a long device name on a line of its own, so join the lines after
# the header: device, size, used, available, use%, mount point.
free=$(echo "$output" |
  awk 'NR > 1 { line = line " " $0 } END { n = split(line, f); if (n == 6) print f[4] }')
if [ "$status" != 0 ] || ! echo "$free" | grep -q '^[0-9][0-9]*$'; then
  space="BAD: do not install. The free space could not be read."
elif [ "$free" -lt "$needed" ]; then
  space="BAD: do not install. Only $((free / 1024)) MB free for the system, $((needed / 1024)) MB needed."
else
  space="GOOD: $((free / 1024)) MB free for the system."
fi

# A problem comes first and alone, so that a GOOD never stands beside it.
verdict=$(printf '%s\n%s\n' "$loader" "$space")
if echo "$verdict" | grep -q '^BAD'; then
  verdict=$(echo "$verdict" | grep '^BAD')
fi
echo "$verdict" >>"$log"
sync
echo "$verdict"
