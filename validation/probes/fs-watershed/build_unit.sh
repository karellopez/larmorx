#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_unit.sh [<workspace>]: FreeSurfer 8.2.0's mri_watershed (the pinned tag's
# mri_watershed/mri_watershed.cpp, patched: its main renamed ws_orig_main and MRIstripSkull's call
# of Watershed replaced by ws_unit_hook, declared before MRIstripSkull's prototype) with this
# folder's harness ws_unit.cpp, built against the unit oracle as
# validation/probes/fs-topo-fixer/build_unit.sh builds its harness (Ubuntu's gcc-8 8.4.0, the harness
# flags without -Werror, the official build's utils and packages, ITK 4.13.2's VNL). The help header
# is made with xxd -i, as the official build's add_help does.
# Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-watershed/ws_unit with a BUILD_INFO.txt.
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
out=$ws/oracles/freesurfer-8.2.0-probes/fs-watershed
[ -x "$gcc" ] || { echo "no unit oracle toolchain at $unit (build.py all first)" >&2; exit 1; }
mkdir -p "$out/src"
src=$tag/mri_watershed/mri_watershed.cpp
(cd "$tag/mri_watershed" && xxd -i mri_watershed.help.xml) > "$out/src/mri_watershed.help.xml.h"
# the two changes, each checked to apply exactly once
grep -c '^int main(int argc, char \*argv\[\])$' "$src" | grep -qx 1
grep -c '^  if (Watershed(parms,MRI_var)==-1)$' "$src" | grep -qx 1
grep -c '^MRI \*MRIstripSkull(MRI \*mri_with_skull,$' "$src" | grep -qx 2
awk 'BEGIN{d=0}
  /^MRI \*MRIstripSkull\(MRI \*mri_with_skull,$/ && !d {print "static int ws_unit_hook(STRIP_PARMS *parms, MRI_variables *MRI_var);"; d=1}
  {print}' "$src" |
  sed -e 's/^int main(int argc, char \*argv\[\])$/int ws_orig_main(int argc, char *argv[])/' \
      -e 's/^  if (Watershed(parms,MRI_var)==-1)$/  if (ws_unit_hook(parms,MRI_var)==-1)/' \
      > "$out/src/mri_watershed.patched.cpp"
libs=("$b/utils/libutils.a")
for p in jpeg/libjpeg tiff/libtiff xml2/libxml2 minc/libminc netcdf/libnetcdf nrrdio/libnrrdio \
  dicom/libdicom cephes/libcephes nifti/libnifti dcm2niix/libdcm2niixfs gifti/libgifti expat/libexpat; do
  libs+=("$b/packages/$p.a")
done
for l in vnl_algo vnl v3p_netlib netlib vcl; do libs+=("$itk/lib/libitk$l-4.13.a"); done
flags=(-DHAVE_OPENGL -DHAVE_OPENMP -DHAVE_ZLIB -DITK_USE_SYSTEM_ZLIB -DLinux -DUSING_DCM2NIIXFSWRAPPER
  -DUSING_MGH_NIFTI_IO -I"$out/src" -I"$tag/mri_watershed" -I"$s/include" -I"$b/include"
  -I"$s/packages/minc" -I"$s/packages/netcdf" -I"$s/packages/nifti" -isystem "$itk/include/ITK-4.13"
  -fopenmp -fno-builtin -Wall -Wextra -Wno-cpp -Wno-restrict -Wno-format-overflow -Wno-sign-compare
  -Wno-unused-result -Wno-unused-parameter -Wno-bool-compare -Wno-unused-but-set-variable -fPIC
  -fdata-sections -ffunction-sections -O3 -DNDEBUG -std=c++11)
"$gcc" "${flags[@]}" -c "$here/ws_unit.cpp" -o "$out/ws_unit.o"
"$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/ws_unit.o" \
  -o "$out/ws_unit" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
  "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
sha256sum "$out/ws_unit" "$here/ws_unit.cpp" "$src" "$out/src/mri_watershed.patched.cpp" > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
echo "built $out/ws_unit"
