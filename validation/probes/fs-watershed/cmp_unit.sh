#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# cmp_unit.sh <fs_watershed_unit> <run>... [-- <extra options>]: FreeSurfer's mri_watershed with the
# unit hook (ws_unit, build_unit.sh) and the port's (the example fs_watershed_unit) on recon-all's
# call (-T1 -brain_atlas <FS>/average/RB_all_withskull_2020_01_02.gca
# transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz), the extra options first, each in
# its own copy of the recorded run's T1.mgz and talairach_with_skull.lta (<run>: a folder of
# <workspace>/oracles/freesurfer-8.2.0/runs/). With WS_ARGS set, its words are the whole call
# instead (@FS@ is FREESURFER_HOME; nu.mgz and orig.mgz are copied too, and dim.mgz is made: nu.mgz
# times 0.4).
# Standard output compared: where the port stops at a step not ported yet, its output must be the
# start of FreeSurfer's (up to the last UNIT block); otherwise the whole output, and the volumes
# both wrote (their voxels and geometry, compare_mgz.py). The heap usage line of the
# largest-component search (each process's own data size) and the main basin's printed size
# (FS-1656: heap addresses in FreeSurfer) are masked. SAME or the differing lines.
# WS_UNIT=ws_unit_own takes the harness whose sphere averages its own marks (with WS_OWN_MARKS=1 for
# the port); WS_KEEP=<folder> keeps the masked outputs. LARMORX_UPSTREAM_DEFECTS=reproduce for the
# port's values to be FreeSurfer's (the C library's tanh, and the defects).
# Run it boxed; one thread each.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
fsh=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
unit=$ws/oracles/freesurfer-8.2.0-probes/fs-watershed/${WS_UNIT:-ws_unit}
py=$ws/.venv/bin/python
port=$1; shift
runs=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do runs+=("$1"); shift; done
[ $# -gt 0 ] && shift
extra=("$@")
tmp=$(mktemp -d "${TMPDIR:-/tmp}/ws-unit.XXXXXX")
bad=0
mask() {
  sed -E -e 's/heap usage = [0-9]+ Kbytes/heap usage = N Kbytes/' \
    -e '/main basin size=/{s/size= *[0-9]+ voxels/size=N voxels/;n;s/= *[0-9]+ mmm3 = *[0-9.]+ cm3/= N mmm3 = N cm3/;}' "$1"
}
for run in "${runs[@]}"; do
  subj=$(ls -d "$ws/oracles/freesurfer-8.2.0/runs/$run/subjects/"*/ | grep -v fsaverage | head -1)
  args=("${extra[@]}" -T1 -brain_atlas "$fsh/average/RB_all_withskull_2020_01_02.gca"
    transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz)
  [ -n "${WS_ARGS:-}" ] && read -r -a args <<< "${WS_ARGS//@FS@/$fsh}"
  for side in fs port; do
    d=$tmp/$run/$side; mkdir -p "$d/transforms"
    cp "$subj/mri/T1.mgz" "$d/"; cp "$subj/mri/transforms/talairach_with_skull.lta" "$d/transforms/"
    if [ -n "${WS_ARGS:-}" ]; then
      cp "$subj/mri/nu.mgz" "$subj/mri/orig.mgz" "$d/"
      "$py" -I -c 'import sys, nibabel as nb, numpy as np
i = nb.load(sys.argv[1]); a = (np.asarray(i.dataobj).astype(np.float64) * 0.4).astype(np.uint8)
nb.save(nb.MGHImage(a, i.affine, i.header), sys.argv[2])' "$d/nu.mgz" "$d/dim.mgz"
    fi
  done
  d=$tmp/$run
  (cd "$d/fs" && env FS_DISABLE_LANG=1 OMP_NUM_THREADS=1 FREESURFER_HOME="$fsh" \
    FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}" "$unit" "${args[@]}" > ../fs.txt 2> ../fs.err; echo "fs status $?" >> ../fs.err)
  (cd "$d/port" && env FS_DISABLE_LANG=1 OMP_NUM_THREADS=1 FREESURFER_HOME="$fsh" "$port" "${args[@]}" > ../port.txt 2> ../port.err)
  mask "$d/fs.txt" > "$d/fs.m"; mask "$d/port.txt" > "$d/port.m"
  lines=$(grep -c '^UNIT ' "$d/fs.m")
  if grep -q 'not ported yet' "$d/port.err"; then
    n=$(wc -c < "$d/port.m")
    if [ "$n" -gt 0 ] && cmp -s -n "$n" "$d/fs.m" "$d/port.m"; then
      echo "$run: SAME up to the port's stop ($lines UNIT lines; $(grep '^UNIT var' "$d/fs.m" | tail -1 | cut -c10-))"
    else
      bad=$((bad + 1)); echo "$run: DIFFERS"; diff "$d/fs.m" "$d/port.m" | head -8
    fi
  elif cmp -s "$d/fs.m" "$d/port.m"; then
    out=${args[-1]}
    # the surfaces the options wrote: the bytes after the creation line (compare_surf.py)
    for f in $(cd "$d" && ls fs port 2>/dev/null | grep '_surface$' | sort -u); do
      "$py" -I "$here/compare_surf.py" "$d/fs/$f" "$d/port/$f" || { bad=$((bad + 1)); echo "$run: $f DIFFERS"; }
    done
    if [ -f "$d/fs/$out" ] || [ -f "$d/port/$out" ]; then
      if "$py" -I "$here/compare_mgz.py" "$d/fs/$out" "$d/port/$out"; then
        echo "$run: SAME, $out the same ($lines UNIT lines; $(tail -1 "$d/fs.err"); $(tail -1 "$d/port.err"))"
      else
        bad=$((bad + 1)); echo "$run: stdout SAME, $out DIFFERS"
      fi
    else
      echo "$run: SAME, no output ($(tail -1 "$d/fs.err"); $(tail -1 "$d/port.err"))"
    fi
  else
    bad=$((bad + 1)); echo "$run: DIFFERS"; diff "$d/fs.m" "$d/port.m" | head -8
  fi
  if [ -n "${WS_KEEP:-}" ]; then
    mkdir -p "$WS_KEEP/$run"; cp "$d"/fs.m "$d"/port.m "$d"/*.err "$WS_KEEP/$run/"
  fi
  rm -rf "$d/fs" "$d/port"
done
rm -rf "$tmp"
[ $bad = 0 ] && echo UNIT-PASS || echo "UNIT-FAIL $bad"
