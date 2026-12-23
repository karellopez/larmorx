#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds fs_filter_probe with the fs.volume probe's own build (its compiler, flags and libraries: ../freesurfer-volume-probe/
# build.sh). Usage: build.sh <workspace> <output-binary>
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
exec "$HERE/../freesurfer-volume-probe/build.sh" "${1:?workspace}" "${2:?output binary}" "$HERE/fs_filter_probe.cpp"
