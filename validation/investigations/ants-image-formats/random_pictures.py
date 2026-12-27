# SPDX-License-Identifier: Apache-2.0
"""TIFF and JPEG files at random (or the files of a folder) through ImageMath's ``m``: ANTs beside larmorx with ``reproduce``.
Where they differ ANTs runs again with its memory filled: ``memory`` is a file whose voxels ANTs does not read. See README.md.

    python random_pictures.py --larmorx <program> tiff|jpeg|arithmetic [--files 1000] [--seed 1]
    python random_pictures.py --larmorx <program> <folder>
"""

from __future__ import annotations

import argparse
import collections
import gzip
import os
import re
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from larmorx_validation.parity import ants_jpeg_arithmetic, ants_jpeg_files, ants_tiff_files
from larmorx_validation.parity.ants_programs import ants_bin

Made = tuple[bytes, object]
INKS = {0: 1, 1: 1, 2: 3, 3: 1, 5: 4, 6: 3, 8: 3}
KINDS = {1: "u1", 2: "u1", 4: "u1", 8: "u1", 16: "u2", 32: "u4"}


def a_tiff(r: np.random.Generator) -> Made:
    """Any layout, depth, codec, predictor, byte order and orientation, further samples, several pages."""
    h, w = (int(v) for v in r.integers(1, 40, 2))
    ink = int(r.choice([0, 1, 1, 2, 2, 3, 5, 6, 8]))
    depths = {0: [1, 2, 4, 8, 8, 16], 1: [1, 2, 4, 8, 16, 16, 32], 2: [8, 8, 16], 3: [1, 2, 4, 8]}
    bits = int(r.choice(depths.get(ink, [8])))
    samples, tags = INKS[ink], {}
    if ink <= 3 and bits >= 8 and r.random() < 0.3:
        more = r.integers(0, 3, int(r.integers(1, 3)))
        samples += len(more)
        tags[338] = ("H", more.tolist())
    data = r.integers(0, 1 << min(bits, 31), (h, w, samples))
    if r.random() < 0.4:
        data = data * 0 + (np.indices((h, w)).sum(0) * 3 % (1 << min(bits, 8)))[..., None]
    page = {"data": data.astype(KINDS[bits]), "bits": bits, "photometric": ink, "tags": tags}
    page["order"] = str(r.choice(["<", ">"]))
    if ink == 3:
        tags[320] = ("H", r.integers(0, 256 if r.random() < 0.3 else 65536, 3 << bits).tolist())
    if ink == 6:
        tags[530] = ("H", [1, 1])
    if samples > 1 and ink != 8 and r.random() < 0.3:
        page["planar"] = 2
    if r.random() < 0.5:
        page["tile"] = tuple(int(16 * v) for v in r.integers(1, 4, 2))
    else:
        page["strip"] = int(r.integers(1, h + 3))
    if r.random() < 0.4:
        page["codec"] = 8
        if bits >= 8 and r.random() < 0.5:
            page["predictor"] = 2
    if r.random() < 0.3:
        tags[274] = ("H", [int(r.integers(1, 9))])
    pages = [
        page | {"data": np.roll(page["data"], k, 0)} for k in range(int(r.choice([1, 1, 1, 3])))
    ]
    said = {k: v for k, v in page.items() if k != "data"}
    said["tags"] = {k: v for k, v in tags.items() if k != 320}
    return ants_tiff_files.tiff(pages), (h, w, samples, len(pages), said)


def _factors(r: np.random.Generator, n: int, most: int) -> list[tuple[int, int]]:
    if n == 1:
        return [(1, 1)]
    out = [tuple(int(v) for v in r.integers(1, most + 1, 2)) for _ in range(n)]
    while sum(a * b for a, b in out) > 10:
        out = [(max(1, a - 1), max(1, b - 1)) for a, b in out]
    return out


def _planes(r: np.random.Generator, n: int) -> list[np.ndarray]:
    shape = tuple(int(v) for v in r.integers(1, 45, 2))
    if r.random() < 0.3:
        return [r.integers(0, 256, shape).astype("u1") for _ in range(n)]
    return [ants_tiff_files.picture(shape, int(r.integers(1000))).astype("u1") for _ in range(n)]


def a_jpeg(r: np.random.Generator) -> Made:
    """Any sampling factors, the components' names and markers that decide the colours."""
    n = int(r.choice([1, 3, 3, 3, 4]))
    names = {
        1: [[1]],
        3: [[1, 2, 3], [0, 1, 2], [82, 71, 66], [1, 34, 35]],
        4: [[1, 2, 3, 4], [0, 1, 2, 3], [67, 77, 89, 75]],
    }[n]
    ids = names[int(r.integers(len(names)))]
    marks = [b"", ants_jpeg_files.JFIF, ants_jpeg_files.adobe(int(r.integers(3)))]
    mark, factors, step = marks[int(r.integers(3))], _factors(r, n, 4), int(r.choice([1, 6, 30]))
    return ants_jpeg_files.encode(_planes(r, n), factors, ids, mark, step), (factors, ids, mark[:4], step)  # fmt: skip


