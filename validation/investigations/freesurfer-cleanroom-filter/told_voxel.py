# SPDX-License-Identifier: Apache-2.0
"""The lines about a diagnostic voxel in the control points' searches (``specs/freesurfer-filter.md`` §26, §28): the open filter comparison's
calls of ``gcp``, ``fcp``, ``n3d`` and ``n3g`` once more, each with a voxel drawn inside its volume (``+gxyz=``), FreeSurfer's compiled
functions beside the candidate. The number of rejected control points, memory in FreeSurfer (FS-595), is left out; where FreeSurfer crashes,
or the candidate names a read outside a volume or a histogram (FS-588, FS-597), any answer counts. No diagnostic level is set.

    PYTHONPATH=validation/src python -P told_voxel.py <fs_filter_probe> <the candidate> <folder> [<seed>]
"""

from __future__ import annotations

import os
import random
import re
import subprocess
import sys
from pathlib import Path

from wide_rows import load

ASKED = ("gcp", "fcp", "n3d", "n3g")


def main() -> int:
    loop = load("freesurfer-filter-probe")
    probe, candidate = (os.path.abspath(a) for a in sys.argv[1:3])
    folder, seed = Path(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 7
    r, asked = random.Random(seed), []
    gen = loop.Gen(seed)
    for group in ("fnm1", "fnm2", "frules2"):
        for b in getattr(gen, group)():
            for line in b.lines:
                words = line.split()
                if words[0] in ASKED and words[1] == "b" and not b.env:
                    at = ",".join(str(r.randrange(max(1, int(n)))) for n in words[3:6])
                    asked.append(f"+gxyz={at} {line}")
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "told.txt").write_text("\n".join(asked) + "\n", encoding="latin-1")

    def answers(program: str) -> list[tuple[bytes, list[bytes], bool]]:
        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip
        done = subprocess.run([program, "batch", "told.txt"], cwd=folder, env=env, capture_output=True, check=True)  # fmt: skip
        out = []
        for line in done.stdout.splitlines():
            result, streams = line.rsplit(b" | ", 1)
            texts = [bytes.fromhex(w[1:].decode()) for w in streams.split(b" ")]
            memory = any(re.search(rb"upstream defect FS-5(88|97) ", t) for t in texts)
            texts = [re.sub(rb"upstream defect [^\n]*\n", b"", t) for t in texts]
            texts = [re.sub(rb"!!!!! \d+ control", b"!!!!! control", t) for t in texts]
            out.append((result, texts, memory))
        return out

    same = apart = 0
    for line, a, b in zip(asked, answers(probe), answers(candidate), strict=True):
        if a[:2] == b[:2]:
            same += 1
        elif a[0][:5] == b"CRASH" or b[2]:
            apart += 1
        else:
            print("differs:", line[:80])
    print(f"{len(asked)} lines: {same} the same, {apart} from a crash or memory of FreeSurfer's")
    return 0 if same + apart == len(asked) else 1


if __name__ == "__main__":
    sys.exit(main())
