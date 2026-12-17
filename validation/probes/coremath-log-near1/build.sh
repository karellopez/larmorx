#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds the probe and CORE-MATH's C cr_log as a shared library.
# Usage: build.sh <out-dir> [<core-math clone>]   (default: <workspace>/tags/core-math)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh <out-dir> [<core-math clone>]}
cm=${2:-$here/../../../../tags/core-math}
mkdir -p "$out"
gcc -O2 -ffp-contract=off -fPIC -shared -o "$out/libcrlog.so" \
  "$cm/src/binary64/log/log.c" -lm
CARGO_TARGET_DIR="$out/target" cargo build --release --offline --manifest-path "$here/Cargo.toml"
cp "$out/target/release/coremath-log-near1" "$out/"
echo "built $out/coremath-log-near1 and $out/libcrlog.so"
