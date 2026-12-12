#!/usr/bin/env bash
# Memory and idle CPU of one build, headless and with its window (X server needed).
#   measure_linux.sh <DropAir> <label>
program=$1 label=$2
export PORT=8796 DROP_AIR_NO_DISCOVERY=1 DROP_AIR_NO_UPDATE_CHECK=1
ticks() { awk '{print $14+$15}' "/proc/$1/stat"; }
for mode in headless window; do
  export DROP_AIR_DATA_DIR=$(mktemp -d)
  if [ $mode = headless ]; then "$program" --headless >/dev/null 2>&1 & else "$program" >/dev/null 2>&1 & fi
  app=$!
  sleep 20
  before=$(ticks $app); sleep 30; after=$(ticks $app)
  rss=$(ps -o rss= --ppid $app --pid $app 2>/dev/null | awk '{s+=$1} END {print int(s/1024)}')
  echo "$label $mode: memory ${rss} MB (app and its web processes), CPU $(( (after - before) * 100 / $(getconf CLK_TCK) * 10 / 30 )) /1000 of one core while idle"
  kill $app; wait $app 2>/dev/null
  sleep 2
done
