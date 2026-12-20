#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# tcsh 6.21.00's behaviours defect2seg's replica models (docs/findings/freesurfer-defect2seg.md §1):
# an error of a built-in ends the script after the rest of its line, with that rest's status; an
# error inside a command substitution ends only the substitution; an empty list drops its word;
# bc and printf's minutes. Small test scripts in a scratch folder; prints each case's output and
# exit status. No FreeSurfer program runs.
#
#   bash validation/probes/fs-defect2seg/tcsh_lines.sh
set -u
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
t() {
  printf '#!/bin/tcsh -f\n%s\n' "$2" > "$d/t.csh"
  chmod +x "$d/t.csh"
  (cd "$d" && env -i PATH=/usr/bin:/bin HOME="$d" LC_ALL=C ./t.csh --sd x > "$d/o" 2>&1)
  st=$?
  echo "$1: $(tr '\n' '|' < "$d/o") status $st"
}
t "setenv, then shift on its line" 'setenv SUBJECTS_DIR = $argv[1]; shift;
echo not reached'
t "setenv alone on its line" 'setenv SUBJECTS_DIR = x
echo not reached'
t "setenv, then false on its line" 'setenv SUBJECTS_DIR = x; false
echo not reached'
t "an undefined variable in a substitution" 'set outdir = `dirname $outputseg`
echo "[$outdir]"
mkdir -p $outdir
pushd $outdir > /dev/null
echo not reached'
t "an empty list drops its word" 'set aseg = ()
set cmd = (mri_label2label --label-cortex s.surf $aseg 0 l.label)
echo "$cmd" $#cmd'
for s in 0 1 19 20 49 61 3599; do
  echo "minutes $s s: /50 $(LC_ALL=C printf %5.2f "$(echo "$s/50" | bc -l)") /60 $(LC_ALL=C printf %5.2f "$(echo "$s/60" | bc -l)")"
done
