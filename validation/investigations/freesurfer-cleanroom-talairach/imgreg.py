#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Black-box probes of ``imgreg_4dfp`` (FreeSurfer 8.2.0's copy) on designed synthetic 4dfp images.

``imgreg_4dfp`` is RUN, never opened. Each case writes a target, a mask and a source image (256^3
float32, 1 mm, the headers ``gauss_4dfp`` writes for the recorded heads) and a t4 file, runs one
registration call and reads what it prints: the first ``eta,q`` line (the similarity and the
intensity ratio at the t4 given, before any move), the translation grid's lines (mode 4355), the
profiles and the final report. The same numbers are computed here from the images under candidate
definitions (which voxels are summed, how the source is sampled, which normalisation), so the one
that reproduces the program's numbers is the behaviour the spec states.

    python -P imgreg.py cases [names...]   # the cases below -> results/imgreg.json
    python -P imgreg.py model              # the similarity against every number printed
    python -P imgreg.py search             # the local search against every parameters block printed
    python -P imgreg.py schedule           # the search's schedule against every log
    python -P imgreg.py frame              # the frame for odd and even source grids

Every run goes through the oracle-output cache (``probe.run``; never cached: the program rewrites
its t4 file in place).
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

N = 256
#: The frame's origin in voxels (spec section 4.2: x = A v + b, A = diag(-1, -1, 1), b = (128, 128, -127)).
ORIGIN = np.array([128.0, 128.0, 127.0])


def work() -> Path:
    return probe.work() / "imgreg"


def ifh_text(name: str) -> str:
    """The header ``gauss_4dfp`` wrote for a recorded head (256^3, 1 mm, float, little endian),
    with the data file's name replaced."""
    src = probe.work() / "steps" / "ds000005-sub-01" / "recorded" / "talsrcimg_g11.4dfp.ifh"
    text = src.read_text()
    return re.sub(r"(name of data file\s*:=\s*)\S+", rf"\g<1>{name}.4dfp.img", text)


def write_4dfp(folder: Path, name: str, arr: np.ndarray) -> list[Path]:
    """``arr`` as ``[i, j, k]`` (first index fastest in the file)."""
    img = folder / f"{name}.4dfp.img"
    arr.astype("<f4").transpose(2, 1, 0).tofile(img)
    ifh = folder / f"{name}.4dfp.ifh"
    ifh.write_text(ifh_text(name))
    return [img, ifh]


def frame() -> np.ndarray:
    f = np.eye(4)
    f[:3, :3], f[:3, 3] = probe.FRAME_A, probe.FRAME_B
    return f


def vox2vox(t4: np.ndarray) -> np.ndarray:
    f = frame()
    return np.linalg.inv(f) @ t4 @ f


def coords() -> np.ndarray:
    return np.stack(np.meshgrid(*(np.arange(N, dtype=np.float64),) * 3, indexing="ij"), axis=0)


def ball(radius: float, centre: np.ndarray = ORIGIN) -> np.ndarray:
    c = coords()
    r2 = sum((c[a] - centre[a]) ** 2 for a in range(3))
    return r2 <= radius * radius


def smooth_field(seed: int, sigma: float = 4.0) -> np.ndarray:
    from scipy import ndimage

    rng = np.random.default_rng(seed)
    g = ndimage.gaussian_filter(rng.standard_normal((N, N, N)), sigma)
    return g / g.std()


def sample(src: np.ndarray, pts: np.ndarray, order: int = 1) -> np.ndarray:
    from scipy import ndimage

    return ndimage.map_coordinates(src, pts, order=order, mode="constant", cval=0.0)


