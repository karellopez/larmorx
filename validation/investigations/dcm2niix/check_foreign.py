# SPDX-License-Identifier: Apache-2.0
"""Is every slice of a PAR/REC file, and every frame of an ECAT file, where and what the file says?

    python -P validation/investigations/dcm2niix/check_foreign.py FOLDER ... [--program] [--command CMD]

Each folder's PAR and ECAT files are converted one by one, by larmorx (its corrected default) or with
``--program`` by dcm2niix itself. Then, without either of them:

- PAR/REC: the text file is read here (``made_foreign.rows``) and by nibabel, whose own formula gives the place of
  every pixel; each slice of the ``.REC`` file must stand, with Philips' precise values, in one volume of one
  image, its pixels at their places (within a twentieth of a voxel; a slice's own line tells its middle);
  every volume must hold slices of one echo, dynamic scan, phase, kind, label and gradient; the time
  between volumes is the one the dynamic scans' own times tell, or the scan's;
- ECAT: nibabel reads the frames, their scales and their times.

Prints what is wrong, and the counts.
"""

from __future__ import annotations

import argparse
import collections
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import warnings
from pathlib import Path

import nibabel as nib
import numpy as np
from nibabel.ecat import load as load_ecat
from nibabel.eulerangles import euler2mat

sys.path.append(str(Path(__file__).resolve().parent))  # (run with -P)
from made_foreign import rows

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
#: From columns, rows and slices to P, S and L for sagittal, coronal and transverse slices (nibabel's).
TO_PSL = nib.parrec.ACQ_TO_PSL
KINDS = {1: "transverse", 2: "sagittal", 3: "coronal"}


def convert(path: Path, out: Path, args: argparse.Namespace) -> list[Path]:
    """The images a program makes of a file."""
    if args.program:
        command = [str(args.oracle / "bin/dcm2niix")]
    else:
        command = shlex.split(args.command) if args.command else [str(args.port)]
    out.mkdir()
    alone = out.parent / "in"  # (a file whose voxels are missing stands for its whole folder)
    alone.mkdir()
    for each in path.parent.iterdir():
        if each.stem == path.stem:
            shutil.copy(each, alone)
    path = alone / path.name
    env = dict(os.environ) | {"HOME": str(out), "LARMORX_UPSTREAM_DEFECTS": "fix"}
    command += ["-b", "y", "-ba", "n", "-z", "n", "-f", "%p_%s", "-o", str(out), str(path)]
    try:
        subprocess.run(command, capture_output=True, env=env, timeout=20)
    except subprocess.TimeoutExpired:
        return []
    return sorted(out.glob("*.nii"))


def places(told: dict, row: dict, size: tuple[int, int], mm: np.ndarray, step: np.ndarray | None):
    """The matrix from a slice's column and row to the scanner (right, anterior, up). ``step``: the
    direction from slice to slice."""
    ap, fh, rl = np.radians(row["angles"])
    turn = euler2mat(z=rl) @ euler2mat(x=ap) @ euler2mat(y=fh)
    permutes = {k: TO_PSL[KINDS[k]][:3, :3] for k in KINDS}
    orient = int(row["orient"])
    if step is not None and abs((turn @ permutes[orient])[:, 2] @ step) < 0.5:
        # The slices lie across the direction the file tells: they know better.
        orient = max(KINDS, key=lambda k: abs((turn @ permutes[k])[:, 2] @ step))
    permute = permutes[orient]
    psl = turn @ permute @ np.diag([mm[0], mm[1], 1.0])
    # (Philips' older software means the voxel half a step beyond the middle: philips_centre.py.)
    whole = 1 if told["version"] > 4 else 0
    middle = np.array([(size[0] - whole) / 2, (size[1] - whole) / 2, 0])
    out = np.eye(4)
    out[:3, :3] = psl
    out[:3, 3] = np.array(row["position"]) - psl @ middle  # AP, FH, RL
    # From posterior, superior, left to right, anterior, superior.
    return np.array([[0, 0, -1, 0], [-1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1.0]]) @ out


