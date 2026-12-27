# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface's two corrected defaults of relay 85, on made heads: ``--mmvol`` at the volume's end (FS-2254) and
the track file of ``--tps-vector`` (FS-2196).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--ends``: the specification's small heads whose surface touches the volume's last column, last row, first slice or a corner, with labels drawn at
random on the far side (``validation/investigations/freesurfer-mris-place-surface-spec-check/ends.py`` makes them and runs FreeSurfer's program
through the oracle-output cache): every coordinate and line of the port's ``reproduce``, and how many vertices the default moves.

``--tracks``: a ball in volumes of 1 mm, of 0.8 x 0.7 x 1.2 mm and in one turned in the scanner, its points given in the scanner's coordinates:
FreeSurfer's track file byte for byte in ``reproduce``; the default's read by nibabel, its lines' ends against the vertices the program wrote and
the points' targets.

    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-place-surface/ends.py --ends --tracks <larmorx-freesurfer> --work <folder>
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

REPO = Path(__file__).resolve().parents[3]
CHECK = REPO / "validation" / "investigations" / "freesurfer-mris-place-surface-spec-check"
sys.path.insert(0, str(REPO / "validation" / "src"))
sys.path.insert(0, str(CHECK))
import ends  # noqa: E402  (the specification's made heads: this file is started with -P)
import more  # noqa: E402
import place  # noqa: E402


def port(program: str, mode: str, args: list, folder: Path) -> tuple[int, str, str]:
    folder.mkdir(parents=True, exist_ok=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("LARMORX_")}
    p = subprocess.run(
        [program, "--n-threads", "2", "--upstream-defects", mode, "freesurfer", "mris_place_surface", *map(str, args)],
        cwd=folder, env={**env, "SUBJECTS_DIR": str(more.IN)}, capture_output=True, text=True, timeout=1800,
    )  # fmt: skip
    return p.returncode, p.stdout, p.stderr


def at_the_end(program: str, work: Path, heads: int) -> int:
    bad = noted = moved_by_default = 0
    for seed in range(heads):
        head = more.IN / "ends" / str(seed)
        if not (head / "label" / "lh.aparc.annot").is_file():
            ends.make(head, seed)
        args = [*more.call("lh", "pial.T2", head), "--mmvol", str(head / "mri" / "T2.mgz"), "T2"]
        few = next(a for a in args if str(a).endswith("autodet.gw.stats.lh.dat"))
        work.mkdir(parents=True, exist_ok=True)
        every = whole_statistics(Path(few), work / "autodet.gw.stats.lh.dat")
        whole = [str(every) if a == few else a for a in args]
        theirs, text = more.official(f"end-{seed}", args)
        p = place.surface(theirs)[0]
        got = {}
        for mode in ("reproduce", "fix"):
            code, out, err = port(program, mode, args if mode == "reproduce" else whole, work / f"end-{seed}-{mode}")  # fmt: skip
            q = place.surface(work / f"end-{seed}-{mode}" / "out.surf")[0]
            got[mode] = (code, int((p != q).any(1).sum()), more.lines(out), "FS-2254" in err, float(np.abs(p - q).max()))  # fmt: skip
        code, moved, lines, said, _far = got["reproduce"]
        a = more.lines(text)
        wrong = sum(x != y for x, y in zip(a, lines, strict=False)) + abs(len(a) - len(lines))
        bad += bool(code or moved or wrong)
        noted += said
        moved_by_default += bool(got["fix"][1])
        print(f"end {seed}: {len(p)} vertices, {moved} differ, {len(a)} lines, {wrong} differ; past the end: {said}; the default moves {got['fix'][1]} (at most {got['fix'][4]:.2f} mm)", flush=True)  # fmt: skip
    print(f"ENDS: {heads} heads, {bad} differ in reproduce; the end is passed on {noted}, the default differs on {moved_by_default}")  # fmt: skip
    return bad


#: the volumes: voxel sizes (mm) and the axes' directions (a row an axis), the scanner's place of the middle
GRIDS = {
    "1 mm, conformed": (
        (1.0, 1.0, 1.0),
        ((-1, 0, 0), (0, 0, -1), (0, 1, 0)),
        (3.0, -7.5, 11.25),
    ),
    "0.8 x 0.7 x 1.2 mm": (
        (0.8, 0.7, 1.2),
        ((-1, 0, 0), (0, 0, -1), (0, 1, 0)),
        (3.0, -7.5, 11.25),
    ),
    "1 mm, axial, turned by 20 degrees": (
        (1.0, 1.0, 1.0),
        ((0.9396926, 0.3420201, 0), (-0.3420201, 0.9396926, 0), (0, 0, 1)),
        (-4.0, 2.0, 20.0),
    ),
}


