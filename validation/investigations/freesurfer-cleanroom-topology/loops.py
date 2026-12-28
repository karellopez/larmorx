# SPDX-License-Identifier: Apache-2.0
"""``mris_topo_fixer``: single loops of a large defect, found by FreeSurfer's official program and by the clean room from the same seed.

    loops.py --run ds005454-sub-16-classic --hemi lh --defect 14 --seeds 1-20 [--keep loops.pkl] --program '<command of larmorx, the program's name follows>'
    loops.py ... --again loops.pkl          # the clean room alone, beside the kept loops

One loop is asked for (`-minimal -int -match 0 -loop_pct 0 -nmin 1 -pct .0001`, both weights 0), so the first loop found is cut and written: the faces it
went through are read back from the surface (:func:`loop`). No option of debugging is used. Run it in a memory box; each program has 4 GiB and three minutes.
"""

from __future__ import annotations

import argparse
import os
import pickle
import resource
import shlex
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_topo_fixer import PROGRAM, copy_head, read_surface

WORDS = "-orig_name orig.nofix -out_name new -minimal -int -match 0 -loop_pct 0 -nmin 1 -pct .0001 -unmri 0 -curv 0"  # fmt: skip


def loop(before: Path, after: Path) -> list[int] | None:
    """The faces a first cut went through, one after the other: each was cut in three, and two of the parts were added in the loop's order."""
    if not after.is_file():
        return None
    (at, faces), (_, new) = read_surface(before), read_surface(after)
    n, own = len(at), {}
    for f, (old, now) in enumerate(zip(faces, new, strict=False)):
        if old != now:
            own.update({(old[k], old[(k + 1) % 3]): f for k in range(3)})
    out, i, more = [], 0, new[len(faces) :]
    while i + 1 < len(more) and max(more[i][:2]) < n <= more[i][2] and more[i + 1][0] == more[i][1] and more[i + 1][1] >= n:  # fmt: skip
        out.append(own.get((more[i][0], more[i][1])))
        i += 2
    return out


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    a.add_argument("--run", required=True)
    a.add_argument("--hemi", default="lh")
    a.add_argument("--defect", required=True)
    a.add_argument("--seeds", default="1-20")
    a.add_argument("--program", required=True)
    a.add_argument("--keep", type=Path)
    a.add_argument("--again", type=Path)
    o = a.parse_args()
    resource.setrlimit(resource.RLIMIT_AS, (4 << 30, 4 << 30))
    head = next(h for h in recorded() if h.parent.parent.name == o.run)
    known = pickle.loads(o.again.read_bytes()) if o.again else {}
    first, last = (int(s) for s in (o.seeds + "-" + o.seeds).split("-")[:2])
    seeds = list(known) or list(range(first, last + 1))

    def one(seed: int) -> tuple[int, list[int] | None, list[int] | None]:
        with tempfile.TemporaryDirectory() as folder:
            where = Path(folder)
            copy_head(head, o.hemi, where / "s")
            words = [*WORDS.split(), "-seed", str(seed), "s", o.hemi, o.defect]
            before, after = (where / f"s/surf/{o.hemi}.{n}" for n in ("orig.nofix", "new"))
            theirs = known.get(seed)
            if not o.again:
                official(PROGRAM, words, where, {"SUBJECTS_DIR": "."}, 600)
                theirs = loop(before, after)
                after.unlink(missing_ok=True)
            env = {**os.environ, "SUBJECTS_DIR": ".", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
            subprocess.run([*shlex.split(o.program), PROGRAM, *words], cwd=where, env=env, capture_output=True, timeout=180, check=False)  # fmt: skip
            return seed, theirs, loop(before, after)

    with ThreadPoolExecutor(3) as pool:
        found = list(pool.map(one, seeds))
    for seed, theirs, ours in found:
        if theirs != ours:
            print(seed, "official", theirs, "\n   ours", ours)
    print(sum(t == u for _, t, u in found), "of", len(found), "loops the same")
    if o.keep:
        o.keep.write_bytes(pickle.dumps({s: t for s, t, _ in found}))


if __name__ == "__main__":
    main()
