#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds the probe and CORE-MATH's C cr_cos twice as shared libraries: the newer cosine (the
# algorithm larmorx_core::math::cos ports since 2026-12-15) and the older one (commit
# 040ee482a8ca, the pinned clone, which the port followed before).
# Usage: build.sh <out-dir> <newer core-math clone> [<older core-math clone>]
#   (older default: <workspace>/tags/core-math)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh <out-dir> <newer core-math clone> [<older core-math clone>]}
new=${2:?usage: build.sh <out-dir> <newer core-math clone> [<older core-math clone>]}
old=${3:-$here/../../../../tags/core-math}
mkdir -p "$out"
gcc -O2 -ffp-contract=off -fPIC -shared -o "$out/libcrcos-new.so" "$new/src/binary64/cos/cos.c" -lm
gcc -O2 -ffp-contract=off -fPIC -shared -o "$out/libcrcos-old.so" "$old/src/binary64/cos/cos.c" -lm
echo "newer: $(git -C "$new" rev-parse HEAD) $(sha256sum "$new/src/binary64/cos/cos.c" | cut -c1-16)" > "$out/BUILD_INFO"
echo "older: $(git -C "$old" rev-parse HEAD) $(sha256sum "$old/src/binary64/cos/cos.c" | cut -c1-16)" >> "$out/BUILD_INFO"
gcc --version | head -1 >> "$out/BUILD_INFO"
CARGO_TARGET_DIR="$out/target" cargo build --release --offline --manifest-path "$here/Cargo.toml"
cp "$out/target/release/coremath-cos" "$out/"
echo "built $out/coremath-cos, $out/libcrcos-new.so and $out/libcrcos-old.so"
