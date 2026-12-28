#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The golden tests on a Linux without /tmp (README.md), as GitHub's Windows machines have none.
# golden.sh <python> <scratch folder outside /tmp> [pytest's arguments, e.g. -k mri_segstats]
# Run from the root of a checkout whose python/larmorx holds its compiled extension.
set -eu
[ $# -ge 2 ] || { echo "usage: golden.sh <python> <scratch folder> [pytest's arguments]" >&2; exit 2; }
PY=$1
mkdir -p "$2/t"
S=$(cd "$2" && pwd)
shift 2
case $S/ in /tmp/*) echo "the scratch folder must not be below /tmp" >&2; exit 2 ;; esac
command -v bwrap > /dev/null || { echo "bubblewrap (bwrap) is needed" >&2; exit 2; }
exec bwrap --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --symlink usr/sbin /sbin --ro-bind /etc /etc --proc /proc --dev /dev --bind /home /home \
  --die-with-parent --setenv TMPDIR "$S/t" --setenv PYTHONPATH "$PWD/python" --unsetenv FSLDIR --chdir "$PWD" \
  "$PY" -m pytest -q -p no:cacheprovider --basetemp "$S/t/pytest" tests/golden "$@"
