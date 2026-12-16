#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it names
# FreeSurfer's functions).
#
# race_inputs.sh <out-folder> (track A's relay 71, FS-1346): FreeSurfer 8.2.0's mri_ca_register on
# the two-input renormalization case (`careg_probe renorm2`'s inputs, written by program.py under
# <workspace>/oracles/inputs/fs-careg/renorm2) at 1, 4, 4, 4, 8 and 8 threads, each morph's hash:
# GCAmahDist's statics shared by the energy's threads make the multi-threaded morphs differ from
# run to run. Run it inside scripts/orchestration/boxed.sh (4 GiB is plenty); no diagnostic level.
set -u
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
L=$1
IN=$WS/oracles/inputs/fs-careg/renorm2
export FREESURFER_HOME=$FSH FS_LICENSE=/usr/local/freesurfer/license.txt LC_ALL=C LANG=C PATH=$FSH/bin:/usr/bin:/bin FS_DISABLE_LANG=1 USER=probe TZ=UTC0
k=0
for th in 1 4 4 4 8 8; do
  k=$((k+1)); d=$L/w$k; rm -rf $d; mkdir -p $d; cp $IN/* $d/
  (cd $d && OMP_NUM_THREADS=$th timeout 1200 $FSH/bin/mri_ca_register -nobigventricles -T renorm2.lta renorm2a.mgh renorm2b.mgh renorm2.gca out.m3z > out.txt 2> err.txt; echo "rc=$?" >> err.txt)
  echo "run $k threads $th: m3z $(zcat $d/out.m3z | sha256sum | cut -c1-16) $(tail -1 $d/err.txt)"
done
echo RACE-DONE
