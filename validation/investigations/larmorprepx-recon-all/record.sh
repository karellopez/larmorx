#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# FreeSurfer 8.2.0's recon-all -no-v8 as fMRIPrep calls it, on the T1w reference and the brain of one of fMRIPrep's
# recorded runs, every step recorded by fs_time_recorder.py (../freesurfer-oracle), with its RUN_INFO.txt.
#
#   record.sh <freesurfer home> <licence file> <T1w reference> <its brain> <subject id> <out dir> <threads> <python>
#
# <out dir>/inputs/          copies of the two images, which recon-all and the injection read
# <out dir>/subjects/<id>    recon-all's subject directory
# <out dir>/record/          steps/NNNN-<program>.json and blobs/
# <out dir>/recon-all.out    what the calls printed, one after the other
# <out dir>/RUN_INFO.txt     what ran, where, with what; its last line "EXIT <status>"
#
# The calls are those in the recorded scripts/recon-all*.log of fMRIPrep 25.2.6 (sMRIPrep 0.19.2's init_surface_recon_wf and
# init_autorecon_resume_wf, the -no<step> words that nipype adds for what is there already), but for: -no-v8; <threads> in
# place of 8; no -parallel (each change belongs to one step), so one hemisphere after the other. As there: one thread for ITK
# (recon-all's own choice without -itkthreads), LC_ALL=C.UTF-8. <python> has niworkflows and nilearn (inject_mask.py).
# The licence file is read in place. No option of debugging, no DIAG (CLAUDE.md, "Working on this machine").
set -u
FS=$1 LIC=$2 T1=$3 BRAIN=$4 SID=$5 OUT=$6 TH=$7 PYTHON=$8
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
[ -e "$OUT/subjects/$SID" ] && { echo "$OUT/subjects/$SID is there already" >&2; exit 2; }
mkdir -p "$OUT/subjects" "$OUT/inputs"
FROM_T1=$T1 FROM_BRAIN=$BRAIN
cp "$T1" "$BRAIN" "$OUT/inputs/"
chmod a-w "$OUT"/inputs/*
T1=$OUT/inputs/$(basename "$T1") BRAIN=$OUT/inputs/$(basename "$BRAIN")
unset "${!DIAG@}" PYTHONPATH
export FREESURFER_HOME=$FS FS_LICENSE=$LIC SUBJECTS_DIR=$OUT/subjects LC_ALL=C.UTF-8
set +u
source "$FS/SetUpFreeSurfer.sh" > /dev/null 2>&1
set -u
export LARMORX_FS_RECORD=$OUT/record LARMORX_FS_SUBJDIR=$SUBJECTS_DIR/$SID
{
  echo "what: FreeSurfer recon-all as fMRIPrep 25.2.6 calls it, every step recorded (validation/investigations/larmorprepx-recon-all/record.sh)"
  echo "subject: $SID"
  echo "T1w reference: $FROM_T1"
  echo "T1w sha256: $(sha256sum "$T1" | cut -d' ' -f1)"
  echo "brain: $FROM_BRAIN"
  echo "brain sha256: $(sha256sum "$BRAIN" | cut -d' ' -f1)"
  echo "freesurfer: $(cat "$FS/build-stamp.txt" 2>/dev/null)"
  echo "recorder sha256: $(sha256sum "$FS/bin/fs_time" | cut -d' ' -f1)"
  echo "threads: $TH (-openmp); ITK: 1"
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //'), $(nproc) logical"
  echo "os: $(. /etc/os-release; echo "$PRETTY_NAME")"
  echo "start: $(date -Is)"
} > "$OUT/RUN_INFO.txt"
finish() {
  "$FS/bin/fs_time" --larmorx-final
  {
    echo "end: $(date -Is)"
    echo "steps recorded: $(ls "$OUT/record/steps" 2>/dev/null | wc -l)"
    echo "EXIT $1"
  } >> "$OUT/RUN_INFO.txt"
  exit "$1"
}
call() {
  local cmd=(recon-all "$@" -openmp "$TH" -subjid "$SID" -sd "$SUBJECTS_DIR" -no-v8)
  echo "call: $(date -Is) ${cmd[*]}" >> "$OUT/RUN_INFO.txt"
  "${cmd[@]}" >> "$OUT/recon-all.out" 2>&1 || finish $?
}
call -autorecon1 -i "$T1" -noskullstrip -noT2pial -noFLAIRpial
echo "call: $(date -Is) inject_mask.py $BRAIN" >> "$OUT/RUN_INFO.txt"
# (in an environment of its own: FreeSurfer's set-up is not for this Python)
env -i HOME="$HOME" PATH=/usr/bin:/bin LC_ALL=C.UTF-8 OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 \
  "$PYTHON" -P "$HERE/inject_mask.py" "$SUBJECTS_DIR" "$SID" "$BRAIN" >> "$OUT/recon-all.out" 2>&1 || finish $?
call -gcareg
call -autorecon2-volonly -nogcareg
for h in lh rh; do
  call -autorecon-hemi $h -noparcstats -noparcstats2 -noparcstats3 -nohyporelabel -nobalabels -$h-only
done
call -cortribbon
for h in lh rh; do
  call -autorecon-hemi $h -nohyporelabel -$h-only -notessellate -nosmooth1 -noinflate1 -noqsphere -nofix -nowhite -nosmooth2 \
    -noinflate2 -nocurvHK -nocurvstats -nosphere -nosurfreg -nojacobian_white -noavgcurv -nocortparc -nopial -nocortparc2 \
    -nocortparc3 -nopctsurfcon
done
call -autorecon3 -nosphere -nosurfreg -nojacobian_white -noavgcurv -nocortparc -nopial -noparcstats -nocortparc2 -noparcstats2 \
  -nocortparc3 -noparcstats3 -nopctsurfcon -nocortribbon -nobalabels
finish 0
