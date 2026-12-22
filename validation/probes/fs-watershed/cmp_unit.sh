#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# cmp_unit.sh <fs_watershed_unit> <run>... [-- <extra options>]: FreeSurfer's mri_watershed with the
# unit hook (ws_unit, build_unit.sh) and the port's (the example fs_watershed_unit) on recon-all's
# call (-T1 -brain_atlas <FS>/average/RB_all_withskull_2020_01_02.gca
# transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz), the extra options first, in a
# copy of each recorded run's T1.mgz and talairach_with_skull.lta (<run>: a folder of
# <workspace>/oracles/freesurfer-8.2.0/runs/); standard output compared: SAME or the differing lines.
# The heap usage line of the largest-component search (the process's own data size: FreeSurfer's
# and the port's differ by design) and the main basin's printed size (FS-1656) are masked. With WS_ARGS set, its words are the whole call instead (nu.mgz and orig.mgz are copied too).
# Run it boxed; one thread each.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
fsh=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
unit=$ws/oracles/freesurfer-8.2.0-probes/fs-watershed/ws_unit
port=$1; shift
runs=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do runs+=("$1"); shift; done
[ $# -gt 0 ] && shift
extra=("$@")
tmp=$(mktemp -d "${TMPDIR:-/tmp}/ws-unit.XXXXXX")
bad=0
for run in "${runs[@]}"; do
  subj=$(ls -d "$ws/oracles/freesurfer-8.2.0/runs/$run/subjects/"*/ | grep -v fsaverage | head -1)
  d=$tmp/$run; mkdir -p "$d/transforms"
  cp "$subj/mri/T1.mgz" "$d/"; cp "$subj/mri/transforms/talairach_with_skull.lta" "$d/transforms/"
  args=("${extra[@]}" -T1 -brain_atlas "$fsh/average/RB_all_withskull_2020_01_02.gca"
    transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz)
  if [ -n "${WS_ARGS:-}" ]; then
    cp "$subj/mri/nu.mgz" "$subj/mri/orig.mgz" "$d/"
    # dim.mgz: nu.mgz's voxels times 0.4, truncated (a dark volume: the watershed scales it)
    "$ws/.venv/bin/python" -I -c 'import sys, nibabel as nb, numpy as np
i = nb.load(sys.argv[1]); a = (np.asarray(i.dataobj).astype(np.float64) * 0.4).astype(np.uint8)
nb.save(nb.MGHImage(a, i.affine, i.header), sys.argv[2])' "$d/nu.mgz" "$d/dim.mgz"
    read -r -a args <<< "${WS_ARGS//@FS@/$fsh}"
  fi
  (cd "$d" && env FS_DISABLE_LANG=1 OMP_NUM_THREADS=1 FREESURFER_HOME="$fsh" \
    FS_LICENSE="${FS_LICENSE:-/usr/local/freesurfer/license.txt}" "$unit" "${args[@]}" > fs.txt 2> fs.err; echo "fs status $?" >> fs.err)
  (cd "$d" && env FS_DISABLE_LANG=1 OMP_NUM_THREADS=1 FREESURFER_HOME="$fsh" "$port" "${args[@]}" > port.txt 2> port.err)
  # the main basin's printed size holds a heap address per seed in FreeSurfer (FS-1656): masked
  for f in fs port; do sed -i -E -e 's/heap usage = [0-9]+ Kbytes/heap usage = N Kbytes/' \
    -e 's/main basin size= *[0-9]+ voxels/main basin size=N voxels/' \
    -e 's/^( +)= [0-9]+ mmm3 = [0-9.]+ cm3/\1= N mmm3 = N cm3/' "$d/$f.txt"; done
  if cmp -s "$d/fs.txt" "$d/port.txt" && grep -q '^UNIT end' "$d/fs.txt"; then
    echo "$run: SAME ($(grep -c '^UNIT ' "$d/fs.txt") UNIT lines; $(grep '^UNIT var' "$d/fs.txt" | tail -1 | cut -c10-))"
  elif cmp -s "$d/fs.txt" "$d/port.txt"; then
    echo "$run: SAME, no end ($(tail -1 "$d/fs.err"); $(tail -1 "$d/port.err"))"
  else
    bad=$((bad + 1)); echo "$run: DIFFERS"; diff "$d/fs.txt" "$d/port.txt" | head -8
  fi
  rm -f "$d"/*.mgz
done
rm -rf "$tmp"
[ $bad = 0 ] && echo UNIT-PASS || echo "UNIT-FAIL $bad"
