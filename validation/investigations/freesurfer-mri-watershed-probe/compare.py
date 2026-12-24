# SPDX-License-Identifier: Apache-2.0
"""mri_watershed as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official
program, never reads it. The behaviour it checks is ``specs/mri_watershed.md``'s.

Each case runs in a folder of its own holding links to one recorded head's inputs
(``ds000005-sub-01-classic``: ``T1.mgz``, ``nu.mgz``, the native ``001.mgz``, the atlas's
transform) and volumes made from them (masks, edits, a float copy, an empty volume, a small ball,
a scanner-to-scanner form of the transform): the official program (by name, one thread,
``FS_DISABLE_LANG=1``, through the oracle-output cache) in one, the candidate in another, for each
mode (``{mode}`` in its command line: ``reproduce``, FreeSurfer's results, then ``fix``, the default).
Compared: the exit status, both streams (the candidate's ``larmorx:`` notice lines set apart) and
every file the run leaves, provenance aside (``larmorx_validation.freesurfer.files.same_result``).
``PROBE`` draws calls at random for random testing (``docs/validation/difftest.md``). Masked: the
largest-component search's heap usage (each process's own memory) and the main basin's
printed size (FS-1656: it changes from run to run). ``--heads`` adds recon-all's call on the six
recorded heads. No case gives the official program a diagnostic setting: its licence check prints
the licence file from a diagnostic level of 1.

    python -P validation/investigations/freesurfer-mri-watershed-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_watershed' \\
        [--modes reproduce,fix] [--only <case,...>] [--heads]

One line per case and mode: ``SAME``; ``FIXED`` (``fix`` only: different, with a notice); ``CLOSE``
(``fix`` only: no notice, the same status, the brain within Dice 0.99 of the official one: the last
bits of the C library's ``tanh``, spec §9); else ``DIFFERS``. Every volume that differs has its Dice
printed. ``COMPARE-PASS`` or ``COMPARE-FAIL <n>``. Run it boxed.
"""

from __future__ import annotations

import argparse
import re
import shlex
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
from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Probe  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
RUN = "ds000005-sub-01-classic"
HEADS = (
    "ds000005-sub-01",
    "ds000228-sub-pixar008",
    "ds002422-sub-02",
    "ds004173-sub-603309",
    "ds005003-sub-RS001",
    "ds005454-sub-16",
)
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
    ("seeds12", ["-T1", *A, *[w for k in range(12) for w in ("-s", str(100 + 5 * k), "110", "120")], *IO]),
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
    ("sa-xmask", ["-sa-xmask", "T1.mgz", "o.mgz", "xm.mgz"]),
    ("sa-xmask-size", ["-sa-xmask", "T1.mgz", "o.mgz", "xm.mgz", "small.mgz"]),
    ("keep", ["-T1", "-wat", "-keep", "pre.mgz", "post.mgz", "kept.mgz", *IO]),
    ("keep-missing", ["-T1", "-wat", "-keep", "pre.mgz", "nosuch.mgz", "kept.mgz", *IO]),
    ("mask", ["-T1", "-wat", "-mask", "nu.mgz", "m.mgz", "-mask", "T1.mgz", "m2.mgz", *IO]),
    ("mask-missing", ["-T1", "-wat", "-mask", "nosuch.mgz", "m.mgz", *IO]),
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
    text = re.sub(r"TimeStamp: \S+", "TimeStamp: T", text)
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
    (d / "transforms").mkdir(parents=True, exist_ok=True)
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


