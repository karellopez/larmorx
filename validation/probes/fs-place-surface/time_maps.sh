#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# time_maps.sh <larmorx-freesurfer> <folder with surf/lh.white and surf/lh.pial> [rounds]: the three map modes as
# recon-all calls them, FreeSurfer's program and the port alternating at 1, 4 and 8 threads (the same count on both
# sides); one line per call and count: the two medians in seconds. Run it boxed; the files compared at the end.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
port=$1; s=$(cd "$2" && pwd)/surf; rounds=${3:-3}
export FREESURFER_HOME=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 FS_DISABLE_LANG=1 LC_ALL=C
export FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} SUBJECTS_DIR=${SUBJECTS_DIR:-/tmp}
o=$(mktemp -d); trap 'rm -rf "$o"' EXIT
median() { sort -n | awk '{a[NR]=$1} END{print a[int((NR+1)/2)]}'; }
clock() { local a b; a=$(date +%s.%N); "$@" > /dev/null 2>&1; b=$(date +%s.%N); echo "$a $b" | awk '{printf "%.3f\n", $2-$1}'; }
for call in "curv --curv-map $s/lh.white 2 10" "area --area-map $s/lh.white" "thick --thickness $s/lh.white $s/lh.pial 20 5"; do
  name=${call%% *}; args=${call#* }
  for n in 1 4 8; do
    : > "$o/a"; : > "$o/b"
    for _ in $(seq "$rounds"); do
      OMP_NUM_THREADS=$n clock "$FREESURFER_HOME/bin/mris_place_surface" $args "$o/lh.fs-$name" >> "$o/a"
      clock "$port" --n-threads "$n" freesurfer mris_place_surface $args "$o/lh.port-$name-$n" >> "$o/b"
    done
    cmp "$o/lh.fs-$name" "$o/lh.port-$name-$n"
    echo "$name $n threads: FreeSurfer $(median < "$o/a") s, the port $(median < "$o/b") s"
  done
done
echo TIME-END
