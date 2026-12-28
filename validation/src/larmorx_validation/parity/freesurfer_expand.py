# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_expand`` (the clean room of crate larmorx-fs-surfaces, written from ``specs/mris_expand.md``) with FreeSurfer 8.2.0's
program, which is run, never opened.

Each line runs in a folder of small made surfaces: a folded ball with a cap without thickness, its outer surface, the sphere it was
unfolded on; a ball with a narrow groove; two sheets less than a millimetre apart. sMRIPrep's call runs on recorded heads (some
15 minutes of FreeSurfer's program each, kept by the oracle-output cache). Never ``-v`` nor ``-w``: FreeSurfer's programs may print
their licence file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

import nibabel as nib
import nibabel.freesurfer as nf
import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place_heads import ball, converted
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-expand"
PROGRAM = "mris_expand"
#: What FreeSurfer takes from memory never written: the end of one message.
MEMORY = ("FS-2065",)
#: The surfaces' own volume.
INFO = {
    "head": [2, 0, 20], "valid": "1  # volume info valid", "filename": "../mri/filled.mgz", "volume": [256, 256, 256], "voxelsize": [1.0, 1.0, 1.0],
    "xras": [-1.0, 0.0, 0.0], "yras": [0.0, 0.0, -1.0], "zras": [0.0, 1.0, 0.0], "cras": [1.0, -2.0, 3.0],
}  # fmt: skip


def write(path: Path, at: np.ndarray, f: np.ndarray, info: bool = True) -> None:
    kind = {"volume_info": INFO} if info else {}
    nf.write_geometry(path, at, f, create_stamp="made by freesurfer_expand.py", **kind)


def radius(u: np.ndarray, seed: int, folds: float) -> np.ndarray:
    k = np.random.default_rng(seed).normal(size=(5, 3)) * 2.6
    return 22 * (1 + folds * np.sin(u @ k.T).sum(axis=1))


def make(where: Path, side: str, seed: int, steps: int = 3, size: float = 1.0, folds: float = 0.07, cap: float = 0.93, bent: float = 0.012) -> np.ndarray:  # fmt: skip
    """A white and an outer surface, the sphere they were unfolded on, the thickness (none on a cap): the unit directions."""
    where.mkdir(exist_ok=True, parents=True)
    u, f = ball(steps)
    white = u * (size * radius(u, seed, folds))[:, None]
    far = np.where(u[:, 0] > cap, 0.0, 2.6 + 0.5 * np.sin(3 * u[:, 0] + 2 * u[:, 1])) * size
    write(where / f"{side}.white", white, f)
    write(where / f"{side}.pial", white + u * far[:, None], f)
    write(where / f"{side}.outer", white + u * (1.4 * far)[:, None], f)
    moved = u + np.random.default_rng(seed).normal(size=u.shape) * bent
    write(where / f"{side}.sphere", 100 * moved / np.linalg.norm(moved, axis=1)[:, None], f)
    nf.write_morph_data(where / f"{side}.thickness", far.astype(np.float32), fnum=len(f))
    nf.write_morph_data(where / f"{side}.thin", (far / 2).astype(np.float32), fnum=len(f))
    return u


def label(path: Path, inside: np.ndarray, at: np.ndarray) -> None:
    lines = [f"{v} {at[v][0]:.3f} {at[v][1]:.3f} {at[v][2]:.3f} 0.0\n" for v in inside]
    path.write_text(f"#!ascii label , from subject a\n{len(inside)}\n{''.join(lines)}", "utf-8")


def shares(where: Path, u: np.ndarray) -> None:
    """Maps of each vertex's own share, and labels."""
    share = (0.5 + 0.3 * np.sin(4 * u[:, 1] + u[:, 2])).astype(np.float32)[:, None, None]
    share[:9] = 0
    eye = np.diag([-1.0, 1, 1, 1])
    for name in ("map.mgz", "map.mgh"):
        nib.save(nib.MGHImage(share, eye), where / name)
    nib.save(nib.Nifti1Image(share, eye), where / "map.nii.gz")
    nib.save(nib.MGHImage((share > 0.4).astype(np.uint8), eye), where / "bytes.mgz")
    nib.save(nib.MGHImage(share[:99], eye), where / "small.mgz")
    label(where / "part.label", np.flatnonzero((u[:, 1] > -0.2) & (u[:, 0] < 0.8)), 20 * u)
    # (all but a few: FreeSurfer looks for a face of the label from every vertex, millimetre by millimetre, for hours where it is far)
    label(where / "most.label", np.flatnonzero(u[:, 1] > -0.85), 20 * u)
    label(where / "none.label", np.arange(0), u)
    label(where / "all.label", np.arange(len(u)), 20 * u)


