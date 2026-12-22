#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds FreeSurfer 8.2.0's mris_fix_topology with -mappings' two mistakes corrected (FS-1579):
# mrisFindOptimalDefectMapping writes the temporary surface's neighbour and face lists into the
# source surface (v_dstt taken from mris_src), then the neighbours' distances into lists the
# temporary surface never has (a null pointer: the official program always ends there). The copy of
# utils/mrisurf_defect.cpp takes v_dstt from mris_dst and leaves the four distance lines out
# (nothing reads them); every other line and program file is FreeSurfer's, compiled with the unit
# oracle's own commands (build.sh; the unit oracle must be built first) and linked before its
# library. The corrected program is what larmorx's -mappings is compared with (mappings.py); a
# check without -mappings shows that the build gives the official program's results.
# Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-fix-topology/mris_fix_topology_mappings,
# its sources beside it and BUILD_INFO-mappings.txt.
#
#   validation/probes/fs-fix-topology/build_mappings.sh [<workspace>]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=${1:-$(cd "$here/../../../.." && pwd)}
case "$ws/" in */.claude/worktrees/*) ws=${ws%%/larmorx/.claude/worktrees*} ;; esac
unit=$ws/oracles/freesurfer-8.2.0-unit
b=$unit/build/fs
s=$unit/src/fs-shadow
tag=$ws/tags/freesurfer-8.2.0
itk=$unit/itk-4.13.2
gcc=$unit/toolchain/bin/g++
out=$ws/oracles/freesurfer-8.2.0-probes/fs-fix-topology
src=$out/mappings-src
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$src"
python3 -I - "$s/utils/mrisurf_defect.cpp" "$src/mrisurf_defect.cpp" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8", errors="surrogateescape").read()
fix = [
    ("VERTEX_TOPOLOGY       * const v_dstt = &mris_src->vertices_topology[vno_dst];",
     "VERTEX_TOPOLOGY       * const v_dstt = &mris_dst->vertices_topology[vno_dst];"),
    ("          v_dst->dist[i] = v_src->dist[m];\n", ""),
    ("          v_dst->dist_orig[i] = v_src->dist_orig[m];\n", ""),
    ("        v_dst->dist[m] = v_src->dist[m];\n", ""),
    ("        v_dst->dist_orig[m] = v_src->dist_orig[m];\n", ""),
]
for old, new in fix:
    if text.count(old) != 1:
        raise SystemExit(f"{text.count(old)} times in the source: {old!r}")
    text = text.replace(old, new)
open(sys.argv[2], "w", encoding="utf-8", errors="surrogateescape").write(text)
PY
(cd "$tag/mris_fix_topology" && xxd -i mris_fix_topology.help.xml "$src/mris_fix_topology.help.xml.h")
compile() { # <the unit oracle's file whose command is taken> <source> <object> <include folders...>
  local like=$1 from=$2 to=$3
  shift 3
  mapfile -d '' cmd < <(python3 -I - "$b/compile_commands.json" "$like" "$from" "$to" "$@" <<'PY'
import json, shlex, sys
cc, like, src, obj, *inc = sys.argv[1:]
cmd = next(e["command"] for e in json.load(open(cc)) if e["file"].endswith(like))
a = shlex.split(cmd)
o = a.index("-o")
del a[o:o + 2]
c = a.index("-c")
del a[c:c + 2]
shadow = next(x for x in a if x.startswith("-fmacro-prefix-map="))
a += [shadow.replace(shadow.split("=")[1], src.rsplit("/", 1)[0]) + "/utils"] if like.endswith("defect.cpp") else []
a += ["-I" + i for i in inc] + ["-o", obj, "-c", src]
sys.stdout.write("\0".join(a) + "\0")
PY
)
  (cd "$b" && "${cmd[@]}")
}
compile /utils/mrisurf_defect.cpp "$src/mrisurf_defect.cpp" "$src/mrisurf_defect.o" "$s/utils"
compile /mri_normalize/mri_normalize.cpp "$tag/mris_fix_topology/mris_fix_topology.cpp" \
  "$src/mris_fix_topology.o" "$src"
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
exe=$out/mris_fix_topology_mappings
"$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$src/mris_fix_topology.o" \
  "$src/mrisurf_defect.o" -o "$exe" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
  "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
(cd "$out" && sha256sum mris_fix_topology_mappings mappings-src/mrisurf_defect.cpp) > "$out/BUILD_INFO-mappings.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO-mappings.txt"
echo "built $exe"