def dice(a: Path, b: Path) -> float | None:
    """The overlap of two volumes' non-zero voxels (``None``: not two volumes of one shape)."""
    try:
        x, y = (np.asarray(nb.load(p).dataobj) != 0 for p in (a, b))
    except Exception:
        return None
    total = int(x.sum()) + int(y.sum())
    return (2 * int((x & y).sum()) / total if total else 1.0) if x.shape == y.shape else None


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the volume, the atlas, the watershed's numbers, the surfaces and the edits together."""
    chance = lambda p: rng.random() < p  # noqa: E731
    pick = lambda *x: str(x[rng.integers(len(x))])  # noqa: E731
    number = lambda lo, hi: f"{rng.uniform(lo, hi):.2f}"  # noqa: E731
    volume = pick("T1.mgz", "T1.mgz", "fl.mgz", "nu.mgz", "001.mgz")
    words = ["-T1"] if volume in ("T1.mgz", "fl.mgz") else []
    atlas = chance(0.45)
    words += A if atlas else []
    if atlas:
        for option, p, value in (("-b", 0.2, lambda: number(0.1, 1)), ("-w", 0.2, lambda: number(0.1, 1))):  # fmt: skip
            words += [option, value()] if chance(p) else []
        words += [w for w in ("-no_ta", "-no_seedpt", "-no_wta", "-atlas") if chance(0.15)]
    words += [pick("-less", "-more")] if chance(0.25) else []
    words += [
        w
        for w, p in (("-n", 0.15), ("-first_temp", 0.15), ("-wat", 0.12), ("-noT1", 0.05))
        if chance(p)
    ]
    for option, p, value in (
        ("-h", 0.35, lambda: [str(rng.integers(1, 60))]), ("-t", 0.2, lambda: [str(rng.integers(5, 90))]),
        ("-c", 0.15, lambda: [str(k) for k in rng.integers(118, 139, 3)]), ("-r", 0.15, lambda: [str(rng.integers(55, 95))]),
        ("-man", 0.1, lambda: [str(k) for k in np.sort(rng.integers(5, 90, 3))]), ("-dark", 0.08, lambda: [str(rng.integers(0, 6))]),
        ("-surf", 0.2, lambda: ["./s"]), ("-brainsurf", 0.15, lambda: ["./b"]), ("-shk_br_surf", 0.1, lambda: [str(rng.integers(1, 6)), "./k"]),
        ("-xthresh", 0.1, lambda: [number(80, 130)]), ("-mask", 0.15, lambda: ["nu.mgz", "m.mgz"]),
    ):  # fmt: skip
        words += [option, *value()] if chance(p) else []
    for _ in range(int(rng.integers(0, 4)) if chance(0.3) else 0):
        words += ["-s", *(str(k) for k in rng.integers(90, 167, 3))]
    words += ["-LABEL"] if "-surf" in words and chance(0.4) else []
    return [*words, volume, "o.mgz"]


#: The same inputs and draws for the shared driver and random testing (``docs/validation/difftest.md``).
PROBE = Probe(
    program="mri_watershed",
    cases=lambda n, seed: [blackbox.random_case(PROBE, k) for k in range(seed, seed + n)],
    inputs={"small": lambda ws, d: make_inputs(ws, d)},
    mask=mask,
    drawn=drawn,
)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--heads", action="store_true")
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
    runs = ws / "oracles/freesurfer-8.2.0/runs"
    given = {str(p.relative_to(root / "in")) for p in (root / "in").rglob("*") if p.is_file()}
    subject = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01"
    only = set(filter(None, a.only.split(",")))
    modes = a.modes.split(",")
    bad = 0
    cases = [(name, words, None) for name, words in CASES]
    if a.heads:
        cases += [(f"head-{h}", CASES[0][1], h) for h in HEADS]
    for name, words, head in cases:
        if only and name not in only:
            continue
        args = [w.replace("@FS@", str(fs)).replace("@RUN@", str(subject)) for w in words]
        got = {}
        for side in ("fs", *modes):
            d = root / f"{name}-{side}"
            (d / "transforms").mkdir(parents=True)
            if head is None:
                for f in given:
                    (d / f).hardlink_to(root / "in" / f)
            else:
                mri = next((runs / f"{head}-classic/subjects").glob("sub*/mri"))
                for f in ("T1.mgz", LTA):
                    shutil.copyfile(mri / f, d / f)
            if side == "fs":
                done = oracle_cache.run(
                    ["mri_watershed", *args], env=dict(env), cwd=d, outputs=[d], policy=POLICY,
                    timeout=3600, runner="mri-watershed-probe", inputs=sorted(p for p in d.rglob("*") if p.is_file()),
                )  # fmt: skip
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                p = subprocess.run(
                    [*shlex.split(a.candidate.replace("{mode}", side)), *args], env=dict(env), cwd=d, capture_output=True, text=True, errors="replace",
                    timeout=3600,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            out, err = (t.replace(str(d), "@DIR@") for t in (out, err))
            err, notes = split_notices(err)
            got[side] = (rc, mask(out), err, notes, files_of(d, given))
        rc0, o0, e0, _, f0 = got["fs"]
        for mode in modes:
            rc1, o1, e1, notes, f1 = got[mode]
            diffs, least = [], 1.0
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
                    o = dice(f0[k], f1[k]) if k.endswith(".mgz") else None
                    least = min(least, 1.0 if o is None else o)
                    diffs.append(f"{k}: " + (why if o is None else f"Dice {o:.4f}"))
            tail = f"exit {rc0}, {len(f0)} files; notices {notes}"
            if not diffs:
                print(f"{name} [{mode}]: SAME ({tail})")
            elif mode == "fix" and notes:
                print(f"{name} [fix]: FIXED ({tail}): {'; '.join(diffs)}")
            elif mode == "fix" and rc0 == rc1 and 0.99 < least < 1.0:
                print(f"{name} [fix]: CLOSE ({tail}): {'; '.join(diffs)}")
            else:
                bad += 1
                print(f"{name} [{mode}]: DIFFERS ({tail}): {'; '.join(diffs)}")
            sys.stdout.flush()
        for side in ("fs", *modes):
            shutil.rmtree(root / f"{name}-{side}")
    shutil.rmtree(root)
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
