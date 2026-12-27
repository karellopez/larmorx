#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# One call of a candidate many times on several threads against its answer on one: the text (times and memory aside) and the status.
#   again.sh <candidate> <runs> <threads> <program> <words> ...      (in the folder of its files)
# An error of threads may show once in ten runs: a stack overflow of `mri_diff` did (2026-12-27), which no suite had met.
set -u
P=$1 RUNS=$2 THREADS=$3
shift 3
answer() {
  OMP_NUM_THREADS=$1 "$P" "${@:2}" 2> /dev/null | grep -v 'took\|VmPeak' | sha256sum
  echo "${PIPESTATUS[0]}"
}
want=$(answer 1 "$@")
for i in $(seq "$RUNS"); do
  [ "$(answer "$THREADS" "$@")" = "$want" ] || { echo "run $i differs: $*"; exit 1; }
done
echo "the same in $RUNS runs on $THREADS threads: $*"
