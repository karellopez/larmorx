# SPDX-License-Identifier: Apache-2.0
"""mri_watershed as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs in a folder of its own holding links to one recorded head's inputs
(``ds000005-sub-01-classic``: ``T1.mgz``, ``nu.mgz``, the native ``001.mgz``, the atlas's
transform) and volumes made from them (masks, edits, a float copy, an empty volume, a small ball,
a scanner-to-scanner form of the transform): the official program (run by name through the
oracle-output cache at one thread) in one, the port (``<larmorx-freesurfer> --upstream-defects
<mode> freesurfer mri_watershed``) in another; compared: the exit status, both streams (the port's
``larmorx:`` notices set apart) and every file the run leaves, provenance aside
(``larmorx_validation.freesurfer.files.same_result``). Masked: the largest-component search's heap
usage (each process's own memory) and the main basin's printed size (FS-1656: heap addresses in
FreeSurfer). Never a diagnostic setting on the official program (its licence check prints the
licence file from a diagnostic level of 1).

    python -P validation/probes/fs-watershed/check.py <larmorx-freesurfer> [--modes reproduce,fix]
        [--only <case,...>] [--threads N]

``reproduce``: one line per case, ``SAME`` or what differs. ``fix``: ``SAME``, ``FIXED`` (different, with
a notice) or ``LIBM`` (volumes that differ in a few voxels without one: the C library's ``tanh``,
correctly rounded by default; the count is printed). ``CHECK-PASS`` or ``CHECK-FAIL <n>``. Run it boxed.
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
RUN = "ds000005-sub-01-classic"
GCA = "average/RB_all_withskull_2020_01_02.gca"
LTA = "transforms/talairach_with_skull.lta"
A = ["-brain_atlas", f"@FS@/{GCA}", LTA]
IO = ["T1.mgz", "o.mgz"]
# a surface name of 505 bytes: past 512 with every ending
LONGSURF = "./" + "/".join(["."] * 251) + "/s"

CASES: list[tuple[str, list[str]]] = [
    # recon-all's call, and the program without the atlas
    ("recon", ["-T1", *A, "T1.mgz", "brainmask.auto.mgz"]),
    ("plain", IO),
    ("nu", ["nu.mgz", "o.mgz"]),
    ("nu-atlas", [*A, "nu.mgz", "o.mgz"]),
    ("native", ["001.mgz", "o.mgz"]),
    ("native-atlas", [*A, "001.mgz", "o.mgz"]),
    ("float", ["-T1", "fl.mgz", "o.mgz"]),
    # the modes
    ("wat", ["-T1", "-wat", *IO]),
    ("wat-temp", ["-T1", "-wat+temp", *IO]),
    ("first-temp", ["-T1", "-first_temp", *A, *IO]),
    ("less", ["-T1", "-less", *A, *IO]),
    ("more", ["-T1", "-more", *A, *IO]),
    ("atlas", ["-T1", "-atlas", *A, *IO]),
    ("atlas-alone", ["-T1", "-atlas", *IO]),
    ("noT1", ["-noT1", *IO]),
    # the watershed's numbers
    ("n", ["-T1", "-n", *IO]),
    ("h-t", ["-T1", "-h", "30", "-t", "60", *IO]),
    ("seeds", ["-T1", "-s", "128", "120", "110", "-s", "100", "130", "120", *IO]),
    ("seed-edge", ["-T1", "-s", "1", "1", "1", "-s", "128", "120", "110", *IO]),
    ("center", ["-T1", "-c", "128", "128", "120", "-r", "75", *IO]),
    ("priors", ["-T1", *A, "-b", "0.5", "-w", "0.6", *IO]),
    ("no-ta", ["-T1", *A, "-no_ta", *IO]),
    ("no-seedpt", ["-T1", *A, "-no_seedpt", *IO]),
    ("no-wta", ["-T1", *A, "-no_wta", *IO]),
    ("man", ["-T1", "-man", "30", "45", "60", *IO]),
    ("dark", ["-T1", "-dark", "3", *IO]),
    ("dark0", ["-T1", "-dark", "0", *IO]),
    ("debug-voxel", ["-T1", "-debug_voxel", "100", "100", "100", *IO]),
    # the surfaces and labels
    ("surf", ["-T1", "-surf", "./s", *A, *IO]),
    ("label", ["-T1", "-surf", "./s", "-LABEL", *IO]),
    ("brainsurf", ["-T1", "-brainsurf", "./s", *IO]),
    ("shk", ["-T1", "-shk_br_surf", "3", "./s", *IO]),
    ("surf-debug", ["-T1", "-surf_debug", "-surf", "./s", *IO]),
    ("surf-sras", ["-T1", "-useSRAS", "-brainsurf", "./s", *IO]),
    ("surf-long", ["-T1", "-brainsurf", LONGSURF, *IO]),
    # the output's edits
    ("xthresh", ["-T1", "-wat", "-xthresh", "115.5", *IO]),
    ("xmask", ["-T1", "-wat", "-xmask", "xm.mgz", *IO]),
    ("xmask-size", ["-T1", "-wat", "-xmask", "small.mgz", *IO]),
    ("xmask21", ["-T1", "-wat", *["-xmask", "xm.mgz"] * 21, *IO]),
    ("sa-xmask", ["-sa-xmask", "T1.mgz", "xm.mgz", "o.mgz"]),
    ("sa-xmask-size", ["-sa-xmask", "T1.mgz", "small.mgz", "o.mgz"]),
    ("keep", ["-T1", "-wat", "-keep", "pre.mgz", "post.mgz", "kept.mgz", *IO]),
    ("keep-missing", ["-T1", "-wat", "-keep", "pre.mgz", "nosuch.mgz", "kept.mgz", *IO]),
    ("mask", ["-T1", "-wat", "-mask", "nu.mgz", "m.mgz", "-mask", "T1.mgz", "m2.mgz", *IO]),
    ("mask-missing", ["-T1", "-wat", "-mask", "nosuch.mgz", "m.mgz", *IO]),
    ("mask-long", ["-T1", "-wat", "-mask", "n" * 1100, "m.mgz", *IO]),
    ("mask51", ["-wat", *["-mask", "nu.mgz", "m.mgz"] * 51, *IO]),
    ("copy", ["-copy", "nu.mgz", "o.mgz"]),
    ("copy-missing", ["-copy", "nosuch.mgz", "o.mgz"]),
    ("rusage", ["-copy", "-rusage", "ru.txt", "nu.mgz", "o.mgz"]),
    # the atlas and its transform
    ("ras", ["-T1", "-brain_atlas", f"@FS@/{GCA}", "ras.lta", *IO]),
    ("morph", ["-T1", "-brain_atlas", f"@FS@/{GCA}", "@RUN@/mri/transforms/talairach.m3z", *IO]),
    ("no-gca", ["-brain_atlas", "nosuch.gca", LTA, *IO]),
    ("no-lta", ["-brain_atlas", f"@FS@/{GCA}", "nosuch.lta", *IO]),
    ("needs-atlas", ["-b", "0.3", *IO]),
    # what cannot be stripped, read or written
    ("zero", ["zero.mgz", "o.mgz"]),
    ("zero-wat", ["-wat", "zero.mgz", "o.mgz"]),
    ("ball", ["-T1", "ball.mgz", "o.mgz"]),
    ("ball-nu", ["ball.mgz", "o.mgz"]),
    ("noinput", ["nosuch.mgz", "o.mgz"]),
    ("nodir", ["-T1", "-wat", "T1.mgz", "nosuch/o.mgz"]),
    # the command line
    ("noargs", []),
    ("onearg", ["T1.mgz"]),
    ("help", ["--help"]),
    ("usage", ["--usage"]),
    ("version", ["--version"]),
    ("all-info", ["--all-info"]),
    ("unknown", ["-zz", *IO]),
    ("unknown1", ["-z", *IO]),
    ("dash", ["-", *IO]),
    ("s-short", ["-s", "1", "2", "T1.mgz", "o.mgz"]),
    ("s-negative", ["-s", "-1", "2", "3", *IO]),
    ("c-short", ["-c", "1", "2", "o.mgz"]),
    ("r-short", ["-r", "7", "o.mgz"]),
    ("h-short", ["-h", "7", "o.mgz"]),
    ("t-short", ["-t", "7", "o.mgz"]),
    ("missing-surf", ["-surf"]),
    ("missing-man", ["-man", "3"]),
    ("missing-xthresh", ["-xthresh"]),
]  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def mask(text: str) -> str:
    text = re.sub(r"heap usage = \d+ Kbytes", "heap usage = N Kbytes", text)
    return re.sub(
        r"(main basin size=) *\d+( voxels.*\n *= )*\d+ mmm3 = *[\d.]+ cm3",
        r"\1N\2N mmm3 = N cm3",
        text,
    )


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        (notes if ln.startswith("larmorx: ") else keep).append(ln)
    ids = [m.group(1) for n in notes if (m := re.search(r"defect ([A-Z]+-\d+)", n))]
    return "".join(keep), sorted(set(ids)) + [n.strip() for n in notes if "defect " not in n]


def make_inputs(ws: Path, d: Path) -> None:
    """The head's inputs and the volumes made from them, in ``d``."""
    mri = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01/mri"
    (d / "transforms").mkdir(parents=True)
    for name in ("T1.mgz", "nu.mgz", LTA):
        shutil.copyfile(mri / name, d / name)
    shutil.copyfile(mri / "orig/001.mgz", d / "001.mgz")
    t1 = nb.load(d / "T1.mgz")
    x = np.asarray(t1.dataobj).astype(np.uint8)

    def save(name: str, a: np.ndarray, affine: np.ndarray = t1.affine) -> None:
        nb.save(nb.MGHImage(a, affine), d / name)

    save("fl.mgz", x.astype(np.float32))
    save("xm.mgz", (x >= 108).astype(np.uint8))
    save("small.mgz", np.ones((64, 64, 64), np.uint8))
    save("zero.mgz", np.zeros_like(x))
    save("pre.mgz", x)
    post = x.copy()
    post[90:100, 100:110, 100:110] = 1
    post[60:70, 60:70, 200:210] = 255
    save("post.mgz", post)
    g = np.indices(x.shape) - 128
    r2 = (g**2).sum(axis=0)
    ball = np.where(r2 <= 20**2, 110, 0) + np.where((r2 > 60**2) & (r2 <= 70**2), 60, 0)
    save("ball.mgz", ball.astype(np.uint8))
    # the transform between scanner coordinates: dst vox2ras x voxel-to-voxel x inverse src vox2ras
    text = (d / LTA).read_text(encoding="utf-8")
    m = np.array(
        [[float(v) for v in ln.split()] for ln in text.split("1 4 4\n")[1].splitlines()[:4]]
    )
    geo = []
    for part in re.split(r"^(?:src|dst) volume info$", text, flags=re.M)[1:]:
        f = {
            k.strip(): v.split()
            for k, v in (ln.split("=") for ln in part.splitlines() if "=" in ln)
        }
        dims = [float(v) for v in f["volume"]]
        size = np.diag([float(v) for v in f["voxelsize"]])
        rot = np.array([[float(v) for v in f[k]] for k in ("xras", "yras", "zras")]).T @ size
        aff = np.eye(4)
        aff[:3, :3] = rot
        aff[:3, 3] = [float(v) for v in f["cras"]] - rot @ (np.array(dims) / 2)
        geo.append(aff)
    ras = geo[1] @ m @ np.linalg.inv(geo[0])
    rows = "".join(" ".join(f"{v:.15e}" for v in row) + " \n" for row in ras)
    old = text.split("1 4 4\n")[1]
    new = rows + old.split("\n", 4)[4]
    text = text.replace(old, new)
    text = re.sub(r"^type\s*=\s*0", "type      = 1", text, count=1, flags=re.M)
    (d / "ras.lta").write_text(text, encoding="utf-8")


