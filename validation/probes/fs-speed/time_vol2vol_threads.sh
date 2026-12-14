#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# time_vol2vol_threads.sh <rounds> <threads list> <name filter> <work folder> <label=larmorx-freesurfer>...:
# FreeSurfer 8.2.0's mri_vol2vol (MRIvol2Vol's OpenMP loop: OMP_NUM_THREADS) and one or more builds of the
# port (larmorx's --n-threads, fix mode) alternately on ds000005's v8 volumes, at each thread count of the
# list, the wall time of each run in seconds and the medians per call, side and thread count at the end.
# The outputs stay in the work folder as <call>-t<threads>-<label>.mgz (FreeSurfer's label "fs"); a line
# "SAME" or "DIFF" compares each port output's header and voxels (the decompressed bytes before the tags)
# with FreeSurfer's. Run it inside a
# memory box (scripts/orchestration/boxed.sh). Never a diagnostic level above 0 on the official program.
# LARMORX_WORKSPACE names the workspace (default: the folder above the repository; set it in a worktree).
# Relay 62 of track C (MRIvol2Vol on threads).
set -u
N=$1; TH=$2; F=$3; T=$4; shift 4
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
V8=$WS/oracles/freesurfer-8.2.0/runs/ds000005-sub-01-v8/subjects/sub-01
mkdir -p "$T"; cd "$T" || exit 1
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  SUBJECTS_DIR=$(dirname "$V8") PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe FREESURFER_SEED=1234
CASES=(
 "vsinus|--mov $FSH/average/vsinus.no-sp.prior.mni152.1.0mm.mgz --lta $V8/mri/transforms/synthmorph.1.0mm.1.0mm/reg.targ_to_invol.lta --targ $V8/mri/nu.mgz --o @O.mgz"
 "nearest|--mov $V8/mri/aseg.mgz --targ $V8/mri/rawavg.mgz --regheader --interp nearest --o @O.mgz"
 "trilin|--mov $V8/mri/nu.mgz --targ $V8/mri/rawavg.mgz --regheader --o @O.mgz"
 "cubic|--mov $V8/mri/nu.mgz --targ $V8/mri/rawavg.mgz --regheader --cubic --o @O.mgz"
 "sinc|--mov $V8/mri/nu.mgz --targ $V8/mri/rawavg.mgz --regheader --interp sinc 3 --o @O.mgz"
 "sinc-lta|--mov $V8/mri/nu.mgz --lta $V8/mri/transforms/synthmorph.1.0mm.1.0mm/reg.targ_to_invol.lta --targ $FSH/average/vsinus.no-sp.prior.mni152.1.0mm.mgz --inv --interp sinc 3 --o @O.mgz"
)
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2>&1; rc=$?; e=$(date +%s.%N); printf "rc=%s %.3f" "$rc" "$(echo "$e - $s" | bc)"; }
LOG=times.txt; : > "$LOG"
for k in $(seq "$N"); do
  for th in $TH; do
    for c in "${CASES[@]}"; do
      IFS='|' read -r name args <<< "$c"
      echo "$name" | grep -qE "$F" || continue
      # shellcheck disable=SC2086
      o=$(OMP_NUM_THREADS=$th t "$FSH/bin/mri_vol2vol" ${args//@O/$name-t$th-fs})
      echo "$k $name $th fs $o" | tee -a "$LOG"
      for lb in "$@"; do
        l=${lb%%=*}; b=${lb#*=}
        # shellcheck disable=SC2086
        p=$(t "$b" --n-threads "$th" --upstream-defects fix freesurfer mri_vol2vol ${args//@O/$name-t$th-$l})
        echo "$k $name $th $l $p" | tee -a "$LOG"
      done
    done
  done
done
for f in *-fs.mgz; do
  for lb in "$@"; do
    l=${lb%%=*}; o=${f%-fs.mgz}-$l.mgz
    [ -f "$o" ] || continue
    python3 -I -c '
import gzip, struct, sys
a, b = (gzip.open(n).read() for n in sys.argv[1:3])
w, h, d, nf, ty = struct.unpack(">5i", a[4:24])
n = 284 + w * h * d * nf * {0: 1, 1: 4, 3: 4, 4: 2, 10: 2}.get(ty, 8)
print("SAME" if a[:n] == b[:n] else "DIFF", sys.argv[2])' "$f" "$o"
  done
done
echo "medians (seconds): call threads side"
python3 -I -c '
import statistics, sys
v, bad = {}, set()
for line in open(sys.argv[1]):
    k, name, th, side, rc, sec = line.split()
    v.setdefault((name, int(th), side), []).append(float(sec))
    if rc != "rc=0":
        bad.add((name, int(th), side))
for key in sorted(v):
    print(*key, f"{statistics.median(v[key]):.3f}", "(a run failed)" if key in bad else "")' "$LOG"
