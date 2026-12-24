#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# tanh_spread.sh <scratch dir> <fs_watershed_unit>: what the last bit of `tanh` does to recon-all's
# skull strip (classic stream, six heads) against the recorded brainmask.auto.mgz, one line per head
# and rounding: the voxels that differ, Dice, the defects noted, the share of wrong vertices.
#
# CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).
#
# LARMORX_ROUNDING separates the last bit of `tanh` from the defects' corrections (findings, section 5):
# `original` (the program's default) computes with the C library's functions, as FreeSurfer's build does,
# `exact` with the exactly rounded ones. (Until 2026-12-23 `exact` was the default, and the other
# column came from a build changed for this measurement.)
# LARMORX_WORKSPACE names the workspace; run it in a memory box (8 GiB).
set -eu
[ $# -eq 2 ] || { echo "usage: tanh_spread.sh <scratch dir> <fs_watershed_unit>" >&2; exit 2; }
D=$1; b=$2
FS=$LARMORX_WORKSPACE/oracles/freesurfer-8.2.0
export FREESURFER_HOME=$FS/root/usr/local/freesurfer/8.2.0 WS_TIME=1 WS_THREADS=${WS_THREADS:-4}
unset LARMORX_UPSTREAM_DEFECTS
for run in ${HEADS:-ds000005-sub-01 ds000228-sub-pixar008 ds002422-sub-02 ds004173-sub-603309 ds005003-sub-RS001 ds005454-sub-16}; do
  M=$(ls -d "$FS/runs/$run-classic/subjects/sub"*/mri | head -1)
  for how in original exact; do
    d=$D/$run-$how; mkdir -p "$d/transforms"
    cp "$M/T1.mgz" "$d"; cp "$M/transforms/talairach_with_skull.lta" "$d/transforms"
    (cd "$d" && LARMORX_ROUNDING=$how "$b" -T1 -brain_atlas "$FREESURFER_HOME/average/RB_all_withskull_2020_01_02.gca" \
      transforms/talairach_with_skull.lta T1.mgz o.mgz > out.txt 2> err.txt)
    python -I - "$M/brainmask.auto.mgz" "$d/o.mgz" "$run $how" \
      "$(grep -o 'FS-1[0-9]*' "$d/err.txt" | sort -u | tr '\n' ' ')" \
      "$(grep -h 'after  Erosion' "$d/out.txt" | tr -s ' ')" <<'P'
import sys

import nibabel as nb
import numpy as np

a, b = (np.asarray(nb.load(p).dataobj) > 0 for p in sys.argv[1:3])
dice = 2 * (a & b).sum() / (a.sum() + b.sum())
print(sys.argv[3], "differ", int((a != b).sum()), "of", int(a.sum()), f"Dice {dice:.5f}", *sys.argv[4:])
P
    rm -r "$d"
  done
done
echo SPREAD-END
