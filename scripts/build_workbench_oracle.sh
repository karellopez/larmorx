#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Build Connectome Workbench's wb_command from the pinned release tag, as a parity oracle.
#
# The first oracle of larmorx's Workbench replicas is the official release build
# (oracles/workbench-2.2.1/official, GCC 9.4: "--fetch-official" downloads and unpacks it). This
# script makes the second one: the same source built with conda-forge's GCC 14.3 (the compiler of
# the ANTs oracle), so that a disagreement with one binary can be told from the source's meaning
# (CLAUDE.md rule 8).
# - Source: <workspace>/tags/workbench-2.2.1 (GitHub's archive of the tag v2.2.1, SHA-256
#   e8c4c1d76df7dc657840c3a9756d83a418cdcd03037d4054819249d72f0d8477, commit 01164ffa), read-only.
# - Only the target wb_command: neither the GUI library nor wb_view.
# - Release flags (-O3 -DNDEBUG), OpenMP, no -march: baseline x86-64, so no fused multiply-adds
#   outside the hand-written SIMD dot products (chosen at run time; no surface command uses them).
# - Qt 6, zlib, FreeType, OpenSSL and Mesa from conda-forge, in a user-level environment made once
#   (--make-env; no administrator rights):
#     <ws>/oracles/toolchains/workbench-qt6
# - FSL is removed from PATH: it ships its own compilers, qmake and binutils.
#
# Usage:
#   scripts/build_workbench_oracle.sh [--workspace <ws>] [--jobs N] [--out <dir>]
#     [--make-env] [--fetch-official] [--micromamba <program>]
# Defaults: --jobs 3, --out <ws>/oracles/workbench-2.2.1; <ws> is the directory above the
# repository (give it when the script runs from a worktree). Output: <out>/bin/wb_command,
# <out>/BUILD_INFO.txt, <out>/logs/. About 40 minutes with 3 jobs. Run it in a memory box
# (scripts/orchestration/boxed.sh 12 ...).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WS="$(cd "$HERE/../.." && pwd)"
OUT=""
JOBS=3
MAKE_ENV=0
OFFICIAL=0
MAMBA="$(command -v micromamba || echo "$HOME/fsl/bin/micromamba")"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --workspace) WS="$(cd "$2" && pwd)"; shift 2 ;;
    --jobs) JOBS="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --make-env) MAKE_ENV=1; shift ;;
    --fetch-official) OFFICIAL=1; shift ;;
    --micromamba) MAMBA="$2"; shift 2 ;;
    -h|--help) sed -n '2,32p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
VERSION=2.2.1
COMMIT=01164ffa47f2778088bd6ff472ec9cd9a57f5b42
SRC="$WS/tags/workbench-$VERSION"
[[ -n "$OUT" ]] || OUT="$WS/oracles/workbench-$VERSION"
TOOLCHAIN="$WS/oracles/toolchains/gcc-14.3/bin/x86_64-conda-linux-gnu"
ENV="$WS/oracles/toolchains/workbench-qt6"
[[ -f "$SRC/src/CMakeLists.txt" ]] || { echo "pinned source not found: $SRC" >&2; exit 1; }
[[ -x "$TOOLCHAIN-g++" ]] || { echo "compiler not found: $TOOLCHAIN-g++" >&2; exit 1; }
mkdir -p "$OUT/logs" "$OUT/bin"

if [[ $OFFICIAL == 1 ]]; then
  ZIP="$WS/oracles/downloads/workbench-$VERSION/workbench-linux64-v$VERSION.zip"
  mkdir -p "$(dirname "$ZIP")"
  [[ -f "$ZIP" ]] || curl -sfL -o "$ZIP" \
    "https://www.humanconnectome.org/storage/app/media/workbench/workbench-linux64-v$VERSION.zip"
  echo "4a4cf2b8ae79fe476adabf51ece716aaad0a73991d96fb2cdee45b4edb46f9c4  $ZIP" | sha256sum -c -
  mkdir -p "$OUT/official"
  [[ -d "$OUT/official/workbench" ]] || unzip -q "$ZIP" -d "$OUT/official"
fi

