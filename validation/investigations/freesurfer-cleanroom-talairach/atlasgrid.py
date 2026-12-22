#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""``talairach_avi --atlas`` with an atlas on another grid than FreeSurfer's (256^3, 1 mm).

The official programs are RUN, never opened. Four commands (results in ``results/atlas-grid.json``):

    python -P atlasgrid.py sampling        # how imgreg_4dfp reads a target and a mask between voxels
    python -P atlasgrid.py reach           # the lattice's points for 24 source grids
    python -P atlasgrid.py run [--program P]   # talairach_avi with a 32^3 atlas of 8 mm, and the clean room
    python -P atlasgrid.py odd --program P     # a head cropped to odd sizes, both programs

``sampling`` writes white-noise images on grids of 8, 4 and 1 mm and compares ``imgreg_4dfp``'s first
``eta,q`` line (and the translation grid's 507 rows) with the similarity of the spec (section 4.5)
under the rule of its section 4.4: the target sampled trilinearly, the mask at the voxel (ceil,
floor, ceil) of the position. ``run`` gives ``talairach_avi`` a FREESURFER_HOME of links to the
official one, with the small atlas ``small`` in ``average/`` beside the standard mask (refused) and
beside a small one (accepted: the transform takes the atlas's voxels as MNI305's, defect FS-1736).
``odd`` crops a recorded head to even and odd sizes and compares the clean room's transform with
FreeSurfer's on each (the frame of an odd grid, spec section 4.2, through the whole program).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import probe  # noqa: E402

RESULT = probe.RESULTS / "atlas-grid.json"
MASK = "711-2B_as_mni_average_305_mask"
#: The head's transform (atlas mm to head mm) in ``run``.
TRUE = np.array([[1.05, 0.02, -0.01, 3.0], [-0.03, 0.96, 0.10, -6.0], [0.02, -0.12, 1.04, 9.0],
                 [0, 0, 0, 1.0]])  # fmt: skip


def store(key: str, value: object) -> None:
    old = json.loads(RESULT.read_text()) if RESULT.exists() else {}
    old[key] = value
    RESULT.write_text(probe.scrub(json.dumps(old, indent=1, default=float)) + "\n")


def frame(n: int, mm: float) -> np.ndarray:
    """The registration's frame of a cubic grid (spec section 4.2)."""
    f = np.diag([-mm, -mm, mm, 1.0])
    f[:3, 3] = mm * (n // 2), mm * (n // 2), mm * (1 - (-(-n // 2)))
    return f


def centre(n: int, mm: float) -> tuple[float, float]:
    """The sizes of the header's ``center`` along the first axis and along the other two, as the
    programs write them for a grid (observed: 124 and 125 mm for 248 voxels of 1 mm, 124 and 124
    for 247)."""
    return mm * -(-n // 2), mm * (n // 2 + 1)


def lattice(n: int, mm: float, h: float) -> list[np.ndarray]:
    """The lattice of ``h`` mm of a source's grid along each axis (spec section 4.5): as many steps
    as fit in the field of view, from the last one before the header's centre."""
    count = int(np.floor(n * mm / h + 1e-9)) + 1
    near, far = centre(n, mm)
    first = [-int(np.floor(c / h + 1e-9)) for c in (near, far, far)]
    return [h * np.arange(f, f + count) for f in first]


def places(n: int, mm: float) -> np.ndarray:
    """Every voxel's place in the frame."""
    g = np.stack(np.meshgrid(*[np.arange(n, dtype=float)] * 3, indexing="ij"))
    f = frame(n, mm)
    return np.einsum("ij,jxyz->ixyz", f[:3, :3], g) + f[:3, 3][:, None, None, None]


def write(folder: Path, name: str, arr: np.ndarray, mm: float) -> list[Path]:
    """A 4dfp image and its header (the lines ``gauss_4dfp`` writes), on ``arr``'s grid with voxels
    of ``mm``."""
    n = arr.shape[0]
    near, far = centre(n, mm)
    lines = ["INTERFILE\t:=", "version of keys\t:= 3.3", "number format\t\t:= float",
             f"name of data file\t:= {name}.4dfp.img", "number of bytes per pixel\t:= 4",
             "imagedata byte order\t:= littleendian", "orientation\t\t:= 2",
             "number of dimensions\t:= 4", *(f"matrix size [{d}]\t:= {n}" for d in (1, 2, 3)),
             "matrix size [4]\t:= 1", *(f"scaling factor (mm/pixel) [{d}]\t:= {mm:.6f}" for d in (1, 2, 3)),
             f"mmppix\t:= {mm:10.6f}{-mm:10.6f}{-mm:10.6f}",
             f"center\t:= {near:10.4f}{-far:10.4f}{-far:10.4f}"]  # fmt: skip
    ifh, img = folder / f"{name}.4dfp.ifh", folder / f"{name}.4dfp.img"
    ifh.write_text("\n".join(lines) + "\n")
    arr.astype("<f4").transpose(2, 1, 0).tofile(img)
    return [img, ifh]


def noise(n: int, mm: float, seed: int, ball: float) -> np.ndarray:
    """White noise within ``ball`` mm of the frame's origin, zeros beyond."""
    v = np.random.default_rng(seed).uniform(50, 150, (n, n, n))
    return np.where((places(n, mm) ** 2).sum(0) <= ball**2, v, 0.0).astype(np.float32)


def similarity(t: np.ndarray, tmm: float, m: np.ndarray | None, s: np.ndarray, smm: float,
               h: float, move: tuple[float, float, float] = (0, 0, 0)) -> tuple[int, float, float]:  # fmt: skip
    """The spec's similarity on the lattice of ``h`` mm: points compared, eta, q."""
    nt, ns = t.shape[0], s.shape[0]
    x = np.stack(np.meshgrid(*lattice(ns, smm, h), indexing="ij")).reshape(3, -1)
    one = np.ones(x.shape[1])
    ut = (np.linalg.inv(frame(nt, tmm)) @ np.vstack([x, one]))[:3]
    us = (np.linalg.inv(frame(ns, smm)) @ np.vstack([x + np.array(move)[:, None], one]))[:3]
    keep = ((ut >= 0) & (ut <= nt - 1) & (us >= 0) & (us <= ns - 1)).all(0)
    ut, us = ut[:, keep], us[:, keep]
    if m is not None:
        at = np.stack([np.ceil(ut[0]), np.floor(ut[1]), np.ceil(ut[2])]).astype(int)
        inside = m[at[0], at[1], at[2]] != 0
        ut, us = ut[:, inside], us[:, inside]
    a = ndimage.map_coordinates(t.astype(float), ut, order=1, mode="nearest")
    b = ndimage.map_coordinates(s.astype(float), us, order=1, mode="nearest")
    return a.size, float((a * b).sum() / np.sqrt((a * a).sum() * (b * b).sum())), float(a.sum() / b.sum())  # fmt: skip


def grid_rows(text: str) -> list[list[float]]:
    """The translation grid's lines: x, y, z, rank, q."""
    return [[float(line[i : i + 10]) for i in range(0, 50, 10)] for line in text.splitlines()
            if len(line) == 50 and re.fullmatch(r"(?:[ -]*\d+\.\d{4}){5}", line)]  # fmt: skip


def cmd_sampling(args: argparse.Namespace) -> int:
    out = {}
    for name, (nt, tmm), (ns, smm), mode, masked in (
        ("target_8mm", (32, 8.0), (256, 1.0), 1283, True),
        ("target_4mm", (64, 4.0), (256, 1.0), 1283, True),
        ("both_8mm", (32, 8.0), (32, 8.0), 1283, True),
        ("both_8mm_no_mask", (32, 8.0), (32, 8.0), 1283, False),
        ("grid_target_8mm", (32, 8.0), (256, 1.0), 4355, False),
        ("grid_target_8mm_source_4mm", (32, 8.0), (64, 4.0), 4355, False),
        ("grid_source_8mm", (256, 1.0), (32, 8.0), 4355, False),
    ):
        folder = probe.work() / "atlas-grid" / name
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        # (the grids' cases: noise up to the faces, so that every point left out shows)
        ball = 90.0 if mode != 4355 else 1e9
        t, s = noise(nt, tmm, 5, ball), noise(ns, smm, 6, ball)
        m = ((places(nt, tmm) ** 2).sum(0) <= 70**2).astype(np.float32) if masked else None
        files = write(folder, "tgt", t, tmm) + write(folder, "src", s, smm)
        if m is not None:
            files += write(folder, "msk", m, tmm)
        probe.write_t4(folder / "reg_t4", np.eye(4), 1.0)
        argv = ["imgreg_4dfp", "tgt", "msk" if masked else "none", "src", "none", "reg_t4", str(mode)]  # fmt: skip
        done = probe.run(argv, folder, "fs-talairach-cleanroom-imgreg",
                         inputs=[*files, folder / "reg_t4"],
                         never="a black-box probe: the t4 file is read and rewritten in place")  # fmt: skip
        text = done.text("stdout")
        if mode == 4355:
            rows = grid_rows(text)
            rank = q = 0.0
            for row in rows:
                n, eta, ratio = similarity(t, tmm, m, s, smm, 9.0, tuple(row[:3]))
                rank, q = max(rank, abs(n * eta - row[3])), max(q, abs(ratio - row[4]))
            out[name] = {"rows": len(rows), "largest_rank_difference": rank, "largest_q_difference": q}  # fmt: skip
        else:
            eta, q = map(float, re.search(r"eta,q\s+(\S+)\s+(\S+)", text).groups())
            n, model_eta, model_q = similarity(t, tmm, m, s, smm, 5.0)
            out[name] = {"printed": [eta, q], "points": n, "model": [round(model_eta, 6), round(model_q, 6)]}  # fmt: skip
        out[name]["exit"] = done.returncode
        print(name, out[name])
    store("sampling", out)
    return 0


#: Source grids (voxels per axis, mm) for ``reach``: 1 to 12 mm, odd and even.
REACH = ((150, 1.0), (151, 1.0), (156, 1.0), (157, 1.0), (160, 1.0), (163, 1.0), (176, 1.0), (178, 1.0),
         (80, 2.0), (81, 2.0), (88, 2.0), (64, 3.0), (48, 4.0), (44, 4.0), (45, 4.0), (50, 5.0), (28, 6.0), (30, 6.0),
         (33, 7.0), (24, 8.0), (31, 8.0), (20, 9.0), (26, 10.0), (21, 12.0))  # fmt: skip


def cmd_reach(args: argparse.Namespace) -> int:
    """Which lattice points a source's grid gives: the translation grids' 507 rows, and the first
    ``eta,q`` of a rigid call (the 5 mm lattice) at two t4 that take its far points inside."""
    out = {}
    t = noise(32, 8.0, 5, 1e9)
    for ns, smm in REACH:
        folder = probe.work() / "atlas-grid" / "reach" / f"{ns}_{smm:g}mm"
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        s = noise(ns, smm, 6, 1e9)
        files = write(folder, "tgt", t, 8.0) + write(folder, "src", s, smm)
        rec = {"grid_rank": 0.0, "grid_q": 0.0, "rows": 0, "local_eta": 0.0, "local_q": 0.0}
        for mode, start in ((4355, (0, 0, 0)), (4355, (15, 0, 0)), (4355, (-15, 0, 0)),
                            (1283, (7, 9, 8)), (1283, (-7, -9, -8))):  # fmt: skip
            t4 = np.eye(4)
            t4[:3, 3] = start
            probe.write_t4(folder / "reg_t4", t4, 1.0)
            text = probe.run(["imgreg_4dfp", "tgt", "none", "src", "none", "reg_t4", str(mode)], folder,
                             "fs-talairach-cleanroom-imgreg", inputs=[*files, folder / "reg_t4"],
                             never="a black-box probe: the t4 file is read and rewritten in place").text("stdout")  # fmt: skip
            if mode == 1283:
                eta, q = map(float, re.search(r"eta,q\s+(\S+)\s+(\S+)", text).groups())
                _n, e, r = similarity(t, 8.0, None, s, smm, 5.0, start)
                rec["local_eta"] = max(rec["local_eta"], abs(e - eta))
                rec["local_q"] = max(rec["local_q"], abs(r - q))
                continue
            for row in grid_rows(text)[:: 1 if start[0] == 0 else 13]:
                n, e, r = similarity(t, 8.0, None, s, smm, 9.0, tuple(row[:3]))
                rec["grid_rank"] = max(rec["grid_rank"], abs(n * e - row[3]))
                rec["grid_q"] = max(rec["grid_q"], abs(r - row[4]))
                rec["rows"] += 1
        shutil.rmtree(folder)
        out[f"{ns} x {smm:g} mm"] = {k: round(v, 6) for k, v in rec.items()}
        print(f"{ns} x {smm:g} mm", out[f"{ns} x {smm:g} mm"], flush=True)
    store("reach", out)
    return 0


def brightness(p: np.ndarray) -> np.ndarray:
    """A head-like image: an ellipsoid with two brighter blobs and a darker one."""

    def blob(centre: tuple, radii: tuple) -> np.ndarray:
        return np.clip(1 - sum(((p[a] - centre[a]) / radii[a]) ** 2 for a in range(3)), 0, None)

    head = blob((0, 0, 0), (80, 95, 85))
    v = 1000 * head + 1500 * blob((30, 20, 10), (35, 30, 25)) + 900 * blob((-25, -35, 20), (25, 40, 30))  # fmt: skip
    return np.clip(v - 600 * blob((5, 40, -30), (30, 20, 25)) * (head > 0), 0, None)


def linked_home(home: Path, small_mask: bool) -> list[Path]:
    """A FREESURFER_HOME of links to the official one, with the small atlas (and mask)."""
    real = probe.fs_home()
    (home / "average").mkdir(parents=True)
    for e in os.scandir(real):
        if e.name != "average":
            os.symlink(e.path, home / e.name)
    for e in os.scandir(real / "average"):
        if not (small_mask and e.name.startswith(MASK)):
            os.symlink(e.path, home / "average" / e.name)
    x = places(32, 8.0)
    files = write(home / "average", "small", brightness(x), 8.0)
    if small_mask:
        files += write(home / "average", MASK, np.where((x**2).sum(0) < 75**2, 15.0, 0.0), 8.0)
    return files


def write_head(path: Path) -> None:
    """The small atlas seen through :data:`TRUE`, as a volume of 32^3 voxels of 8 mm."""
    back = np.linalg.inv(TRUE)
    seen = np.einsum("ij,jxyz->ixyz", back[:3, :3], places(32, 8.0)) + back[:3, 3][:, None, None, None]  # fmt: skip
    voxels = np.clip(np.rint(brightness(seen) / 10), 0, 255).astype(np.uint8)
    header = struct.pack(">7ih15f", 1, 32, 32, 32, 1, 0, 0, 1, 8, 8, 8, -1, 0, 0, 0, 0, -1, 0, 1, 0, 4, -3, 2.5)  # fmt: skip
    probe.write_mgz(path, header.ljust(284, b"\0") + voxels.transpose(2, 1, 0).tobytes())


def distances(freesurfer: Path, folder: Path) -> dict:
    """The clean room's two transforms (``<folder>/<mode>/t.xfm``) against FreeSurfer's: reproduced
    against it as it is, corrected against it with the atlas's own grid in place of MNI305's; over
    points within 70 mm of the origin (reproduced: an eighth of that, where FreeSurfer's puts it)."""
    out = {}
    mni305 = np.array([[-1, 0, 0, 128], [0, 0, 1, -128], [0, -1, 0, 128], [0, 0, 0, 1.0]])
    for mode, side, centre in (("reproduce", 8.0, (112, -112, 112)), ("fix", 70.0, (0, 0, 0))):
        want = probe.read_xfm(freesurfer)
        if mode == "fix":
            want = mni305 @ np.diag([8.0, 8.0, 8.0, 1.0]) @ np.linalg.inv(mni305) @ want
        there = np.random.default_rng(1).uniform(-side, side, (3, 5000)) + np.array(centre)[:, None]
        points = np.linalg.inv(want) @ np.vstack([there, np.ones(5000)])
        got = probe.read_xfm(folder / mode / "t.xfm")
        d = np.linalg.norm(((got - want) @ points)[:3], axis=0)
        out[mode] = {"mean": float(d.mean()), "max": float(d.max())}
    return out


def cmd_run(args: argparse.Namespace) -> int:
    top = probe.work() / "atlas-grid" / "run"
    shutil.rmtree(top, ignore_errors=True)
    call = ["--i", "in.mgz", "--xfm", "out/t.xfm", "--atlas", "small"]
    out: dict = {}
    for name, small in (("standard_mask", False), ("small_mask", True)):
        home, folder = top / name / "home", top / name / "run"
        files = linked_home(home, small)
        folder.mkdir()
        write_head(folder / "in.mgz")
        done = probe.run(["talairach_avi", *call], folder, "fs-talairach-cleanroom-atlasgrid",
                         inputs=[*probe.atlas_inputs(), *files, folder / "in.mgz"],
                         env_extra={"FREESURFER_HOME": str(home), "FREESURFER": str(home)},
                         never="a FREESURFER_HOME of links: the key does not hold its files")  # fmt: skip
        log = (folder / "out" / "talairach_avi.log").read_text().splitlines()
        rec: dict = {"exit": done.returncode, "stdout_first": done.text("stdout").splitlines()[0],
                     "mismatch_line": any(s.endswith("mismatch") for s in log)}  # fmt: skip
        if done.returncode == 0:
            rec["xfm"] = probe.read_xfm(folder / "out" / "t.xfm")[:3].tolist()
        for mode in ("reproduce", "fix") if args.program else ():
            env = {"PATH": "/usr/bin:/bin", "HOME": str(folder), "LC_ALL": "C"}
            r = subprocess.run([str(args.program.resolve()), "--upstream-defects", mode, "--atlases",
                                str(home / "average"), *call[:3], f"{mode}/t.xfm", *call[4:]],
                               cwd=folder, env=env, capture_output=True, text=True, timeout=300)  # fmt: skip
            rec[mode] = {"exit": r.returncode, "stdout_first": r.stdout.splitlines()[0],
                         "notice": "FS-1736" in r.stderr}  # fmt: skip
        if args.program and done.returncode == 0:
            for mode, d in distances(folder / "out" / "t.xfm", folder).items():
                rec[mode]["displacement_mm"] = d
        out[name] = rec
        print(name, json.dumps(rec, indent=1))
    store("run", out)
    return 0


def write_crop(path: Path, head: str, high: tuple[int, int, int]) -> str:
    """A head's recorded ``orig_nu.mgz`` cropped to the voxels from (4, 6, 2) to ``high``, each at
    its scanner place; the sizes."""
    data, m, raw = probe.read_mgz(probe.subject_mri(head) / "orig_nu.mgz")
    low = np.array([4, 6, 2])
    d = data[tuple(slice(a, b) for a, b in zip(low, high, strict=True))]
    n = np.array(d.shape)
    header = bytearray(raw[:284])
    header[4:16] = struct.pack(">3i", *map(int, n))
    header[78:90] = struct.pack(">3f", *(m @ np.append(low + n / 2, 1))[:3])
    probe.write_mgz(path, bytes(header) + d.transpose(2, 1, 0).astype(np.uint8).tobytes())
    return "x".join(map(str, n))


def cmd_odd(args: argparse.Namespace) -> int:
    pts, out = probe.brain_points(args.head), {}
    for high in ((252, 254, 250), (251, 254, 250), (252, 253, 250), (252, 254, 249), (251, 253, 249)):  # fmt: skip
        folder = probe.work() / "atlas-grid" / "odd" / args.head / "x".join(map(str, high))
        shutil.rmtree(folder, ignore_errors=True)
        (folder / "mine").mkdir(parents=True)
        name = write_crop(folder / "in.mgz", args.head, high)
        os.symlink(folder / "in.mgz", folder / "mine" / "in.mgz")
        call = ["--i", "in.mgz", "--xfm", "out/t.xfm"]
        done = probe.run(["talairach_avi", *call], folder, "fs-talairach-cleanroom-odd",
                         inputs=[*probe.atlas_inputs(), folder / "in.mgz"], outputs=[folder / "out"])  # fmt: skip
        subprocess.run([str(args.program.resolve()), "--atlases", str(probe.fs_home() / "average"), *call],
                       cwd=folder / "mine", env={"PATH": "/usr/bin:/bin", "HOME": str(folder)}, check=True,
                       capture_output=True, timeout=300)  # fmt: skip
        official = probe.read_xfm(folder / "out" / "t.xfm")
        out[name] = probe.measures(official, probe.read_xfm(folder / "mine" / "out" / "t.xfm"), pts)
        print(name, "exit", done.returncode, out[name])
    store("odd", {args.head: out})
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("sampling").set_defaults(fn=cmd_sampling)
    sub.add_parser("reach").set_defaults(fn=cmd_reach)
    p = sub.add_parser("run")
    p.add_argument("--program", type=Path, help="the clean room's program (candidate/)")
    p.set_defaults(fn=cmd_run)
    p = sub.add_parser("odd")
    p.add_argument("--program", type=Path, required=True)
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_odd)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
