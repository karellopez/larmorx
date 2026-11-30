#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_symbols.sh [<workspace>] <folder>/<file>.cpp...: FreeSurfer 8.2.0's programs from the pinned tag
# (`<workspace>/tags/freesurfer-8.2.0/<folder>/<file>.cpp`) built against the unit oracle as
# validation/probes/fs-normalize/build.sh builds its probe (Ubuntu's gcc-8 8.4.0, the unit oracle's harness
# flags without -Werror, the official build's utils and packages, ITK 4.13.2's VNL), with their function
# names kept (not stripped), for a sampling profile of FreeSurfer's own code (sample.sh): the official
# binaries are stripped. Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-speed/<file> with a
# BUILD_INFO.txt. A speed tool: the outputs' identity is the official programs' (compare a run of each).
#
#   validation/probes/fs-speed/build_symbols.sh <workspace> mri_segment/mri_segment.cpp mri_convert/mri_make_uchar.cpp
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
out=$ws/oracles/freesurfer-8.2.0-probes/fs-speed
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$out"
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
built=()
for src in "$@"; do
  dir=$(dirname "$src"); name=$(basename "$src" .cpp)
  # the help text's header, as FreeSurfer's build makes it (`xxd -i`)
  mkdir -p "$out/gen"
  if [ -f "$tag/$dir/$name.help.xml" ]; then
    (cd "$tag/$dir" && xxd -i "$name.help.xml") > "$out/gen/$name.help.xml.h"
  fi
  flags=(-DHAVE_OPENGL -DHAVE_OPENMP -DHAVE_ZLIB -DITK_USE_SYSTEM_ZLIB -DLinux -DUSING_DCM2NIIXFSWRAPPER
    -DUSING_MGH_NIFTI_IO -I"$tag/$dir" -I"$out/gen" -I"$b/$dir" -I"$s/include" -I"$b/include" -I"$s/packages/minc"
    -I"$s/packages/netcdf" -I"$s/packages/nifti" -isystem "$itk/include/ITK-4.13" -fopenmp -fno-builtin -Wall
    -Wextra -Wno-cpp -Wno-restrict -Wno-format-overflow -Wno-sign-compare -Wno-unused-result
    -Wno-unused-parameter -Wno-bool-compare -Wno-unused-but-set-variable -fPIC -fdata-sections
    -ffunction-sections -O3 -DNDEBUG -std=c++11)
  "$gcc" "${flags[@]}" -c "$tag/$src" -o "$out/$name.o"
  "$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/$name.o" -o "$out/$name" \
    "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
    "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
    /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
  echo "built $out/$name"
  built+=("$out/$name" "$tag/$src")
done
sha256sum "${built[@]}" > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
