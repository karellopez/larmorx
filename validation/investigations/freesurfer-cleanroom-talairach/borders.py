#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Black-box probes of what happens at the image's borders in the Talairach step's programs:
``gauss_4dfp``'s longer grid and what it holds beyond the faces, and which lattice points
``imgreg_4dfp`` compares when the head's grid is smaller than the atlas's (spec §4.3, §4.5).

    python -P borders.py lengths   # gauss_4dfp's padded sizes for many grids -> borders.json
    python -P borders.py gauss     # gauss_4dfp on random images against the spec's filter
    python -P borders.py points    # every profile of a small random volume's rigid stage and the
                                   # cropped head's stages against the spec's rule of points

The programs are RUN, never opened. ``points`` reads the logs of ``probe.py cases``.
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

import imgreg  # noqa: E402
import probe  # noqa: E402

RESULT = probe.RESULTS / "borders.json"
F_HALF = 1.1
SIGMA_MM = 10.0 * np.sqrt(np.log(2) / (2 * np.pi**2)) / F_HALF


def store(key: str, value: object) -> None:
    old = json.loads(RESULT.read_text()) if RESULT.exists() else {}
    old[key] = value
    RESULT.write_text(json.dumps(old, indent=1) + "\n")


def gauss_4dfp(name: str, arr: np.ndarray, mm: float) -> tuple[np.ndarray, list[int]]:
    """``gauss_4dfp <image> 1.1`` on ``arr`` (voxels of ``mm`` mm): the result and the padded sizes
    it prints."""
    folder = probe.work() / "borders" / name
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    text = (
        probe.work() / "steps" / "ds000005-sub-01" / "recorded" / "talsrcimg.4dfp.ifh"
    ).read_text()
    for d, n in enumerate(arr.shape, 1):
        text = re.sub(rf"(matrix size \[{d}\]\s*:=\s*)\d+", rf"\g<1>{n}", text)
        text = re.sub(
            rf"(scaling factor \(mm/pixel\) \[{d}\]\s*:=\s*)[0-9.]+", rf"\g<1>{mm:.6f}", text
        )
    text = re.sub(r"(name of data file\s*:=\s*)\S+", r"\g<1>im.4dfp.img", text)
    files = [folder / "im.4dfp.ifh", folder / "im.4dfp.img"]
    files[0].write_text(text)
    arr.astype("<f4").transpose(2, 1, 0).tofile(files[1])
    done = probe.run(["gauss_4dfp", "im", str(F_HALF)], folder, "fs-talairach-cleanroom-gauss",
                     inputs=files, never="a black-box probe on a temporary image")  # fmt: skip
    if done.returncode != 0:
        raise SystemExit(f"gauss_4dfp: exit {done.returncode}")
    sizes = re.search(r"padded to (\d+) (\d+) (\d+)", done.text("stdout") + done.text("stderr"))
    out = np.fromfile(folder / "im_g11.4dfp.img", dtype="<f4").reshape(arr.shape[::-1])
    return out.transpose(2, 1, 0).astype(np.float64), [int(x) for x in sizes.groups()]


# ---------------------------------------------------------------- the filter as the spec states it


def ring_length(n: int, axis: int, mm: float) -> int:
    """The next of {8, 9, 10, 12} x 2^k at least 2 round(2 sigma) (axes 1 and 2) or 2 round(4
    sigma) (axis 3) voxels longer than ``n``."""
    least = n + 2 * int((4.0 if axis == 2 else 2.0) * SIGMA_MM / mm + 0.5)
    return min(b << k for k in range(24) for b in (8, 9, 10, 12) if (b << k) >= least)


def spec_blur(a: np.ndarray, mm: float) -> np.ndarray:
    """The documented transfer function on the ring: zeros added along the first two axes, the
    last plane fading out and the first one fading in along the third."""
    out = a.astype(np.float64)
    for axis in range(3):
        n = a.shape[axis]
        length = ring_length(n, axis, mm)
        x = np.moveaxis(out, axis, -1)
        added = np.zeros((*x.shape[:-1], length - n))
        if axis == 2:
            half, odd = (length - n) // 2, (length - n) % 2
            fade = 0.5 * (1.0 + np.cos(np.pi * np.arange(half + odd + 1) / half))
            for m in range(1, half + odd + 1):
                added[..., m - 1] = x[..., -1] * fade[m - odd]
            for m in range(1, half + 1):
                added[..., -m] += x[..., 0] * fade[m]
        ring = np.concatenate([x, added], axis=-1)
        f = np.fft.fftfreq(length, d=mm / 10.0)
        h = np.exp(-np.log(2.0) * (f / F_HALF) ** 2)
        x = np.real(np.fft.ifft(np.fft.fft(ring, axis=-1) * h, axis=-1))[..., :n]
        out = np.moveaxis(x, -1, axis)
    return out


def cmd_lengths(args: argparse.Namespace) -> int:
    rows, bad = {}, 0
    for mm in (0.8, 1.0, 1.2, 2.0, 4.0):
        got = {}
        for n in (8, 12, 16, 20, 24, 28, 31, 32, 36, 40, 48, 56, 64, 72, 80, 96, 112, 128, 150, 176,
                  200, 224, 240, 250, 256, 272, 280, 300, 320):  # fmt: skip
            along_x = gauss_4dfp("lengths", np.ones((n, 8, 8)), mm)[1][0]
            along_z = gauss_4dfp("lengths", np.ones((8, 8, n)), mm)[1][2]
            got[n] = [along_x, along_z]
            bad += got[n] != [ring_length(n, 0, mm), ring_length(n, 2, mm)]
        rows[f"{mm:g} mm"] = got
    print(f"{sum(map(len, rows.values()))} grids, {bad} lengths differ from the rule")
    store("lengths", {"differ": bad, "axis 1 and axis 3 by size": rows})
    return bad


