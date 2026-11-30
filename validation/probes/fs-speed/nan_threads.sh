#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# nan_threads.sh <larmorx-freesurfer> <work folder>: FS-1304. A 64^3 float volume with two NaNs, at (31, 5, 7)
# and (32, 0, 0), read by FreeSurfer 8.2.0's official mri_convert at 1, 2, 4 and 8 OpenMP threads and by the port
# at 1 and 8 (larmorx's --n-threads): the "NaN found at voxel" line of each run. FreeSurfer's reader removes the
# NaNs on OpenMP's threads (MRIremoveNaNs) and prints the first one a thread meets: at one thread (31, 5, 7, 0),
# on more the voxel the thread holding column 32 meets first. Inside a memory box; never a diagnostic level above
# 0. LARMORX_WORKSPACE names the workspace (default: the folder above the repository; set it in a worktree).
set -u
B=$1; T=$2
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
FSH=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
mkdir -p "$T"; cd "$T"
"$WS/.venv/bin/python" -I -c '
import numpy as np, nibabel as nib
a = np.ones((64, 64, 64), np.float32)
a[31, 5, 7] = np.nan
a[32, 0, 0] = np.nan
nib.save(nib.MGHImage(a, np.eye(4)), "nans.mgz")'
export FREESURFER_HOME=$FSH FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C \
  FS_DISABLE_LANG=1 PATH=$FSH/bin:/usr/bin:/bin
for t in 1 1 2 2 4 4 8 8 8; do
  OMP_NUM_THREADS=$t "$FSH/bin/mri_convert" nans.mgz out.mgz > o.txt 2>&1
  echo "FreeSurfer $t threads: $(sed -n '/NaN found at/p' o.txt)"
done
for t in 1 8; do
  "$B" --n-threads "$t" --upstream-defects reproduce freesurfer mri_convert nans.mgz pout.mgz > p.txt 2>&1
  echo "port $t threads: $(sed -n '/NaN found at/p' p.txt)"
done
