# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""Every option as the last word of the line, without its value or with one of several: FreeSurfer's status and lines
beside the candidate's (`reproduce`). Three differ: FreeSurfer prints there what lies past its arguments."""

import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from trials import *

source = (pathlib.Path(HERE).parents[4] / "crates/larmorx-fs-atlas/src/cli.rs").read_text()
words = {
    w
    for arm in re.findall(r'((?:"[A-Za-z0-9_-]+"\s*\|?\s*)+)=>', source)
    for w in re.findall(r'"([^"]+)"', arm)
}
words |= {
    c
    for arm in re.findall(r"((?:b'[A-Z]'\s*\|?\s*)+)=>", source)
    for c in re.findall(r"b'(.)'", arm)
}
# (an official program is never given an option of debugging: it prints the licence file)
never = re.compile(
    r"debug|diag|^w$|^v$|write_grad|snapshot|from_atlas|^g$|help|version|usage", re.I
)
n = 0
for tail in ("", " a"):
    for w in sorted(words):
        if never.search(w):
            continue
        line = f"-levels 1 -{w}{tail}"
        a, b = (
            run(line, tag="missing" + t, bin=p)
            for t, p in (("", None), ("-ours", os.environ["CANDIDATE"]))
        )
        n += 1
        if (a["status"], a["output"]) != (b["status"], b["output"]):
            print(
                line,
                "| FreeSurfer",
                a["status"],
                repr(a["output"][:90]),
                "| candidate",
                b["status"],
                repr(b["output"][:90]),
            )
print(n, "calls")