def fill(where: Path) -> None:
    u = make(where, "lh", 3)
    make(where, "rh", 4)
    make(where / "fine", "lh", 5, steps=4)
    shares(where, u)
    f = ball(3)[1]
    (where / "alone").mkdir()
    for name in ("white", "pial", "thickness"):
        shutil.copyfile(where / f"lh.{name}", where / "alone" / f"lh.{name}")
    u, f = ball(4)
    # a groove around the ball whose walls are some 4 mm from each other; two halves pressed together, less than a millimetre apart
    away = u[:, 2] - 0.15 * u[:, 0]
    groove = u * (22 + u[:, 1] - 9 * np.exp(-((away / 0.11) ** 2)))[:, None]
    write(where / "lh.groove", groove, f)
    flat = u * 20.0
    flat[:, 2] = np.where(np.abs(u[:, 2]) < 0.02, 0, np.sign(u[:, 2]) * (0.4 + 0.3 * np.cos(9 * u[:, 0]))) + 2 * np.sin(4 * u[:, 1])  # fmt: skip
    write(where / "lh.sheets", flat, f)
    for name in ("white", "pial"):
        at, faces = nf.read_geometry(where / f"lh.{name}")
        write(where / f"lh.bare{name}", at, faces, info=False)
    volume(where / "t1.mgz", 3)
    converted(where, ("t1",), ("mnc", "img", "nrrd"))


def volume(path: Path, seed: int) -> None:
    """Bright inside the ball, dark outside, in the surfaces' own space (3 mm voxels)."""
    way = np.array([[-3.0, 0, 0, 97], [0, 0, 3, -98], [0, -3, 0, 99], [0, 0, 0, 1]])
    own = np.array([[-3.0, 0, 0, 96], [0, 0, 3, -96], [0, -3, 0, 96], [0, 0, 0, 1]])
    ijk = np.stack(np.meshgrid(*[np.arange(64)] * 3, indexing="ij"), axis=-1).reshape(-1, 3)
    p = (np.c_[ijk, np.ones(len(ijk))] @ own.T)[:, :3]
    far = np.linalg.norm(p, axis=1)
    out = far - radius(p / np.maximum(far, 1e-6)[:, None], seed, 0.07)
    t1 = 150 / (1 + np.exp((out - 1.2) / 1.5))
    t1 += np.random.default_rng(9).normal(size=len(p)) * 2
    nib.save(nib.MGHImage(np.clip(t1, 0, 255).astype(np.uint8).reshape(64, 64, 64), way), path)


