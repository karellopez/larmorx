#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The sampler benchmark (relay 60 of track C): fssample (FreeSurfer 8.2.0's MRIsampleVolumeFrame) and the port's
# sampler_bench (its general sampler and VolumeSampler) alternating, three rounds of 2^24 points of a 256^3 volume
# per type and order; inside scripts/orchestration/boxed.sh 8. Paths: <workspace> the workspace, <worktree> the
# checkout (the example built with cargo build --release -p larmorx-freesurfer-volume --example sampler_bench).
set -u
F=${LARMORX_WORKSPACE:?}/oracles/freesurfer-8.2.0-probes/fs-sampler/fssample
P=${1:?the sampler_bench binary}
export FS_DISABLE_LANG=1
for order in random grid; do for ty in float short int uchar; do
  for r in 1 2 3; do
    "$F" $ty 256 16777216 1 $order
    "$P" $ty 256 16777216 1 $order
  done
done; done
echo SBENCH-DONE
