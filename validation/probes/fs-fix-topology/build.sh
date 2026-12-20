#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds fsfixtopo (fsfixtopo.cpp, which includes FreeSurfer 8.2.0's utils/mrisurf_defect.cpp)
# against FreeSurfer 8.2.0's unit oracle: mrisurf_defect.cpp's own compile command from the unit
# oracle's build (compile_commands.json: Ubuntu's gcc-8 8.4.0, the same flags, definitions and
# prefix map; -Werror dropped for the probe's own lines), the source replaced by fsfixtopo.cpp and
# the file's folder added to the include path; linked with the unit oracle's libraries as the
# official programs are (fs-surfio's build.sh). The unit oracle must be built first
# (validation/investigations/freesurfer-unit-oracle, build.py all). Output:
# <workspace>/oracles/freesurfer-8.2.0-probes/fs-fix-topology/fsfixtopo and BUILD_INFO.txt.
#
#   validation/probes/fs-fix-topology/build.sh [<workspace>]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=${1:-$(cd "$here/../../../.." && pwd)}
case "$ws/" in */.claude/worktrees/*) ws=${ws%%/larmorx/.claude/worktrees*} ;; esac
unit=$ws/oracles/freesurfer-8.2.0-unit
b=$unit/build/fs
s=$unit/src/fs-shadow
itk=$unit/itk-4.13.2
gcc=$unit/toolchain/bin/g++
out=$ws/oracles/freesurfer-8.2.0-probes/fs-fix-topology
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$out"
mapfile -d '' cmd < <(python3 -I - "$b/compile_commands.json" "$here/fsfixtopo.cpp" \
  "$out/fsfixtopo.o" "$s/utils" <<'PY'
import json, shlex, sys
cc, src, obj, inc = sys.argv[1:]
cmd = next(e["command"] for e in json.load(open(cc)) if e["file"].endswith("/utils/mrisurf_defect.cpp"))
a = [x for x in shlex.split(cmd) if x != "-Werror"]
o = a.index("-o")
del a[o:o + 2]
c = a.index("-c")
del a[c:c + 2]
a += ["-I" + inc, "-o", obj, "-c", src]
sys.stdout.write("\0".join(a) + "\0")
PY
)
(cd "$b" && "${cmd[@]}")
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
"$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/fsfixtopo.o" \
  -o "$out/fsfixtopo" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
  "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
sha256sum "$out/fsfixtopo" "$here/fsfixtopo.cpp" > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
echo "built $out/fsfixtopo"
