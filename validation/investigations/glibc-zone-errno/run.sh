#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# errno after the C library's first look at the time zone (glibc, black box): builds the two
# probes into <out> and prints one line per TZ setting and per first call.
#     validation/investigations/glibc-zone-errno/run.sh <out folder>
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?an output folder}
mkdir -p "$out"
cd "$out"
gcc -O0 -o tz_errno "$here/tz_errno.c"
gcc -O0 -o tz_keep "$here/tz_keep.c"
echo "== errno after localtime twice, localtime_r, ctime (0 before each call)"
for tz in UNSET "" ":" UTC UTC0 :UTC :UTC0 ::UTC Europe/Madrid /etc/localtime /nonexistent \
    EST5EDT GMT+1 "<+0530>-5:30" garbage1x America /usr/share/zoneinfo/ /etc/passwd; do
    if [ "$tz" = UNSET ]; then r=$(env -u TZ ./tz_errno localtime localtime localtime_r ctime)
    else r=$(TZ="$tz" ./tz_errno localtime localtime localtime_r ctime); fi
    printf '%-22s %s\n' "[$tz]" "$r"
done
printf '%-22s %s\n' "[a x 300]" "$(TZ="$(printf 'a%.0s' $(seq 300))" ./tz_errno localtime)"
echo "== the first call of a process with TZ=UTC0, then localtime"
for first in localtime localtime_r gmtime gmtime_r ctime mktime strftime strftimec asctime time \
    tzset; do
    printf '%-12s %s\n' "$first" "$(TZ=UTC0 ./tz_errno "$first" localtime)"
done
echo "== a change of TZ in the process"
env -u TZ ./tz_errno localtime setenv=UTC0 localtime localtime setenv=Europe/Madrid localtime \
    setenv=UTC0 localtime
echo "== errno 5 before the first localtime"
for tz in UTC Europe/Madrid UTC0 ""; do printf '%-16s %s\n' "[$tz]" "$(TZ="$tz" ./tz_keep)"; done