def tracks(program: str, work: Path) -> int:
    bad = 0
    for k, (name, (size, axes, centre)) in enumerate(GRIDS.items()):
        d = more.IN / "tracks" / str(k)
        d.mkdir(parents=True, exist_ok=True)
        n = np.array((64, 60, 56))
        s, dc, c = np.array(size), np.array(axes, float), np.array(centre)
        unit, faces = ends.ball(4)
        info = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz", "volume": n, "voxelsize": s,
                "xras": dc[0], "yras": dc[1], "zras": dc[2], "cras": c}  # fmt: skip
        nib.freesurfer.write_geometry(str(d / "lh.ball"), unit * 14, faces, create_stamp="made", volume_info=info)  # fmt: skip
        h = nib.freesurfer.mghformat.MGHHeader()
        h.set_data_shape(tuple(n))
        h.set_data_dtype(np.uint8)
        h["delta"], h["Mdc"], h["Pxyz_c"], h["goodRASFlag"] = s, dc, c, 1
        nib.save(nib.MGHImage(np.full(tuple(n), 80, np.uint8), None, h), d / "t1.mgz")
        img = nib.load(d / "t1.mgz")
        to_scanner = img.affine @ np.linalg.inv(img.header.get_vox2ras_tkr())
        pick = np.random.default_rng(k).choice(len(unit), 6, replace=False)
        points = (np.c_[unit[pick] * 14.6, np.ones(6)] @ to_scanner.T)[:, :3]
        (d / "points.json").write_text(json.dumps({"data_type": "fs_pointset", "version": 1, "vox2ras": "scanner_ras",
            "points": [{"coordinates": dict(zip("xyz", map(float, x), strict=True)), "legacy_stat": 1} for x in points]}))  # fmt: skip
        stats = whole_statistics(d / "none", d / "autodet.gw.stats.lh.dat")
        args = ["--adgws-in", stats, "--invol", d / "t1.mgz", "--lh", "--white", "--i", d / "lh.ball", "--o", "out.surf", "--wm", d / "t1.mgz", "--no-rip", "--no-intensity-proc",
                "--nsmooth", "1", "--max-cbv-dist", "3", "--tps", "1", d / "points.json", "2", "0", "0", "60", "0", "2", "--tps-vector", "p.trk", "--tps-targetpointset", "targets.json"]  # fmt: skip
        theirs, _text = more.official(f"tracks-{k}", list(map(str, args)))
        same = {}
        for mode in ("reproduce", "fix"):
            w = work / f"tracks-{k}-{mode}"
            code, _out, err = port(program, mode, args, w)
            if code:
                print(err[-400:])
            same[mode] = code == 0 and (w / "p.trk").read_bytes() == (theirs.parent / "p.trk").read_bytes()  # fmt: skip
            same[f"{mode} surface"] = place.surface(w / "out.surf")[0].tobytes() == place.surface(theirs)[0].tobytes()  # fmt: skip
        w = work / f"tracks-{k}-fix"
        lines = nib.streamlines.load(str(w / "p.trk")).streamlines
        v = place.surface(w / "out.surf")[0].astype(float)
        aim = json.loads((w / "targets.json").read_text())["points"]
        aim = np.array([[p["coordinates"][a] for a in "xyz"] for p in aim])
        there = (np.c_[v, np.ones(len(v))] @ to_scanner.T)[:, :3]
        aim = (np.c_[aim, np.ones(len(aim))] @ to_scanner.T)[:, :3]
        first = np.array([x[0] for x in lines])
        last = np.array([x[-1] for x in lines])
        near = np.sqrt(((first[:, None] - there[None]) ** 2).sum(-1)).min(1).max()
        far = np.abs(last - aim).max()
        ok = same["reproduce"] and same["reproduce surface"] and same["fix surface"] and near < 1e-4 and far < 1e-4 and len(lines) == len(aim)  # fmt: skip
        bad += not ok
        print(f"tracks {name}: {len(lines)} lines; reproduce's file FreeSurfer's: {same['reproduce']}; by default nibabel's lines begin within {near:.1e} mm of a vertex and end within {far:.1e} mm of the targets; the surface FreeSurfer's in both modes: {same['reproduce surface'] and same['fix surface']}", flush=True)  # fmt: skip
    print(f"TRACKS: {len(GRIDS)} volumes, {bad} wrong")
    return bad


def whole_statistics(few: Path, to: Path) -> Path:
    """The forty statistics (the default asks for all: FS-1478): a recorded head's, with those of ``few`` in their places."""
    values = dict(x.split()[:2] for x in few.read_text().splitlines()) if few.is_file() else {}
    given = (more.HEAD / "surf" / "autodet.gw.stats.lh.dat").read_text().splitlines()
    to.write_text("".join(f"{x.split()[0]} {values.get(x.split()[0], ' '.join(x.split()[1:]))}\n" for x in given if x.strip()))  # fmt: skip
    return to


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("program", help="larmorx-freesurfer")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--ends", action="store_true")
    ap.add_argument("--tracks", action="store_true")
    ap.add_argument("--heads", type=int, default=24)
    a = ap.parse_args()
    bad = 0
    if a.tracks:
        bad += tracks(a.program, a.work)
    if a.ends:
        bad += at_the_end(a.program, a.work, a.heads)
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
