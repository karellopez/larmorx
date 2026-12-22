#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# build_unit.sh [<workspace>]: FreeSurfer 8.2.0's mri_watershed (the pinned tag's
# mri_watershed/mri_watershed.cpp, patched: its main renamed ws_orig_main and MRIstripSkull's call
# of Watershed replaced by ws_unit_hook, declared before MRIstripSkull's prototype; an input that is
# not conformed taken as it is when WS_NOCONFORM is set) with this
# folder's harness ws_unit.cpp, built against the unit oracle as
# validation/probes/fs-topo-fixer/build_unit.sh builds its harness (Ubuntu's gcc-8 8.4.0, the harness
# flags without -Werror, the official build's utils and packages, ITK 4.13.2's VNL). The help header
# is made with xxd -i, as the official build's add_help does.
# Output: <workspace>/oracles/freesurfer-8.2.0-probes/fs-watershed/ws_unit and ws_unit_own (below)
# with a BUILD_INFO.txt.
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
grep -c '^  if (mriConformed(mri_with_skull) == 0)$' "$src" | grep -qx 1
awk 'BEGIN{d=0}
  /^MRI \*MRIstripSkull\(MRI \*mri_with_skull,$/ && !d {print "static int ws_unit_hook(STRIP_PARMS *parms, MRI_variables *MRI_var);"; d=1}
  {print}' "$src" |
  sed -e 's/^int main(int argc, char \*argv\[\])$/int ws_orig_main(int argc, char *argv[])/' \
      -e 's/^  if (Watershed(parms,MRI_var)==-1)$/  if (ws_unit_hook(parms,MRI_var)==-1)/' \
      -e 's/^  if (mriConformed(mri_with_skull) == 0)$/  if (!getenv("WS_NOCONFORM") \&\& mriConformed(mri_with_skull) == 0)/' \
      > "$out/src/mri_watershed.patched.cpp.0"
# the template deformation's stages: a call of ws_unit_surf after each step of Template_Deformation
# (each line unique by its text and indentation there)
stage() {  # <stage> <the whole line>
  grep -cFx -- "$2" "$out/src/mri_watershed.patched.cpp.0" | grep -qx 1 || { echo "no single line: $2" >&2; exit 1; }
  awk -v l="$2" -v s="$1" '{print} $0 == l {print "    ws_unit_surf(\"" s "\", parms, MRI_var);"}' \
    "$out/src/mri_watershed.patched.cpp.0" > "$out/src/mri_watershed.patched.cpp.1"
  mv "$out/src/mri_watershed.patched.cpp.1" "$out/src/mri_watershed.patched.cpp.0"
}
stage fit1 "  FitShape(MRI_var, parms, 5, 150, calcForce1);"
stage local "    local_params(parms,MRI_var);"
stage shrink "    shrinkstep(MRI_var);"
stage valid "    MRI_var->validation=ValidationSurfaceShape(MRI_var);"
stage localval "    MRISComputeLocalValues(MRI_var);"
stage fine "    MRISFineSegmentation(MRI_var);"
stage dark "    MRISgoToClosestDarkestPoint(MRI_var);"
awk 'BEGIN{d=0}
  /^    \/\*Compute local intensity values\*\/$/ {print "    ws_unit_surf(\"scaled\", parms, MRI_var);"; d++}
  /^void Template_Deformation\(STRIP_PARMS \*parms,MRI_variables \*MRI_var\)$/ {print "static void ws_unit_surf(const char *stage, STRIP_PARMS *parms, MRI_variables *v);"}
  {print} END{exit d != 1}' "$out/src/mri_watershed.patched.cpp.0" |
  sed -e 's/^    MRI_var->atlas=parms->atlas;$/&\n    ws_unit_surf("fit2", parms, MRI_var);/' > "$out/src/mri_watershed.patched.cpp"
grep -c 'ws_unit_surf("' "$out/src/mri_watershed.patched.cpp" | grep -qx 9
# the variant ws_unit_own: SphereAverageVals reads the sphere's own values (FS-1664 corrected), for
# what FreeSurfer's program never reaches (the shape refused, -atlas's correction)
own='        VERTEX const \* const vn = &sphere->mris->vertices\[vt->v\[vnb\]\];'
grep -c "^$own" "$out/src/mri_watershed.patched.cpp" | grep -qx 1
mkdir -p "$out/src/own"
sed -e "s|^$own|        auto const * const vn = \&sphere->vertices[vt->v[vnb]];|" \
  "$out/src/mri_watershed.patched.cpp" > "$out/src/own/mri_watershed.patched.cpp"
rm -f "$out/src/mri_watershed.patched.cpp.0"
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
for v in ws_unit ws_unit_own; do
  inc=(); [ $v = ws_unit_own ] && inc=(-I"$out/src/own")
  "$gcc" "${inc[@]}" "${flags[@]}" -c "$here/ws_unit.cpp" -o "$out/$v.o"
  "$gcc" -fopenmp -fdata-sections -ffunction-sections -Wl,--gc-sections -O3 "$out/$v.o" \
    -o "$out/$v" "${libs[@]}" /usr/lib/x86_64-linux-gnu/libz.so -lm \
    "$ws/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
    /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
done
sha256sum "$out/ws_unit" "$out/ws_unit_own" "$here/ws_unit.cpp" "$src" \
  "$out/src/mri_watershed.patched.cpp" "$out/src/own/mri_watershed.patched.cpp" > "$out/BUILD_INFO.txt"
"$gcc" --version | head -1 >> "$out/BUILD_INFO.txt"
echo "built $out/ws_unit and ws_unit_own"
