#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# time_place.sh <larmorx-freesurfer> <run> <rounds> [<threads> ...]: recon-all's first white and pial
# placements of the run's left hemisphere (freesurfer-replay's rebuilt folders), FreeSurfer's program
# and the port in turn, the same thread count on both sides (1 4 8), <rounds> rounds; one line per run
# (program, step, threads, seconds, the processor's seconds, MiB), then the medians and whether every surface was the
# same. Run it in a memory box: scripts/orchestration/boxed.sh 12 ...
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
port=$(realpath "$1"); run=$2; rounds=$3; shift 3
[ $# -gt 0 ] || set -- 1 4 8
export FREESURFER_HOME=$ws/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 FS_DISABLE_LANG=1
export FS_LICENSE=${FS_LICENSE:-/usr/local/freesurfer/license.txt}
python=${PYTHON:-python}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
steps=$("$python" -m larmorx_validation freesurfer-replay steps "$run" | awk '$2=="mris_place_surface"{print $1}' | sed -n '1p;5p')
for s in $steps; do
  "$python" -m larmorx_validation freesurfer-replay rebuild "$run" "$s" "$tmp/$s" > "$tmp/$s.txt"
done
body() { "$python" - "$1" <<'P'
import hashlib, struct, sys
b = open(sys.argv[1], "rb").read(); i = b.index(b"\n\n") + 2
nv, nf = struct.unpack(">ii", b[i:i + 8]); print(hashlib.sha256(b[i:i + 8 + 12 * (nv + nf)]).hexdigest()[:16])
P
}
for ((r = 1; r <= rounds; r++)); do
  for t in "$@"; do
    for s in $steps; do
      dir=$(sed -n 's/^cd //p' "$tmp/$s.txt" | head -1)
      read -r -a args <<< "$(sed -n 's/^mris_place_surface //p' "$tmp/$s.txt" | head -1 | sed -E "s/--threads [0-9]+/--threads $t/")"
      for ((k = 0; k < ${#args[@]}; k++)); do [ "${args[$k]}" = --o ] && args[k + 1]=$tmp/out; done
      for who in FreeSurfer larmorx; do
        cmd=("$FREESURFER_HOME/bin/mris_place_surface")
        [ $who = larmorx ] && cmd=("$port" --n-threads "$t" --upstream-defects reproduce freesurfer mris_place_surface)
        (cd "$dir" && SUBJECTS_DIR=$(dirname "$(dirname "$dir")") OMP_NUM_THREADS=$t LC_ALL=C \
          /usr/bin/time -a -o "$tmp/times" -f "$who $s $t %e %U %M" "${cmd[@]}" "${args[@]}" > /dev/null 2>&1)
        echo "$(tail -1 "$tmp/times") $(body "$tmp/out") load $(cut -d' ' -f1 /proc/loadavg)" | tee -a "$tmp/all"
      done
    done
  done
done
"$python" - "$tmp/all" <<'P'
import statistics as st, sys
rows = [l.split() for l in open(sys.argv[1])]
for key in sorted({(r[1], int(r[2])) for r in rows}):
    v = {w: st.median(float(r[3]) for r in rows if r[0] == w and (r[1], int(r[2])) == key) for w in ("FreeSurfer", "larmorx")}
    print(f"step {key[0]}, {key[1]} threads: FreeSurfer {v['FreeSurfer']:.1f} s, larmorx {v['larmorx']:.1f} s, {v['FreeSurfer'] / v['larmorx']:.1f} times")
print("the same surfaces" if all(len({r[6] for r in rows if r[1] == s}) == 1 for s in {r[1] for r in rows}) else "DIFFERENT SURFACES")
P
