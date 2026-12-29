#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# record.sh on fMRIPrep's three recorded runs with surfaces, one after the other; ends with "QUEUE-DONE <failed>".
#
#   queue.sh <workspace> <licence file> <threads> [<run> ...]
#
# in a memory box, and nice: scripts/orchestration/boxed.sh 6 nice -n 10 queue.sh ... > <log> 2>&1
set -u
WS=$1 LIC=$2 TH=$3; shift 3
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
RUNS=("$@"); [ $# = 0 ] && RUNS=(ds000005-sub-01 ds002422-sub-02 ds000228-sub-pixar008)
OUT=$WS/oracles/freesurfer-8.2.0/fmriprep-inputs
failed=0
for run in "${RUNS[@]}"; do
  sub=sub-${run##*sub-}
  from=$WS/oracles/fmriprep-25.2.6-yardstick/$run-surfaces/work/fmriprep_25_2_wf/${sub/-/_}_wf/anat_fit_wf
  # the reference recon-all was given, and the brain the injection was given (their names in the runs' own reports)
  t1=$(sed 's/.* -i \/work\/\([^ ]*\) .*/\1/' "$from/surface_recon_wf/autorecon1/command.txt")
  brain=$(sed -n 's/^\* in_brain : \/work\///p' "$from/surface_recon_wf/skull_strip_extern/_report/report.rst" | head -1)
  work=$WS/oracles/fmriprep-25.2.6-yardstick/$run-surfaces/work
  echo "$(date '+%m-%d %H:%M') $run starts"
  "$HERE/record.sh" "$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0" "$LIC" "$work/$t1" "$work/$brain" "$sub" \
    "$OUT/$run" "$TH" "$WS/.venv/bin/python"
  status=$?
  echo "$(date '+%m-%d %H:%M') $run ended with $status"
  [ $status = 0 ] || failed=$((failed + 1))
done
echo "QUEUE-DONE $failed"
