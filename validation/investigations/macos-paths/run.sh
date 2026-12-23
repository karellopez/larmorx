#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# run.sh <cargo test arguments...>: builds the tests as always, then runs them with macpath.c preloaded into the test programs only
# (in front of cargo it would break the compiler's own files). Run it in the workspace folder (., crates-freesurfer, ...).
set -eu
D=$(cd "$(dirname "$0")" && pwd); L=$(mktemp -d)/libmacpath.so
gcc -shared -fPIC -O1 -Wall -o "$L" "$D/macpath.c" -ldl
# the tool itself first: a long name refused, a short one not, and statx with a NULL name (what every Rust program does) no crash
N=$(printf './%.0s' $(seq 600))
LD_PRELOAD=$L python3 -I - "$N" <<'PY' || { echo "run.sh: the tool does not work here" >&2; exit 3; }
import ctypes, errno, os, sys
try: os.stat(sys.argv[1]); sys.exit("a path of 1,200 bytes was not refused")
except OSError as e: assert e.errno == errno.ENAMETOOLONG, e
os.stat("."); os.path.realpath("."); assert os.path.exists("/")
lib = ctypes.CDLL(None, use_errno=True); assert lib.statx(0, None, 0, 0x7FF, None) == -1 and ctypes.get_errno() == errno.EFAULT
buf = ctypes.c_char_p; lib.realpath.restype = buf; assert lib.realpath(b".", None)
PY
cargo test --locked --no-run "$@"
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=$L" cargo test --locked --no-fail-fast "$@"
