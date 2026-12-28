#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# The golden tests as another computer would run them, before a push: another user, home folder and computer name, and the
# sign ARM processors give a NaN that an operation makes. Batch 176 was red on GitHub for want of both (2026-12-25): a help that
# names the user's home, and 31 numbers printed "nan" for "-nan". About a minute and a half; exit status 0 when both runs pass.
#
# Usage: golden_elsewhere.sh <checkout> <output folder> [workers, 4]
#   <checkout>   built: its python/larmorx holds the wheel's _core.abi3.so
#   The emulation is validation/probes/fsl-mcflirt-affine-trace/nan_trap.c, built here (x86-64 Linux with gcc), or NAN_TRAP_LIB
#   names it built already (a clean room's agent: the probe's folder is closed to it).
set -u
[ $# -ge 2 ] || { sed -n '3,13p' "$0"; exit 2; }
C=$(cd "$1" && pwd); mkdir -p "$2"; O=$(cd "$2" && pwd); N=${3:-4}
cd "$C" || exit 2
source scripts/orchestration/env.sh > /dev/null 2>&1
unset FSLDIR
export PYTHONPATH=$C/python:$C/validation/src PYTHONDONTWRITEBYTECODE=1
H=$O/home-of-somebody-else; mkdir -p "$H"
run() { # <name> <words before python ...>
  local name=$1; shift
  "$@" python -m pytest -q -p no:cacheprovider -n "$N" tests/golden > "$O/golden-$name.log" 2>&1
  local code=$?; echo "golden, $name: exit $code, $(tail -n 1 "$O/golden-$name.log")"; grep -a '^FAILED' "$O/golden-$name.log" | cut -c1-160
  return $code
}
bad=0
run elsewhere env HOME="$H" USERPROFILE="$H" USER=somebody LOGNAME=somebody || bad=1
mkdir -p "$O/trap"
if [ -n "${NAN_TRAP_LIB:-}" ]; then cp "$NAN_TRAP_LIB" "$O/libnan_trap.so"; else gcc -O2 -shared -fPIC -o "$O/libnan_trap.so" validation/probes/fsl-mcflirt-affine-trace/nan_trap.c -ldl -lm; fi
if [ $? -eq 0 ]; then
  run arm-nan env LD_PRELOAD="$O/libnan_trap.so" NAN_TRAP_ARM=1 NAN_TRAP_DIR="$O/trap" || bad=1
else
  echo "golden, arm-nan: NOT RUN (the emulation was not built)"; bad=1
fi
exit $bad
