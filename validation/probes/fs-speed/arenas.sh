#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# What the C library's allocator holds, arena by arena, each time a port calls one of the named functions: "system bytes" (what
# it took from the system) against "in use bytes" shows the holes long-lived lists leave (relay 82 of track D: findings
# freesurfer-mris-sphere.md §12). Needs gdb and a release build with its symbols. Run it in a memory box, in the call's own folder:
#   arenas.sh "<function> <function> ..." <stops> <larmorx-freesurfer> <arguments...>
# e.g. arenas.sh "larmorx_freesurfer_surf::sampdist::sample_distances larmorx_freesurfer_deform::trial::begin" 2 \
#        crates-freesurfer/target/release/larmorx-freesurfer --n-threads 4 freesurfer mris_sphere -threads 4 -seed 1234 lh.inflated out
set -euo pipefail
[ $# -ge 4 ] || { echo "usage: arenas.sh <functions> <stops> <program> <arguments...>" >&2; exit 2; }
functions=$1 stops=$2; shift 2
script=$(mktemp); trap 'rm -f "$script"' EXIT
{
  echo "set pagination off"
  for f in $functions; do echo "rbreak $f\$"; done
  echo "run"
  for _ in $(seq "$stops"); do printf 'call (void)malloc_stats()\ncontinue\n'; done
  printf 'kill\nquit\n'
} > "$script"
gdb -q -batch -x "$script" --args "$@" 2>&1 | grep -aE "hit Breakpoint|^Arena|system bytes|in use bytes|^Total|mmap" || true