def run_case(name: str, target: np.ndarray, mask: np.ndarray | None, source: np.ndarray,
             t4: np.ndarray, mode: int) -> dict:  # fmt: skip
    folder = work() / name
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    files = write_4dfp(folder, "tgt", target) + write_4dfp(folder, "src", source)
    if mask is not None:
        files += write_4dfp(folder, "msk", mask)
    probe.write_t4(folder / "reg_t4", t4, 1.0)
    files.append(folder / "reg_t4")
    argv = ["imgreg_4dfp", "tgt", "msk" if mask is not None else "none", "src", "none", "reg_t4",
            str(mode)]  # fmt: skip
    done = probe.run(argv, folder, "fs-talairach-cleanroom-imgreg", inputs=files,
                     never="a black-box probe: the t4 file is read and rewritten in place")  # fmt: skip
    out = done.text("stdout")
    (folder / "stdout.txt").write_text(out)
    rec: dict = {"status": done.returncode}
    m = re.search(r"eta,q\s+(\S+)\s+(\S+)", out)
    if m:
        rec["eta0"], rec["q0"] = float(m.group(1)), float(m.group(2))
    etas = re.findall(r"eta,q\s+(\S+)\s+(\S+)", out)
    if etas:
        rec["eta_last"], rec["q_last"] = float(etas[-1][0]), float(etas[-1][1])
    grid = re.findall(r"^\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*$",
                      out, flags=re.M)  # fmt: skip
    if grid:
        rec["grid"] = [[float(x) for x in row] for row in grid]
    rec["t4_out"] = probe.read_t4(folder / "reg_t4").tolist()
    rec["t4_scale"] = probe.read_t4_scale(folder / "reg_t4")
    return rec


def candidates(target: np.ndarray, mask: np.ndarray | None, source: np.ndarray,
               t4: np.ndarray) -> dict:  # fmt: skip
    """The similarity and ratio under candidate definitions, at ``t4``."""
    sel = (mask != 0) if mask is not None else np.ones(target.shape, bool)
    u = np.argwhere(sel).T.astype(np.float64)
    w = mask[sel].astype(np.float64) if mask is not None else np.ones(u.shape[1])
    t = target[sel].astype(np.float64)
    v = vox2vox(t4)
    pts = v[:3, :3] @ u + v[:3, 3:4]
    s = sample(source.astype(np.float64), pts)
    inside = np.all((pts >= 0) & (pts <= N - 1), axis=0)
    res = {}

    def stats(tag: str, keep: np.ndarray, ww: np.ndarray) -> None:
        tt, ss, wk = t[keep], s[keep], ww[keep]
        sts, sss, stt = (wk * tt * ss).sum(), (wk * ss * ss).sum(), (wk * tt * tt).sum()
        res[tag] = {
            "n": int(keep.sum()),
            "cos": sts / np.sqrt(stt * sss),
            "pearson": float(np.corrcoef(tt, ss)[0, 1]) if keep.sum() > 2 else None,
            "ts_ss": sts / sss,
            "tt_ts": stt / sts,
            "sqrt_tt_ss": np.sqrt(stt / sss),
            "sum_ts": sts,
            "sum_ss": sss,
            "sum_tt": stt,
        }

    ones = np.ones_like(w)
    stats("all", np.ones(t.size, bool), ones)
    stats("inside", inside, ones)
    stats("t_nonzero", t != 0, ones)
    stats("weighted", np.ones(t.size, bool), w)
    for k in (2, 3, 4):
        for off in range(k):
            keep = np.all((u % k) == off, axis=0)
            stats(f"lattice{k}_off{off}", keep, ones)
    return res


def t4_translation(d: tuple[float, float, float]) -> np.ndarray:
    m = np.eye(4)
    m[:3, 3] = d
    return m


def t4_rotation_x(deg: float) -> np.ndarray:
    c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
    return np.array([[1, 0, 0, 0], [0, c, -s, 0], [0, s, c, 0], [0, 0, 0, 1.0]])


