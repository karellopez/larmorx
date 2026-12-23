#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_unit.sh [<workspace>]: this folder's harnesses, place_unit.cpp, which includes the pinned
# tag's mris_make_surfaces/mris_place_surface.cpp, and step_unit.cpp (the time step alone), built against the unit oracle as
# validation/probes/fs-topo-fixer/build_unit.sh builds its own (Ubuntu's gcc-8 8.4.0, the harness
# flags, the official build's utils and packages, ITK 4.13.2's VNL).
# Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-place-surface/{place_unit,step_unit} with a
# BUILD_INFO.txt.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
if [ $# -gt 0 ] && [ -d "$1/oracles" ]; then ws=$1; shift; fi
unit=$ws/oracles/freesurfer-8.2.0-unit
tag=$ws/tags/freesurfer-8.2.0
b=$unit/build/fs
s=$unit/src/fs-shadow
itk=$unit/itk-4.13.2
gcc=$unit/toolchain/bin/g++
out=$ws/oracles/freesurfer-8.2.0-probes/fs-place-surface
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$out/gen"
# mris_place_surface.help.xml.h, as FreeSurfer's cmake makes it (xxd -i in the source folder)
(cd "$tag/mris_make_surfaces" && xxd -i mris_place_surface.help.xml) > "$out/gen/mris_place_surface.help.xml.h"
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
dir=mris_make_surfaces
flags=(-DHAVE_OPENGL -DHAVE_OPENMP -DHAVE_ZLIB -DITK_USE_SYSTEM_ZLIB -DLinux -DUSING_DCM2NIIXFSWRAPPER
  -DUSING_MGH_NIFTI_IO -I"$out/gen" -I"$tag/$dir" -I"$tag/resurf/Code" -I"$s/include" -I"$b/include" -I"$tag/utils" -I"$s/packages/minc"
  -I"$s/packages/netcdf" -I"$s/packages/nifti" -I"$s/packages/json" -isystem "$itk/include/ITK-4.13" -fopenmp -fno-builtin
  -Wall -Wextra -Wno-cpp -Wno-restrict -Wno-format-overflow -Wno-sign-compare -Wno-unused-result
  -Wno-unused-parameter -Wno-bool-compare -Wno-unused-but-set-variable -Wno-unused-function -fPIC -fdata-sections
  -ffunction-sections -O3 -DNDEBUG -std=c++11)
for u in place_unit step_unit; do
  "$gcc" "${flags[@]}" -c "$here/$u.cpp" -o "$out/$u.o"
  "$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/$u.o" \
    -o "$out/$u" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
    "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
    /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
done
sha256sum "$out/place_unit" "$here/place_unit.cpp" "$out/step_unit" "$here/step_unit.cpp" "$tag/$dir/mris_place_surface.cpp" > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
echo "built $out/place_unit $out/step_unit"
