#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# opened.sh <workspace> <output folder> [recorded run]: the data files under FreeSurfer's lib/ that each program of a recorded recon-all
# opens (strace), one recorded step a program, FreeSurfer's own program on the replay's copy of the subject, stopped after 70 s (data is
# read at the start). CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS. In a memory box of 14 GiB; about ten minutes on five processors.
set -u
[ $# -ge 2 ] || { sed -n '3,6p' "$0"; exit 2; }
export W=$(cd "$1" && pwd) R=$(cd "$(dirname "$0")/../../.." && pwd) RUN=${3:-ds000005-sub-01-classic-1thread}
mkdir -p "$2"; export O=$(cd "$2" && pwd) H=$W/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0 LARMORX_WORKSPACE=$W
export PYTHONPATH=$R/python:$R/validation/src V=$W/.venv/bin/python
rm -f "$O"/raw-*; mkdir -p "$O/log"
# (the replay gives a program an environment of its own: the paths stand in the wrapper)
cat > "$O/traced.sh" <<X
#!/bin/bash
# (a word of debugging or of a watched voxel makes FreeSurfer print its licence file)
for x in "\${@:2}"; do case "\${x,,}" in -debug*|--debug*|-diag*|--diag*|-v|--v|-w|-vno*) echo "REFUSED: \$x" >&2; exit 96;; esac; done
unset DIAG DIAG_NO
export FREESURFER_HOME=$H FREESURFER=$H FS_LICENSE=/usr/local/freesurfer/license.txt FSFAST_HOME=$H/fsfast MNI_DIR=$H/mni OMP_NUM_THREADS=1
export PATH=$H/bin:$H/mni/bin:/usr/bin:/bin PERL5LIB=$H/mni/share/perl5 MINC_BIN_DIR=$H/mni/bin MINC_LIB_DIR=$H/mni/lib
exec timeout 70 strace -f -qq -e trace=openat,open -o "$O/raw-\$\$-\$1" "$H/bin/\$1" "\${@:2}"
X
chmod +x "$O/traced.sh"
one() {
  w=$(mktemp -d "$O/r-XXXXXX")
  timeout 200 "$V" -m larmorx_validation freesurfer-replay run "$RUN" "$1" --command "$O/traced.sh" --work "$w" > "$O/log/$1.txt" 2>&1
  f=$(cat "$O"/raw-*-"$2" 2>/dev/null | grep -vE "ENOENT|O_DIRECTORY" | grep -oE "$H/lib/[^\"]*" | grep -vE "\.(so|py|pyc|pm|pl|cfg|pth)(\.|$)" | sed "s#$H/##" | sort -u | tr '\n' ' ')
  echo "$1 $2: $(cat "$O"/raw-*-"$2" 2>/dev/null | wc -l) opened; under lib/: $f$(grep -o 'REFUSED.*' "$O/log/$1.txt")"
  rm -rf -- "$w"
}
export -f one
"$V" -m larmorx_validation freesurfer-replay steps "$RUN" | awk '$1 ~ /^[0-9]+$/ && $2 != "final" && !s[$2]++ {print $1, $2}' > "$O/steps"
xargs -P 5 -L 1 bash -c 'one "$0" "$1"' < "$O/steps" | tee "$O/opened.txt"
