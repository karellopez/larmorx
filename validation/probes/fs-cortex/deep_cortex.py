# SPDX-License-Identifier: Apache-2.0
"""Whether FS-1647's correction gives the right labels: the voxels ``mri_relabel_hypointensities`` makes
hypointensities by default and FreeSurfer leaves as cortex, on every recorded run that has any.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each run: the segmentation relabelled in both modes on the step's own files; the voxels that differ; their
distance to the closest vertex of their hemisphere's white surface; their intensity in the bias-corrected T1
(``mri/norm.mgz``) against that of the head's white matter (labels 2, 41), of its cortex within 3 mm of the white
surface, and of its hypointensities (77 in ``reproduce``'s output); what the ribbon says there, and the label
the final ``aseg.mgz`` of the recorded run gives them.

    python -P validation/probes/fs-cortex/deep_cortex.py <larmorx-freesurfer>
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Harness, steps
from mri_relabel_hypointensities import SPEC, calls, contents


def volume(p: Path) -> np.ndarray:
    b = contents(p)
    w, h, d, _, kind = np.frombuffer(b[4:24], ">i4")
    types = {0: "u1", 1: ">i4", 3: ">f4", 4: ">i2", 10: ">u2"}
    v = np.frombuffer(b[284:], types[int(kind)], count=w * h * d)
    return v.reshape((w, h, d), order="F").astype(float)


def main(argv: list[str]) -> int:
    import nibabel.freesurfer as nfs
    from scipy.spatial import cKDTree

    port = Path(argv[0]).resolve()
    h = Harness(SPEC, 1)
    for run_dir in sorted(p for p in h.runs.iterdir() if (p / "record" / "steps").is_dir()):
        record = run_dir / "record"
        call = calls(record, 1)[0]
        with tempfile.TemporaryDirectory() as t:
            got = {}
            for mode in ("reproduce", "fix"):
                d = Path(t) / mode
                h.lay_out(record, call, d)
                subprocess.run([port, "--upstream-defects", mode, "freesurfer", SPEC.program,
                                *call.args], cwd=d / call.cwd, env=h.env, check=True,
                               capture_output=True)  # fmt: skip
                got[mode] = volume(d / call.outputs[0])
            where = got["reproduce"] != got["fix"]
            if not where.any():
                print(f"{run_dir.name}: 0 voxels")
                continue
            later: dict[str, str] = {}
            for step in steps(record, "mris_anatomical_stats"):
                later |= {**step["before"], **step.get("between", {})}
            final = [s for s in steps(record, "mri_surf2volseg") if "mri/aseg.mgz" in s["outputs"]]
            files = {**later, **final[0]["before"], **final[0]["outputs"]}

            def blob(name: str, files=files, record=record, t=t) -> Path:
                sha = files[name]
                p = Path(t) / Path(name).name
                shutil.copyfile(record / "blobs" / sha[:2] / sha, p)
                return p

            t1, ribbon, aseg = (volume(blob(f"mri/{x}.mgz")) for x in ("norm", "ribbon", "aseg"))
            shape = np.array(got["fix"].shape)
            ijk = np.argwhere(np.isin(got["reproduce"], (3, 42)))
            # (tkregister RAS of a conformed volume)
            ras = np.stack([shape[0] / 2 - ijk[:, 0], ijk[:, 2] - shape[2] / 2,
                            shape[1] / 2 - ijk[:, 1]], 1)  # fmt: skip
            dist = np.full(got["fix"].shape, np.nan)
            for hemi, label in (("lh", 3), ("rh", 42)):
                v = nfs.read_geometry(Path(t) / "fix" / "surf" / f"{hemi}.white")[0]
                k = got["reproduce"][tuple(ijk.T)] == label
                dist[tuple(ijk[k].T)] = cKDTree(v).query(ras[k])[0]
            groups = {
                "the voxels": where,
                "white matter": np.isin(got["reproduce"], (2, 41)),
                "cortex near the surface": np.isin(got["reproduce"], (3, 42)) & (dist < 3),
                "hypointensities": got["reproduce"] == 77,
            }
            print(f"{run_dir.name}: {int(where.sum())} voxels, "
                  f"{np.nanmin(dist[where]):.1f} to {np.nanmax(dist[where]):.1f} mm from the closest "
                  "vertex")  # fmt: skip
            for name, m in groups.items():
                q = np.percentile(t1[m], (25, 50, 75))
                print(f"  T1 of {name} ({int(m.sum())}): median {q[1]:.0f}, quartiles {q[0]:.0f} to "
                      f"{q[2]:.0f}")  # fmt: skip
            for name, v in (("ribbon", ribbon), ("the run's aseg.mgz", aseg)):
                n = dict(zip(*(x.astype(int).tolist() for x in np.unique(v[where], return_counts=True)),
                             strict=True))  # fmt: skip
                print(f"  {name}: {n}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
