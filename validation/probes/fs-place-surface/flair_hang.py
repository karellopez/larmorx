# SPDX-License-Identifier: Apache-2.0
"""FS-1876: identical runs of FreeSurfer's official mris_place_surface --mmvol on a small FLAIR whose
histograms end early: how many end, and with which answers.

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/flair_hang.py [runs [folder]]

The inputs are the golden cases' (the example fs_place_surface_golden, built in release) but for the
FLAIR: 60 + 9 T1 / 10 - T1^2 / 250 in the head, 22 around it, the golden volumes' noise once. A run gets
60 s (an ordinary one takes 4). What the memory past the lists holds decides, and with it the length of
the folder's name: 2026-12-23, in a folder with a long name 13 of 20, 7 of 9 and 4 of 9 runs never ended and
one crashed; in the usual one (`oracles/inputs/...`) 9 of 9 ended. Those that ended gave one answer.
"""

from __future__ import annotations

import collections
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prog  # noqa: E402

CALL = (
    "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.vgbumpy --o lh.out --repulse-surf lh.vgcube "
    "--white-surf lh.vgcube --seg aseg.mgh --no-rip --target lh.targ --mmvol flair.mgh FLAIR"
)


def flair(folder: Path) -> None:
    import nibabel as nib
    import numpy as np

    t1 = nib.load(folder / "t1b.mgh")
    v = np.asarray(t1.dataobj).astype(int)
    head = np.asarray(nib.load(folder / "aseg.mgh").dataobj) != 0
    c, r, s = np.indices(v.shape)
    noise = (c * 7 + r * 13 + s * 29) % 13 - 6
    f = np.where(head, 60 + v * 9 // 10 - v * v // 250, 22) + noise
    f = np.clip(f, 0, 255).astype(np.uint8)
    nib.save(nib.MGHImage(f, t1.affine, t1.header), folder / "flair.mgh")


def main(argv: list[str]) -> int:
    runs = int(argv[0]) if argv else 20
    ws = prog.workspace()
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / "flair"
    if len(argv) > 1:
        root = Path(argv[1]).resolve() / "flair-hang"
    prog.fresh(root)
    flair(root / "in")
    env = prog.environment(ws)
    exe = str(ws / prog.FS_HOME / "bin" / prog.PROGRAM)

    def one(i: int) -> str:
        d = root / str(i)
        shutil.copytree(root / "in", d)
        try:
            p = subprocess.run([exe, *CALL.split()], env=env, cwd=d, capture_output=True,
                               check=False, timeout=60)  # fmt: skip
        except subprocess.TimeoutExpired:
            return "never ends"
        out = d / "lh.out"
        answer = prog.example("digest", out)[:16] if out.exists() else "no surface"
        return f"status {prog.status(p.returncode)}, {answer}"

    with ThreadPoolExecutor(3) as pool:
        for answer, n in collections.Counter(pool.map(one, range(runs))).most_common():
            print(f"{n} of {runs}: {answer}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