if [[ $MAKE_ENV == 1 && ! -d "$ENV/conda-meta" ]]; then
  export MAMBA_ROOT_PREFIX="$WS/oracles/toolchains/.mamba-workbench"
  "$MAMBA" create -y -q --no-rc -p "$ENV" -c conda-forge --override-channels \
    'qt6-main>6' 'libzlib=1.3' zlib openssl freetype libglu mesalib glib \
    libgl-devel libglx-devel libegl-devel libopengl-devel 'cmake>=3.5,<4.0' ninja pkg-config
fi
[[ -d "$ENV/conda-meta" ]] || { echo "no Qt environment: run with --make-env" >&2; exit 1; }

CLEANPATH="$(echo "$PATH" | tr ':' '\n' | grep -v '/fsl' | paste -sd:)"
export PATH="$ENV/bin:$(dirname "$TOOLCHAIN-g++"):$CLEANPATH"
unset CFLAGS CXXFLAGS LDFLAGS CPPFLAGS LD_LIBRARY_PATH

LDFLAGS_USED="-L$ENV/lib -Wl,-rpath,$ENV/lib -Wl,-rpath-link,$ENV/lib -static-libstdc++ -static-libgcc"
cmake -S "$SRC/src" -B "$OUT/build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_C_COMPILER="$TOOLCHAIN-gcc" -DCMAKE_CXX_COMPILER="$TOOLCHAIN-g++" \
  -DCMAKE_PREFIX_PATH="$ENV" -DCMAKE_FIND_ROOT_PATH="$ENV" \
  -DCMAKE_EXE_LINKER_FLAGS="$LDFLAGS_USED" \
  -DWORKBENCH_USE_QT6=TRUE -DWORKBENCH_USE_QT5=FALSE \
  -DWORKBENCH_MESA_DIR="$ENV" -DWORKBENCH_FREETYPE_DIR="$ENV" \
  -DWORKBENCH_INCLUDE_HELP_HTML_RESOURCES=FALSE \
  > "$OUT/logs/configure.log" 2>&1
cmake --build "$OUT/build" -j "$JOBS" --target wb_command > "$OUT/logs/build.log" 2>&1
cp "$OUT/build/CommandLine/wb_command" "$OUT/bin/"

{
  echo "Connectome Workbench $VERSION (commit $COMMIT), wb_command only"
  echo "source: tags/workbench-$VERSION, GitHub's archive of the tag v$VERSION"
  echo "  sha256 $(sha256sum "$WS/tags/workbench-$VERSION-download/workbench-$VERSION.tar.gz" | cut -d' ' -f1)"
  echo "script: scripts/build_workbench_oracle.sh"
  echo "compiler: $("$TOOLCHAIN-g++" --version | head -1)"
  echo "flags: $(grep -m1 '^CMAKE_CXX_FLAGS:' "$OUT/build/CMakeCache.txt" | cut -d= -f2-) $(grep -m1 '^CMAKE_CXX_FLAGS_RELEASE:' "$OUT/build/CMakeCache.txt" | cut -d= -f2-)"
  echo "a compile command: $(ninja -C "$OUT/build" -t commands Algorithms/libAlgorithms.a 2>/dev/null | grep -m1 AlgorithmSurfaceApplyAffine.cxx | sed "s#$WS#<ws>#g")"
  echo "linker flags: ${LDFLAGS_USED//$WS/<ws>}"
  echo "Qt: $(ls "$ENV/conda-meta" | grep '^qt6-main' | sed 's/.json//'); zlib: $(ls "$ENV/conda-meta" | grep '^libzlib-[0-9]' | sed 's/.json//')"
  echo "C library: $(ldd --version | head -1)"
  echo "bin/wb_command sha256: $(sha256sum "$OUT/bin/wb_command" | cut -d' ' -f1)"
  echo "built: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  if [[ -x "$OUT/official/workbench/exe_linux64/wb_command" ]]; then
    echo
    echo "official build (oracles/downloads/workbench-$VERSION/workbench-linux64-v$VERSION.zip,"
    echo "  sha256 4a4cf2b8ae79fe476adabf51ece716aaad0a73991d96fb2cdee45b4edb46f9c4):"
    echo "official/workbench/exe_linux64/wb_command sha256: $(sha256sum "$OUT/official/workbench/exe_linux64/wb_command" | cut -d' ' -f1)"
    "$OUT/official/workbench/bin_linux64/wb_command" -version | sed 's/^/  /'
  fi
} > "$OUT/BUILD_INFO.txt"
echo "WORKBENCH ORACLE DONE: $OUT/bin/wb_command"
