#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Every Rust test program of a workspace on a Linux without /tmp (README.md).
# run.sh <workspace folder> <scratch folder outside /tmp> [jobs] [cargo test's arguments, e.g. -p larmorx-freesurfer-cortex]
set -u
[ $# -ge 2 ] || { echo "usage: run.sh <workspace folder> <scratch folder> [jobs] [cargo test's arguments]" >&2; exit 2; }
HERE=$(cd "$(dirname "$0")" && pwd)
WS=$(cd "$1" && pwd)
mkdir -p "$2"
export S
S=$(cd "$2" && pwd)
JOBS=${3:-4}
shift $(($# > 3 ? 3 : $#))
case $S/ in /tmp/*) echo "the scratch folder must not be below /tmp" >&2; exit 2 ;; esac
command -v bwrap > /dev/null || { echo "bubblewrap (bwrap) is needed" >&2; exit 2; }

# A program with the system's folders, /home and no /tmp; its own temporary folder in TMPDIR.
notmp() {
  local t=$1 c=$2
  shift 2
  bwrap --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
    --symlink usr/sbin /sbin --ro-bind /etc /etc --proc /proc --dev /dev --bind /home /home \
    --die-with-parent --setenv TMPDIR "$t" --chdir "$c" "$@"
}
one() {
  local t
  t=$S/t/$(basename "$1")
  mkdir -p "$t"
  timeout 1500 bash -c 'notmp "$@"' _ "$t" "$2" "$1" --test-threads 1 > "$S/out.$(basename "$1")" 2>&1
  echo "$? $(basename "$1")" >> "$S/status.txt"
}
export -f notmp one

# (the check itself: no /tmp, and a file can be made in TMPDIR)
mkdir -p "$S/t"
[ "$(notmp "$S/t" / bash -c 'test -e /tmp || { f=$(mktemp) && rm "$f" && echo good; }')" = good ] \
  || { echo "the box without /tmp does not work here" >&2; exit 2; }

rm -f -- "$S/status.txt" "$S"/out.*
cd "$WS" || exit 2
cargo test "${@:---workspace}" --locked --no-run --message-format=json 2> "$S/build.log" | python3 -c '
import json, sys
for line in sys.stdin:
    d = json.loads(line) if line.startswith("{") else {}
    if d.get("reason") == "compiler-artifact" and d.get("executable") and d["profile"]["test"]:
        print(d["executable"], d["manifest_path"].rsplit("/", 1)[0])
' > "$S/programs.txt"
[ -s "$S/programs.txt" ] || { echo "nothing was built: $S/build.log" >&2; exit 2; }
xargs -a "$S/programs.txt" -L 1 -P "$JOBS" bash -c 'one "$0" "$1"'
awk '/^test result:/{p += $4; f += $6} END{print p + 0, "passed,", f + 0, "failed"}' "$S"/out.*
grep -v '^0 ' "$S/status.txt" | sed 's/^[0-9]* //; s/-[0-9a-f]*$//' | sort -u > "$S/failed.txt"
new=$(grep -vxFf <(sed 's/ .*//; /^#/d; /^$/d' "$HERE/known.txt") "$S/failed.txt")
echo "test programs: $(wc -l < "$S/status.txt"); failed: $(wc -l < "$S/failed.txt"); not in known.txt: ${new:-none}"
[ -z "$new" ]
