# SPDX-License-Identifier: Apache-2.0
"""How much FreeSurfer's own brain changes when its input changes by nothing that matters.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each recorded classic head, recon-all's ``mri_watershed`` call runs in the official program (through
the oracle-output cache, one thread) on ``T1.mgz`` as recorded and on copies with ONE voxel one unit
higher: a voxel inside the head (value 20 to 254), drawn with ``numpy.random.default_rng([seed, head])``,
a different one per seed. Only that byte changes; the header, the tags and the other voxels are the file's.
``--kinds`` adds two larger changes, each of them still rounding: ``edge``, one voxel within three
voxels of the brain's edge (where the surface looks at it); ``percent``, one voxel in a hundred inside the
head, each one unit higher or lower (``permille``: one in a thousand; ``hundred``: 100 voxels).
Each brain is compared with FreeSurfer's own on the unchanged input (Dice, the voxels in one mask only,
the voxels whose value differs), beside the port's with the exactly rounded
functions (``--rounding exact``, its default until 2026-12-23) on the unchanged input. The port runs the
changed inputs too, with ``reproduce``: it must give FreeSurfer's brain on every one.
``--reference`` compares ds005454-sub-16's masks (where the strip fails) with the v8 stream's
``brainmask.mgz`` of the same head (another method, the same grid).

    python -P validation/probes/fs-watershed/input_spread.py <larmorx-freesurfer> [--seeds 1,2,3]
        [--heads <head,...>] [--reference] [--json <file>]

Run it boxed. One line per brain; ``SPREAD-END <n>``, ``n`` the port's reproduce brains that differ.
"""

from __future__ import annotations

import argparse
import gzip
import json
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np
from scipy.ndimage import binary_dilation, binary_erosion

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
#: The port's brain on the unchanged input, computed with the exactly rounded functions.
EXACT = "the port's, --rounding exact"
HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
LTA = "transforms/talairach_with_skull.lta"
OUT = "brainmask.auto.mgz"


