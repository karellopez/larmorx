#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
#
# fs1482_trial.sh <larmorx-freesurfer> <json out>: FS-1482's rule D measurement (track A's relays 71-72). Track E's
# compare.py `trial` (validation/investigations/freesurfer-mri-ca-register-compare/) with the replica as the candidate
# in `reproduce` and LARMORX_MEASURE_FS1482=morph-inverse (the renormalization by structure mapped through the first
# registration's own morph, as the code means, instead of the affine's placement FreeSurfer keeps), at 8 threads,
# against FreeSurfer's runs on the three band heads (the recorded inputs and the six perturbed ones each). The
# measuring setting exists in the replica up to the commit named in docs/findings/freesurfer-mri-ca-register.md
# ("FS-1482's rule D"): build that commit's program to repeat it. Run it inside a memory box
# (scripts/orchestration/boxed.sh 24 ...); about 11 hours with the labels beside other work.
set -u
LXFS=${1:?the release larmorx-freesurfer program}
JSON=${2:?the trial's JSON summary}
cd "$(dirname "$0")/../../.."
export PYTHONPATH=$PWD/validation/src
python -P validation/investigations/freesurfer-mri-ca-register-compare/compare.py trial --tag fs1482 \
  --candidate "/usr/bin/env LARMORX_MEASURE_FS1482=morph-inverse $LXFS --n-threads 8 --upstream-defects reproduce freesurfer mri_ca_register" \
  --threads 8 --json "$JSON"
echo "FS1482-DONE exit $?"