def cmd_cases(args: argparse.Namespace) -> int:
    inner = ball(60.0)
    outer = ball(75.0)
    base = np.where(outer, 100.0 + 20.0 * smooth_field(1), 0.0)
    other = np.where(outer, 100.0 + 20.0 * smooth_field(2), 0.0)
    noise = np.where(outer, np.random.default_rng(3).uniform(50.0, 150.0, (N, N, N)), 0.0)
    mask1 = inner.astype(np.float64)
    half = np.where(inner, np.where(coords()[0] < ORIGIN[0], 1.0, 3.0), 0.0)
    ident = np.eye(4)
    cases = {
        "self": (base, mask1, base, ident, 1283),
        "scale2": (base, mask1, 2.0 * base, ident, 1283),
        "offset50": (base, mask1, np.where(outer, base + 50.0, 0.0), ident, 1283),
        "other": (base, mask1, other, ident, 1283),
        "noise": (base, mask1, noise, ident, 1283),
        "noise_mask15": (base, 15.0 * mask1, noise, ident, 1283),
        "noise_maskhalf": (base, half, noise, ident, 1283),
        "other_shift": (base, mask1, other, t4_translation((0.3, -0.7, 0.45)), 1283),
        "other_rot": (
            base,
            mask1,
            other,
            t4_rotation_x(7.0) @ t4_translation((1.3, 2.2, -0.6)),
            1283,
        ),
        "other_out": (base, mask1, other, t4_translation((90.0, 0.0, 0.0)), 1283),
        "nomask_other": (base, None, other, ident, 1283),
        # mode 4355: the translation grid (its fourth and fifth columns)
        "grid_self": (base, None, base, ident, 4355),
        "grid_src2": (base, None, 2.0 * base, ident, 4355),
        "grid_tgt2": (2.0 * base, None, base, ident, 4355),
        "grid_other": (base, None, other, ident, 4355),
        "grid_other_mask": (base, mask1, other, ident, 4355),
        "grid_noise_mask": (base, mask1, noise, ident, 4355),
        "grid_offset50": (base, None, np.where(outer, base + 50.0, 0.0), ident, 4355),
    }
    path = probe.RESULTS / "imgreg.json"
    old = json.loads(path.read_text()) if path.exists() else {}
    if "other_rot" in old:
        # the rigid call's own t4 read back by a rigid and by an affine call (section 8, FS-1735)
        back = np.array(old["other_rot"]["t4_out"])
        cases["again_1283"] = (base, mask1, other, back, 1283)
        cases["again_3335"] = (base, mask1, other, back, 3335)
    names = args.names or list(cases)
    for name in names:
        tgt, msk, src, t4, mode = cases[name]
        rec = run_case(name, tgt, msk, src, t4, mode)
        rec["t4_in"], rec["mode"] = t4.tolist(), mode
        rec["model"] = candidates(tgt, msk, src, t4)
        old[name] = rec
        print(name, "exit", rec["status"], "eta0", rec.get("eta0"), "q0", rec.get("q0"))
        for tag, c in rec["model"].items():
            if tag in ("all", "inside", "t_nonzero", "weighted") or args.verbose:
                print(f"   {tag:16s} n {c['n']:8d} cos {c['cos']:.6f} pearson {c['pearson']:.6f} "
                      f"ts/ss {c['ts_ss']:.6f} tt/ts {c['tt_ts']:.6f} sqrt {c['sqrt_tt_ss']:.6f}")  # fmt: skip
    path.write_text(probe.scrub(json.dumps(old, indent=1, default=float)) + "\n")
    return 0


#: Source grids for the frame probe (dimensions, voxel size in mm): odd and even sizes.
FRAME_GRIDS = (((255, 255, 255), 1.0), ((175, 241, 257), 1.0), ((127, 129, 131), 2.0),
               ((256, 256, 256), 1.0), ((176, 240, 256), 1.2))  # fmt: skip


