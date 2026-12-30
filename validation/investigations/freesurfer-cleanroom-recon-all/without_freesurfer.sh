#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# recon-all on a computer without a FreeSurfer: every folder that holds one is hidden (bubblewrap), nothing is downloaded, and larmorx reads its
# atlases, tables and labels from its data cache (fill_cache.py).
#
#   without_freesurfer.sh <larmorx> <data cache> <subjects folder> "<hidden folder> ..." <words of recon-all ...>
set -eu
larmorx=$1 cache=$2 subjects=$3 hidden=$4
shift 4
hide=()
for folder in $hidden; do
    [ -d "$folder" ] && hide+=(--tmpfs "$folder")
done
mkdir -p "$subjects/tmp"
exec bwrap --dev-bind / / "${hide[@]}" --die-with-parent \
    env -u FREESURFER_HOME -u FREESURFER -u FS_LICENSE -u SUBJECTS_DIR -u LARMORX_FREESURFER_BIN \
    LARMORX_OFFLINE=1 LARMORX_DATA_DIR="$cache" TMPDIR="$subjects/tmp" \
    "$larmorx" --implementation clean-room freesurfer recon-all -sd "$subjects" "$@"
