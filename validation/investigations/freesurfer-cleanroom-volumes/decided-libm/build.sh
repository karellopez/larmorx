#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build.sh <workspace>: the library of the decided functions into <workspace>/oracles/larmorx-decided-libm, where
# the suites of mri_robust_register and mri_robust_template look for it.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
to="$1/oracles/larmorx-decided-libm"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
CARGO_TARGET_DIR="$work" cargo build --release --manifest-path "$here/Cargo.toml" -j 3
mkdir -p "$to"
cp "$work/release/liblarmorx_decided_libm.so" "$to/libdecided.so"
cat > "$to/README.txt" <<'T'
libdecided.so: cabs, csqrt, clog and acos of larmorx-core (correctly rounded, as larmorx uses them in both modes) for LD_PRELOAD under FreeSurfer's
programs; built by validation/investigations/freesurfer-cleanroom-volumes/decided-libm/build.sh of the larmorx repository.
T