def cmd_frame(args: argparse.Namespace) -> int:
    """``compute_vox2vox`` with source headers of odd and even sizes and the identity t4: the
    source's frame ``x = A_s v + b_s`` from ``V = F_s^-1 F_t`` (``F_t`` the atlas's, section 4.2)."""
    target = str(probe.fs_home() / "average" / "711-2C_as_mni_average_305")
    template = (
        probe.work() / "steps" / "ds000005-sub-01" / "recorded" / "talsrcimg.4dfp.ifh"
    ).read_text()
    out = {}
    for dims, mm in FRAME_GRIDS:
        name = "x".join(map(str, dims)) + f"_{mm:g}mm"
        folder = work() / "frame" / name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        text = template
        for d, n in enumerate(dims, 1):
            text = re.sub(rf"(matrix size \[{d}\]\s*:=\s*)\d+", rf"\g<1>{n}", text)
            text = re.sub(
                rf"(scaling factor \(mm/pixel\) \[{d}\]\s*:=\s*)[0-9.]+", rf"\g<1>{mm:.6f}", text
            )
        (folder / "talsrcimg.4dfp.ifh").write_text(text)
        probe.write_t4(folder / "identity_t4", np.eye(4), 1.0)
        done = probe.run(["compute_vox2vox", "talsrcimg", "identity_t4", target], folder,
                         "fs-talairach-cleanroom-vox2vox",
                         inputs=[folder / "talsrcimg.4dfp.ifh", folder / "identity_t4",
                                 Path(target + ".4dfp.ifh")])  # fmt: skip
        if done.returncode != 0:
            out[name] = {"status": done.returncode}
            continue
        v = probe.read_vox2vox(folder / "identity_t4_vox2vox.txt")
        f_s = frame() @ np.linalg.inv(v)
        n = np.array(dims, dtype=float)
        model = np.array([mm * n[0] / 2, mm * n[1] / 2, -mm * (n[2] / 2 - 1)])
        model_int = np.array([mm * (dims[0] // 2), mm * (dims[1] // 2), -mm * (dims[2] // 2 - 1)])
        out[name] = {"status": 0, "A_s": np.diag(f_s[:3, :3]).round(6).tolist(),
                     "b_s": f_s[:3, 3].round(4).tolist(),
                     "b_model_half": model.tolist(), "b_model_floor": model_int.tolist(),
                     "max_abs_vs_half": float(np.abs(f_s[:3, 3] - model).max()),
                     "max_abs_vs_floor": float(np.abs(f_s[:3, 3] - model_int).max())}  # fmt: skip
        print(name, out[name])
    path = probe.RESULTS / "frame.json"
    path.write_text(json.dumps(out, indent=1) + "\n")
    return 0


# ---------------------------------------------------------------- the model, checked

#: The lattices observed (section 4.5): every local stage's first ``eta,q`` and the affine stages'
#: search run over the frame's points at multiples of 5 mm, the rigid stage's search (its log says
#: ``del 12.0``) over multiples of 12 mm, the translation grid's over multiples of 9 mm.
LATTICE_LOCAL_MM = 5.0
LATTICE_RIGID_MM = 12.0
LATTICE_GRID_MM = 9.0
RIGID_MODE = 1283


class Model:
    """The similarity as the spec states it: target points on the frame's lattice of ``h`` mm
    inside the target's grid and its mask (nonzero), each mapped by the t4 into the source and
    sampled there trilinearly; points whose source position is outside ``[0, n - 1]`` on any axis
    are left out. ``eta`` = cosine, ``q`` = sum(t) / sum(s), the grid's rank = n * eta."""

    def __init__(self, target: np.ndarray, mask: np.ndarray | None, source: np.ndarray, h: float):
        k = int(130 // h)
        g = np.arange(-k, k + 1) * h
        x = np.stack(np.meshgrid(g, g, g, indexing="ij"), axis=0).reshape(3, -1)
        fi = np.linalg.inv(frame())
        u = fi[:3, :3] @ x + fi[:3, 3:4]
        u = u[:, np.all((u >= 0) & (u <= N - 1), axis=0)]
        ui = np.rint(u).astype(int)
        keep = (mask[ui[0], ui[1], ui[2]] != 0) if mask is not None else np.ones(u.shape[1], bool)
        self.u = u[:, keep]
        self.t = target[ui[0][keep], ui[1][keep], ui[2][keep]].astype(np.float64)
        self.source = source.astype(np.float64)

    def __call__(self, t4: np.ndarray) -> tuple[int, float, float]:
        v = vox2vox(t4)
        p = v[:3, :3] @ self.u + v[:3, 3:4]
        ins = np.all((p >= 0) & (p <= N - 1), axis=0)
        s = sample(self.source, p[:, ins])
        t = self.t[ins]
        return (
            int(ins.sum()),
            float((t * s).sum() / np.sqrt((t * t).sum() * (s * s).sum())),
            float(t.sum() / s.sum()),
        )


AFFINE_ELEMENTS = ((0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1))


def curvatures(model: Model, t4: np.ndarray, radii: list[float]) -> list[float]:
    """The final report's numbers: 1 - eta at 7 points -3..3 x radius / 3 along each affine
    parameter (translations in mm, the 3 x 3 elements in percent), the least-squares parabola's
    quadratic coefficient per unit squared, x 100000."""
    k = np.arange(-3, 4)
    w = k * k - 4.0
    out = []
    for p, r in enumerate(radii):
        prof = []
        for step in k * r / 3.0:
            m = t4.copy()
            if p < 3:
                m[p, 3] += step
            else:
                i, j = AFFINE_ELEMENTS[p - 3]
                m[i, j] += step / 100.0
            prof.append(1.0 - model(m)[1])
        out.append(float((np.array(prof) * w).sum() / 84.0 / (r / 3.0) ** 2 * 1e5))
    return out


def read_4dfp_case(folder: Path, name: str) -> np.ndarray | None:
    img = folder / f"{name}.4dfp.img"
    if not img.exists():
        return None
    return np.fromfile(img, dtype="<f4").reshape(N, N, N).transpose(2, 1, 0)


GRID_ROW = (
    r"^\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*(-?\d+\.\d{4})\s*$"
)


def cmd_model(args: argparse.Namespace) -> int:
    """The model above against every number the program printed: the synthetic cases' first
    ``eta,q`` (local modes) and grid rows (mode 4355); on a head's step-by-step run (``probe.py
    steps``): both grids, each local stage's first and last ``eta,q`` at the t4 it read and wrote,
    and the final report's twelve curvatures."""
    res: dict = {"synthetic": {}, "head": {}}
    cases = json.loads((probe.RESULTS / "imgreg.json").read_text())
    for name, rec in cases.items():
        folder = work() / name
        tgt, src = read_4dfp_case(folder, "tgt"), read_4dfp_case(folder, "src")
        if tgt is None or src is None:
            continue
        msk = read_4dfp_case(folder, "msk")
        start = np.array(cases[name].get("t4_in", np.eye(4).tolist()))
        if "grid" in rec:
            model = Model(tgt, msk, src, LATTICE_GRID_MM)
            e4, e5 = [], []
            for row in rec["grid"]:
                m = start.copy()
                m[:3, 3] = row[:3]
                n, eta, q = model(m)
                e4.append(abs(row[3] - n * eta))
                e5.append(abs(row[4] - q))
            res["synthetic"][name] = {
                "rows": len(e4),
                "rank_max_abs": max(e4),
                "q_max_abs": max(e5),
            }
        else:
            model = Model(tgt, msk, src, LATTICE_LOCAL_MM)
            n, eta, q = model(start)
            out = {"n": n, "eta0": rec.get("eta0"), "model_eta": round(eta, 6), "q0": rec.get("q0"),
                   "model_q": round(q, 6)}  # fmt: skip
            back = np.array(rec["t4_out"])
            if rec["mode"] == RIGID_MODE:
                model = Model(tgt, msk, src, LATTICE_RIGID_MM)
            out["eta_last"], out["model_eta_at_written_t4"] = (
                rec.get("eta_last"),
                round(model(back)[1], 6),
            )
            res["synthetic"][name] = out
        print(name, res["synthetic"][name])
    # a head's step-by-step run
    head = args.head
    folder = probe.work() / "steps" / head / "recorded"
    avg = probe.fs_home() / "average"
    atlas = probe.read_4dfp(avg / "711-2C_as_mni_average_305")
    mask = probe.read_4dfp(avg / "711-2B_as_mni_average_305_mask")
    blurred = probe.read_4dfp(folder / "talsrcimg_g11")
    snap = folder / "snap"
    logs = folder / "logs"
    for label, use_mask in (("06-reg1_4355_nomask", None), ("07-reg2_4355", mask)):
        model = Model(atlas, use_mask, blurred, LATTICE_GRID_MM)
        rows = [
            [float(x) for x in r]
            for r in re.findall(GRID_ROW, (logs / f"{label}.txt").read_text(), re.M)
        ]
        e4, e5 = [], []
        for row in rows:
            m = np.eye(4)
            m[:3, 3] = row[:3]
            n, eta, q = model(m)
            e4.append(abs(row[3] - n * eta))
            e5.append(abs(row[4] - q))
        res["head"][label] = {"rows": len(rows), "rank_max_abs": max(e4), "q_max_abs": max(e5),
                              "rank_max_rel": max(a / r[3] for a, r in zip(e4, rows, strict=True))}  # fmt: skip
        print(label, res["head"][label])
    model = Model(atlas, mask, blurred, LATTICE_LOCAL_MM)
    rigid = Model(atlas, mask, blurred, LATTICE_RIGID_MM)
    t4 = f"{probe.T4}"
    pairs = (("08-reg3_1283", "07-reg2_4355"), ("09-reg4_3335", "08-reg3_1283"),
             ("10-reg5_2311", "09-reg4_3335"), ("11-reg6_2311", "10-reg5_2311"))  # fmt: skip
    for label, before in pairs:
        t_in, t_out = probe.read_t4(snap / before / t4), probe.read_t4(snap / label / t4)
        eq = re.findall(r"eta,q\s+(\S+)\s+(\S+)", (logs / f"{label}.txt").read_text())
        n0, eta0, q0 = model(t_in)
        _n1, eta1, q1 = (rigid if label.endswith(str(RIGID_MODE)) else model)(t_out)
        res["head"][label] = {"n": n0, "first_logged": [float(x) for x in eq[0]],
                              "first_model": [round(eta0, 6), round(q0, 6)],
                              "last_logged": [float(x) for x in eq[-1]],
                              "last_model_at_written_t4": [round(eta1, 6), round(q1, 6)]}  # fmt: skip
        print(label, res["head"][label])
    final = probe.read_t4(snap / "11-reg6_2311" / t4)
    text = (logs / "11-reg6_2311.txt").read_text()
    block = text.rsplit("100000*second partial in parameter space", 1)[1].splitlines()[1:3]
    logged = [float(x) for x in " ".join(block).replace(".", " ").split()]
    radii = [0.8] * 3 + [2.4] * 9
    got = curvatures(model, final, radii)
    res["head"]["curvatures"] = {"radii": radii, "logged": logged, "model": [round(x, 2) for x in got],
                                 "max_abs": max(abs(a - b) for a, b in zip(logged, got, strict=True))}  # fmt: skip
    print("curvatures", res["head"]["curvatures"])
    (probe.RESULTS / "imgreg-model.json").write_text(json.dumps(res, indent=1) + "\n")
    return 0


# ---------------------------------------------------------------- the local search


def rotation(axis: int, deg: float) -> np.ndarray:
    c, s = np.cos(np.radians(deg)), np.sin(np.radians(deg))
    i, j = ((1, 2), (2, 0), (0, 1))[axis]
    m = np.eye(3)
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = -s, s
    return m


def rigid_t4(p: np.ndarray) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = rotation(2, p[5]) @ rotation(1, -p[4]) @ rotation(0, p[3])
    m[:3, 3] = p[:3]
    return m


def affine_t4(p: np.ndarray) -> np.ndarray:
    m = np.eye(4)
    m[:3, 3] = p[:3]
    for k, (i, j) in enumerate(AFFINE_ELEMENTS):
        m[i, j] += p[3 + k] / 100.0
    return m


def affine_parameters(t4: np.ndarray) -> np.ndarray:
    return np.array([*t4[:3, 3], *(100.0 * (t4[i, j] - (i == j)) for i, j in AFFINE_ELEMENTS)])


#: The local stages (section 4.5): the t4 before, the lattice, the radii before ``rscale``.
STAGES = {
    "08-reg3_1283": ("07-reg2_4355", LATTICE_RIGID_MM, [5.0] * 6),
    "09-reg4_3335": ("08-reg3_1283", LATTICE_LOCAL_MM, [2.0] * 3 + [6.0] * 9),
    "10-reg5_2311": ("09-reg4_3335", LATTICE_LOCAL_MM, [2.0] * 3 + [6.0] * 9),
    "11-reg6_2311": ("10-reg5_2311", LATTICE_LOCAL_MM, [2.0] * 3 + [6.0] * 9),
}


def search(model: Model, make, p: np.ndarray, radii: list[float], shrinking: bool) -> list[tuple]:
    """The local search as section 4.5 states it: one parameter after the other, each moved at once
    to the minimum of the least-squares parabola through seven costs, a move beyond half the radius
    cut to half of the radius grown by 1.15, the iterations counted down from 5 (a cut adds one, to
    at most 7 left) and ended early when no parameter moved by 1 % of its radius."""
    grown, left, out = np.ones(len(p)), 5, []
    k = np.arange(-3, 4)
    while left > 0:
        rscale = 0.3 + 0.1 * left if shrinking else 1.2
        cuts, largest, p = 0, 0.0, p.copy()
        for i in range(len(p)):
            r = radii[i] * rscale * grown[i]
            cost = []
            for step in k * r / 3.0:
                trial = p.copy()
                trial[i] += step
                cost.append(1.0 - model(make(trial))[1])
            cost = np.array(cost)
            move = -((k * cost).sum() / 28.0) / (2.0 * ((k * k - 4) * cost).sum() / 84.0) / 3.0
            if abs(move) > 0.5:
                grown[i] *= 1.15
                r *= 1.15
                move, cuts = np.copysign(0.5, move), cuts + 1
            p[i] += move * r
            largest = max(largest, abs(move))
        out.append((left, round(rscale, 4), cuts, p, 1.0 - model(make(p))[1], largest))
        if largest < 0.01:
            break
        left = min(left + cuts, 8) - 1
    return out


def printed_search(text: str) -> tuple[list[list[float]], list[tuple]]:
    """A local stage's log: the ``parameters`` blocks (the start, then each iteration's) and, per
    iteration, ``niter``, ``rscale``, the parameters cut (number, growth) and ``eta``."""
    text = text.split("registration optimization eta report")[0]
    blocks = re.split(r"niter,ni,del,rscale", text)

    def parameters(part: str) -> list[float]:
        tail = part.split("parameters\n", 1)[1].split("eta,q", 1)[0]
        return [float(x) for x in re.findall(r"-?\d+\.\d{4}", tail)]

    rows, its = [parameters(blocks[0])], []
    for part in blocks[1:]:
        head = part.split()[:4]
        cuts = [(int(m[1]), float(m[2]))
                for m in re.finditer(r"parameter(...).{10} -> .{9} qaram\s+([\d.]+)", part)]  # fmt: skip
        rows.append(parameters(part))
        its.append(
            (int(head[0]), float(head[3]), cuts, float(part.split("eta,q", 1)[1].split()[0]))
        )
    return rows, its


def cmd_search(args: argparse.Namespace) -> int:
    """The local search above, started from each stage's own t4 file, against every ``parameters``
    block the stage printed (one head's step-by-step run)."""
    folder = probe.work() / "steps" / args.head / "recorded"
    avg = probe.fs_home() / "average"
    atlas = probe.read_4dfp(avg / "711-2C_as_mni_average_305")
    mask = probe.read_4dfp(avg / "711-2B_as_mni_average_305_mask")
    blurred = probe.read_4dfp(folder / "talsrcimg_g11")
    res = {}
    for label, (before, lattice, radii) in STAGES.items():
        rows, its = printed_search((folder / "logs" / f"{label}.txt").read_text())
        start = probe.read_t4(folder / "snap" / before / probe.T4)
        rigid = label.endswith(str(RIGID_MODE))
        p0 = np.array([*start[:3, 3], 0.0, 0.0, 0.0]) if rigid else affine_parameters(start)
        make = rigid_t4 if rigid else affine_t4
        got = search(Model(atlas, mask, blurred, lattice), make, p0, radii, label.endswith("2311"))
        same = [(g[0], g[1], g[2]) for g in got] == [(i[0], i[1], len(i[2])) for i in its]
        diffs = [
            float(np.abs(g[3] - np.array(r)).max()) for g, r in zip(got, rows[1:], strict=False)
        ]
        out = probe.read_t4(folder / "snap" / label / probe.T4)
        res[label] = {"iterations": len(its), "same_schedule_and_cuts": same,
                      "parameters_max_abs_per_iteration": [round(d, 4) for d in diffs],
                      "t4_max_abs": float(np.abs(make(got[-1][3]) - out)[:3].max())}  # fmt: skip
        print(label, res[label])
    path = probe.RESULTS / "imgreg-search.json"
    old = json.loads(path.read_text()) if path.exists() else {}
    old[args.head] = res
    path.write_text(json.dumps(old, indent=1) + "\n")
    return 0


def cmd_schedule(args: argparse.Namespace) -> int:
    """The schedule's rules (how many iterations are left, ``rscale``, the growth, the early end)
    against every local stage of every ``talairach_avi`` log this folder's probes made."""
    res = {"logs": 0, "stages": 0, "iterations": 0, "left_rule_fails": 0, "rscale_rule_fails": 0,
           "growth_rule_fails": 0, "early_end_fails": 0, "largest_move_of_an_early_end": 0.0,
           "smallest_largest_move_going_on": 1.0}  # fmt: skip
    for log in sorted(probe.work().glob("**/talairach_avi.log")):
        res["logs"] += 1
        for part in log.read_text(errors="replace").split("image alignment mode")[1:]:
            mode = int(part.split()[0])
            if mode == 4355 or "no voxels in register" in part:
                continue
            radii = [5.0] * 6 if mode == RIGID_MODE else [2.0] * 3 + [6.0] * 9
            rows, its = printed_search(part)
            res["stages"] += 1
            grown, left = [1.0] * len(radii), 5
            for k, (niter, rscale, cuts, _eta) in enumerate(its):
                res["iterations"] += 1
                res["left_rule_fails"] += niter != left
                rule = 0.3 + 0.1 * niter if mode == 2311 else 1.2
                res["rscale_rule_fails"] += abs(rscale - rule) > 1e-3
                for i, growth in cuts:
                    grown[i - 1] *= 1.15
                    res["growth_rule_fails"] += abs(grown[i - 1] - growth) > 1e-4 * growth
                largest = max(abs(a - b) / (r * rscale * g)
                              for a, b, r, g in zip(rows[k + 1], rows[k], radii, grown, strict=True))  # fmt: skip
                left = min(niter + len(cuts), 8) - 1
                if k < len(its) - 1:
                    res["early_end_fails"] += largest < 0.01
                    key = "smallest_largest_move_going_on"
                    res[key] = min(res[key], largest)
                elif left > 0:
                    res["early_end_fails"] += largest >= 0.01
                    key = "largest_move_of_an_early_end"
                    res[key] = max(res[key], largest)
    print(res)
    (probe.RESULTS / "imgreg-schedule.json").write_text(json.dumps(res, indent=1) + "\n")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("cases")
    p.add_argument("names", nargs="*")
    p.add_argument("--verbose", action="store_true")
    p.set_defaults(fn=cmd_cases)
    p = sub.add_parser("model")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_model)
    p = sub.add_parser("frame")
    p.set_defaults(fn=cmd_frame)
    p = sub.add_parser("search")
    p.add_argument("--head", default="ds000005-sub-01")
    p.set_defaults(fn=cmd_search)
    p = sub.add_parser("schedule")
    p.set_defaults(fn=cmd_schedule)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