#: sMRIPrep's call, and a quick one of its kind.
T, Q = "-thickness lh.white 0.5 lh.mid", "-thickness -navgs 2 0"
LINES: dict[str, tuple[str, list[str]]] = {
    "share": ("a share of the thickness: sMRIPrep's call, other shares, names, averages, weights", [
        T, "-thickness -navgs 2 0 alone/lh.white 0.5 lh.out", "-thickness -navgs 1 0 alone/lh.white 0.8 lh.out", "-thickness rh.white 0.5 rh.mid", "-thickness fine/lh.white 0.5 fine/lh.mid", f"{Q} lh.white 1 lh.out", f"{Q} lh.white 0 lh.out", f"{Q} lh.white -0.3 lh.out", f"{Q} lh.white 2 lh.out",
        f"{Q} -pial lh.barepial lh.barewhite 0.5 lh.out", f"{Q} -thickness_name thin lh.white 0.5 lh.out", f"{Q} -thickness_name none lh.white 0.5 lh.out", f"{Q} -pial outer lh.white 0.5 lh.out", f"{Q} -pial none lh.white 0.5 lh.out", f"{Q} -pial lh.outer lh.white 0.5 lh.out",
        "-thickness -navgs 4 1 lh.white 0.5 lh.out", f"{Q} -t 1 lh.white 0.5 lh.out", f"{Q} -nbrs 1 lh.white 0.5 lh.out", f"{Q} -nbrs 3 lh.white 0.5 lh.out", f"{Q} -location 0.4 lh.white 0.5 lh.out", f"{Q} -location 0 lh.white 0.5 lh.out",
        f"{Q} -convex 0.1 -curv 0.2 -nspring 0.1 -tspring 0.2 -angle 0.05 lh.white 0.5 lh.out", f"{Q} -norm 0.3 -max_spring 0.05 -spring_norm 0.1 lh.white 0.8 lh.out", f"{Q} -o outer -angle 0.2 lh.white 0.5 lh.out"]),
    "map": ("each vertex's own share", [
        "-tmap map.mgz lh.white 0.5 lh.out", "-tmap map.mgh -navgs 2 0 lh.white 0.8 lh.out", "-tmap map.nii.gz -navgs 1 0 lh.white 0.5 lh.out", "-tmap bytes.mgz -navgs 1 0 lh.white 0.5 lh.out", "-tmap small.mgz lh.white 0.5 lh.out", "-tmap none.mgz lh.white 0.5 lh.out",
        f"-tmap map.mgz {Q} lh.white 0.5 lh.out", "-tmap map.mgz -navgs 1 0 -n 2 lh.white 0.5 lh.part", "-tmap random 0 .25 .75 3 -navgs 1 0 -wd s.mgz lh.white 0.5 lh.out", "-tmap map.mgz -tmap random 0 1 1 1 -navgs 1 0 lh.white 0.5 lh.out"]),
    "distance": ("a distance in mm, also inwards and where walls meet", [
        "lh.white 1 lh.out", "lh.white -1.5 lh.out", "lh.white 0 lh.out", "lh.white x lh.out", "rh.white 0.8 rh.out", "lh.groove 2.5 lh.out", "lh.groove 6 lh.out", "lh.groove -3 lh.out", "lh.sheets 2 lh.out", "-navgs 4 1 -s 0.3 lh.sheets 1.5 lh.out", "lh.barewhite 0.6 lh.out",
        "-o outer -s 0.2 -navgs 8 2 lh.white 1 lh.out", "-o none lh.white 0.5 lh.out", "-navgs 8 3 lh.white 1 lh.out", "-navgs 100 20 lh.white 1 lh.out", "-navgs 4.9 0.9 lh.white 1 lh.out", "-navgs 0 0 lh.white 1 lh.out", "-navgs 2 8 lh.white 1 lh.out", "-navgs 4 -1 lh.white 1 lh.out",
        "-t 0.5 lh.white 1 lh.out", "-t 5 lh.white 1 lh.out", "-nbrs 1 lh.white 1 lh.out", "-nbrs 3 -curv 0.5 lh.white 1 lh.out", "-a 5 lh.white 1 lh.out"]),
    "weights": ("every weight alone and all together", [
        "-s 0.5 -navgs 16 4 lh.white 1 lh.out", "-s 0.5 lh.white 1 lh.out", "-convex 0.5 lh.white 1 lh.out", "-norm 0.5 lh.groove 2.5 lh.out", "-norm 1 lh.sheets 2 lh.out", "-max_spring 0.2 lh.white 1 lh.out", "-curv 1 lh.white 1 lh.out", "-location 0.4 lh.white 1 lh.out",
        "-nspring 0.4 lh.white 1 lh.out", "-tspring 0.4 lh.white 1 lh.out", "-spring_norm 0.4 lh.white 1 lh.out", "-angle 0.2 lh.white 1 lh.out", "-pangle 0.2 lh.white 0.5 lh.out", "-nltspring 0.5 -r 3 -surf_repulse 3 lh.white 0.5 lh.out",
        "-convex 0.1 -curv 0.2 -nspring 0.1 -tspring 0.2 -spring_norm 0.1 -angle 0.05 -max_spring 0.05 -norm 0.2 -s 0.2 -navgs 4 1 lh.groove 2 lh.out", "-convex x -norm y -max_spring z -curv w lh.white 0.5 lh.out"]),
    "label": ("a label's vertices alone", ["-label part.label lh.white 1 lh.out", f"{Q} -label most.label lh.white 0.5 lh.out", "-label part.label -max_spring 0.1 lh.white 0.5 lh.out", "-label part.label -curv 0.5 lh.white 1 lh.out", "-label all.label lh.white 0.5 lh.out", "-label none.label lh.white 0.5 lh.out", "-label no.label lh.white 1 lh.out"]),
    "several": ("several surfaces on the way", ["-n 3 lh.white 1.5 lh.layer", f"{Q} -n 2 lh.white 0.5 lh.layer", f"{Q} -n 4 lh.white 1 lh.layer", "-n 2 rh.white 1 rh.layer.x", "-n 2 lh.white 1 layer", f"{Q} -n 2 -a 2 lh.white 0.5 lh.layer", f"{Q} -n 2 -a 1 -label most.label lh.white 0.5 lh.layer", "-n 0 lh.white 1 lh.out", "-n -2 lh.white 1 lh.out"]),
    "intensity": ("vertices that stop where a volume falls to a value", [
        "-intensity 110 t1.mgz lh.white 3 lh.out", f"{Q} -intensity 110 t1.mgz lh.white 1 lh.out", "-thickness -navgs 1 1 -s 0 -intensity 110 t1.mgz lh.white 0.95 lh.out", "-thickness -navgs 2 1 -location 1.3 -intensity 105 t1.mgz lh.white 1.2 lh.out", "-intensity 40 t1.mgz lh.white 2 lh.out", "-intensity -5 t1.mgz lh.white 1 lh.out",
        "-intensity 110 none.mgz lh.white 0.5 lh.out", "-intensity 110 t1.mgz -max_spring 0.1 lh.white 2 lh.out", "-intensity 110 t1.mgz lh.barewhite 2 lh.out", *(f"-intensity 110 t1.{e} lh.white 3 lh.out" for e in ("mnc", "img", "nrrd")), "-tmap random 0 .25 .75 3 -navgs 1 0 -wd s.mnc lh.white 0.5 lh.out"]),
    "files": ("what is read and written", ["lh.none 0.5 lh.out", "map.mgz 0.5 lh.out", "lh.white 0.5 none/lh.out", "lh.white 0.5 lh.out.gii", "lh.white 0.5 lh.out.asc", "lh.white 0.5 lh.white"]),
    "messages": ("the command line: the usage, versions, unknown options, missing values", [
        "", "lh.white 0.5", "lh.white 0.5 lh.out more", "lh.white 0.5 lh.out -thickness", "-u", "-?", "--help", "--version", "-version", "--all-info", "-zz lh.white 0.5 lh.out", "- lh.white 0.5 lh.out", "-THICKNESS -NAVGS 1 0 lh.white 0.5 lh.out", "-Ssomething 0.1 -Rx 0.1 -Tt 0.5 -Aa 1 -Nn 1 lh.white 0.5 lh.out",
        *(f"-{o}" for o in ("label", "convex", "norm", "max_spring", "nbrs", "thickness_name", "navgs", "navgs 3", "intensity", "intensity 3", "curv", "location", "nspring", "angle", "pangle", "spring_norm", "nltspring", "tspring", "surf_repulse", "wd", "pial", "tmap", "tmap random", "tmap random 1 2 3", "o", "r", "s", "t", "a", "n"))]),
}  # fmt: skip

