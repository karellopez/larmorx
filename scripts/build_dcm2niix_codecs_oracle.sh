#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Build dcm2niix v1.0.20241211 with the two decoders its own releases have and FreeSurfer 8.2.0's
# build has not: JPEG 2000 (OpenJPEG) and JPEG-LS (CharLS, inside dcm2niix's own source).
#
# - <out>/bin/dcm2niix: the program, otherwise as scripts/build_dcm2niix_oracle.sh builds it;
# - <out>/bin/encode: pictures as JPEG 2000 and JPEG-LS codestreams, by the same two libraries
#   (validation/investigations/dcm2niix/encode.cpp), for made files (made_codecs.py).
#
# OpenJPEG is version 2.3.0 as ITK 5.4.5 carries it within GDCM (dcm2niix's release fetches a fork of
# 2.1; the standard fixes the lossless mode, and both versions round the lossy one alike).
#
# Usage: scripts/build_dcm2niix_codecs_oracle.sh [--source <dir>] [--toolchain <dir>] [--out <dir>]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WS="${LARMORX_WORKSPACE:-$(cd "$HERE/../.." && pwd)}"
SRC="$WS/tags/dcm2niix-v1.0.20241211"
OPJ="$WS/tags/ITK-v5.4.5/Modules/ThirdParty/GDCM/src/gdcm/Utilities/gdcmopenjpeg/src/lib/openjp2"
TOOLS="$WS/oracles/toolchains/gcc-14.3"
OUT="$WS/oracles/dcm2niix-1.0.20241211-codecs"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --source) SRC="$2"; shift 2 ;;
    --toolchain) TOOLS="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
CXX="$(ls "$TOOLS"/bin/*-g++ | head -1)"
CC="$(ls "$TOOLS"/bin/*-gcc | head -1)"
C="$SRC/console"
[[ -f "$C/charls/jpegls.cpp" && -f "$OPJ/j2k.c" ]] || { echo "sources not found: $C, $OPJ" >&2; exit 1; }
mkdir -p "$OUT/bin" "$OUT/build/opj"

cat > "$OUT/build/opj/opj_config.h" <<'EOF'
#define OPJ_HAVE_STDINT_H 1
#define OPJ_VERSION_MAJOR 2
#define OPJ_VERSION_MINOR 3
#define OPJ_VERSION_BUILD 0
EOF
cat > "$OUT/build/opj/opj_config_private.h" <<'EOF'
#define OPJ_HAVE_INTTYPES_H 1
#define OPJ_PACKAGE_VERSION "2.3.0"
#define _FILE_OFFSET_BITS 64
#define OPJ_HAVE_FSEEKO 1
#define OPJ_HAVE_MALLOC_H
#define OPJ_HAVE_POSIX_MEMALIGN
#define _POSIX_C_SOURCE 200112L
EOF
: > "$OUT/build/opj/openjpeg_mangle.h"

FLAGS=(-O3 -DNDEBUG -msse2 -mfpmath=sse -w)
LINK=(-static-libstdc++ -static-libgcc)
CODECS=(charls/jpegls.cpp charls/jpegmarkersegment.cpp charls/interface.cpp charls/jpegstreamwriter.cpp charls/jpegstreamreader.cpp)
ALL=(main_console.cpp nii_dicom.cpp jpg_0XC3.cpp ujpeg.cpp nifti1_io_core.cpp nii_foreign.cpp nii_ortho.cpp nii_dicom_batch.cpp cJSON.cpp base64.cpp)
OBJECTS=()
for f in bio cio dwt event function_list image invert j2k jp2 mct mqc openjpeg opj_clock opj_malloc pi sparse_array t1 t2 tcd tgt thread; do
  "$CC" "${FLAGS[@]}" -DOPJ_STATIC -DMUTEX_pthread -I"$OUT/build/opj" -I"$OPJ" -c "$OPJ/$f.c" -o "$OUT/build/opj/$f.o"
  OBJECTS+=("$OUT/build/opj/$f.o")
done
INCLUDE=(-DOPJ_STATIC -DmyEnableJNIFTI -DmyEnableJPEGLS -I"$OUT/build/opj" -I"$OPJ" -I.)
( cd "$C" && "$CXX" -std=c++14 "${FLAGS[@]}" "${LINK[@]}" "${INCLUDE[@]}" "${ALL[@]}" "${CODECS[@]}" "${OBJECTS[@]}" -lpthread -o "$OUT/bin/dcm2niix" )
ENCODE="$(cd "$HERE/../validation/investigations/dcm2niix" && pwd)/encode.cpp"
( cd "$C" && "$CXX" -std=c++14 "${FLAGS[@]}" "${LINK[@]}" "${INCLUDE[@]}" "$ENCODE" "${CODECS[@]}" "${OBJECTS[@]}" -lpthread -o "$OUT/bin/encode" )

{
  echo "dcm2niix v1.0.20241211 (github.com/rordenlab/dcm2niix, tag v1.0.20241211) with OpenJPEG 2.3.0 (ITK 5.4.5's, in GDCM) and CharLS (its own copy), built $(date -Iseconds)"
  echo "compiler: $("$CXX" --version | head -1)"
  echo "flags: -std=c++14 ${FLAGS[*]} ${LINK[*]} -DmyEnableJNIFTI -DmyEnableJPEGLS"
  echo "script: scripts/build_dcm2niix_codecs_oracle.sh at $(git -C "$HERE" rev-parse HEAD 2>/dev/null || echo unknown)"
  ( cd "$OUT/bin" && sha256sum dcm2niix encode )
} > "$OUT/BUILD_INFO.txt"
cat "$OUT/BUILD_INFO.txt"
