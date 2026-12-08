#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# sample.sh [--fork] <work folder> <program> [arguments]: a sampling profile through gdb (the machine does not
# allow perf): gdb runs the program and an outside loop interrupts it every 10 ms; each stop prints 16 frames
# into <work>/gdb.out (incl.py and lines.py read it). --fork follows the program's first child (FreeSurfer's
# probes run each case in a child). Inside a memory box.
set -u
FORK=0; [ "${1:-}" = --fork ] && { FORK=1; shift; }
D=$1; shift; P=$1; shift
rm -rf "$D"; mkdir -p "$D"
{ echo "set pagination off"; echo "set print thread-events off"
  [ $FORK = 1 ] && { echo "set follow-fork-mode child"; echo "set detach-on-fork on"; }
  echo "handle SIGINT stop print nopass"; echo "set args $* > $D/prog.out 2>&1"; echo "run"
  for _ in $(seq 3000); do echo "bt 16"; echo "continue"; done; } > "$D/cmds.gdb"
gdb -batch -x "$D/cmds.gdb" "$P" > "$D/gdb.out" 2>&1 &
GP=$!
# the first interrupt after SAMPLE_START seconds (default 0.6: GDB 12.1 crashed here, an internal error, when the
# first came at 0.2 s, during the program's start; relay 61)
sleep "${SAMPLE_START:-0.6}"
for _ in $(seq 30000); do
  sleep 0.01
  kill -0 $GP 2>/dev/null || break
  C=$(pgrep -P $GP | head -1)
  [ -z "$C" ] && continue
  CC=""; [ $FORK = 1 ] && CC=$(pgrep -P "$C" | tail -1)
  kill -INT "${CC:-$C}" 2>/dev/null
done
wait $GP
