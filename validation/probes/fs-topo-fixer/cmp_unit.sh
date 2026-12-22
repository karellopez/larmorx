#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# cmp_unit.sh [--cut] <fs_topo_unit> <surface>...: FreeSurfer's classes (topo_unit, build_unit.sh) and
# the port's (the example fs_topo_unit) on each surface; SAME or the differing lines. With --cut, the
# loop cuts' sequence (topo_unit --cut). Run it boxed.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
fsh=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
unit=$ws/oracles/freesurfer-8.2.0-probes/fs-topo-fixer/topo_unit
mode=(); if [ "${1:-}" = --cut ]; then mode=(--cut); shift; fi
port=$1; shift
tmp=$(mktemp -d)
bad=0
for s in "$@"; do
  env FS_DISABLE_LANG=1 FREESURFER_HOME="$fsh" FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}" "$unit" "${mode[@]}" "$s" > "$tmp/fs.txt" 2> "$tmp/fs.err"
  "$port" "${mode[@]}" "$s" > "$tmp/port.txt" 2> "$tmp/port.err"
  if cmp -s "$tmp/fs.txt" "$tmp/port.txt" && [ -s "$tmp/fs.txt" ]; then
    echo "$(basename "$(dirname "$(dirname "$s")")")/$(basename "$s"): SAME ($(head -1 "$tmp/fs.txt" | cut -d' ' -f3-))"
  else
    bad=$((bad + 1)); echo "$s: DIFFERS"; diff "$tmp/fs.txt" "$tmp/port.txt" | head -6
  fi
done
rm -rf "$tmp"
[ $bad = 0 ] && echo UNIT-PASS || echo "UNIT-FAIL $bad"
