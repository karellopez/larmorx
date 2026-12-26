# SPDX-License-Identifier: Apache-2.0
"""Runs ``model.cpp`` (``specs/freesurfer-mris-register.md`` section 4 as a model; README.md: closed to the clean room) on a
recorded hemisphere and measures its registered sphere against FreeSurfer's.

    g++ -O3 -march=native -std=c++17 -o <folder>/model model.cpp
    python -P model.py --head ds005454-sub-16 --hemi lh --work <folder> [--variant recorded] [--given A B G]
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-register-compare"))

import register as tool  # noqa: E402
import sphere as sp  # noqa: E402
from compare import fs_home  # noqa: E402


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("--head", required=True)
    a.add_argument("--hemi", required=True)
    a.add_argument("--variant", default="recorded")
    a.add_argument("--work", type=Path, required=True)
    a.add_argument("--given", nargs=3, help="the first rotation (degrees) instead of the search")
    a.add_argument("--tag", default="")
    a.add_argument("--program", type=Path)
    o = a.parse_args()
    surf = sp.recorded(o.head) / "surf"
    x, faces = sp.read_surface(
        tool.subject(o.head, o.variant, o.hemi) / "surf" / f"{o.hemi}.sphere"
    )
    y, _ = sp.read_surface(surf / f"{o.hemi}.smoothwm")
    sulc = nf.read_morph_data(surf / f"{o.hemi}.sulc").astype(np.float64)
    pages = Image.open(fs_home() / "average" / sp.FOLDING.replace("{h}", o.hemi))
    maps = []
    for k in range(9):
        pages.seek(k)
        # the file does not say that its numbers are 32-bit floats: the bits as they are
        bits = np.array(pages).astype(np.int32).view(np.float32)
        maps.append(
            bits.astype(np.float64)[::-1].T
        )  # [column from the pole, row around z]: Pillow turned the page over (its orientation tag is 4)
    name = f"{o.head}-{o.hemi}-{o.variant}{o.tag}"
    given, out = o.work / f"{name}.in", o.work / f"{name}.out"
    with given.open("wb") as fh:
        np.array([len(x), len(faces)], np.int32).tofile(fh)
        for v in (x, y, faces.astype(np.int32), sulc, *maps):
            np.ascontiguousarray(v).tofile(fh)
    argv = [
        str(o.program or o.work / "model"),
        str(given),
        str(out),
        *(["given", *o.given] if o.given else []),
    ]
    with (o.work / f"{name}.txt").open("w") as fh:
        done = subprocess.run(argv, stdout=fh, stderr=subprocess.STDOUT)
    said = (o.work / f"{name}.txt").read_text()
    given.unlink()
    if done.returncode:
        print(f"{name}: status {done.returncode}")
        return 1
    p = np.fromfile(out).reshape(-1, 3)
    print(
        f"{name}: FreeSurfer's first rotation {tool.first_rotation(o.head, o.variant, o.hemi)}; the model:"
    )
    print(
        "".join(
            s
            for s in said.splitlines(True)
            if "rotation" in s or ("steps," in s and "averages" not in s)
        ),
        end="",
    )
    for v in (o.variant, *(v for v in ("e1", "e2", "s1", "s2") if tool.done(o.head, v, o.hemi))):
        ref, _ = sp.read_surface(tool.subject(o.head, v, o.hemi) / "surf" / f"{o.hemi}.sphere.reg")
        print(
            f"  from FreeSurfer's {v}: "
            + ", ".join(f"{k} {d:.3f}" for k, d in sp.displacement(ref, p).items())
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
