#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# time_aseg_threads.sh <larmorx-freesurfer> <rounds> <work folder>: mri_label2vol --new-aseg2vol --ttype
# --resmm 0.5 (ds000005's v8 aseg.mgz onto rawavg.mgz): FreeSurfer 8.2.0 (OMP_NUM_THREADS) and the port
# (--n-threads; reproduce, fix) alternately on 1 and 8 threads, the wall time of each in seconds; the outputs
# stay as tt-off<n>.mgz, tt-rep<n>.mgz, tt-fix<n>.mgz. Inside a memory box; never a diagnostic level above 0
# on the official program. LARMORX_WORKSPACE names the workspace (default: the folder above the repository).
set -u
B=$1; N=${2:-3}; T=$3
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
S=$WS/oracles/freesurfer-8.2.0/runs/ds000005-sub-01-v8/subjects/sub-01
mkdir -p "$T"; cd "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  SUBJECTS_DIR=$(dirname "$S") PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe FREESURFER_SEED=1234
A="--seg $S/mri/aseg.mgz --temp $S/mri/rawavg.mgz --regheader --new-aseg2vol --ttype --resmm 0.5"
t() { local s e rc; s=$(date +%s.%N); "$@" > "out-$TAG.txt" 2>&1; rc=$?; e=$(date +%s.%N); printf "rc=%s %.2f" "$rc" "$(echo "$e - $s" | bc)"; }
for _ in $(seq "$N"); do
  for n in 1 8; do
    # shellcheck disable=SC2086
    TAG=off$n; o=$(OMP_NUM_THREADS=$n t "$FSH/bin/mri_label2vol" $A --o "tt-off$n.mgz")
    # shellcheck disable=SC2086
    TAG=rep$n; p=$(t "$B" --n-threads $n --upstream-defects reproduce freesurfer mri_label2vol $A --o "tt-rep$n.mgz")
    # shellcheck disable=SC2086
    TAG=fix$n; f=$(t "$B" --n-threads $n --upstream-defects fix freesurfer mri_label2vol $A --o "tt-fix$n.mgz")
    echo "threads $n | official $o | reproduce $p | fix $f"
  done
done
