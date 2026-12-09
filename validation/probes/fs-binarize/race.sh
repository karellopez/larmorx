#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# race.sh <runs> <work folder> [<head's mri folder>]: FS-1018, measured. FreeSurfer 8.2.0's official mri_binarize
# --match with many values (the match loop's counter `n` is main's variable, shared by OpenMP's threads) on a
# recorded head's aseg.mgz, <runs> times at OMP_NUM_THREADS=1 and at 8: the "Found <n> values in range" line and the
# output's voxels' SHA-256 (nibabel, the header aside) per run; any difference between runs or thread counts is the
# race showing. CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's variables). Inside a memory box;
# never a diagnostic level above 0. LARMORX_WORKSPACE names the workspace.
set -u
N=$1; T=$2
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
M=${3:-$WS/oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01/mri}
PY=$WS/.venv/bin/python
mkdir -p "$T"; cd "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe
VALS="2 3 4 5 7 8 10 11 12 13 14 15 16 17 18 24 26 28 30 31 41 42 43 44 46 47 49 50 51 52 53 54 58 60 62 63 77 85 251 252 253 254 255"
for n in 1 8; do
  for k in $(seq "$N"); do
    # shellcheck disable=SC2086
    found=$(OMP_NUM_THREADS=$n "$FSH/bin/mri_binarize" --i "$M/aseg.mgz" --match $VALS --o "race-t$n.mgz" 2>&1 | grep "values in range")
    sum=$("$PY" -c "import hashlib,sys,nibabel as nb; print(hashlib.sha256(nb.load(sys.argv[1]).get_fdata(dtype='float32').tobytes()).hexdigest()[:16])" "race-t$n.mgz")
    echo "threads $n run $k: $found voxels $sum"
  done
done
echo RACE-END