def files_of(d: Path, given: set[str]) -> dict[str, Path]:
    return {
        str(p.relative_to(d)): p
        for p in sorted(d.rglob("*"))
        if (p.is_file() or p.is_symlink()) and str(p.relative_to(d)) not in given
    }


def voxels_differ(a: Path, b: Path) -> int | None:
    """The number of voxels two volumes of one shape differ in (``None``: not such volumes)."""
    try:
        x, y = (np.asarray(nb.load(p).dataobj) for p in (a, b))
    except Exception:
        return None
    return int((x != y).sum()) if x.shape == y.shape else None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("port")
    ap.add_argument("--only", default="")
    ap.add_argument("--modes", default="reproduce")
    ap.add_argument("--threads", default="1")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    root = ws / "oracles/inputs/fs-watershed/cases"
    if root.exists():
        shutil.rmtree(root)
    make_inputs(ws, root / "in")
    given = {str(p.relative_to(root / "in")) for p in (root / "in").rglob("*") if p.is_file()}
    subject = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01"
    only = set(filter(None, a.only.split(",")))
    modes = a.modes.split(",")
    bad = 0
    for name, words in CASES:
        if only and name not in only:
            continue
        args = [w.replace("@FS@", str(fs)).replace("@RUN@", str(subject)) for w in words]
        got = {}
        for side in ("fs", *modes):
            d = root / f"{name}-{side}"
            (d / "transforms").mkdir(parents=True)
            for f in given:
                (d / f).hardlink_to(root / "in" / f)
            if side == "fs":
                done = oracle_cache.run(
                    ["mri_watershed", *args], env=dict(env), cwd=d, outputs=[d], policy=POLICY,
                    timeout=3600, runner="fs-watershed-check", inputs=sorted(d / f for f in given),
                )  # fmt: skip
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                p = subprocess.run(
                    [a.port, "--n-threads", a.threads, "--upstream-defects", side, "freesurfer",
                     "mri_watershed", *args],
                    env=dict(env), cwd=d, capture_output=True, text=True, errors="replace",
                    timeout=3600,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        rc0, o0, e0, _, f0 = got["fs"]
        for mode in modes:
            rc1, o1, e1, notes, f1 = got[mode]
            diffs, libm = [], 0
            if rc0 != rc1:
                diffs.append(f"exit {rc0} vs {rc1}")
            for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
                if x != y:
                    xl, yl = x.splitlines(), y.splitlines()
                    n = next((i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                             min(len(xl), len(yl)))  # fmt: skip
                    diffs.append(f"{tag} line {n}: {xl[n : n + 1]} vs {yl[n : n + 1]}"[:260])
            if set(f0) != set(f1):
                diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
            for k in sorted(set(f0) & set(f1)):
                same, why = same_result(f0[k], f1[k])
                if not same:
                    n = voxels_differ(f0[k], f1[k]) if k.endswith(".mgz") else None
                    libm += n or 0
                    diffs.append(f"{k}: {why}" + (f" ({n} voxels)" if n is not None else ""))
            tail = f"exit {rc0}, {len(f0)} files; notices {notes}"
            if not diffs:
                print(f"{name} [{mode}]: SAME ({tail})")
            elif mode == "fix" and notes:
                print(f"{name} [fix]: FIXED ({tail}): {'; '.join(diffs)}")
            elif mode == "fix" and rc0 == rc1 and 0 < libm < 2000:
                print(f"{name} [fix]: LIBM ({tail}): {'; '.join(diffs)}")
            else:
                bad += 1
                print(f"{name} [{mode}]: DIFFERS ({tail}): {'; '.join(diffs)}")
            sys.stdout.flush()
        for side in ("fs", *modes):
            shutil.rmtree(root / f"{name}-{side}")
    shutil.rmtree(root)
    print("CHECK-PASS" if bad == 0 else f"CHECK-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