#: Seeded surfaces of each tier, each with one call: their count and seed.
RANDOM = {"smoke": (4, 1), "standard": (80, 2)}
#: The weights that may stand in a call, each with its chance and its range.
WEIGHTS = (("-s", 0.4, 0, 0.6), ("-curv", 0.25, 0, 1), ("-nspring", 0.2, 0, 0.5), ("-tspring", 0.2, 0, 0.5), ("-spring_norm", 0.15, 0, 0.3), ("-convex", 0.15, 0, 0.4), ("-norm", 0.2, 0, 1), ("-max_spring", 0.15, 0, 0.15), ("-angle", 0.15, 0, 0.1), ("-location", 0.2, 0.3, 1.5), ("-t", 0.3, 0.15, 0.8))  # fmt: skip


def drawn(rng: np.random.Generator) -> list[str]:
    """The words of a call but for its folder."""

    def number(low: float, high: float) -> str:
        return f"{rng.uniform(low, high):.3f}"

    share = rng.random() < 0.5
    words: list[str] = []
    if share:
        words += ["-tmap", "r/map.mgz"] if rng.random() < 0.25 else ["-thickness"]
        words += ["-pial", "outer"] if rng.random() < 0.2 else []
    most = int(rng.choice([1, 2, 3, 5] if share else [1, 3, 8, 16, 30]))
    words += ["-navgs", str(most), str(rng.integers(0, most + 1))]
    for option, chance, low, high in WEIGHTS:
        words += [option, number(low, high)] if rng.random() < chance else []
    for option, chance, values in (("-a", 0.2, (1, 3)), ("-nbrs", 0.2, (1, 2, 3))):
        words += [option, str(rng.choice(values))] if rng.random() < chance else []
    if share and rng.random() < 0.15:
        words += ["-n", str(rng.choice([2, 3]))]
    words += ["-label", "r/most.label" if share else "r/part.label"] if rng.random() < 0.15 else []
    words += ["-intensity", number(60, 130), "t1.mgz"] if rng.random() < 0.2 else []
    return [*words, "r/lh.white", number(-0.2, 1.2) if share else number(-2, 3), "lh.out"]