def compare(a: np.ndarray, b: np.ndarray) -> dict:
    x, y = a != 0, b != 0
    both, total = int((x & y).sum()), int(x.sum()) + int(y.sum())
    return {
        "dice": 2 * both / total,
        "only_here": int((x & ~y).sum()),
        "only_there": int((y & ~x).sum()),
        "values": int((a != b).sum()),
        "voxels": int(x.sum()),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", type=Path)
    ap.add_argument("--seeds", default="1,2,3")
    ap.add_argument(
        "--kinds",
        default="one",
        help="one, edge, hundred, permille, percent; empty: the exactly rounded functions only",
    )
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--reference", action="store_true")
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    call = [
        "-T1",
        "-brain_atlas",
        str(fs / "average/RB_all_withskull_2020_01_02.gca"),
        LTA,
        "T1.mgz",
        OUT,
    ]
    root = ws / "oracles/inputs/fs-watershed/spread"
    rows, bad = [], 0

    def folder(name: str, t1: bytes, mri: Path) -> Path:
        d = root / name
        if d.exists():
            shutil.rmtree(d)
        (d / "transforms").mkdir(parents=True)
        (d / "T1.mgz").write_bytes(t1)
        shutil.copyfile(mri / LTA, d / LTA)
        return d

    def data(d: Path) -> np.ndarray:
        return np.asarray(nb.load(d / OUT).dataobj)

    def official(d: Path) -> np.ndarray:
        r = oracle_cache.run(["mri_watershed", *call], env=dict(env), cwd=d, outputs=[d], policy=POLICY,
                             timeout=3600, runner="mri-watershed-spread",
                             inputs=[d / "T1.mgz", d / LTA])  # fmt: skip
        if r.returncode != 0:
            raise SystemExit(f"{d.name}: the official program ended with {r.returncode}")
        return data(d)

    def port(d: Path, mode: str) -> np.ndarray:
        rounding = "exact" if mode == "fix" else "auto"
        subprocess.run([a.program.resolve(), "--n-threads", "1", "--upstream-defects", mode, "--rounding",
                        rounding, "freesurfer", "mri_watershed", *call], env=dict(env), cwd=d, check=True,
                       capture_output=True)  # fmt: skip
        return data(d)

    def report(head: str, brain: str, got: dict, **more: object) -> None:
        rows.append({"head": head, "brain": brain, **more, **got})
        print(f"{head} {brain}: Dice {got['dice']:.4f} (+{got['only_here']} -{got['only_there']} voxels, "
              f"{got['values']} values) {more or ''}", flush=True)  # fmt: skip

    for head in a.heads.split(","):
        mri = next((ws / f"oracles/freesurfer-8.2.0/runs/{head}-classic/subjects").glob("sub*/mri"))
        recorded = (mri / "T1.mgz").read_bytes()
        raw = bytearray(gzip.decompress(recorded))
        img = nb.load(mri / "T1.mgz")
        if img.get_data_dtype() != np.uint8:
            raise SystemExit(f"{head}: T1.mgz is not of bytes")
        x = np.asarray(img.dataobj)
        inside = np.argwhere((x >= 20) & (x <= 254))
        ref = official(folder(f"{head}-fs", recorded, mri))
        fixed = port(folder(f"{head}-fix", recorded, mri), "fix")
        report(head, EXACT, compare(fixed, ref))
        band = binary_dilation(ref != 0, iterations=3) & ~binary_erosion(ref != 0, iterations=3)
        near = np.argwhere((x >= 20) & (x <= 254) & band)
        flat = raw[284 : 284 + x.size]
        if bytes(flat) != x.tobytes(order="F"):
            raise SystemExit(f"{head}: the voxels are not at byte 284")
        for kind in filter(None, a.kinds.split(",")):
            for seed in (int(s) for s in a.seeds.split(",")):
                rng = np.random.default_rng([seed, HEADS.index(head)])
                new = x.copy()
                if kind in ("percent", "permille", "hundred"):
                    n = {"percent": len(inside) // 100, "permille": len(inside) // 1000}.get(
                        kind, 100
                    )
                    where = inside[rng.choice(len(inside), n, replace=False)]
                    step = np.where(rng.integers(2, size=n) == 1, 1, 255).astype(np.uint8)
                    new[tuple(where.T)] += step
                    more = {"changed": n}
                else:
                    among = near if kind == "edge" else inside
                    i, j, k = (int(v) for v in among[rng.integers(len(among))])
                    new[i, j, k] += 1
                    more = {"voxel": [i, j, k], "value": int(x[i, j, k])}
                t1 = gzip.compress(bytes(raw[:284]) + new.tobytes(order="F") + bytes(raw[284 + x.size :]),
                                   6, mtime=0)  # fmt: skip
                moved = official(folder(f"{head}-{kind}-fs{seed}", t1, mri))
                same = np.array_equal(
                    port(folder(f"{head}-{kind}-port{seed}", t1, mri), "reproduce"), moved
                )
                bad += not same
                report(
                    head, f"FreeSurfer's, {kind}", compare(moved, ref), port_reproduces=same, **more
                )
        if a.reference and head == "ds005454-sub-16":
            v8 = nb.load(
                next(
                    (ws / f"oracles/freesurfer-8.2.0/runs/{head}-v8/subjects").glob(
                        "sub-*/mri/brainmask.mgz"
                    )
                )
            )
            if not np.allclose(v8.affine, img.affine) or v8.shape != img.shape:
                raise SystemExit("the v8 stream's brainmask is on another grid")
            y = np.asarray(v8.dataobj)
            for name, m in (
                ("FreeSurfer's against the v8 stream's", ref),
                ("the exactly rounded functions' against the v8 stream's", fixed),
            ):
                report(head, name, compare(m, y))
        for d in root.glob(f"{head}-*"):
            shutil.rmtree(d)
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print(f"SPREAD-END {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
