#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# relay 70: gsample.sh <work> <program> [args]: gdb runs the program; every PERIOD s (default 1) the outer loop records
# the program's CPU seconds (/proc) and interrupts it; each stop prints the live thread count and thread 1's 14 frames.
# DEPTH (default 14): the frames printed (relay 70 of track D).
set -u
D=$1; shift; P=$1; shift
mkdir -p "$D"
{ echo "set pagination off"; echo "set print thread-events off"; echo "set confirm off"
  echo "handle SIGINT stop print nopass"; echo "set args $* > $D/prog.out 2> $D/prog.err"; echo "run"
  for _ in $(seq 6000); do echo 'python print("NTHREADS", len(gdb.selected_inferior().threads()))'; echo "thread 1"; echo "bt ${DEPTH:-14}"; echo "continue"; done; } > "$D/cmds.gdb"
gdb -batch -x "$D/cmds.gdb" "$P" > "$D/gdb.out" 2>&1 &
GP=$!
sleep 1
TICK=$(getconf CLK_TCK); T0=$(date +%s.%N)
: > "$D/cpu.tsv"
while kill -0 $GP 2>/dev/null; do
  sleep "${PERIOD:-1}"
  C=$(pgrep -P $GP | head -1); [ -z "$C" ] && continue
  S=$(cut -d')' -f2 /proc/$C/stat 2>/dev/null) || continue
  set -- $S
  echo "$(echo "$(date +%s.%N) - $T0" | bc) $(( ${12} + ${13} )) $TICK" >> "$D/cpu.tsv"
  kill -INT "$C" 2>/dev/null
done
wait $GP
echo GSAMPLE-END
