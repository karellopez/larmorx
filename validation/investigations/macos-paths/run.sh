#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# run.sh <cargo test arguments...>: builds the tests as always, then runs them with macpath.c preloaded into the test programs only
# (in front of cargo it would break the compiler's own files). Run it in the workspace folder (., crates-freesurfer, ...).
set -eu
D=$(cd "$(dirname "$0")" && pwd); L=$(mktemp -d)/libmacpath.so
gcc -shared -fPIC -O1 -Wall -o "$L" "$D/macpath.c" -ldl
cargo test --locked --no-run "$@"
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=$L" cargo test --locked --no-fail-fast "$@"
