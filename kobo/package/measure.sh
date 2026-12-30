#!/bin/sh
# Measures what reading costs on the Kobo. NickelMenu runs it: the first tap
# starts it, the next one stops it and saves the log.
#
# It takes a sample every 10 seconds that the device is awake. The wait stands
# still while the device sleeps, so it neither wakes it nor keeps it awake. It
# runs from /tmp, so that it does not hold the drive when USB is connected.
dir=/mnt/onboard/.adds/treader
work=/tmp/treader-measure
log=$work/log

# All that is only needed at the start and the end.
details() {
  echo "== $1, $(date)"
  for file in /proc/interrupts /proc/meminfo /proc/[0-9]*/stat \
    /sys/class/power_supply/*/uevent /sys/class/backlight/*/brightness \
    /sys/class/net/*/operstate \
    /sys/devices/system/cpu/cpu[0-9]*/cpufreq/stats/time_in_state; do
    [ -r "$file" ] && echo "-- $file" && cat "$file"
  done 2>/dev/null
  echo "== end of $1"
}

# The battery and the processor, then Nickel with tReader in it. The ticks are
# hundredths of a second, and "own" is what measuring itself has used.
sample() {
  "$work/snapshot" "$log" >/dev/null
  read -r stat <"/proc/$nickel/stat"
  set -- $stat
  line="nickel ticks $((${14} + ${15}))"
  while read -r name value _; do
    case $name in VmHWM: | VmRSS: | VmSwap:) line="$line, $name $value kB" ;; esac
  done <"/proc/$nickel/status"
  while read -r name value _; do
    case $name in MemAvailable:) line="$line, $name $value kB" && break ;; esac
  done </proc/meminfo
  for file in /sys/class/backlight/*/brightness; do
    [ -r "$file" ] && read -r value <"$file" && line="$line, light $value"
  done
  read -r stat <"/proc/$$/stat"
  set -- $stat
  echo "$line, own ticks $((${14} + ${15} + ${16} + ${17}))"
}

save() {
  cp "$log" "$dir/$(cat "$work/name")"
}

if [ "$1" = loop ]; then
  nickel=$(pidof nickel)
  nickel=${nickel%% *}
  count=0
  # It ends by itself after two hours awake.
  while [ "$count" -lt 720 ]; do
    sample >>"$log" 2>&1
    count=$((count + 1))
    # So that little is lost if the device restarts.
    [ $((count % 6)) = 0 ] && save
    sleep 10
  done
  save
  rm "$work/pid"
  exit
fi

if [ -f "$work/pid" ] && kill "$(cat "$work/pid")" 2>/dev/null; then
  rm "$work/pid"
  "$work/snapshot" "$log" >/dev/null
  details stop >>"$log"
  if save && sync; then
    echo "Measuring has stopped. The log is saved."
  else
    echo "Measuring has stopped, but the log could not be saved."
  fi
  exit
fi

mkdir -p "$work"
cp "$dir/snapshot" "$dir/measure.sh" "$work/" || exit
echo "reading-$(date +%Y-%m-%d-%H%M%S).log" >"$work/name"
details start >"$log"
/bin/sh "$work/measure.sh" loop </dev/null >/dev/null 2>&1 &
echo $! >"$work/pid"
echo "Measuring has started. Open your book and read. Tap the same menu item when you are done."
