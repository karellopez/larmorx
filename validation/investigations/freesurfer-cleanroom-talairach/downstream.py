#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""How much a floor-sized change of the Talairach transform moves recon-all's next steps.

recon-all's nu step ends with ``mri_make_uchar nu.mgz transforms/talairach.xfm nu.mgz``, which maps
intensities from statistics taken near the Talairach origin; the stats' eTIV is ``1948106 / det``
of the transform (the spec, section 1). This probe RUNS ``mri_make_uchar`` (never opened) on each
head's ``orig_nu.mgz`` (the same kind of volume: AntsN4BiasFieldCorrectionFs's 8-bit output) with
the recorded ``talairach.auto.xfm`` and with copies changed by the size of the judging rule's
floor (0.2 mm mean displacement in the brain): six translations of 0.2 mm and two uniform scalings
of the linear part about the brain's centre. It reports the mapping line, how many output voxels
change and by how much, and the eTIV change.

    python -P downstream.py uchar [--heads ...]   # -> results/uchar.json
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import probe  # noqa: E402

FLOOR_MM = 0.2


def write_xfm(path: Path, m: np.ndarray) -> None:
    rows = [" ".join(f"{m[r, c]:f}" for c in range(4)) for r in range(3)]
    path.write_text("MNI Transform File\n% avi2talxfm\n\nTransform_Type = Linear;\nLinear_Transform = \n"
                    + "\n".join(rows) + ";\n")  # fmt: skip


def variants(ref: np.ndarray, pts: np.ndarray) -> dict[str, np.ndarray]:
    """The recorded transform and copies moving the brain by 0.2 mm (mean)."""
    out = {"recorded": ref}
    for a, name in enumerate("xyz"):
        for sign, tag in ((1.0, "+"), (-1.0, "-")):
            m = ref.copy()
            m[a, 3] += sign * FLOOR_MM
            out[f"t{name}{tag}"] = m
    mni = ref @ pts
    centre = mni[:3].mean(axis=1)
    r = np.linalg.norm(mni[:3] - centre[:, None], axis=0).mean()
    for sign, tag in ((1.0, "+"), (-1.0, "-")):
        k = 1.0 + sign * FLOOR_MM / r
        s = np.eye(4)
        s[:3, :3] *= k
        s[:3, 3] = centre - k * centre
        out[f"scale{tag}"] = s @ ref
    return out


def cmd_uchar(args: argparse.Namespace) -> int:
    path = probe.RESULTS / "uchar.json"
    res = json.loads(path.read_text()) if path.exists() else {}
    for head in args.heads or list(probe.HEADS):
        folder = probe.work() / "uchar" / head
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        shutil.copyfile(probe.subject_mri(head) / "orig_nu.mgz", folder / "in.mgz")
        ref = probe.read_xfm(probe.subject_mri(head) / "transforms" / "talairach.auto.xfm")
        pts = probe.brain_points(head)
        rec: dict = {}
        base = None
        for name, m in variants(ref, pts).items():
            write_xfm(folder / f"{name}.xfm", m)
            done = probe.run(["mri_make_uchar", "in.mgz", f"{name}.xfm", f"out_{name}.mgz"], folder,
                             "fs-talairach-cleanroom-uchar",
                             inputs=[folder / "in.mgz", folder / f"{name}.xfm"],
                             outputs=[folder / f"out_{name}.mgz"])  # fmt: skip
            line = next((s for s in done.text("stdout").splitlines() if "mapping" in s), "")
            vox, _v2r, _raw = probe.read_mgz(folder / f"out_{name}.mgz")
            vox = vox.astype(np.int16)
            entry = {"status": done.returncode, "mapping": re.sub(r"\s+", " ", line.strip()),
                     "disp_mean_mm": float(np.linalg.norm(((m - ref) @ pts)[:3], axis=0).mean()),
                     "etiv_change": float(np.linalg.det(ref[:3, :3]) / np.linalg.det(m[:3, :3]) - 1)}  # fmt: skip
            if base is None:
                base = vox
            else:
                d = np.abs(vox - base)
                entry.update(changed=int((d > 0).sum()), changed_fraction_nonzero=float((d > 0).sum() / (base > 0).sum()),
                             max_abs=int(d.max()), mean_abs_nonzero=float(d[base > 0].mean()))  # fmt: skip
            rec[name] = entry
            print(head, name, entry.get("changed"), entry.get("max_abs"), entry["mapping"][:60])
        res[head] = rec
    path.write_text(probe.scrub(json.dumps(res, indent=1)) + "\n")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("uchar")
    p.add_argument("--heads", nargs="*")
    p.set_defaults(fn=cmd_uchar)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
