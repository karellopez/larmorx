# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register` on a small atlas and small heads, FreeSurfer's official program beside a candidate: the options
recon-all does not use, a few seconds a run (README.md).

    python -P small.py --candidate '<command line>' [--only <names>] [--show] [--threads 2] [--jobs 1] [--mode reproduce]

The atlas (64^3 voxels, a node of the morph every 2, the classes every 4), the heads and the transforms are those of
mri_ca_label's small cases (``../freesurfer-cleanroom-calabel/small.py``). FreeSurfer runs through the oracle-output cache.
Compared: the exit status, the lines (times, memory and call counts masked), every file written byte for byte but
for the morph's positions and the vector field's displacements, which must agree within :data:`NEAR` of a voxel: the
steps are of a fixed size, so nothing depends on the last digits of a search.
"""

from __future__ import annotations

import argparse
import difflib
import fcntl
import gzip
import importlib.util
import os
import re
import shlex
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def _module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


label_small = _module("careg_label_small", HERE.parent / "freesurfer-cleanroom-calabel" / "small.py")
compare = _module("careg_compare", HERE.parent / "freesurfer-mri-ca-register-compare" / "compare.py")
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.parity import freesurfer_words  # noqa: E402

#: How far a node may lie from FreeSurfer's, in voxels.
NEAR = 2e-4

#: A registration of two fixed steps a level.
F = "-levels 1 -N 2 -FIXED"
END = "-T h.lta h.mgh a.gca o.m3z"
#: Each case's arguments.
CASES = {
    "plain": f"{F} -VF v.txt {END}",
}


def call(name: str) -> tuple[dict[str, str], list[str]]:
    words = CASES[name].split() if name in CASES else shlex.split(name)
    n = next((i for i, w in enumerate(words) if not re.fullmatch(r"[A-Z_]+=.*", w)), len(words))
    return dict(w.split("=", 1) for w in words[:n]), words[n:]


def names(argv: list[str]) -> list[str]:
    """The made files a run may depend on: those its arguments name."""
    known = {*label_small.COMMON, *label_small.RARE}
    return sorted({n for n in argv if n in known})


def data_of(name: str) -> bytes:
    return label_small.data_of(name)


def inputs(d: Path, argv: list[str]) -> None:
    d.mkdir(parents=True, exist_ok=True)
    for name in names(argv):
        (d / name).write_bytes(data_of(name))


MASKS = (
    (r"tsec [0-9.e+-]+", "tsec"),
    (r"(GCAMregister done in|GCAmapRenormalizeWithAlignment\(\) took) [0-9.e+-]+ min", r"\1"),
    (r"took \d+ hours, \d+ minutes and \d+ seconds", "took"),
    (r"(FSRUNTIME@ \S+) +[0-9.]+ hours \d+ threads", r"\1"),
    (r"(#VMPC# \S+ VmPeak) +-?\d+", r"\1"),
    (r"(Calls to \w+) +\d+ tmin = [0-9.e+-]+", r"\1"),
    (r"OpenMP = \d+", "OpenMP"),
)


def masked(text: str, d: Path) -> str:
    # (FreeSurfer writes a NUL byte after an error's text: FS-01)
    text = freesurfer_words.untold(text).replace(str(d), "<folder>").replace("\0", "")
    for a, b in MASKS:
        text = re.sub(a, b, text)
    return text


def read(d: Path, argv: list[str], p) -> dict[str, str | bytes]:
    code = 139 if p.returncode == -11 else p.returncode
    out: dict[str, str | bytes] = {"status": str(code), "output": masked(p.stdout, d), "errors": masked(p.stderr, d)}  # fmt: skip
    given = names(argv)
    for f in sorted(d.rglob("*")):
        if f.is_file() and f.name not in given:
            data = f.read_bytes()
            data = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
            if f.name.endswith(".label_intensities.txt"):
                # (FS-1354: with -histo-norm the labels that label_scales.dat does not list are memory)
                data = b"\n".join(v for v in data.splitlines() if int(v.split()[0]) < 64)
            if f.name.endswith(".lta"):
                data = re.sub(rb"(?m)^# created by .*$", b"# created", data)
            out[f.name] = data.replace(str(d).encode(), b"<folder>")
    return out


RMS = re.compile(r"(rms=? ?)([0-9.e+-]+)", re.I)


def same_lines(a: str, b: str) -> bool:
    """Equal lines, the energies to five digits."""
    x, y = a.splitlines(), b.splitlines()
    if len(x) != len(y):
        return False
    for s, t in zip(x, y, strict=True):
        if s != t:
            u, v = RMS.search(s), RMS.search(t)
            if not u or not v or RMS.sub(r"\1", s) != RMS.sub(r"\1", t):
                return False
            if abs(float(u[2]) - float(v[2])) > 1e-5 * abs(float(u[2])):
                return False
    return True


def morph(data: bytes) -> dict | None:
    n = struct.unpack(">3i", data[4:16])
    if struct.unpack(">f", data[:4])[0] != 1.0:
        return None
    count = n[0] * n[1] * n[2]
    rec = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
    nodes = np.frombuffer(data, dtype=rec, count=count, offset=24)
    return {"head": data[:24], "orig": nodes["orig"].astype(float), "pos": nodes["pos"].astype(float),
            "node": nodes["node"], "rest": data[24 + 36 * count :], "n": n}  # fmt: skip


def volume_of(name: str, data: bytes) -> tuple[int, str, int] | None:
    """Where the numbers of a warp volume start, their kind and their count."""
    if name.endswith((".mgz", ".mgh")):
        w, h, d, frames, kind = struct.unpack(">5i", data[4:24])
        return (284, ">f4", w * h * d * frames) if kind == 3 and frames == 3 else None
    if name.endswith((".nii", ".nii.gz")):
        return int(struct.unpack("<f", data[108:112])[0]), "<f4", int(np.prod(struct.unpack("<8h", data[40:56])[1:6]))  # fmt: skip
    return None


def difference(name: str, a: str | bytes | None, b: str | bytes | None) -> str:
    """What differs, an empty text where nothing does."""
    if a is None or b is None:
        return "FreeSurfer has none" if a is None else "missing"
    if name in ("output", "errors", "status"):
        if a == b or (name == "output" and same_lines(a, b)):
            return ""
        lines = difflib.unified_diff(a.splitlines(), b.splitlines(), "FreeSurfer", "ours", lineterm="", n=0)  # fmt: skip
        return "\n" + "\n".join("      " + s[:190] for s in list(lines)[2:14])
    if a == b:
        return ""
    if name.endswith((".m3z", ".m3d")) and (x := morph(a)) and (y := morph(b)):
        if x["n"] != y["n"]:
            return f"{x['n']} nodes, ours {y['n']}"
        said = []
        for key, what in (("pos", "positions"), ("orig", "original positions")):
            e = np.abs(x[key] - y[key])
            if e.max() > NEAR or not np.isfinite(e).all():
                said.append(f"{what}: {(e.max(1) > NEAR).sum()} nodes, up to {e.max():.3g}, mean {e.mean():.2g}; FreeSurfer's moved {np.abs(x['pos'] - x['orig']).max():.3g}")  # fmt: skip
        for key in ("head", "rest"):
            if x[key] != y[key]:
                u, v = (np.frombuffer(m[key][: len(m[key]) // 4 * 4], ">i4") for m in (x, y))
                said.append(f"{key}: {(u != v).sum() if len(u) == len(v) else (len(u), len(v))} numbers of {len(u)}")  # fmt: skip
        if (x["node"] != y["node"]).any():
            said.append("node numbers")
        return "; ".join(said)
    if name.startswith("v.") or name == "v":
        x, y = (np.array([s.split() for s in t.decode().splitlines()], dtype=float) for t in (a, b))
        if x.shape != y.shape:
            return f"{x.shape} against {y.shape}"
        e = np.abs(x[:, :3] - y[:, :3]).max()
        means = (x[:, 3] != y[:, 3]).sum()
        return "" if e <= NEAR and not means else f"displacements up to {e:.3g}, {means} means (up to {np.abs(x[:, 3] - y[:, 3]).max():.3g})"  # fmt: skip
    if len(a) == len(b) and (at := volume_of(name, a)):
        # the places of the nodes as a volume's voxels, whatever stands before and after them
        first, kind, n = at
        u, v = (np.frombuffer(t, kind, count=n, offset=first).astype(float) for t in (a, b))
        rest = a[:first] == b[:first] and a[first + 4 * n :] == b[first + 4 * n :]
        e = np.abs(u - v).max()
        return "" if rest and e <= NEAR else f"places up to {e:.3g}, the rest {'the same' if rest else 'not'}"  # fmt: skip
    if len(a) == len(b):
        u, v = (np.frombuffer(t[: len(t) // 4 * 4], ">f4") for t in (a, b))
        off = np.flatnonzero(u.view(">u4") != v.view(">u4"))
        return f"{len(off)} of {len(u)} numbers, the first at {off[:3]}: {u[off[:3]]} against {v[off[:3]]}"
    return f"{len(a)} bytes against {len(b)}"


def policy() -> oracle_cache.Policy:
    return oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=compare.VOLATILE)  # fmt: skip


def root() -> Path:
    return label_small.calabel.ws() / "oracles" / "inputs" / "fs-ca-register-small"


def official(d: Path, name: str) -> dict:
    given, argv = call(name)
    clean(d)
    inputs(d, argv)
    env = compare.official_env(1, d) | given
    freesurfer_words.refuse(argv, env)
    p = oracle_cache.run(["mri_ca_register", *argv], env=env, cwd=d, outputs=[d], policy=policy(),
                         timeout=7200, runner="fs-ca-register-small", inputs=[d / n for n in names(argv)])  # fmt: skip
    return read(d, argv, p)


def clean(d: Path) -> None:
    for f in d.rglob("*") if d.is_dir() else ():
        if f.is_file():
            f.unlink()


def one(d: Path, name: str, args: argparse.Namespace) -> tuple[bool, str]:
    """A case run by both, in one folder (the morph names its input whole)."""
    a = official(d, name)
    given, argv = call(name)
    clean(d)
    inputs(d, argv)
    env = compare.official_env(args.threads, d) | given
    env["PATH"] = "/usr/bin:/bin"
    env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CAREG_")}
    p = subprocess.run([*shlex.split(args.candidate), "--upstream-defects", args.mode, *argv], cwd=d, env=env, capture_output=True, text=True)  # fmt: skip
    b = read(d, argv, p)
    if a["status"] == b["status"] == "139":
        # where both crash, FreeSurfer's last lines were still in its buffer
        lines = str(a["output"]).splitlines()[:-1]
        a["output"], b["output"] = "\n".join(lines), "\n".join(str(b["output"]).splitlines()[: len(lines)])  # fmt: skip
    off = {k: t for k in {**a, **b} if (t := difference(k, a.get(k), b.get(k)))}
    text = f"{name}: status {a['status']}, {'same' if not off else 'DIFFERENT: ' + ', '.join(off)}"
    if ids := freesurfer_words.told(p.stderr):
        text += f" (told: {', '.join(ids)})"
    for k, t in off.items() if args.show else ():
        text += f"\n    {k}: {t}"
    return not off, text


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--mode", default="fix", choices=("fix", "reproduce"))
    ap.add_argument("--jobs", type=int, default=1, help="cases at once")
    args = ap.parse_args()
    root().mkdir(parents=True, exist_ok=True)
    chosen = [n for n in CASES if not args.only or any(re.fullmatch(w, n) for w in args.only.split(","))]  # fmt: skip
    differ = 0

    def locked(name: str) -> tuple[bool, str]:
        with (root() / f"LOCK-{name}").open("w") as lock:  # one at a time in a case's folder
            fcntl.flock(lock, fcntl.LOCK_EX)
            return one(root() / name, name, args)

    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(locked, chosen):
            differ += not same
            print(text, flush=True)
    print(f"{differ} of {len(chosen)} cases differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
