#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# time_ca_register.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work> [<options before recon-all's>]
#
# mri_ca_register's recorded call (recon-all's `-nobigventricles -T transforms/talairach.lta -align-after -mask
# brainmask.mgz norm.mgz RB_all_2020-01-02.gca transforms/talairach.m3z`, the classic stream), with the options
# given after <work> before it (`-levels 1 -n 1`: a short schedule), on one recorded head (a run folder under
# oracles/freesurfer-8.2.0/runs/, e.g. ds000005-sub-01-classic-1thread), FreeSurfer 8.2.0's official program and the
# port (reproduce) alternately, at each thread count (FreeSurfer's OMP_NUM_THREADS, the port's --n-threads),
# <rounds> times; one line per run pair: round, threads, each side's status and seconds, and whether the two outputs
# (talairach.m3z decompressed, talairach.label_intensities.txt) are the same (track A's relay 69). Run it inside a
# memory box (scripts/orchestration/boxed.sh, about 3 GiB a side); no diagnostic level is set on the official program.
# LX_UPSTREAM_DEFECTS=fix times the port's default mode instead of reproduce (relay 72); the lines name the mode.
# VENTRICLES=-bigventricles puts that option in place of the call's -nobigventricles (relay 76).
# ALIGN=-align puts that option in place of the call's -align-after (relay 77: the linear renormalization by
# structure alignment and the morph's reinitialisation; -align-after after -align would turn -align off).
set -u
B=$1; N=$2; shift 2
TH=()
while [ "$1" != "--" ]; do TH+=("$1"); shift; done
shift
HEAD=$1; T=$2; shift 2
PRE="$*"
MODE=${LX_UPSTREAM_DEFECTS:-reproduce}
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
MRI=$(ls -d "$WS"/oracles/freesurfer-8.2.0/runs/"$HEAD"/subjects/*/mri | grep -v fsaverage | head -1)
mkdir -p "$T"
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe
prep() {
  rm -rf "$T/$1"; mkdir -p "$T/$1/transforms"
  cp "$MRI/norm.mgz" "$MRI/brainmask.mgz" "$T/$1/"
  cp "$MRI/transforms/talairach.lta" "$T/$1/transforms/"
}
ARGS="$PRE ${VENTRICLES:--nobigventricles} -T transforms/talairach.lta ${ALIGN:--align-after} -mask brainmask.mgz norm.mgz $FSH/average/RB_all_2020-01-02.gca transforms/talairach.m3z"
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2> err.txt; rc=$?; e=$(date +%s.%N); printf "rc=%s %.1f" "$rc" "$(echo "$e - $s" | bc)"; }
same() {
  python3 - "$1" "$2" <<'PY'
import gzip, sys
a, c = sys.argv[1:]
m = gzip.decompress(open(f"{a}/transforms/talairach.m3z", "rb").read()) == gzip.decompress(
    open(f"{c}/transforms/talairach.m3z", "rb").read())
t = open(f"{a}/talairach.label_intensities.txt", "rb").read() == open(
    f"{c}/talairach.label_intensities.txt", "rb").read()
print("same" if m and t else f"DIFFER (m3z {m}, intensities {t})")
PY
}
for k in $(seq "$N"); do
  for n in "${TH[@]}"; do
    prep off; prep rep
    # shellcheck disable=SC2086
    o=$(cd "$T/off" && OMP_NUM_THREADS=$n t "$FSH/bin/mri_ca_register" $ARGS)
    # shellcheck disable=SC2086
    p=$(cd "$T/rep" && t "$B" --n-threads "$n" --upstream-defects "$MODE" freesurfer mri_ca_register $ARGS)
    echo "$k ca_register threads=$n | official $o | port ($MODE) $p | $(same "$T/off" "$T/rep" 2>&1)"
  done
done
echo TIME-CAREG-DONE
