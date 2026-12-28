#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# replay.sh <workspace> <output folder> <data folder> <larmorx program> [recorded run] [side by side]: every recorded step of a recon-all by
# larmorx's clean rooms (reproduce, one thread), twice: with the installed FreeSurfer's folder, and with the files of download.py alone
# (FREESURFER_HOME names them; a call that still names the installed folder is refused). A line a step and way: same / OTHER (the step's own
# comparison with the recording in log/). A program the build does not have is OTHER both ways. In a memory box of 14 GiB; about ten minutes.
set -u
[ $# -ge 4 ] || { sed -n '3,8p' "$0"; exit 2; }
export W=$(cd "$1" && pwd) R=$(cd "$(dirname "$0")/../../.." && pwd) RUN=${5:-ds000005-sub-01-classic-1thread} V=$1/.venv/bin/python
mkdir -p "$2/log"; export O=$(cd "$2" && pwd) LARMORX_WORKSPACE=$W PYTHONPATH=$R/python:$R/validation/src
N=$(cd "$3" && pwd); L=$(realpath "$4"); H=$W/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0
unset LARMORX_FREESURFER_BIN
C="$L --n-threads 1 --upstream-defects reproduce --implementation clean-room freesurfer"
printf '#!/bin/bash\nexec %s "$@"\n' "$C" > "$O/installed.sh"
cat > "$O/downloaded.sh" <<X
#!/bin/bash
a=(); for x in "\$@"; do a+=("\${x//"$H"/$N}"); done
[[ "\${a[*]}" == *"$H"* ]] && { echo "THE INSTALLED FOLDER IS STILL NAMED" >&2; exit 97; }
export FREESURFER_HOME=$N FREESURFER=$N PATH=/usr/bin:/bin; exec $C "\${a[@]}"
X
chmod +x "$O"/*.sh
one() {
  w=$(mktemp -d "$O/r-XXXXXX"); r=same
  timeout 900 "$V" -m larmorx_validation freesurfer-replay run "$RUN" "$1" --command "$O/$3.sh" --work "$w" > "$O/log/$3-$1.txt" 2>&1 || r=OTHER
  echo "$1 $2 $3 $r"; rm -rf -- "$w"
}
export -f one
"$V" -m larmorx_validation freesurfer-replay steps "$RUN" | awk '$1 ~ /^[0-9]+$/ && $2 != "final" {print $1, $2, "installed"; print $1, $2, "downloaded"}' > "$O/steps"
xargs -P "${6:-6}" -L 1 bash -c 'one "$0" "$1" "$2"' < "$O/steps" > "$O/replay.txt"
# a step that is the same with the installed folder and OTHER with the downloaded one: what differs, folder names and times left out
sort -n "$O/replay.txt" | awk '{r[$1" "$2" "$3]=$4; s[$1" "$2]=1} END{for(k in s){a=r[k" installed"]; b=r[k" downloaded"]; c[a"/"b]++; if(a=="same"&&b!="same")print k > "'"$O"'/look"} for(k in c)print c[k], "steps", k}'
[ -f "$O/look" ] && while read -r n p; do grep -hE "^ +(differs|missing)|lines differ" "$O/log/downloaded-$n.txt" | grep -vE "the same values|lines differ" | sed "s/^/VALUES $n $p /"; done < "$O/look"
echo REPLAY-END
