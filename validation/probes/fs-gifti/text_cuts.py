# SPDX-License-Identifier: Apache-2.0
"""GIFTI-01: a surface whose numbers are written as text, read with its header one byte longer each time, so that
gifticlib's buffer ends at every place of a line. FreeSurfer 8.2.0's ``mris_convert`` (through the oracle-output
cache), larmorx's in both modes, and the numbers as nibabel reads them.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

    scripts/orchestration/boxed.sh 4 python -P validation/probes/fs-gifti/text_cuts.py <larmorx-freesurfer>

``reproduce`` must give FreeSurfer's vertices in every file, the default nibabel's, with a notice exactly where the
two differ. Exit status 1 otherwise.
"""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402

LENGTHS = 64


def surface() -> tuple[np.ndarray, np.ndarray]:
    """A bumpy grid on a sphere: 60 x 100 vertices, seeded."""
    rng = np.random.default_rng(20261225)
    rows, cols = 60, 100
    t = np.linspace(0.02, np.pi - 0.02, rows)[:, None]
    p = np.arange(cols)[None] * 2 * np.pi / cols
    r = 60 + 5 * rng.random((rows, cols))
    v = np.stack([r * np.sin(t) * np.cos(p), r * np.sin(t) * np.sin(p), r * np.cos(t)], -1)
    i, j = np.meshgrid(np.arange(rows - 1), np.arange(cols), indexing="ij")
    a, b = i * cols + j, i * cols + (j + 1) % cols
    f = np.concatenate([np.stack([a, b, a + cols], -1), np.stack([b, b + cols, a + cols], -1)])
    return v.reshape(-1, 3).astype(np.float32), f.reshape(-1, 3).astype(np.int32)


def vertices(status: int, file: Path) -> np.ndarray | None:
    return nb.freesurfer.read_geometry(file)[0].astype(np.float32) if status == 0 else None


def same(a: np.ndarray | None, b: np.ndarray | None) -> bool:
    return a is not None and b is not None and np.array_equal(a, b)


def main() -> int:
    port = Path(sys.argv[1]).resolve()
    env = {"PATH": f"{freesurfer_env()['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C",
           "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
    points, faces = surface()
    image = nb.gifti.GiftiImage(darrays=[
        nb.gifti.GiftiDataArray(points, "NIFTI_INTENT_POINTSET", "NIFTI_TYPE_FLOAT32", encoding="ASCII"),
        nb.gifti.GiftiDataArray(faces, "NIFTI_INTENT_TRIANGLE", "NIFTI_TYPE_INT32", encoding="ASCII"),
    ])  # fmt: skip
    text = image.to_bytes()
    counts = {"FreeSurfer loses a number": 0, "reproduce is not FreeSurfer's": 0,
              "the default is not the file's": 0, "the notice is wrong": 0}  # fmt: skip
    wrong = []
    with tempfile.TemporaryDirectory() as tmp:
        for pad in range(LENGTHS):
            d = Path(tmp) / f"{pad}"
            d.mkdir()
            file = d / "text.surf.gii"
            file.write_bytes(text.replace(b"?>", b"?>" + b" " * pad, 1))
            want = nb.load(file).darrays[0].data.astype(np.float32)
            done = oracle_cache.run(["mris_convert", "text.surf.gii", "lh.theirs"], env=env, cwd=d,
                                    outputs=[d], policy=policy, timeout=120, runner="gifti-text-cuts",
                                    inputs=[file])  # fmt: skip
            theirs = vertices(done.returncode, d / "lh.theirs")
            ours = {}
            for mode in ("reproduce", "fix"):
                out = subprocess.run(
                    [port, "--n-threads", "1", "--upstream-defects", mode, "freesurfer", "mris_convert",
                     "text.surf.gii", f"lh.{mode}"],
                    env=env, cwd=d, capture_output=True, text=True, timeout=120, check=False,
                )  # fmt: skip
                noted = bool(re.search(r"GIFTI-01", out.stderr))
                ours[mode] = vertices(out.returncode, d / f"lh.{mode}"), noted
            lost = not same(theirs, want)
            if lost and theirs is not None:
                wrong.append(int((np.abs(theirs - want).max(1) > 1e-3).sum()))
            counts["FreeSurfer loses a number"] += lost
            counts["reproduce is not FreeSurfer's"] += not same(ours["reproduce"][0], theirs)
            counts["the default is not the file's"] += not same(ours["fix"][0], want)
            counts["the notice is wrong"] += any(n != lost for _, n in ours.values())
    print(f"{LENGTHS} files of {len(points):,} vertices")
    for what, n in counts.items():
        print(f"  {what}: {n}")
    if wrong:
        print(f"  vertices more than 0.001 mm away in those: {min(wrong):,} to {max(wrong):,}")
    return int(any(n for what, n in list(counts.items())[1:]))


if __name__ == "__main__":
    raise SystemExit(main())
