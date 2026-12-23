#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_unit.sh [<workspace>]: FreeSurfer 8.2.0's mris_topo_fixer classes (the pinned tag's
# mris_topo_fixer/{surface,fastloop,loop,face,vertex,segment,patchdisk,globals,mris_topology}.cpp)
# with this folder's harness topo_unit.cpp, built against the unit oracle as
# validation/probes/fs-speed/build_symbols.sh builds the official programs (Ubuntu's gcc-8 8.4.0,
# the harness flags without -Werror, the official build's utils and packages, ITK 4.13.2's VNL).
# Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-topo-fixer/topo_unit with a BUILD_INFO.txt.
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
out=$ws/oracles/freesurfer-8.2.0-probes/fs-topo-fixer
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$out"
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
dir=mris_topo_fixer
flags=(-DHAVE_OPENGL -DHAVE_OPENMP -DHAVE_ZLIB -DITK_USE_SYSTEM_ZLIB -DLinux -DUSING_DCM2NIIXFSWRAPPER
  -DUSING_MGH_NIFTI_IO -I"$tag/$dir" -I"$b/$dir" -I"$s/include" -I"$b/include" -I"$tag/utils" -I"$s/packages/minc"
  -I"$s/packages/netcdf" -I"$s/packages/nifti" -isystem "$itk/include/ITK-4.13" -fopenmp -fno-builtin -Wall
  -Wextra -Wno-cpp -Wno-restrict -Wno-format-overflow -Wno-sign-compare -Wno-unused-result
  -Wno-unused-parameter -Wno-bool-compare -Wno-unused-but-set-variable -fPIC -fdata-sections
  -ffunction-sections -O3 -DNDEBUG -std=c++11)
objs=()
for f in surface fastloop loop face vertex segment patchdisk globals mris_topology; do
  "$gcc" "${flags[@]}" -c "$tag/$dir/$f.cpp" -o "$out/$f.o"
  objs+=("$out/$f.o")
done
"$gcc" "${flags[@]}" -c "$here/topo_unit.cpp" -o "$out/topo_unit.o"
"$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/topo_unit.o" "${objs[@]}" \
  -o "$out/topo_unit" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
  "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
sha256sum "$out/topo_unit" "$here/topo_unit.cpp" "$tag/$dir"/*.cpp > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
echo "built $out/topo_unit"
