#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# A trial's runs (spec §6.3: the recorded inputs and p1..p6 on every head) one after the other, then
# compare.py trial --tag <tag>. The next candidate starts once the previous one's morph is written, so one
# candidate runs beside the single-threaded mri_ca_label runs, and never more than <jobs> runs at once (an
# mri_ca_label holds up to 2.1 GB, the candidate about 1.5: 5 fit a 12 GiB box; trial r38, 2026-12-22, lost 21 of
# its 42 label runs to the box without a word).
# What is complete is kept: a run with its labels is skipped, a finished registration without labels gets only its
# mri_ca_label. A label run that does not end with status 0 stops the chain: exit -9 or 137 is the memory box.
#
# The labels are FreeSurfer's mri_ca_label's, half an hour a run, unless LABELLER names another program (the clean
# room's mri_ca_label, which gives FreeSurfer's labels voxel for voxel: ../../freesurfer-cleanroom-calabel); then
# FreeSurfer's program labels the runs named in CONTROL ("<head>:<realisation> ...", chosen before the trial) and
# ../../freesurfer-cleanroom-calabel/again.py --match cand-<tag> compares the two there.
#
# usage: [LABELLER='<command>' CONTROL='<head>:<run> ...'] trial_chain.sh <tag> <candidate program> <threads> <jobs> "<heads>" <log folder>
# (inside scripts/orchestration/boxed.sh; LARMORX_WORKSPACE and LD_LIBRARY_PATH set as the README says)
set -u
[ $# -eq 6 ] || { sed -n '16,17p' "$0"; exit 2; }
LABELLER=${LABELLER:-} CONTROL=${CONTROL:-}
TAG=$1 PROG=$2 THREADS=$3 JOBS=$4 HEADS=$5 LOGS=$6
mkdir -p "$LOGS"
HERE=$(cd "$(dirname "$0")" && pwd)
T=$HERE/../../freesurfer-mri-ca-register-compare/compare.py
export PYTHONPATH=$HERE/../../../src
W=$LARMORX_WORKSPACE/oracles/inputs/fs-ca-register
declare -A RUN=()

stop_all() { for p in $(jobs -rp); do pkill -TERM -P "$p"; kill "$p"; done 2>/dev/null; }

# One finished run's log: the label run's exit status, or a clear line and the end of the chain.
check() {
  local name=${RUN[$1]:-} log st
  [ -n "$name" ] || return 0
  log=$LOGS/$name.log
  st=$(sed -nE 's/^ *labels: exit (-?[0-9]+).*/\1/p; s/.*"label": \{"status": (-?[0-9]+).*/\1/p' "$log" | tail -1)
  case $st in
    0) echo "$name labels done $(date +%T)"; return 0;;
    -9|137) echo "CHAINSTOP $TAG: $name: mri_ca_label was KILLED by the memory box (exit $st): fewer jobs or a larger box, then start this chain again";;
    '') echo "CHAINSTOP $TAG: $name: no labels (see $log)";;
    *) echo "CHAINSTOP $TAG: $name: mri_ca_label ended with exit $st (see $log)";;
  esac
  stop_all
  exit 1
}
# Every run that ended since the last look is checked once.
sweep() { local p; for p in "${!RUN[@]}"; do kill -0 "$p" 2>/dev/null || { check "$p"; unset "RUN[$p]"; }; done; }

for h in $HEADS; do
  for r in recorded p1 p2 p3 p4 p5 p6; do
    v=cand-$TAG; [ $r = recorded ] || v=cand-$TAG-$r
    d=$W/$h/$v; name=$TAG-$h-$r
    by=$LABELLER; case " $CONTROL " in *" $h:$r "*) by=;; esac
    [ -s "$d/label/mri/aseg.auto_noCCseg.mgz" ] && continue
    sweep
    while [ ${#RUN[@]} -ge "$JOBS" ]; do sleep 5; sweep; done
    if grep -qx 'exit 0' "$d/CANDIDATE.txt" 2>/dev/null && [ -s "$d/mri/transforms/talairach.m3z" ]; then
      python -P "$T" job --kind label --head "$h" --variant "$v" --again --labeller "$by" > "$LOGS/$name.log" 2>&1 &
      RUN[$!]=$name
      continue
    fi
    [ -d "$d" ] && rm -rf "$d"
    python -P "$T" candidate --head "$h" --realisation $r --tag "$TAG" --candidate "$PROG" \
      --threads "$THREADS" --labeller "$by" > "$LOGS/$name.log" 2>&1 &
    pid=$!; RUN[$pid]=$name
    timeout 7200 bash -c "until [ -f '$d/register.log' ] || ! kill -0 $pid 2>/dev/null; do sleep 5; done"
    echo "$name registration done $(date +%T)"
  done
done
while [ ${#RUN[@]} -gt 0 ]; do sleep 5; sweep; done
echo "runs done $(date +%T)"
python -P "$T" trial --tag "$TAG" --json "$LOGS/$TAG-trial.json"
echo "CHAINDONE $TAG status $? $(date +%T)"
