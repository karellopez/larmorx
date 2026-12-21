#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: track A's probe folder).
#
# histo_runs.sh <workspace> <folder> [n]: FreeSurfer's own mri_ca_register -histo-norm on ds000005's recorded inputs
# (classic, one thread: oracles/inputs/fs-careg/ds000005-sub-01-classic-1thread, as check.py copies them), n times
# (default 2), one run at a time, each in its own folder <folder>/r<i>, no oracle cache, no diagnostic level. Then the
# label intensities files compared: FS-1354's lines (labels without a library histogram) differ from run to run
# (relay 74). Run it inside a memory box (scripts/orchestration/boxed.sh 8 ...); about 90 s a run.
set -u
WS=$1; P=$2; N=${3:-2}
FH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
IN=$WS/oracles/inputs/fs-careg/ds000005-sub-01-classic-1thread
for i in $(seq 1 "$N"); do
  d=$P/r$i; rm -rf -- "$d"; mkdir -p "$d/transforms"
  cp "$IN/norm.mgz" "$IN/brainmask.mgz" "$d/"; cp "$IN/talairach.lta" "$d/transforms/"
  (cd "$d" && env -i PATH="$FH/bin:/usr/bin:/bin" LC_ALL=C LANG=C OMP_NUM_THREADS=1 FS_DISABLE_LANG=1 USER=larmorx \
    TZ=UTC0 FREESURFER_HOME="$FH" FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}" \
    timeout 1800 "$FH/bin/mri_ca_register" -nobigventricles -histo-norm -levels 1 -n 1 -T transforms/talairach.lta \
    -mask brainmask.mgz norm.mgz "$FH/average/RB_all_2020-01-02.gca" transforms/talairach.m3z > out.txt 2> err.txt)
  echo "r$i status $?"
  rm -f -- "$d/norm.mgz" "$d/brainmask.mgz"
done
for i in $(seq 1 "$N"); do
  echo "r$i $(sha256sum < "$P/r$i/talairach.label_intensities.txt" | cut -c1-16) intensities," \
    "$(sha256sum < "$P/r$i/transforms/talairach.m3z" | cut -c1-16) morph"
done
for i in $(seq 2 "$N"); do
  echo "r1 against r$i: $(diff "$P/r1/talairach.label_intensities.txt" "$P/r$i/talairach.label_intensities.txt" \
    | grep -c '^<') lines differ"
done
