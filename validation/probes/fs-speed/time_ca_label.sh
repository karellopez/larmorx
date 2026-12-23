#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# time_ca_label.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work>
#
# mri_ca_label's recorded call (recon-all's `-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz
# transforms/talairach.m3z RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz`, the classic stream) on one recorded head
# (a run folder under oracles/freesurfer-8.2.0/runs/, e.g. ds000005-sub-01-classic-1thread), FreeSurfer 8.2.0's
# official program and the port alternately, at each thread count (FreeSurfer's OMP_NUM_THREADS, the port's
# --n-threads), <rounds> times; one line per run pair: round, threads, each side's status, seconds and peak memory,
# and whether the two outputs (the labels' header and voxels, the label intensities) are the same (track A's relay
# 79). Run it inside a memory box (scripts/orchestration/boxed.sh, about 3 GiB); no diagnostic level is set on the
# official program. LX_UPSTREAM_DEFECTS=fix times the port's default mode instead of reproduce.
set -u
B=$1; N=$2; shift 2
TH=()
while [ "$1" != "--" ]; do TH+=("$1"); shift; done
shift
HEAD=$1; T=$2
MODE=${LX_UPSTREAM_DEFECTS:-reproduce}
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
MRI=$(ls -d "$WS"/oracles/freesurfer-8.2.0/runs/"$HEAD"/subjects/*/mri | grep -v fsaverage | head -1)
mkdir -p "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe
prep() {
  rm -rf "$T/$1"; mkdir -p "$T/$1/transforms"
  cp "$MRI/norm.mgz" "$T/$1/"
  cp "$MRI/transforms/talairach.m3z" "$T/$1/transforms/"
}
ARGS="-relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz transforms/talairach.m3z $FSH/average/RB_all_2020-01-02.gca aseg.auto_noCCseg.mgz"
t() {
  local rc
  /usr/bin/time -o time.txt -f "%e s %M kB" "$@" > out.txt 2> err.txt; rc=$?
  printf "rc=%s %s" "$rc" "$(tail -1 time.txt)"
}
same() {
  python3 - "$1" "$2" <<'PY'
import gzip, struct, sys
def voxels(p):
    b = gzip.decompress(open(p, "rb").read())
    w, h, d, n, t = struct.unpack(">5i", b[4:24])
    return b[: 284 + w * h * d * n * {0: 1, 4: 2}.get(t, 4)]
a, c = sys.argv[1:]
m = voxels(f"{a}/aseg.auto_noCCseg.mgz") == voxels(f"{c}/aseg.auto_noCCseg.mgz")
n = "aseg.auto_noCCseg.label_intensities.txt"
t = open(f"{a}/{n}", "rb").read() == open(f"{c}/{n}", "rb").read()
print("same" if m and t else f"DIFFER (labels {m}, intensities {t})")
PY
}
for k in $(seq "$N"); do
  for n in "${TH[@]}"; do
    prep off; prep rep
    # shellcheck disable=SC2086
    o=$(cd "$T/off" && OMP_NUM_THREADS=$n t "$FSH/bin/mri_ca_label" $ARGS)
    # shellcheck disable=SC2086
    p=$(cd "$T/rep" && t "$B" --n-threads "$n" --upstream-defects "$MODE" freesurfer mri_ca_label $ARGS)
    echo "$k ca_label threads=$n | official $o | port ($MODE) $p | $(same "$T/off" "$T/rep" 2>&1)"
  done
done
echo CALABEL-TIMES-DONE
