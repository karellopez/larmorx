#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# cpu.sh <probe> <candidate> <batch> [n]: the probe's and the candidate's CPU seconds (user + system, the probe's
# child processes included), the best of n runs each (5 by default), one thread each, in the batch's folder. On a
# loaded machine wall times move by a factor of two or more; CPU seconds move far less (relay 1 of the third
# FreeSurfer clean-room chain, 2026-12-22: a load of 120 on 32 threads). Run it inside a memory box.
P=$1; C=$2; b=$3; n=${4:-5}
for who in probe cand; do
  best=999
  for _ in $(seq "$n"); do
    if [ "$who" = probe ]; then
      t=$( { LC_ALL=C /usr/bin/time -f "%U %S" env -i PATH=/usr/bin:/bin LC_ALL=C OMP_NUM_THREADS=1 "$P" batch "$b" > /dev/null; } 2>&1 | tail -1)
    else
      t=$( { LC_ALL=C /usr/bin/time -f "%U %S" env -i PATH=/usr/bin:/bin LC_ALL=C LARMORX_UPSTREAM_DEFECTS=reproduce "$C" batch "$b" > /dev/null; } 2>&1 | tail -1)
    fi
    s=$(echo "$t" | LC_ALL=C awk '{print $1 + $2}')
    best=$(echo "if ($s < $best) $s else $best" | bc)
  done
  echo "$b $who cpu $best"
done
