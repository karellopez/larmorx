#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# run.sh <output folder> [workspace folder ...]: every Rust test under a clock that jumps (README.md). Run from the
# repository's root; the workspaces are `.`, crates-gpl, crates-nc and crates-freesurfer. x86-64 or ARM Linux with gcc.
set -u
[ $# -ge 1 ] || { sed -n '3,4p' "$0"; exit 2; }
mkdir -p "$1"; O=$(cd "$1" && pwd); H=$(cd "$(dirname "$0")" && pwd); shift
gcc -O2 -shared -fPIC -o "$O/jumping_clock.so" "$H/jumping_clock.c" -ldl || exit 2
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=$O/jumping_clock.so" CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=$O/jumping_clock.so"
for w in "${@:-.}"; do
  n=$(echo "$w" | tr -d './'); n=${n:-root}
  ( cd "$w" && cargo test --release --locked --workspace --no-fail-fast ) > "$O/$n.log" 2>&1
  echo "$w: exit $? $(awk '/^test result:/{p+=$4;f+=$6} END{print p+0,"passed,",f+0,"failed"}' "$O/$n.log")"
  grep -aE "^test .*FAILED" "$O/$n.log"
done