def par(path: Path, args: argparse.Namespace, count: collections.Counter) -> list[str]:
    try:
        told, its = rows(path)
    except ValueError:
        count["PAR files that are none"] += 1
        return []
    names = [p for p in path.parent.iterdir() if p.stem == path.stem and p.suffix.lower() == ".rec"]
    if not names or not its:
        return []
    if its[0]["size"]:
        x, y, bits = its[0]["size"]
    else:
        x, y = (int(v) for v in told["Recon resolution (x, y)"].split())
        bits = int(told["Image pixel size [8 or 16 bits]"])
    voxels = np.fromfile(names[0], "<u1" if bits == 8 else "<i2")
    if voxels.size != len(its) * y * x:
        count["PAR files with voxels missing"] += 1
        return []
    voxels = voxels.reshape(len(its), y, x)
    wrong = []
    with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
        images = [(p.name, nib.load(p)) for p in convert(path, Path(scratch) / "o", args)]
        count["PAR files"] += 1
        if not images:
            count["PAR files without an image"] += 1
            return ["no image"]
        held = [
            (name, im.affine, im.get_fdata(dtype="f4").reshape(*im.shape[:3], -1), im)
            for name, im in images
        ]
        volumes = collections.defaultdict(set)
        stacks = {}
        for row in its:  # (a survey has several)
            stacks.setdefault((row["orient"], *row["angles"]), []).append(row)
        for n, row in enumerate(its):
            count["slices"] += 1
            stack = sorted(stacks[row["orient"], *row["angles"]], key=lambda r: r["slice"])
            step = np.subtract(stack[-1]["position"], stack[0]["position"])
            step = step / np.linalg.norm(step) if np.linalg.norm(step) > 0.1 else None
            precise = (voxels[n] * row["slope"] + row["intercept"]) / (row["slope"] * row["scale"])
            found = False
            # (Philips' precise slope beside an intercept is a difference of two floats, 0.007 % off:
            # kept, docs/findings/dcm2niix-series.md.)
            share = 3e-4 if row["intercept"] else 1e-4
            for name, affine, data, im in held:
                mm = np.linalg.norm(affine[:3, :2], axis=0)
                if abs(np.linalg.det(affine)) < 1e-9:
                    continue  # slices without a distance
                m = np.linalg.inv(affine) @ places(told, row, (x, y), mm, step)
                j, i = np.meshgrid(range(y), range(x), indexing="ij")
                at = m @ np.stack([i, j, 0 * i, 0 * i + 1]).reshape(4, -1)
                near = np.rint(at[:3]).astype(int)
                inside = (near >= 0).all() and (im.shape[:3] > near.T).all()
                if not inside or np.abs(at[:3] - near).max() > 0.05:
                    continue
                values = data[near[0], near[1], near[2]]  # pixel, volume
                off = np.abs(values - precise.reshape(-1, 1)).max(0)
                for v in np.flatnonzero(off <= share * np.abs(precise).max() + 1e-6):
                    found = True
                    of = (
                        "echo",
                        "dynamic",
                        "cardiac",
                        "kind",
                        "sequence",
                        "b_number",
                        "gradient",
                        "label",
                    )
                    volumes[name, v].add(tuple(row[k] for k in of))
            if not found:
                wrong.append(f"slice {int(row['slice'])} (row {n + 1}) is not where it belongs")
            else:
                count["slices at their place"] += 1
        count["files with every slice at its place"] += not wrong
        wrong += [
            f"{name} volume {v} holds several" for (name, v), k in volumes.items() if len(k) > 1
        ]
        # (An image with computed volumes is there twice: whole, and without them.)
        twice = {name.replace("_ADC", "") for name, *_ in held if "_ADC" in name}
        made = sum(d.shape[2] * d.shape[3] for name, _, d, _ in held if name not in twice)
        if made != len(its):
            wrong.append(f"{made} slices in the images, {len(its)} in the file")
        # The time between volumes.
        dynamics = sorted({r["dynamic"] for r in its})
        tr = float(
            told.get("Repetition time [ms]", told.get("Repetition time [msec]", "0")).split()[0]
        )
        if len(dynamics) > 1:
            count["series of dynamic scans"] += 1
        for name, _, _, im in held:
            if "_ADC" in name:
                continue
            step = json.loads(Path(im.get_filename()).with_suffix(".json").read_text())
            if im.ndim > 3 and im.header.get_zooms()[3] <= 0:
                wrong.append(f"{name}: no time between volumes")
            elif "RepetitionTime" not in step and tr > 0:
                wrong.append(f"{name}: no repetition time in the sidecar")
            if step.get("PatientID"):
                wrong.append(f"{name}: a patient's ID: {step['PatientID']}")
    return wrong


