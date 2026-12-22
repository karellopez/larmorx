#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# cmp_ident.sh [--patch|--fit] <fs_topo_unit> <surface> <sphere> [<surface> <sphere> ...]: the
# defects' identification (MRISidentifyDefects) of FreeSurfer's library (topo_unit --identify,
# build_unit.sh) and the port's (fs_topo_unit --identify) on each pair; both streams compared. SAME
# (the first line, and the removals printed) or the differing lines. With --patch, every defect's
# patch cut and put back (topo_unit --patch); with --fit, the fitness of every defect's patches
# (topo_unit --fit, with the subject's mri/brain.mgz and mri/wm.mgz beside the surface's surf/
# folder). Run it boxed.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
fsh=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
unit=$ws/oracles/freesurfer-8.2.0-probes/fs-topo-fixer/topo_unit
mode=--identify; case "${1:-}" in --patch | --fit) mode=$1; shift ;; esac
port=$1; shift
tmp=$(mktemp -d)
bad=0
while [ $# -ge 2 ]; do
  s=$1; q=$2; shift 2
  extra=()
  if [ "$mode" = --fit ]; then
    m=$(dirname "$(dirname "$s")")/mri; extra=("$m/brain.mgz" "$m/wm.mgz")
  fi
  env FS_DISABLE_LANG=1 FREESURFER_HOME="$fsh" FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}" \
    "$unit" "$mode" "$s" "$q" "${extra[@]}" > "$tmp/fs.txt" 2> "$tmp/fs.err"
  "$port" "$mode" "$s" "$q" "${extra[@]}" > "$tmp/port.txt" 2> "$tmp/port.err"
  name="$(basename "$(dirname "$(dirname "$(dirname "$(dirname "$s")")")")")/$(basename "$s")"
  if cmp -s "$tmp/fs.txt" "$tmp/port.txt" && cmp -s "$tmp/fs.err" "$tmp/port.err" && [ -s "$tmp/fs.txt" ]; then
    echo "$name: SAME ($(head -1 "$tmp/fs.txt"); $(grep -c -- '-removing defect' "$tmp/fs.err") removals)"
  else
    bad=$((bad + 1)); echo "$name: DIFFERS"
    diff "$tmp/fs.txt" "$tmp/port.txt" | head -6; diff "$tmp/fs.err" "$tmp/port.err" | head -6
  fi
done
rm -rf "$tmp"
[ $bad = 0 ] && echo IDENT-PASS || echo "IDENT-FAIL $bad"