def cmd_gauss(args: argparse.Namespace) -> int:
    rng = np.random.default_rng(3)
    out = {}
    for shape, mm in (((32, 32, 32), 1.0), ((31, 29, 33), 2.0), ((40, 20, 31), 1.2),
                      ((24, 36, 29), 3.0), ((32, 32, 32), 4.0)):  # fmt: skip
        a = rng.integers(0, 200, shape).astype(np.float64)
        g, sizes = gauss_4dfp("gauss", a, mm)
        diff = float(np.abs(spec_blur(a, mm) - g).max())
        out["x".join(map(str, shape)) + f" at {mm:g} mm"] = {"padded": sizes, "max_abs": diff}
        print(shape, mm, sizes, f"largest difference {diff:.1e} (values up to 199)")
    store("gauss", out)
    return 0


# ---------------------------------------------------------------- the points compared


class Compare:
    """The similarity on the lattice of ``h`` mm for a head of its own grid (spec §4.5)."""

    def __init__(
        self, blurred: np.ndarray, mm: float, h: float, atlas: np.ndarray, mask: np.ndarray
    ):
        d = np.array(blurred.shape)
        frame = np.diag([-mm, -mm, mm, 1.0])
        frame[:3, 3] = [mm * (d[0] // 2), mm * (d[1] // 2), mm * (1 - -(-d[2] // 2))]
        self.back, self.src, self.end = np.linalg.inv(frame), blurred, (d - 1)[:, None]
        k = np.arange(-int(130 // h), int(130 // h) + 1) * h
        x = np.stack(np.meshgrid(k, k, k, indexing="ij"), 0).reshape(3, -1)
        fi = np.linalg.inv(imgreg.frame())
        u = np.rint(fi[:3, :3] @ x + fi[:3, 3:4]).astype(int)
        reach = (h * np.floor(d * mm / 2.0 / h + 0.5))[:, None]
        keep = np.all((u >= 0) & (u < imgreg.N), 0) & np.all(np.abs(x) <= reach + 1e-6, 0)
        x, u = x[:, keep], u[:, keep]
        keep = mask[tuple(u)] != 0
        self.x, self.t = x[:, keep], atlas[tuple(u[:, keep])].astype(np.float64)

    def places(self, t4: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        y = t4[:3, :3] @ self.x + t4[:3, 3:4]
        p = self.back[:3, :3] @ y + self.back[:3, 3:4]
        return p, np.all((p >= 0) & (p <= self.end), 0)

    def eta(self, t4: np.ndarray, points: np.ndarray | None = None) -> float:
        p, inside = self.places(t4)
        if points is not None:
            inside &= points
        s, t = imgreg.sample(self.src, p[:, inside]), self.t[inside]
        return float((t * s).sum() / np.sqrt((t * t).sum() * (s * s).sum()))


def cmd_points(args: argparse.Namespace) -> int:
    """At each iteration's printed start, every parameter's seven costs: the printed table (four
    decimals) and the printed move against the rule of points."""
    avg = probe.fs_home() / "average"
    atlas = probe.read_4dfp(avg / "711-2C_as_mni_average_305")
    mask = probe.read_4dfp(avg / "711-2B_as_mni_average_305_mask")
    k = np.arange(-3, 4)
    out = {}
    for case, mm, stages in (("small_32", 4.0, (2,)), ("cropped_256x256x200", 1.0, (2, 3, 4, 5))):
        data, _m, _r = probe.read_mgz(probe.work() / "cases" / case / "in.mgz")
        blurred = spec_blur(data.astype(np.float64), mm)
        log = probe.work() / "cases" / case / "transforms" / "talairach_avi.log"
        parts = log.read_text().split("image alignment mode")[1:]
        table_max, profiles = 0.0, 0
        for n in stages:
            part = parts[n].split("---------")[0]
            rigid = part.split()[0] == str(imgreg.RIGID_MODE)
            compare = Compare(blurred, mm, 12.0 if rigid else 5.0, atlas, mask)
            make = imgreg.rigid_t4 if rigid else imgreg.affine_t4
            rows, its = imgreg.printed_search(part)
            base = [5.0] * 6 if rigid else [2.0] * 3 + [6.0] * 9
            grown = np.ones(len(base))
            blocks = re.split(r"niter,ni,del,rscale", part)[1:]
            for i, (_left, rscale, cuts, _eta) in enumerate(its):
                p = np.array(rows[i])
                table = np.array([[float(v) for v in line.split()]
                                  for line in blocks[i].split("eta,q", 1)[1].splitlines()[1:8]])  # fmt: skip
                points = compare.places(make(p))[1]
                for a in range(len(p)):
                    r = base[a] * rscale * grown[a]
                    trials = [p + np.eye(len(p))[a] * step * r / 3.0 for step in k]
                    cost = np.array([1.0 - compare.eta(make(q), points) for q in trials])
                    table_max = max(table_max, float(np.abs(cost - table[:, a]).max()))
                    profiles += 1
                    p[a] = rows[i + 1][a]
                for a, growth in cuts:
                    grown[a - 1] = growth
        out[case] = {"profiles": profiles, "largest_difference_from_the_printed_table": table_max}
        print(case, out[case])
    store("points", out)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, fn in (("lengths", cmd_lengths), ("gauss", cmd_gauss), ("points", cmd_points)):
        sub.add_parser(name).set_defaults(fn=fn)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