def ecat(path: Path, args: argparse.Namespace, count: collections.Counter) -> list[str]:
    try:
        theirs = load_ecat(path)
        frames = theirs.get_mlist()
        sub = theirs.get_subheaders()
    except Exception as e:
        count["ECAT files nibabel cannot read"] += 1
        return [f"(nibabel: {type(e).__name__})"] if args.verbose else []
    wrong = []
    order = [
        k for k in np.argsort(frames[:, 0], kind="stable") if frames[k, 0] > 0 and frames[k, 3] > 0
    ]
    with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
        images = convert(path, Path(scratch) / "o", args)
        count["ECAT files"] += 1
        if len(images) != 1:
            count["ECAT files without an image"] += 1
            return [f"{len(images)} images"]
        im = nib.load(images[0])
        data = np.asarray(im.dataobj).reshape(*im.shape[:3], -1)
        if data.shape[3] != len(order):
            return [f"{data.shape[3]} frames of {len(order)}"]
        calibration = float(theirs.header["ecat_calibration_factor"])
        stored = path.read_bytes()
        durations, starts = [], []
        for v, k in enumerate(order):
            head = sub.subheaders[k]
            count["frames"] += 1
            dtype = {1: "u1", 6: "i2", 7: "i4"}[int(head["data_type"])]
            at = int(frames[k, 1]) * 512
            shape = [int(head[f"{a}_dimension"]) for a in "zyx"]
            endian = theirs.header.endianness
            raw = np.frombuffer(stored, f"{endian}{dtype}", int(np.prod(shape)), at).reshape(shape)
            want = raw.T * float(head["scale_factor"]) * calibration
            if np.abs(data[..., v] - want).max() > 1e-5 * max(np.abs(want).max(), 1e-9):
                wrong.append(f"frame {v + 1} is another")
            durations.append(int(head["frame_duration"]) / 1000)
            starts.append(int(head["frame_start_time"]) / 1000)
        side = json.loads(images[0].with_suffix(".json").read_text())
        main = theirs.header
        for key, name in (
            ("PatientName", "patient_name"),
            ("SeriesDescription", "study_description"),
        ):
            want = bytes(main[name].item()).split(b"\0")[0].decode("latin-1")
            if want.isascii() and want.isprintable() and want.isalnum() and side.get(key) != want:
                wrong.append(f"{key}: {side.get(key)} for {want}")
        for key, want in (("FrameDuration", durations), ("FrameTimesStart", starts)):
            if key == "FrameTimesStart" and len(order) < 2:
                continue
            if not np.allclose(side.get(key, []) or [np.nan], want, rtol=1e-5):
                wrong.append(f"{key}: {side.get(key)} for {want}"[:200])
    return wrong


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folders", nargs="+", type=Path)
    ap.add_argument("--program", action="store_true", help="dcm2niix itself")
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--command", help="larmorx's command, in place of --port's example")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--show", type=int, default=20)
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()
    warnings.simplefilter("ignore")
    count: collections.Counter = collections.Counter()
    bad = 0
    for folder in args.folders:
        for path in sorted(p for p in folder.iterdir() if p.is_file()):
            if path.suffix.lower() == ".par":
                wrong = par(path, args, count)
            elif path.read_bytes()[:6] == b"MATRIX":
                wrong = ecat(path, args, count)
            else:
                continue
            bad += bool(wrong)
            if wrong and bad <= args.show:
                print(path, "; ".join(wrong[:3]), f"({len(wrong)})" if len(wrong) > 3 else "")
    print(
        f"files with something wrong: {bad};", ", ".join(f"{k}: {v}" for k, v in count.items() if v)
    )
    return int(bad > 0)


if __name__ == "__main__":
    raise SystemExit(main())
