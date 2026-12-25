#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# python_tests.sh <dir> <ssh host> <test files...>: Python tests of the checkout on the Windows machine, with the
# extension cross-built by `cross_build.sh <dir> . build --locked --release -p larmorx-py`. They run from the drive
# letter P:, in a temporary folder whose name has a blank and a `~`, with uv's Python 3.12 and its packages in one
# folder of %TEMP% that is removed at the end. Run from the repository's root (2026-12-24, larmorprepx's anatomy:
# 22 tests passed).
set -eu
[ $# -ge 3 ] || { echo "usage: python_tests.sh <dir> <ssh host> <test files...>" >&2; exit 2; }
DIR=$(cd "$1" && pwd); HOST=$2; shift 2
B=$DIR/bundle; rm -rf "$B"; mkdir -p "$B/t" "$B/v"
cp -r python "$B/python"; cp -r validation/src "$B/v/src"
rm -f "$B"/python/larmorx/*.so
find "$B" -name __pycache__ -type d -prune -exec rm -r {} +
cp "$DIR/target/x86_64-pc-windows-gnu/release/_core.dll" "$B/python/larmorx/_core.pyd"
cp tests/python/conftest.py "$@" "$B/t/"
{
  echo '@echo off'
  echo 'cd /d %TEMP%\larmorx-python'
  echo 'set UV_CACHE_DIR=%CD%\uvcache'
  echo 'uv venv -q --python 3.12 venv'
  echo 'uv pip install -q --python venv\Scripts\python.exe numpy nibabel scipy pytest'
  echo 'mkdir "tmp ~1 x"'
  echo 'set TMP=%CD%\tmp ~1 x'
  echo 'set TEMP=%TMP%'
  echo 'subst P: "%CD%"'
  echo 'P:'
  echo 'set PYTHONPATH=P:\python;P:\v\src'
  echo 'venv\Scripts\python.exe -m pytest -q -p no:cacheprovider t'
  echo 'echo EXIT %ERRORLEVEL%'
  echo 'C:'
  echo 'subst P: /d'
} | sed 's/$/\r/' > "$B/run.cmd"
python3 -c "import shutil, sys; shutil.make_archive(sys.argv[1], 'zip', sys.argv[1])" "$B"
ssh -o BatchMode=yes "$HOST" 'mkdir %TEMP%\larmorx-python'
scp -q -o BatchMode=yes "$B.zip" "$HOST:AppData/Local/Temp/larmorx-python/bundle.zip"
ssh -o BatchMode=yes "$HOST" 'cd /d %TEMP%\larmorx-python && tar -xf bundle.zip && run.cmd'
ssh -o BatchMode=yes "$HOST" 'rmdir /s /q %TEMP%\larmorx-python'
rm -rf "$B" "$B.zip"
