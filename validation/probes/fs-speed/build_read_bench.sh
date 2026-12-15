#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_read_bench.sh [<workspace>]: the surface read's stage bench (read_bench.cpp, relay 65 of track D) built
# against FreeSurfer 8.2.0's unit oracle as validation/probes/fs-surfio/build.sh builds fssurfio (Ubuntu's gcc-8
# 8.4.0, the unit oracle's harness flags without -Werror, the official build's utils and packages, ITK 4.13.2's
# VNL), linked with fs-surfio's io_statics.o (mrisurf_io.cpp with its own compile command: the triangle file's
# reader; build fs-surfio first). Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-speed/read_bench with
# its line in read_bench.BUILD_INFO.txt. A speed tool: the outputs' identity is fssurfio's and the official
# programs'.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
ws=$(cd "$here/../../../.." && pwd)
case "$here" in */larmorx/.claude/worktrees/*) ws=${here%%/larmorx/.claude/worktrees/*} ;; esac
if [ $# -gt 0 ] && [ -d "$1/oracles" ]; then ws=$1; shift; fi
unit=$ws/oracles/freesurfer-8.2.0-unit
b=$unit/build/fs
s=$unit/src/fs-shadow
itk=$unit/itk-4.13.2
gcc=$unit/toolchain/bin/g++
io=$ws/oracles/freesurfer-8.2.0-probes/fs-surfio/io_statics.o
out=$ws/oracles/freesurfer-8.2.0-probes/fs-speed
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
[ -f "$io" ] || { echo "no $io (validation/probes/fs-surfio/build.sh first)" >&2; exit 1; }
mkdir -p "$out"
flags=(-DHAVE_OPENGL -DHAVE_OPENMP -DHAVE_ZLIB -DITK_USE_SYSTEM_ZLIB -DLinux -DUSING_DCM2NIIXFSWRAPPER
  -DUSING_MGH_NIFTI_IO -I"$s/include" -I"$b/include" -I"$s/packages/minc" -I"$s/packages/netcdf"
  -I"$s/packages/nifti" -I"$s/packages/gifti" -isystem "$itk/include/ITK-4.13" -fopenmp -fno-builtin -Wall -Wextra
  -Wno-cpp -Wno-restrict -Wno-format-overflow -Wno-sign-compare -Wno-unused-result
  -Wno-unused-parameter -Wno-bool-compare -Wno-unused-but-set-variable -fPIC -fdata-sections
  -ffunction-sections -O3 -DNDEBUG -std=c++11)
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
"$gcc" "${flags[@]}" -c "$here/read_bench.cpp" -o "$out/read_bench.o"
"$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/read_bench.o" "$io" \
  -o "$out/read_bench" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
  "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
{ sha256sum "$out/read_bench" "$here/read_bench.cpp" "$io"; "$gcc" --version | head -1; } > "$out/read_bench.BUILD_INFO.txt"
echo "built $out/read_bench"
