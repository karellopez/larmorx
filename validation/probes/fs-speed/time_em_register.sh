#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# time_em_register.sh <larmorx-freesurfer> <rounds> <threads...> -- <head> <work>
#
# mri_em_register's two recorded calls (classic's `-skull` on nu.mgz, both streams' `-uns 3 -mask brainmask.mgz`)
# on one recorded head (a run folder under oracles/freesurfer-8.2.0/runs/, e.g. ds000005-sub-01-classic), FreeSurfer
# 8.2.0's official program and the port (reproduce) alternately, at each thread count (FreeSurfer's OMP_NUM_THREADS,
# the port's --n-threads), <rounds> times; one line per run: round, call, threads, side, status, seconds. The outputs
# (the .lta without its provenance line, the .log) are compared after each pair: `same` or `DIFFER`.
# CALLS (default "skull uns") picks the calls. Run it inside a memory box (scripts/orchestration/boxed.sh); no diagnostic level is set on the official program.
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
}
call_args() {
  case $1 in
    skull) echo "-skull nu.mgz $FSH/average/RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta";;
    uns) echo "-uns 3 -mask brainmask.mgz nu.mgz $FSH/average/RB_all_2020-01-02.gca transforms/talairach.lta";;
  esac
}
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2> err.txt; rc=$?; e=$(date +%s.%N); printf "rc=%s %.1f" "$rc" "$(echo "$e - $s" | bc)"; }
for k in $(seq "$N"); do
  for n in "${TH[@]}"; do
    for c in ${CALLS:-skull uns}; do
      prep off; prep rep
      # shellcheck disable=SC2046
      o=$(cd "$T/off" && OMP_NUM_THREADS=$n t "$FSH/bin/mri_em_register" $(call_args $c))
      # shellcheck disable=SC2046
      p=$(cd "$T/rep" && t "$B" --n-threads "$n" --upstream-defects reproduce freesurfer mri_em_register $(call_args $c))
      same=same
      n_out=0
      for f in "$T"/off/transforms/*.lta "$T"/off/*.log; do
        [ -f "$f" ] || continue
        n_out=$((n_out + 1))
        g=${f/\/off\//\/rep\/}
        if ! diff -q <(grep -v "created by" "$f") <(grep -v "created by" "$g") > /dev/null 2>&1; then same=DIFFER; fi
      done
      [ "$n_out" = 2 ] || same="DIFFER (outputs: $n_out of 2)"
      echo "$k $c threads=$n | official $o | port $p | $same"
    done
  done
done
echo TIME-EM-DONE
