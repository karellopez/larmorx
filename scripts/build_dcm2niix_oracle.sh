#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Build dcm2niix v1.0.20241211 (the version inside FreeSurfer 8.2.0) from its own release as an
# oracle, and the harness that prints what its header reader finds.
#
# - <out>/bin/dcm2niix: the whole program with the options FreeSurfer 8.2.0's build has (no JPEG
#   2000, no JPEG-LS, miniz's deflate, JNIfTI), CMake's release flags;
# - <out>/bin/header_dump, header_dump_fs: the reader's structures field by field
#   (validation/investigations/dcm2niix/make_header_dump.py), as the program and as FreeSurfer
#   (-DUSING_DCM2NIIXFSWRAPPER) compile it; with --image 1 also the NIfTI header and the voxels of each
#   file. FreeSurfer also sets -DUSING_MGH_NIFTI_IO: the matrix and byte-swap functions come from its
#   own nifticlib, compiled as C, whose norms are sums of doubles; the _fs builds link it where
#   FreeSurfer 8.2.0's unit oracle exists;
# - <out>/bin/header_dump_pattern, header_dump_fs_pattern: the same with every uninitialised local
#   variable filled with a pattern (the two above: with zeros), to find values never set;
# - <out>/bin/header_dump_fs82, where FreeSurfer 8.2.0's unit oracle exists: the harness on
#   FreeSurfer's own library (its copy of the source, its compiler GCC 8.4.0).
#
# - <out>/bin/series_dump_fs, series_dump_fs_pattern, series_dump_fs82: what FreeSurfer gets for a whole
#   series (validation/investigations/dcm2niix/series_dump.cpp), from the release built as FreeSurfer
#   builds it, and from FreeSurfer's own library.
#
# The compiler is the ANTs oracle's (conda-forge GCC 14.3, oracles/toolchains/gcc-14.3).
#
# Usage: scripts/build_dcm2niix_oracle.sh [--source <dir>] [--toolchain <dir>] [--out <dir>]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WS="${LARMORX_WORKSPACE:-$(cd "$HERE/../.." && pwd)}"
SRC="$WS/tags/dcm2niix-v1.0.20241211"
TOOLS="$WS/oracles/toolchains/gcc-14.3"
OUT="$WS/oracles/dcm2niix-1.0.20241211"
PYTHON="${PYTHON:-$WS/.venv/bin/python}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --source) SRC="$2"; shift 2 ;;
    --toolchain) TOOLS="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
CXX="$(ls "$TOOLS"/bin/*-g++ | head -1)"
C="$SRC/console"
[[ -f "$C/nii_dicom.cpp" ]] || { echo "dcm2niix's source not found at $SRC" >&2; exit 1; }
mkdir -p "$OUT/bin" "$OUT/build"

FLAGS=(-O3 -DNDEBUG -msse2 -mfpmath=sse -w -static-libstdc++ -static-libgcc)
OPTIONS=(-DmyDisableOpenJPEG -DmyEnableJNIFTI)
FS=(-DUSING_DCM2NIIXFSWRAPPER)
ALL=(main_console.cpp nii_dicom.cpp jpg_0XC3.cpp ujpeg.cpp nifti1_io_core.cpp nii_foreign.cpp nii_ortho.cpp nii_dicom_batch.cpp cJSON.cpp base64.cpp)
READER=(nii_dicom.cpp jpg_0XC3.cpp ujpeg.cpp nifti1_io_core.cpp)

( cd "$C" && "$CXX" "${FLAGS[@]}" "${OPTIONS[@]}" "${ALL[@]}" -o "$OUT/bin/dcm2niix" )
"$PYTHON" -P "$HERE/../validation/investigations/dcm2niix/make_header_dump.py" "$C/nii_dicom.h" "$OUT/build/header_dump.cpp"
UNIT="$WS/oracles/freesurfer-8.2.0-unit"
LIB="$UNIT/build/fs/packages"
AFTER=()
[[ -f "$LIB/nifti/libnifti.a" ]] && FS+=(-DUSING_MGH_NIFTI_IO)
dump() { # <name> <option ...>
  local name="$1"; shift
  ( cd "$C" && "$CXX" "${FLAGS[@]}" "${OPTIONS[@]}" "$@" -I. "$OUT/build/header_dump.cpp" "${READER[@]}" "${AFTER[@]}" -o "$OUT/bin/$name" )
}
dump header_dump -ftrivial-auto-var-init=zero
dump header_dump_pattern -ftrivial-auto-var-init=pattern
[[ -f "$LIB/nifti/libnifti.a" ]] && AFTER=("$LIB/nifti/libnifti.a" "$("$UNIT/toolchain/bin/g++" -print-file-name=libz.so)")
dump header_dump_fs -ftrivial-auto-var-init=zero "${FS[@]}"
dump header_dump_fs_pattern -ftrivial-auto-var-init=pattern "${FS[@]}"
HARNESS="$(cd "$HERE/../validation/investigations/dcm2niix" && pwd)/series_dump.cpp"
series() { # <name> <option ...>
  local name="$1"; shift
  ( cd "$C" && "$CXX" "${FLAGS[@]}" "${OPTIONS[@]}" "$@" "${FS[@]}" -I. "$HARNESS" dcm2niix_fswrapper.cpp "${ALL[@]:1}" "${AFTER[@]}" -o "$OUT/bin/$name" )
}
series series_dump_fs -ftrivial-auto-var-init=zero
series series_dump_fs_pattern -ftrivial-auto-var-init=pattern
if [[ -f "$LIB/dcm2niix/libdcm2niixfs.a" ]]; then
  "$UNIT/toolchain/bin/g++" -O2 -w "${OPTIONS[@]}" "${FS[@]}" -DFREESURFER_COPY -I"$WS/tags/freesurfer-8.2.0/packages/dcm2niix" \
    "$HARNESS" "$LIB/dcm2niix/libdcm2niixfs.a" "$LIB/nifti/libnifti.a" -lz -o "$OUT/bin/series_dump_fs82"
  "$UNIT/toolchain/bin/g++" -O2 -w "${OPTIONS[@]}" "${FS[@]}" -I"$C" \
    "$OUT/build/header_dump.cpp" "$LIB/dcm2niix/libdcm2niixfs.a" "$LIB/nifti/libnifti.a" -lz \
    -o "$OUT/bin/header_dump_fs82"
fi

{
  echo "dcm2niix v1.0.20241211 (github.com/rordenlab/dcm2niix, tag v1.0.20241211), built $(date -Iseconds)"
  echo "archive sha256: $(sha256sum "$SRC-download"/*.tar.gz 2>/dev/null | cut -d' ' -f1)"
  echo "compiler: $("$CXX" --version | head -1)"
  echo "flags: ${FLAGS[*]} ${OPTIONS[*]}"
  echo "FreeSurfer's flags for header_dump_fs*: ${FS[*]}"
  echo "script: scripts/build_dcm2niix_oracle.sh at $(git -C "$HERE" rev-parse HEAD 2>/dev/null || echo unknown)"
  ( cd "$OUT/bin" && sha256sum dcm2niix header_dump* series_dump* )
} > "$OUT/BUILD_INFO.txt"
cat "$OUT/BUILD_INFO.txt"