def drawn_surface(rng: np.random.Generator) -> dict:
    return {
        "seed": int(rng.integers(1 << 30)), "steps": int(rng.choice([2, 3])), "size": float(rng.choice([0.3, 1.0, 1.0, 3.0])), "folds": float(rng.choice([0.0, 0.05, 0.1])),
        "cap": float(rng.choice([0.93, 2.0, 0.5])), "bent": float(rng.choice([0.0, 0.012, 0.05])),
    }  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head in the folder, and a call on it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    shares(where / "r", make(where / "r", "lh", **drawn_surface(rng)))
    return " ".join(drawn(rng))


#: The time the program takes, its peak memory, a map's address, the second of the run (`--all-info`).
TIMES = ((r"surface expansion took .*", "surface expansion took *"), (r"VmPeak \d+", "VmPeak *"), (r"mri_dtrans [1-9a-f][0-9a-f]*", "mri_dtrans *"), (r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *"))  # fmt: skip


def mask(text: str) -> str:
    for pattern, to in TIMES:
        text = re.sub(pattern, to, text)
    return text


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})
#: What a head's surface folder needs.
FILES = ("white", "pial", "sphere", "thickness")


def official(words: list[str], where: Path, given: list[Path]) -> str:
    """FreeSurfer's answer to sMRIPrep's call, kept by the oracle-output cache: what it printed, its surface in the folder."""
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer", volatile=(r"surface expansion took .*", r"VmPeak \d+"))  # fmt: skip
    done = oracle_cache.run([PROGRAM, *words], env=env, cwd=where, outputs=[where / words[-1]], policy=policy, timeout=7200, runner=SUITE, inputs=given)  # fmt: skip
    if done.returncode != 0:
        raise Outcome(SKIPPED, f"FreeSurfer's program ended with status {done.returncode}")
    return done.stdout_bytes.decode("utf-8", "replace")


def run_head(surf: Path, side: str, checks: CheckList) -> None:
    """sMRIPrep's call on a recorded head: every vertex, every line."""
    words = ["-thickness", f"{side}.white", "0.5", f"{side}.midthickness"]

    def give(where: Path) -> None:
        for name in FILES:
            shutil.copyfile(surf / f"{side}.{name}", where / f"{side}.{name}")

    with folder(give) as at:
        made = at.where / words[-1]
        said = mask(official(words, at.where, [at.where / f"{side}.{name}" for name in FILES]))
        want = nf.read_geometry(made)[0].astype(np.float32)
        made.unlink()
        for mode in ("reproduce", "fix"):
            (code, out, err), _ = larmorx(PROGRAM, words, at.where, {}, mode)
            wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
            if made.is_file():
                got = nf.read_geometry(made)[0].astype(np.float32)
                others = int((got != want).any(1).sum())
                if others:
                    wrong.append(f"{others} of {len(want)} vertices are others, by {np.abs(got - want).max():.3g} mm at most")  # fmt: skip
                made.unlink()
            else:
                wrong.append("no surface")
            wrong += ["other lines"] if mask(out) != said else []
            checks(f"{side}.midthickness, {mode}", not wrong, detail="; ".join(wrong)[:900])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), case.payload[2], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h / "surf" for h in recorded() if not h.parent.parent.name.endswith("-1thread")]
    heads = [h for h in heads if all((h / f"{s}.{n}").is_file() for s in ("lh", "rh") for n in FILES)]  # fmt: skip
    # (a quarter of an hour of FreeSurfer's program each)
    calls = list(zip(heads, ("lh", "rh", "lh"), strict=False))[: 1 if tier == "smoke" else 3]
    what = "sMRIPrep's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"call-{h.parents[2].name}-{side}", "recorded", what, ("recorded", os.fspath(h), side))
        for h, side in calls
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_expand: the clean room",
        tool="larmorx freesurfer mris_expand (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_expand, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("sMRIPrep's call on recorded heads", "every vertex's coordinates and every line identical, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_expand.md` and runs of FreeSurfer's program. Not compared: `-w` (snapshots) and `-v`, with which FreeSurfer's licence check may "
        "print the licence file (`-v` prints its own line here and nothing about the vertex; `-w`'s log, targets and snapshots are from the "
        "specification alone); the calls FreeSurfer never ends (`-t 0`, `-navgs 0 0` with "
        "a share, `-n` with `-a` and a distance, a label of a few vertices with a share); `-tmap random` with a deviation above 0, whose seed is the clock's.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on made surfaces of 258 and 1,026 vertices, seeded surfaces with seeded options, and sMRIPrep's call on recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
