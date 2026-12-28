#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# ci_tests.sh <dir> <ssh host> [pytest arguments...]: what GitHub's job "Test wheel" runs on Windows, on a Windows machine before a
# push: `python -m pytest` in a clean copy of HEAD, the golden tests among them. The Rust tests alone did not see what a whole
# Windows name does to a program's text (batches 177 and 178 were red on GitHub for that).
# The extension is cross-built first by `cross_build.sh <dir> . build --locked --release -p larmorx-py` (from the same HEAD).
# uv's Python 3.12 and the project's test group; everything in one folder of %TEMP% that is removed at the end. The copy is
# reached as <a free drive>:\a\larmorx\larmorx, as GitHub's is D:\a\larmorx\larmorx, with TMP and TEMP on C: by their long names: that
# drive has no \tmp, so a program that falls back on /tmp fails here as it does there (batch 180: the laptop's C:\tmp hid two). Left out: test_smoke.py, which asks the
# installed wheel's metadata (nothing is installed here). Run from the repository's root; exit status 0 when all pass.
set -eu
[ $# -ge 2 ] || { echo "usage: ci_tests.sh <dir> <ssh host> [pytest arguments...]" >&2; exit 2; }
DIR=$(cd "$1" && pwd); HOST=$2; shift 2
B=$(mktemp -d); trap 'rm -rf -- "$B"' EXIT; mkdir "$B/new"
git archive HEAD | tar -x -C "$B/new"
cp "${CARGO_TARGET_DIR:-$DIR/target}/x86_64-pc-windows-gnu/release/_core.dll" "$B/new/python/larmorx/_core.pyd"
PACKAGES=$(python3 - "$B/new/pyproject.toml" <<'PY'
import re, sys
t = open(sys.argv[1], encoding="utf-8").read()
group = re.search(r"^test = \[(.*?)^\]|^test = \[([^\n]*)\]", t[t.index("[dependency-groups]"):], re.S | re.M)
own = re.search(r"^dependencies = \[(.*?)\]", t, re.S | re.M)
names = re.findall(r'"([^"]+)"', (group[1] or group[2]) + (own[1] if own else ""))
print(" ".join(f'"{n}"' for n in [*names, "pytest-xdist"]))
PY
)
{
  echo '@echo off'
  echo 'cd /d %TEMP%\larmorx-ci'
  echo 'set UV_CACHE_DIR=%CD%\uvcache'
  echo 'uv venv -q --python 3.12 venv'
  echo "uv pip install -q --python venv\\Scripts\\python.exe $PACKAGES"
  echo 'mkdir temporary'
  echo 'mkdir a\larmorx'
  echo 'move new a\larmorx\larmorx > nul'
  echo 'set HERE=%CD%'
  echo 'set TMP=%CD%\temporary'
  echo 'set TEMP=%TMP%'
  echo 'set DRIVE='
  echo 'for %%L in (V U T S R Q P) do if not exist %%L:\ if not defined DRIVE set DRIVE=%%L:'
  echo 'subst %DRIVE% "%HERE%"'
  echo 'cd /d %DRIVE%\a\larmorx\larmorx'
  echo 'set PYTHONPATH=%CD%\python'
  echo "%HERE%\\venv\\Scripts\\python.exe -m pytest -q -p no:cacheprovider -n 6 --ignore=tests/python/test_smoke.py $*"
  echo 'echo EXIT %ERRORLEVEL%'
  echo 'cd /d "%HERE%"'
  echo 'subst %DRIVE% /d'
} | sed 's/$/\r/' > "$B/run.cmd"
( cd "$B" && python3 -c "import shutil; shutil.make_archive('bundle', 'zip', '.', 'new')" )
ssh -o BatchMode=yes "$HOST" 'if exist %TEMP%\larmorx-ci rmdir /s /q %TEMP%\larmorx-ci'
ssh -o BatchMode=yes "$HOST" 'mkdir %TEMP%\larmorx-ci'
scp -q -o BatchMode=yes "$B/bundle.zip" "$B/run.cmd" "$HOST:AppData/Local/Temp/larmorx-ci/"
ssh -o BatchMode=yes "$HOST" 'cd /d %TEMP%\larmorx-ci && tar -xf bundle.zip && run.cmd' | tr -d '\r' > "$B/out" || true
grep -aE '^FAILED|^ERROR|[0-9]+ (passed|failed)|expected, .* found|^EXIT|^error' "$B/out" | cut -c1-300 || tail -n 5 "$B/out"
ssh -o BatchMode=yes "$HOST" 'rmdir /s /q %TEMP%\larmorx-ci' || true
grep -q '^EXIT 0' "$B/out"
