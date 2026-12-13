#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The ported pieces' cost on ds000005's recorded inputs (track A relay 64): FreeSurfer's (fscareg) against the port's
# (careg_probe reproduce), alternating, at 1, 4 and 8 threads (OMP_NUM_THREADS for FreeSurfer, the thread count for
# the port): ops A (the set-up: inputs, atlas, GCAMinit, one hash) and ops B (A plus the recorded positions, 10
# energy evaluations, 5 smoothness and Jacobian terms, the smoothed input and 5 log-likelihood terms); B - A is the
# pieces' cost. Relay 65 added ops G (A plus the recorded positions, the smoothed input and three whole gradients,
# gcamComputeGradient with main()'s parameters: the label, log-likelihood, smoothness and Jacobian terms, the
# magnitude limit, the smoothing over 256 averages) and L (A plus the recorded positions and three label terms).
# Relay 66 added ops F (A plus the recorded positions, the smoothed input, one gradient and the time-step search,
# gcamFindOptimalTimeStep) and R (A plus three steps of one registration level, GCAMregisterLevel, with the first
# level's coefficients). Relay 67 added ops M (A plus the recorded positions and 40 metric properties) and E (A plus the
# recorded positions, one metric properties and 20 energy evaluations: log-likelihood, Jacobian, smoothness, label)
# and P (A plus the recorded positions and one metric properties: the base of M, E and L), U (A plus the recorded
# positions, jitter's folds and their removal, GCAMremoveNegativeNodes: 21 rounds on ds000005) and J (U without the
# removal: its base).
# check.py must have run once (it copies the case into oracles/inputs/fs-careg/). Run it inside
# scripts/orchestration/boxed.sh (20 GiB); one line per run.
#
#   validation/probes/fs-careg/time_pieces.sh <workspace> <careg_probe> [rounds] [op sets, default "A B"]
set -u
ws=$1; P=$2; rounds=${3:-2}; sets=${4:-A B}
export FS_DISABLE_LANG=1 FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt}
export FREESURFER_HOME=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
F=$ws/oracles/freesurfer-8.2.0-probes/fs-careg/fscareg
C=$ws/oracles/inputs/fs-careg/ds000005-sub-01-classic
G=$FREESURFER_HOME/average/RB_all_2020-01-02.gca
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
cp "$C"/norm.mgz "$C"/brainmask.mgz "$C"/talairach.lta "$C"/talairach.m3z "$W"/; cd "$W" || exit 1
OPA="hash"
OPB="pos talairach.m3z metric $(for _ in 1 2 3 4 5 6 7 8 9 10; do echo -n 'energy '; done)"
OPB="$OPB $(for _ in 1 2 3 4 5; do echo -n 'clear tsmooth tjac '; done) smooth 2"
OPB="$OPB $(for _ in 1 2 3 4 5; do echo -n 'clear tll '; done) hash"
OPG="pos talairach.m3z metric smooth 2 grad grad grad hash"
OPL="pos talairach.m3z metric clear tlabel clear tlabel clear tlabel hash"
OPF="pos talairach.m3z metric smooth 2 grad fots hash"
OPP="pos talairach.m3z metric hash"
OPU="pos talairach.m3z jitter 1 metric unfold hash"
OPJ="pos talairach.m3z jitter 1 metric hash"
OPM="pos talairach.m3z $(for _ in $(seq 40); do echo -n 'metric '; done) hash"
OPE="pos talairach.m3z metric $(for _ in $(seq 20); do echo -n 'energy '; done) hash"
OPR="parm l_smoothness 0.15564202334630353 parm tol 0.25 parm niterations 3 smooth 2 level hash"
for t in 1 4 8; do
  for round in $(seq 1 "$rounds"); do
    for side in fs port; do
      for ops in $sets; do
        case $ops in A) o=$OPA ;; B) o=$OPB ;; G) o=$OPG ;; L) o=$OPL ;; F) o=$OPF ;; R) o=$OPR ;; M) o=$OPM ;; P) o=$OPP ;; U) o=$OPU ;; J) o=$OPJ ;; E) o=$OPE ;; *) echo "unknown op set $ops"; exit 2 ;; esac
        s=$(date +%s.%N)
        if [ $side = fs ]; then
          # shellcheck disable=SC2086
          OMP_NUM_THREADS=$t "$F" norm.mgz brainmask.mgz "$G" talairach.lta $o > /dev/null 2>&1
        else
          # shellcheck disable=SC2086
          "$P" reproduce $t norm.mgz brainmask.mgz "$G" talairach.lta $o > /dev/null 2>&1
        fi
        st=$?
        e=$(date +%s.%N)
        echo "t=$t round=$round side=$side ops=$ops status=$st seconds=$(echo "$e - $s" | bc)"
      done
    done
  done
done
