#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# a program under strace: every file it opens, asks for, writes, links, moves or removes
n=$(date +%s%N).$$; name=$(basename "$0")
printf '%s\0' "$name" "$PWD" "$@" > "$TRACES/$n.call"
exec strace -f -qq --seccomp-bpf -s 4096 -e trace=openat,open,creat,rename,renameat,renameat2,unlink,unlinkat,symlink,symlinkat,link,linkat,mkdir,mkdirat,truncate,utimensat,chdir,stat,lstat,newfstatat,statx,access,faccessat,faccessat2,readlink,readlinkat -o "$TRACES/$n.trace" "$LX" --implementation clean-room freesurfer "$name" "$@"
