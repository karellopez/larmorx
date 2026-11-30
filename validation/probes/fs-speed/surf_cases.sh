#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# surf_cases.sh <fs_surfio_probe> <cases file> <first line> <last line> <work folder>: each line of an fs-surfio
# case file (validation/probes/fs-surfio; real.py --mki writes <workspace>/oracles/inputs/fs-surfio/real-mki-cases.txt)
# alone, FreeSurfer's fssurfio and the port's probe (reproduce) alternately, the wall time of each in seconds.
# `flr dvs <surface> 0 0000000000000000` lines time a surface's read (MRISread and an empty dilation). Inside a
# memory box. LARMORX_WORKSPACE names the workspace (default: the folder above the repository).
set -u
P=$1; C=$2; A=${3:-1}; Z=${4:-60}; T=$5
WS=${LARMORX_WORKSPACE:-$(cd "$(dirname "$0")/../../../.." && pwd)}
O=$WS/oracles/freesurfer-8.2.0-probes/fs-surfio/fssurfio
mkdir -p "$T"; cd "$T"
export FREESURFER_HOME=$WS/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 \
  FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt} LC_ALL=C LANG=C OMP_NUM_THREADS=1 PATH=/usr/bin:/bin \
  FS_DISABLE_LANG=1
t() { local s e rc; s=$(date +%s.%N); "$@" > out.txt 2>&1; rc=$?; e=$(date +%s.%N); printf "rc=%s %.2f" "$rc" "$(echo "$e - $s" | bc)"; }
for i in $(seq "$A" "$Z"); do
  sed -n "${i}p" "$C" > "$T/one.txt"
  n=$(awk '{print $2, $3, $4}' "$T/one.txt" | sed 's#/.*/runs/##; s#-classic/subjects/[^/]*/surf/# #')
  echo "$i $n | official $(t "$O" "$T/one.txt") | port $(t "$P" run "$T/one.txt" reproduce)"
done
