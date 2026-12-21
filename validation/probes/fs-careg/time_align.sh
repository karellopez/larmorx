#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# mri_ca_register -align on program.py's renormalization case through renorm_out.lta (track A relay 77): FreeSurfer's
# official program against the port (reproduce), alternating, ROUNDS rounds each at THREADS threads (OMP_NUM_THREADS for FreeSurfer, the thread
# count for the port); one line per run with its elapsed seconds. The case's inputs come from program.py's small cases
# (oracles/inputs/fs-careg/renorm). Run it inside scripts/orchestration/boxed.sh.
#
#   validation/probes/fs-careg/time_align.sh <workspace> <larmorx-freesurfer> [rounds] [threads] [extra args]
set -u
ws=$1; LX=$2; rounds=${3:-3}; threads=${4:-1}; extra=${5:--levels 1 -n 1}
FH=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
C=$ws/oracles/inputs/fs-careg/renorm
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
cp "$C"/renorm.mgh "$C"/renorm.gca "$C"/renorm_out.lta "$W"/; cd "$W" || exit 1
E=(env -i PATH="$FH/bin:/usr/bin:/bin" LC_ALL=C LANG=C OMP_NUM_THREADS="$threads" FS_DISABLE_LANG=1 USER=larmorx TZ=UTC0
   FREESURFER_HOME="$FH" FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}")
# shellcheck disable=SC2206
A=(-align $extra -T renorm_out.lta renorm.mgh renorm.gca out.m3z)
for r in $(seq "$rounds"); do
  s=$(date +%s.%N); "${E[@]}" "$FH/bin/mri_ca_register" "${A[@]}" > /dev/null 2>&1; st=$?; e=$(date +%s.%N)
  echo "round $r freesurfer threads $threads status $st seconds $(echo "$e - $s" | bc)"
  s=$(date +%s.%N); "${E[@]}" "$LX" --n-threads "$threads" --upstream-defects reproduce freesurfer mri_ca_register "${A[@]}" > /dev/null 2>&1; st=$?; e=$(date +%s.%N)
  echo "round $r port threads $threads status $st seconds $(echo "$e - $s" | bc)"
done
