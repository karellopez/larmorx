#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# time_ca_normalize.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work>
#
# mri_ca_normalize's recorded call (recon-all's `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca
# transforms/talairach.lta norm.mgz`, both streams) on one recorded head (a run folder under
# oracles/freesurfer-8.2.0/runs/, e.g. ds000005-sub-01-classic), FreeSurfer 8.2.0's official program and the port
# (reproduce) alternately, at each thread count (FreeSurfer's OMP_NUM_THREADS, the port's --n-threads), <rounds>
# times; one line per run pair: round, threads, each side's status and seconds, and whether the two outputs
# (norm.mgz, ctrl_pts.mgz: decompressed, their command lines left out) are the same (track D's relay 62). Run it
# inside a memory box (scripts/orchestration/boxed.sh); no diagnostic level is set on the official program.
# XFORM=talairach.m3z: the head's nonlinear morph in place of talairach.lta (a classic head; relay 64).
set -u
B=$1; N=$2; shift 2
TH=()
while [ "$1" != "--" ]; do TH+=("$1"); shift; done
shift
HEAD=$1; T=$2
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
MRI=$(ls -d "$WS"/oracles/freesurfer-8.2.0/runs/"$HEAD"/subjects/*/mri | grep -v fsaverage | head -1)
mkdir -p "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe
prep() {
  rm -rf "$T/$1"; mkdir -p "$T/$1/transforms"
  cp "$MRI/nu.mgz" "$MRI/brainmask.mgz" "$T/$1/"
  cp "$MRI/transforms/${XFORM:-talairach.lta}" "$T/$1/transforms/"
}
ARGS="-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz $FSH/average/RB_all_2020-01-02.gca transforms/${XFORM:-talairach.lta} norm.mgz"
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2> err.txt; rc=$?; e=$(date +%s.%N); printf "rc=%s %.1f" "$rc" "$(echo "$e - $s" | bc)"; }
same() {
  python3 - "$1" "$2" <<'PY'
import gzip, sys
def strip(b):
    b = gzip.decompress(b)
    i = b.find(b"ProgramName: ")
    while i >= 8:
        k = b.find(b"\0", i)
        b = b[: i - 8] + b"<CMD>" + (b[k:] if k >= 0 else b"")
        i = b.find(b"ProgramName: ", i - 8 + 5)
    return b
a, c = sys.argv[1:]
ok = all(strip(open(f"{a}/{n}", "rb").read()) == strip(open(f"{c}/{n}", "rb").read())
         for n in ("norm.mgz", "ctrl_pts.mgz"))
print("same" if ok else "DIFFER")
PY
}
for k in $(seq "$N"); do
  for n in "${TH[@]}"; do
    prep off; prep rep
    # shellcheck disable=SC2086
    o=$(cd "$T/off" && OMP_NUM_THREADS=$n t "$FSH/bin/mri_ca_normalize" $ARGS)
    # shellcheck disable=SC2086
    p=$(cd "$T/rep" && t "$B" --n-threads "$n" --upstream-defects reproduce freesurfer mri_ca_normalize $ARGS)
    echo "$k ca_normalize threads=$n | official $o | port $p | $(same "$T/off" "$T/rep" 2>&1)"
  done
done
echo TIME-CANORM-DONE
