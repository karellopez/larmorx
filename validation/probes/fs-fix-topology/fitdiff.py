# SPDX-License-Identifier: Apache-2.0
"""Measures how far two FIXTOPO6 dumps' patch fitnesses lie apart (relay 74 of track C): for every first patch of
every defect, FreeSurfer's fitness against the port's, the count of patches whose fitness differs, the largest
absolute and relative differences, and whether each defect's best first patch (the largest fitness, the earliest on a
tie) is the same. Used for the default mode (the correctly rounded maths) against FreeSurfer's glibc maths.
CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

    python -P fitdiff.py <fs dump> <port dump>
"""

import pathlib
import struct
import sys

src = (pathlib.Path(__file__).parent / "cmpdump.py").read_text()
exec(src[: src.index("a, b = parse(")])  # noqa: S102 - the parser of cmpdump.py, beside this file


def fitnesses(path):
    out = {}
    for k, v in parse(path):  # noqa: F821 - from cmpdump.py
        w = k.split()
        if w[-1] == "fitness" and w[-3] == "patch":
            d = int(k.split()[1])
            out.setdefault(d, []).append(struct.unpack("<d", v)[0])
    return out


a, b = fitnesses(sys.argv[1]), fitnesses(sys.argv[2])
ndiff = npatch = nbest = 0
dmax = rmax = 0.0
for d in sorted(a):
    fa, fb = a[d], b[d]
    for x, y in zip(fa, fb, strict=True):
        npatch += 1
        if x != y:
            ndiff += 1
            dmax = max(dmax, abs(x - y))
            rmax = max(rmax, abs(x - y) / max(abs(x), 1e-300))
    if fa.index(max(fa)) != fb.index(max(fb)):
        nbest += 1
print(
    f"patches {npatch} differing {ndiff} max_abs {dmax:.3e} max_rel {rmax:.3e} "
    f"defects {len(a)} best_first_patch_changed {nbest}"
)
