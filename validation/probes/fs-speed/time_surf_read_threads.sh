#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# time_surf_read_threads.sh <fs_surfio_probe> <rounds> <threads...> -- <head> <work>
#
# A surface read (`MRISread` and an empty dilation: fs-surfio's `flr dvs <surface> 0 0000000000000000`) of one
# recorded head's lh/rh white and pial surfaces (a run folder under oracles/freesurfer-8.2.0/runs/, e.g.
# ds000005-sub-01-classic), FreeSurfer's fssurfio (OMP_NUM_THREADS) and the port's probe (reproduce,
# FS_SURFIO_PROBE_THREADS) alternately at each thread count, <rounds> times; one line per run pair: round,
# threads, each side's status and seconds for the four reads, and whether the two outputs are the same (track
# D's relay 64: the surface normals on threads). Run it inside a memory box (scripts/orchestration/boxed.sh);
# LARMORX_WORKSPACE names the workspace (scripts/orchestration/env.sh sets it).
set -u
P=$1; N=$2; shift 2
TH=()
while [ "$1" != "--" ]; do TH+=("$1"); shift; done
shift
HEAD=$1; T=$(realpath -m "$2")
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
O=$WS/oracles/freesurfer-8.2.0-probes/fs-surfio/fssurfio
SURF=$(ls -d "$WS"/oracles/freesurfer-8.2.0/runs/"$HEAD"/subjects/*/surf | grep -v fsaverage | head -1)
mkdir -p "$T"; cd "$T" || exit 1
: > cases.txt
for s in lh.white lh.pial rh.white rh.pial; do echo "flr dvs $SURF/$s 0 0000000000000000" >> cases.txt; done
export FREESURFER_HOME=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 \
  FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C PATH=/usr/bin:/bin FS_DISABLE_LANG=1
t() { local s e rc; s=$(date +%s.%N); "$@" > "$OUT" 2> /dev/null; rc=$?; e=$(date +%s.%N); printf "rc=%s %.2f" "$rc" "$(echo "$e - $s" | bc)"; }
for k in $(seq "$N"); do
  for n in "${TH[@]}"; do
    o=$(OUT=off.txt OMP_NUM_THREADS=$n t "$O" "$T/cases.txt")
    p=$(OUT=rep.txt FS_SURFIO_PROBE_THREADS=$n t "$P" run "$T/cases.txt" reproduce)
    same=$(cut -f1 rep.txt | cmp -s - off.txt && echo same || echo DIFFER)
    case "$o $p" in *rc=0*rc=0*) ;; *) same=FAILED ;; esac
    echo "$k surf_read threads=$n | official $o | port $p | $same"
  done
done
echo TIME-SURF-READ-DONE
