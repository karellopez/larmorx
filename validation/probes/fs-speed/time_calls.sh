#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# time_calls.sh <larmorx-freesurfer> <rounds> <name filter> <work folder>: FreeSurfer 8.2.0's mri_convert,
# mri_vol2vol and mri_concat and the port (reproduce, fix) alternately on ds000005's recorded volumes (the
# classic run's for mri_convert, the v8 run's for the others), one thread, the wall time of each in seconds;
# the outputs stay in the work folder as <call>-off, -rep and -fix (compare them with cmp_outputs.py). Run it
# inside a memory box (scripts/orchestration/boxed.sh). Never a diagnostic level above 0 on the official
# programs. LARMORX_WORKSPACE names the workspace (default: the folder above the repository; set it in a
# worktree).
set -u
B=$1; N=${2:-3}; F=${3:-.}; T=$4
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
V8=$WS/oracles/freesurfer-8.2.0/runs/ds000005-sub-01-v8/subjects/sub-01
CL=$WS/oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01
mkdir -p "$T"; cd "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  OMP_NUM_THREADS=1 SUBJECTS_DIR=$(dirname "$V8") PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe \
  FREESURFER_SEED=1234
CASES=(
 "convert-conform|mri_convert|$CL/mri/rawavg.mgz @O.mgz --conform"
 "convert-nifti|mri_convert|$CL/mri/orig.mgz @O.nii.gz"
 "vol2vol-vsinus|mri_vol2vol|--mov $FSH/average/vsinus.no-sp.prior.mni152.1.0mm.mgz --lta $V8/mri/transforms/synthmorph.1.0mm.1.0mm/reg.targ_to_invol.lta --targ $V8/mri/nu.mgz --o @O.mgz"
 "vol2vol-nearest|mri_vol2vol|--mov $V8/mri/aseg.mgz --targ $V8/mri/rawavg.mgz --regheader --interp nearest --o @O.mgz"
 "vol2vol-trilin|mri_vol2vol|--mov $V8/mri/nu.mgz --targ $V8/mri/rawavg.mgz --regheader --o @O.mgz"
 "vol2vol-cubic|mri_vol2vol|--mov $V8/mri/nu.mgz --targ $V8/mri/rawavg.mgz --regheader --cubic --o @O.mgz"
 "concat-frames|mri_concat|$V8/mri/nu.mgz $V8/mri/norm.mgz $V8/mri/brain.mgz $V8/mri/T1.mgz --o @O.mgz"
 "concat-mean|mri_concat|$V8/mri/nu.mgz $V8/mri/norm.mgz $V8/mri/brain.mgz --mean --o @O.mgz"
 "concat-std|mri_concat|$V8/mri/nu.mgz $V8/mri/norm.mgz $V8/mri/brain.mgz --std --o @O.mgz"
 "concat-mul|mri_concat|$V8/mri/nu.mgz --mul 100 --o @O.mgz"
 "concat-mcadura|mri_concat|$V8/mri/aseg.mgz $V8/mri/aseg.mgz --sum --ctab $FSH/models/mca-dura.ctab --o @O.mgz"
)
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2>&1; rc=$?; e=$(date +%s.%N); printf "rc=%s %.2f" "$rc" "$(echo "$e - $s" | bc)"; }
for k in $(seq "$N"); do
  for c in "${CASES[@]}"; do
    IFS='|' read -r name prog args <<< "$c"
    echo "$name" | grep -qE "$F" || continue
    # shellcheck disable=SC2086
    o=$(t "$FSH/bin/$prog" ${args//@O/$name-off})
    # shellcheck disable=SC2086
    r=$(t "$B" --upstream-defects reproduce freesurfer "$prog" ${args//@O/$name-rep})
    # shellcheck disable=SC2086
    f=$(t "$B" --upstream-defects fix freesurfer "$prog" ${args//@O/$name-fix})
    echo "$k $name | official $o | reproduce $r | fix $f"
  done
done
