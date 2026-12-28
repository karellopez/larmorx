#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# run.sh <cargo test arguments...>: builds the tests as always, then runs them with macpath.c preloaded into the test programs only, in
# a temporary folder like macOS's: its name is a link's, its real name another that holds it (/var/... and /private/var/...).
# (in front of cargo it would break the compiler's own files). Run it in the workspace folder (., crates-freesurfer, ...).
set -eu
D=$(cd "$(dirname "$0")" && pwd); L=$(mktemp -d)/libmacpath.so
gcc -shared -fPIC -O1 -Wall -o "$L" "$D/macpath.c" -ldl
# the tool itself first: a long name refused, a short one not, and statx with a NULL name (what every Rust program does) no crash
N=$(printf './%.0s' $(seq 600))
LD_PRELOAD=$L python3 -I - "$N" <<'PY' || { echo "run.sh: the tool does not work here" >&2; exit 3; }
import ctypes, errno, sys
lib = ctypes.CDLL(None, use_errno=True); long = sys.argv[1].encode()  # the functions themselves, whichever Python this is
assert len(long) > 1024 and lib.open64(long, 0) == -1 and ctypes.get_errno() == errno.ENAMETOOLONG, "a path of 1,200 bytes was not refused"
assert lib.open64(b".", 0) >= 0, "a short path was refused"
assert lib.statx(0, None, 0, 0x7FF, None) == -1 and ctypes.get_errno() == errno.EFAULT
lib.realpath.restype = ctypes.c_char_p; assert lib.realpath(b".", None)
PY
cargo test --locked --no-run "$@"
# (not mktemp's own name, tmp.XXXX: label-cortex's golden test takes a line with "/tmp." for one that names FreeSurfer's own temporary file)
B=$(mktemp -d "${TMPDIR:-/tmp}/mac-XXXXXX"); trap 'rm -rf -- "$B"' EXIT; mkdir -p "$B/private$B/T"; ln -s "$B/private$B/T" "$B/T"
case $(realpath "$B/T") in *"$B/T") ;; *) echo "run.sh: the temporary folder's real name does not hold its name" >&2; exit 3;; esac
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=$L TMPDIR=$B/T" cargo test --locked --no-fail-fast "$@"
