#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# lost.sh <other sha>: in the merge under way, lines and names of either side that the result no longer holds (defects, tests, modules, PROVENANCE rows)
# (a defect both sides added at different places merges without a conflict)
grep -oE '^ +[A-Z]+_[0-9]+ = ' crates/larmorx-core/src/defects.rs | sort | uniq -d | sed 's/^ */defined twice in defects.rs: /; s/ = $//'
F="crates/larmorx-core/src/defects.rs tests/parity/test_memory_peak.py $(git diff --name-only HEAD | grep -E 'src/lib.rs$|PROVENANCE.md$|policy.py$|registry.py$')"
for f in $F; do for c in HEAD $1; do git cat-file -e $c:$f 2>/dev/null || continue; case $f in *defects.rs) P='^    [A-Z][A-Z0-9]*_[0-9]+ = ';; *.py) P='^(def|class) \w+|^    "[^"]+",$';; *lib.rs) P='^pub (mod|use) .*';; *) P='^[-|] .*';; esac
n=$(comm -13 <(grep -oE "$P" $f | sort -u) <(git show $c:$f | grep -oE "$P" | sort -u) | wc -l); [ $n -gt 0 ] && echo "$f: $n of $c not in the result: $(comm -13 <(grep -oE "$P" $f | sort -u) <(git show $c:$f | grep -oE "$P" | sort -u) | head -3 | cut -c1-110 | tr '\n' ';')"; done; done; echo "lost.sh done; marks left: $(git diff --name-only HEAD | xargs grep -lE '^(<<<<<<<|>>>>>>>) ' 2>/dev/null | wc -l)"
