#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# FreeSurfer 8.2.0's longitudinal stream on two images of one person, every step recorded: the two time points
# (run_recon.sh, one after the other), the base made from them (recon-all -base) and the first time point from
# the base (recon-all -long). Each of the four is a run folder of its own, as run_recon.sh makes them, so the
# replay tool reads each one; the other subjects a run reads stand beside its own as links.
#
#   run_longitudinal.sh <freesurfer home> <licence file> <out dir> <name> <threads> \
#       <T1w 1> <subject 1> <T1w 2> <subject 2> <base id> [recon-all args, given to all four]
#
# <out dir>/<name>-tp1, -tp2, -base, -long   run folders (subjects/, record/, recon-all.out, RUN_INFO.txt)
# <out dir>/<name>-*/linked.sha256           every file of the linked subjects before the run; checked again
#                                            after it (RUN_INFO.txt's "linked subjects": unchanged or CHANGED)
# A run that ended with "EXIT 0" is not run again. The last line printed: "LONGITUDINAL-END <status>".
set -u
FS=$1 LIC=$2 OUT=$3 NAME=$4 TH=$5 T1A=$6 SA=$7 T1B=$8 SB=$9 BASE=${10}
shift 10
D=$(cd "$(dirname "$0")" && pwd)

whole() { tail -n 1 "$1/RUN_INFO.txt" 2> /dev/null | grep -qx "EXIT 0"; }
end() { echo "LONGITUDINAL-END $1"; exit "$1"; }

# one recorded recon-all: <run folder> <subject folder's name> <the subjects it reads, as folders> -- <its own arguments>
recorded() {
  local run=$1 sid=$2 others=()
  shift 2
  while [ "$1" != -- ]; do others+=("$1"); shift; done
  shift
  mkdir -p "$run/subjects"
  export FREESURFER_HOME=$FS FS_LICENSE=$LIC SUBJECTS_DIR=$run/subjects
  set +u
  source "$FS/SetUpFreeSurfer.sh" > /dev/null 2>&1
  set -u
  export LARMORX_FS_RECORD=$run/record LARMORX_FS_SUBJDIR=$SUBJECTS_DIR/$sid
  : > "$run/linked.sha256"
  for o in "${others[@]}"; do
    ln -s "$o" "$SUBJECTS_DIR/$(basename "$o")"
    find "$o" -type f -print0 | sort -z | xargs -0 sha256sum >> "$run/linked.sha256"
  done
  local cmd=(recon-all "$@" -all -openmp "$TH" -itkthreads "$TH" "${EXTRA[@]}")
  {
    echo "what: FreeSurfer recon-all's longitudinal stream, every step recorded (validation/investigations/freesurfer-oracle/run_longitudinal.sh)"
    echo "command: ${cmd[*]}"
    echo "subject: $sid"
    echo "reads: ${others[*]}"
    echo "freesurfer: $(cat "$FS/build-stamp.txt" 2> /dev/null)"
    echo "freesurfer package sha256: $(cut -d' ' -f1 "$FS/../../../../../download/SHA256SUMS" 2> /dev/null)"
    echo "recorder sha256: $(sha256sum "$FS/bin/fs_time" | cut -d' ' -f1)"
    echo "threads: $TH (-openmp, -itkthreads)"
    echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //'), $(nproc) logical"
    echo "os: $(. /etc/os-release; echo "$PRETTY_NAME")"
    echo "start: $(date -Is)"
  } > "$run/RUN_INFO.txt"
  "${cmd[@]}" > "$run/recon-all.out" 2>&1
  local status=$?
  "$FS/bin/fs_time" --larmorx-final
  local same=unchanged
  sha256sum --quiet -c "$run/linked.sha256" > "$run/linked.changed" 2>&1 || same=CHANGED
  {
    echo "linked subjects: $same"
    echo "end: $(date -Is)"
    echo "steps recorded: $(ls "$run/record/steps" 2> /dev/null | wc -l)"
    echo "EXIT $status"
  } >> "$run/RUN_INFO.txt"
  return $status
}

EXTRA=("$@")
P=$OUT/$NAME
for k in 1 2; do
  [ $k = 1 ] && t1=$T1A sid=$SA || t1=$T1B sid=$SB
  whole "$P-tp$k" && continue
  bash "$D/run_recon.sh" "$FS" "$LIC" "$t1" "$sid" "$P-tp$k" "$TH" "${EXTRA[@]}" || end 1
  echo "tp$k: $(tail -n 1 "$P-tp$k/RUN_INFO.txt") $(date -Is)"
done
A=$P-tp1/subjects/$SA B=$P-tp2/subjects/$SB
if ! whole "$P-base"; then
  recorded "$P-base" "$BASE" "$A" "$B" -- -base "$BASE" -tp "$SA" -tp "$SB" || end 1
  echo "base: $(tail -n 1 "$P-base/RUN_INFO.txt") $(date -Is)"
fi
if ! whole "$P-long"; then
  recorded "$P-long" "$SA.long.$BASE" "$A" "$P-base/subjects/$BASE" "$B" -- -long "$SA" "$BASE" || end 1
  echo "long: $(tail -n 1 "$P-long/RUN_INFO.txt") $(date -Is)"
fi
end 0
