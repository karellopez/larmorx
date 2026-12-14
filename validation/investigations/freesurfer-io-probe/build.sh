#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds fs_io_probe against the unit oracle's FreeSurfer 8.2.0 libraries (queue item 3.1-02:
# <workspace>/oracles/freesurfer-8.2.0-unit), with its compiler (Ubuntu's GCC 8.4.0) and
# FreeSurfer's flags. Usage: build.sh <workspace> <output-binary> [<source.cpp>, default fs_io_probe.cpp]
set -euo pipefail
W=${1:?workspace}
OUT=${2:?output binary}
U="$W/oracles/freesurfer-8.2.0-unit"
B="$U/build/fs"
S="$U/src/fs-shadow"
I="$U/itk-4.13.2"
HERE=$(cd "$(dirname "$0")" && pwd)
SRC=${3:-$HERE/fs_io_probe.cpp}
# part 4 (from larmorx 5cd8372e) also takes the dicom package's headers (the DICOM reader's declarations)
"$U/toolchain/bin/g++" -fopenmp -fno-builtin -O3 -DNDEBUG -std=c++11 -fPIC \
  -DHAVE_OPENMP -DHAVE_ZLIB -DLinux \
  -I"$S/include" -I"$B/include" -I"$S/packages/minc" -I"$S/packages/netcdf" -I"$S/packages/nifti" \
  -I"$S/packages/gifti" -I"$S/packages/dicom" -isystem "$I/include/ITK-4.13" \
  -c "$SRC" -o "$OUT.o"
# part 3: gifti_statics.cpp (two calls by name of GIFTI helpers the library does not export) built
# with the library's GIFTI source file's own compile command from the unit oracle's build (its
# compile_commands.json: the same flags and definitions), the source and output replaced and that
# file's folder added to the include path; the linker then takes that file's symbols from it, never
# the library's copy
mapfile -d '' GCMD < <(python3 -I - "$B/compile_commands.json" "$HERE/gifti_statics.cpp" \
  "$OUT.gifti.o" "$S/utils" <<'PY'
import json, shlex, sys
cc, src, obj, inc = sys.argv[1:]
cmd = next(e["command"] for e in json.load(open(cc)) if e["file"].endswith("/utils/gifti.cpp"))
a = shlex.split(cmd)
o = a.index("-o")
del a[o:o + 2]
c = a.index("-c")
del a[c:c + 2]
a += ["-I" + inc, "-o", obj, "-c", src]
sys.stdout.write("\0".join(a) + "\0")
PY
)
(cd "$B" && "${GCMD[@]}")
"$U/toolchain/bin/g++" -fopenmp -O3 -Wl,--gc-sections "$OUT.o" "$OUT.gifti.o" -o "$OUT" \
  "$B/utils/libutils.a" "$B/packages/jpeg/libjpeg.a" "$B/packages/tiff/libtiff.a" \
  "$B/packages/xml2/libxml2.a" "$B/packages/minc/libminc.a" "$B/packages/netcdf/libnetcdf.a" \
  "$B/packages/nrrdio/libnrrdio.a" "$B/packages/dicom/libdicom.a" "$B/packages/cephes/libcephes.a" \
  "$B/packages/nifti/libnifti.a" "$B/packages/dcm2niix/libdcm2niixfs.a" "$B/packages/gifti/libgifti.a" \
  "$B/packages/expat/libexpat.a" /usr/lib/x86_64-linux-gnu/libz.so \
  "$I/lib/libitkvnl_algo-4.13.a" "$I/lib/libitkvnl-4.13.a" "$I/lib/libitkv3p_netlib-4.13.a" \
  "$I/lib/libitknetlib-4.13.a" "$I/lib/libitkvcl-4.13.a" -lm \
  "$W/oracles/toolchains/gcc-8.4-ubuntu/usr/lib/gcc/x86_64-linux-gnu/8/libgomp.so" \
  /lib/x86_64-linux-gnu/libpthread.a -lcrypt -lrt
rm -f "$OUT.o" "$OUT.gifti.o"
echo "built $OUT"
# the comparison loop's guard runs use the fs.maths probe's guard allocator (guard_malloc.so beside
# the probe: ../freesurfer-maths-probe/build.sh builds it)
