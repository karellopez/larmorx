#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The least times of the small volume programs on a recorded head, FreeSurfer's beside a candidate's.
#   LARMORX_WORKSPACE=<workspace> small_time.sh <candidate> <scratch folder> [rounds] ['<threads> ...'] [recording]
# The head's volumes are copied into the scratch folder: the recording is only read.
set -u
export LC_ALL=C
P=$1 S=$2 R=${3:-3} T=${4:-1 4 8} RUN=${5:-ds000005-sub-01-classic}
O=$LARMORX_WORKSPACE/oracles/freesurfer-8.2.0
export FREESURFER_HOME=$O/root/usr/local/freesurfer/8.2.0 FS_LICENSE=/usr/local/freesurfer/license.txt
A=h/mri
if [ ! -d "$S/$A" ]; then
  mkdir -p "$S/$A/transforms" "$S/out"
  M=$(echo "$O/runs/$RUN"/subjects/sub-*/mri)
  cp "$M"/{norm,nu,aseg,aseg.auto,aseg.auto_noCCseg,brainmask,brainmask.auto,wm,brain,brain.finalsurfs}.mgz "$S/$A/"
  cp "$M/transforms/talairach.m3z" "$S/$A/transforms/"
fi
cd "$S" || exit 1
export SUBJECTS_DIR=$PWD
calls=(
  "mri_diff $A/norm.mgz $A/norm.mgz"
  "mri_diff $A/norm.mgz $A/nu.mgz --pix-only --ssd --rms --diff out/d.mgh"
  "mri_diff $A/transforms/talairach.m3z $A/transforms/talairach.m3z"
  "mri_seg_diff --seg1 $A/aseg.auto.mgz --seg2 $A/aseg.mgz --diff out/s.mgh --diff-force"
  "mri_compile_edits h out/e.mgh"
  "mri_fuse_segmentations -a $A/aseg.mgz $A/aseg.mgz $A/aseg.mgz -c $A/aseg.auto_noCCseg.mgz $A/aseg.auto_noCCseg.mgz $A/aseg.auto_noCCseg.mgz -n $A/norm.mgz $A/nu.mgz $A/norm.mgz $A/norm.mgz out/f.mgh"
)
least() { # <threads> <program and words>: the least of the rounds, in seconds
  local best=999 s e
  for _ in $(seq "$R"); do
    s=$(date +%s.%N)
    OMP_NUM_THREADS=$1 "${@:2}" > /dev/null 2>&1
    e=$(date +%s.%N)
    best=$(awk -v b="$best" -v s="$s" -v e="$e" 'BEGIN{d = e - s; print (d < b) ? d : b}')
  done
  printf '%.2f' "$best"
}
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
for c in "${calls[@]}"; do
  read -ra w <<< "$c"
  for t in $T; do
    echo "${c:0:64} | $t threads | larmorx $(least "$t" "$P" "${w[@]}") | FreeSurfer $(least "$t" "$FREESURFER_HOME/bin/${w[0]}" "${w[@]:1}")"
  done
done