def an_arithmetic_one(r: np.random.Generator) -> Made:
    """Arithmetic coding, sequential or progressive, now and then cut short or damaged."""
    n, low = int(r.choice([1, 1, 3, 3, 4])), int(r.integers(6))
    kw = {
        "step": int(r.choice([1, 2, 6, 20])),
        "restart": int(r.choice([0, 0, 1, 4])),
        "progressive": bool(n < 4 and r.random() < 0.5),
        "limits": (low, low + int(r.integers(5))),
        "ac_limit": int(r.integers(1, 64)),
        "tables": tuple(r.integers(0, 4, 4).tolist()),
    }
    factors = _factors(r, n, 2)
    data = bytearray(ants_jpeg_arithmetic.encode(_planes(r, n), factors, **kw))
    if r.random() < 0.15:
        del data[int(len(data) * r.random()) :]
    elif r.random() < 0.15:
        data[int(r.integers(len(data) // 2, len(data)))] ^= int(r.integers(1, 256))
    return bytes(data), (factors, kw)


MAKERS = {
    "tiff": (a_tiff, ".tif"),
    "jpeg": (a_jpeg, ".jpg"),
    "arithmetic": (an_arithmetic_one, ".jpg"),
}


def body(path: Path) -> tuple[bytes, bytes] | None:
    if not path.is_file():
        return None
    data = path.read_bytes()
    at = data.index(b"\n\n") + 2
    voxels = data[at:]
    return data[:at], gzip.decompress(voxels) if voxels[:2] == b"\x1f\x8b" else voxels


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--larmorx", required=True, help="the standalone program")
    parser.add_argument("what", help="tiff, jpeg, arithmetic, or a folder of files")
    parser.add_argument("--files", type=int, default=1000)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument(
        "--limit", type=float, default=20, help="seconds a run may take (some of ANTs' never end)"
    )
    a = parser.parse_args()
    programs = (
        [str(ants_bin() / "ImageMath")],
        [str(Path(a.larmorx).resolve()), "ants", "ImageMath"],
    )
    env = os.environ | {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip

    def run(program: list[str], dim: str, source: Path, out: Path, more: dict) -> tuple:
        words = [*program, dim, str(out), "m", str(source), "1"]
        try:
            p = subprocess.run(
                words, env=env | more, capture_output=True, check=False, timeout=a.limit
            )
        except subprocess.TimeoutExpired:
            return "never ends", None, ""
        got = body(out)
        out.unlink(missing_ok=True)
        return p.returncode, got, (p.stderr + p.stdout).decode("utf-8", "replace")

    def one(job: tuple[Path | None, int]) -> tuple:
        source, k = job
        what, dim = "", "2"
        if source is None:
            make, ending = MAKERS[a.what]
            data, what = make(np.random.default_rng([a.seed, k]))
            source = Path(tmp) / f"{a.seed}-{k}{ending}"
            source.write_bytes(data)
            dim = "3" if a.what == "tiff" and what[3] > 1 else "2"
        out = Path(tmp) / f"out{k}.nrrd"
        theirs, ours = (run(p, dim, source, out, {}) for p in programs)
        kind = "same"
        if theirs[1] != ours[1] or (theirs[0] == 0) != (ours[0] == 0):
            again = run(programs[0], dim, source, out, {"MALLOC_PERTURB_": "77"})
            kind = "OTHER" if again[:2] == theirs[:2] else "memory"
        defects = sorted(set(re.findall(r"upstream defect ([A-Z]+-\d+)", ours[2])))
        return kind, source.name, theirs[0], ours[0], defects, what

    with (
        tempfile.TemporaryDirectory(prefix="lx-pictures-") as tmp,
        ThreadPoolExecutor(a.jobs) as ex,
    ):
        if a.what in MAKERS:
            jobs = [(None, k) for k in range(a.files)]
        else:
            jobs = [(p, k) for k, p in enumerate(sorted(Path(a.what).iterdir()))]
        rows = list(ex.map(one, jobs))
    counts = collections.Counter((r[0], "ANTs reads" if r[2] == 0 else "ANTs does not", "larmorx reads" if r[3] == 0 else "larmorx does not") for r in rows)  # fmt: skip
    for what, n in counts.most_common():
        print(n, *what)
    for r in [r for r in rows if r[0] == "OTHER"][:20]:
        print(*r[1:])


if __name__ == "__main__":
    main()
