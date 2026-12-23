#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# cmp_place.sh mris_place_surface <arguments>: the command `freesurfer-replay run <run> <step>
# --command "<this script>"` runs in the step's rebuilt subject folder: FreeSurfer's program with
# its positioning replaced (place_unit, build_unit.sh) and the port's (fs_place_unit) on the same
# arguments; the digests of the surface before each positioning and the two streams compared (the
# minutes and the memory peaks masked). One line per call appended to $CMP_LOG: SAME, or DIFFERS
# with the fields. PORT names fs_place_unit; PORT_FLAGS its own options (--n-threads 4);
# EXTRA the arguments added to both; KEEP a folder for the raw values.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
unit=$ws/oracles/freesurfer-8.2.0-probes/fs-place-surface/place_unit
export FREESURFER_HOME=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 FS_DISABLE_LANG=1
export FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt}
shift
set -- "$@" ${EXTRA:-}
tmp=$(mktemp -d)
[ -n "${KEEP:-}" ] && export PLACE_RAW=$KEEP/fs
t0=$(date +%s.%N)
PLACE_OUT=$tmp/fs "$unit" "$@" > "$tmp/fs.out" 2> "$tmp/fs.err"; s1=$?
t1=$(date +%s.%N)
[ -n "${KEEP:-}" ] && export PLACE_RAW=$KEEP/port
PLACE_OUT=$tmp/port "$PORT" ${PORT_FLAGS:-} "$@" > "$tmp/port.out" 2> "$tmp/port.err"; s2=$?
t2=$(date +%s.%N)
# up to the last positioning; the lines a run's time or memory changes; the program's own name
mask() {
  awk '{l[NR]=$0} /done positioning surface/{last=NR} END{for(i=1;i<=(last?last:NR);i++)print l[i]}' "$1" |
    sed -E 's/VMPeak = [0-9]+/VMPeak = #/; s/finished in +[0-9.]+ min/finished in # min/; s/^(place_unit|[^ ]*\/place_unit|mris_place_surface) /P /; s/[0-9.]+ minutes/# minutes/'
}
diffs=$(diff "$tmp/fs" "$tmp/port" | awk '/^</{print $2":"$3}' | tr '\n' ' ')
mask "$tmp/fs.out" > "$tmp/a"; mask "$tmp/port.out" > "$tmp/b"
out=same; cmp -s "$tmp/a" "$tmp/b" || out="$(diff "$tmp/a" "$tmp/b" | head -6 | tr '\n' '|')"
grep -v '^\[larmorx\]\|^larmorx' "$tmp/port.err" > "$tmp/pe"
err=same; cmp -s "$tmp/fs.err" "$tmp/pe" || err="$(diff "$tmp/fs.err" "$tmp/pe" | head -4 | tr '\n' '|')"
secs=$(echo "$t0 $t1 $t2" | LC_ALL=C awk '{printf "%.1f s against %.1f s", $2-$1, $3-$2}')
name="$(basename "$(dirname "$PWD")") $*"
if [ $s1 = $s2 ] && [ -z "$diffs" ] && [ "$out" = same ] && [ "$err" = same ] && [ -s "$tmp/fs" ]; then
  echo "SAME ($(wc -l < "$tmp/fs") digests, status $s1; $secs): $name" >> "$CMP_LOG"
else
  echo "DIFFERS (status $s1 $s2; fields: $diffs; stdout: $out; stderr: $err; $secs): $name" >> "$CMP_LOG"
fi
rm -rf "$tmp"
