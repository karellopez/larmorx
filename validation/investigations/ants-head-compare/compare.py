# SPDX-License-Identifier: Apache-2.0
"""N4BiasFieldCorrection's, Atropos' and antsAI's calls in fMRIPrep and larmorprepx, run by any program and laid
beside ANTs' own runs (open: it holds nothing of ANTs' source; ANTs is run as a black box). The measures and the limits:
``specs/N4BiasFieldCorrection.md``, ``specs/Atropos.md``, ``specs/antsAI.md``, "How a result is judged".

    python -P compare.py cases [KIND]                the cases, and whether their inputs are there
    python -P compare.py words CASE                  a case's arguments, one line
    python -P compare.py run CASE... --tag TAG [--program 'COMMAND'] [--threads 4] [--seed 50495] [--perturb K] [--again]
    python -P compare.py table CASE... [--candidate TAG...] [--json FILE]

``COMMAND`` is started with the program's own arguments behind it (``larmorx ants N4BiasFieldCorrection``; the default is
ANTs, the oracle's build); ``{threads}`` in it is the thread count, ``{program}`` the program's name. A tag that begins
with ``ants`` is a run of ANTs with the recorded settings: the table makes ANTs' own spread from all of a case's ``ants``
runs and lays every candidate beside it. ``--perturb K``: the image changed by at most half a unit of its last digit
(a floating-point image, a field map's magnitude: a millionth)."""

import argparse
import importlib.util
import itertools
import json
import os
import re
import shlex
import shutil
import subprocess
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "registration_compare", HERE.parent / "ants-registration-compare/compare.py"
)
reg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(reg)
ORACLES, RUNS = reg.ORACLES, reg.RUNS
WORK = Path(os.environ.get("ANTS_HEAD_COMPARE", ORACLES / "inputs/ants-head-compare"))
BRAIN = "anat_fit_wf/brain_extraction_wf"
BOLD = "*/bold_fit_wf/enhance_and_skullstrip_bold_wf"
#: Each kind of call: the program, and its node in fMRIPrep's working folder.
KINDS = {
    "n4-first": ("N4BiasFieldCorrection", f"{BRAIN}/inu_n4/mapflow/_inu_n40"),
    "n4-final": (
        "N4BiasFieldCorrection",
        f"{BRAIN}/atropos_wf/inu_n4_final/mapflow/_inu_n4_final0",
    ),
    "n4-bold": ("N4BiasFieldCorrection", f"{BOLD}/n4_correct"),
    "n4-fmap": (
        "N4BiasFieldCorrection",
        "fmap_preproc_wf/wf_*/magnitude_wf/brainextraction_wf/n4",
    ),
    "atropos": ("Atropos", f"{BRAIN}/atropos_wf/01_atropos"),
    "ai-head": ("antsAI", f"{BRAIN}/init_aff"),
    "ai-bold": ("antsAI", f"{BOLD}/init_aff"),
}
HEADS = dict(reg.HEADS)
CASES = {
    f"{kind}-{head}": (kind, run)
    for kind in KINDS
    for head, run in HEADS.items()
    if kind != "n4-fmap"
}
CASES |= {
    "n4-fmap-ds005454": ("n4-fmap", "ds005454-sub-16"),
    "n4-fmap-ds002422": ("n4-fmap", "ds002422-sub-02"),
}


def words_of(case: str) -> list[str]:
    """The recorded arguments, their files where they lie on this machine, the outputs with fixed names."""
    kind, run = CASES[case]
    root = reg.folder_of(run)
    nodes = sorted(root.glob(f"work/fmriprep_*_wf/sub_*_wf/{KINDS[kind][1]}/command.txt"))
    if not nodes:
        raise FileNotFoundError(f"{case}: no recorded node")
    made = ORACLES / "inputs/fmriprep-registration" / root.name

    def host(m: re.Match[str]) -> str:
        path = m.group(0)
        for inside, outside in (
            ("/work/", root / "work"),
            ("/out/", root / "out"),
            ("/templateflow/", ORACLES / "templateflow"),
        ):
            if path.startswith(inside):
                there = outside / path[len(inside) :]
                return str(there if there.exists() else made / there.name)
        return path

    text = re.sub(r"(?<![\w/])/[^\s,\]]+", host, nodes[0].read_text("utf-8"))
    text = re.sub(r"\[\s+", "[", re.sub(r"\s+\]", "]", re.sub(r",\s+", ",", text)))
    words = shlex.split(text)[1:]
    out = {
        "n4": "[corrected.nii.gz,bias.nii.gz]",
        "at": "[labels.nii.gz,posterior_%02d.nii.gz]",
        "ai": "start.mat",
    }[kind[:2]]
    at = next(i for i, w in enumerate(words) if w in ("--output", "-o"))
    words[at + 1] = out
    return words if any(w in ("-v", "--verbose") for w in words) else [*words, "-v", "1"]


def image_of(case: str, words: list[str]) -> str:
    """The image the call corrects, labels or lays on the template."""
    if CASES[case][0].startswith("ai"):
        return words[words.index("-m") + 1].split(",")[1]
    option = "--intensity-image" if CASES[case][0] == "atropos" else "--input-image"
    return words[words.index(option) + 1]


def perturbed(source: Path, seed: int, out: Path, whole: bool) -> Path:
    """The image with noise where it is not 0: at most half a unit of a whole number's last digit (``whole``), a
    millionth of a floating-point value."""
    import nibabel as nb

    image = nb.load(source)
    if whole and image.get_data_dtype().kind in "iu":
        return reg.perturbed(source, seed, out)
    data = np.asarray(image.dataobj, np.float32)
    noise = np.random.default_rng(seed).random(data.shape, np.float32) - 0.5
    nb.save(nb.Nifti1Image(data * (1 + 2e-6 * noise), image.affine, image.header), out)
    return out


def positive_only(words: list[str], image: str, out: Path) -> list[str]:
    """N4's call with a mask of the voxels above 0, no rescaling: ANTs then fits what larmorx fits by default (a voxel
    of 0 has no logarithm: the register's ANTS-40), and its result can be a yardstick."""
    import nibabel as nb

    i = nb.load(image)
    mask = (np.asarray(i.dataobj, np.float32) > 0).astype(np.uint8)
    header = i.header.copy()
    header.set_data_dtype(np.uint8)
    header.set_slope_inter(1, 0)
    nb.save(nb.Nifti1Image(mask, i.affine, header), out)
    return [w for w in words if w != "-r"] + ["-x", out.name, "-r", "0"]


def elsewhere(words: list[str], k: int, folder: Path) -> tuple[list[str], list[Path]]:
    """The call with its images turned by ``k`` thousandths of a radian in the header alone: N4 does not look at
    directions, but ANTs' rounding does (``specs/N4BiasFieldCorrection.md``, 4.1)."""
    import nibabel as nb

    made = []
    for option in ("--input-image", "--weight-image", "-x"):
        if option in words:
            at = words.index(option) + 1
            image = nb.load(folder / words[at])
            affine = image.affine.copy()
            a = k * 1e-3
            turn = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])
            affine[:3, :3] = turn @ affine[:3, :3]
            header = image.header.copy()
            header.set_sform(affine, 1)
            header.set_qform(affine, 1)
            made.append(folder / f"turned{at}.nii")
            nb.save(nb.Nifti1Image(np.asanyarray(image.dataobj), None, header), made[-1])
            words = [*words[:at], made[-1].name, *words[at + 1 :]]
    return words, made


def run(case: str, a: argparse.Namespace) -> None:
    folder = WORK / case / a.tag
    if (folder / "run.json").exists() and not a.again:
        print(f"{case} {a.tag}: there already", flush=True)
        return
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    words = words_of(case)
    named = [p for w in words for p in re.findall(r"/[^,\[\]]+", w)]
    if gone := [p for p in named if not Path(p).exists()]:
        raise SystemExit(f"{case}: not there: {gone}")
    if CASES[case][0].startswith("n4") and not a.as_recorded:
        words = positive_only(words, image_of(case, words), folder / "positive.nii.gz")
    if a.perturb is not None:
        old = image_of(case, words)
        # a magnitude's background is 1, 2, 3: half a unit there is no small change
        whole = CASES[case][0] != "n4-fmap"
        new = str(perturbed(Path(old), a.perturb, folder / "perturbed.nii", whole))
        words = [w.replace(old, new) for w in words]
    for edit in a.edit:
        old, new = edit.split("=>")
        text, old = "\0".join(words), old.replace(" ", "\0")
        if old not in text:
            raise SystemExit(f"{case}: no {edit!r} in its words")
        words = text.replace(old, new.replace(" ", "\0")).split("\0")
    made: list[Path] = []
    if a.turn:
        words, made = elsewhere(words, a.turn, folder)
    name = KINDS[CASES[case][0]][0]
    program = a.program or str(ORACLES / "ants-2.6.5/bin/{program}")
    program = program.replace("{threads}", str(a.threads)).replace("{program}", name)
    env = {k: v for k, v in os.environ.items() if k != "LD_PRELOAD"}
    env |= {"ANTS_RANDOM_SEED": str(a.seed), "NSLOTS": str(a.threads)}
    env |= {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(a.threads)}
    load, start = os.getloadavg()[0], time.perf_counter()
    with open(folder / "log.txt", "w", encoding="utf-8") as log:
        p = subprocess.Popen(
            [*shlex.split(program), *words], cwd=folder, env=env, stdout=log, stderr=log
        )
        _, status, used = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    seconds = time.perf_counter() - start
    for path in (folder / "perturbed.nii", *made):
        path.unlink(missing_ok=True)
    facts = {
        "case": case,
        "tag": a.tag,
        "program": program.replace(str(reg.WORKSPACE), "<workspace>"),
        "threads": a.threads,
        "seed": a.seed,
        "perturb": a.perturb,
        "edits": a.edit,
        "turned": a.turn,
        "status": p.returncode,
        "seconds": round(seconds, 2),
        "peak_mib": round(used.ru_maxrss / 1024),
        "load_before": round(load, 1),
    }
    (folder / "run.json").write_text(json.dumps(facts, indent=1), "utf-8")
    print(
        f"{case} {a.tag}: status {p.returncode}, {seconds:.1f} s at {a.threads} threads, "
        f"{facts['peak_mib']} MiB, load {load:.1f}",
        flush=True,
    )


# ------------------------------------------------------------------------------------------------
# The measures of a pair of results, and of one


def load(path: Path) -> np.ndarray:
    import nibabel as nb

    return np.asarray(nb.load(path).dataobj, np.float32).squeeze()


_regions: dict[str, tuple[np.ndarray, np.ndarray]] = {}


def regions(case: str) -> tuple[np.ndarray, np.ndarray]:
    """Where a bias field matters (the head's bright voxels) and where the image should be even (white matter; for
    the functional images and magnitudes the brightest half of the head)."""
    if case not in _regions:
        kind, run = CASES[case]
        image = load(Path(image_of(case, words_of(case))))
        head = image > 0.2 * np.percentile(image[image > 0], 98)
        even = image > np.median(image[head])
        if kind in ("n4-first", "n4-final"):
            white = load(reg.derivative(run, "anat/*_label-WM_probseg.nii.gz"))
            if white.shape == image.shape:
                even = white > 0.9
        _regions[case] = head, even
    return _regions[case]


def pair(case: str, a: Path, b: Path) -> dict[str, float]:
    kind = CASES[case][0]
    if kind.startswith("n4"):
        head, _ = regions(case)
        d = np.log(load(a / "bias.nii.gz")[head]) - np.log(load(b / "bias.nii.gz")[head])
        scale = float(np.median(d))
        d -= scale
        return {
            "scale_%": 100 * abs(np.expm1(scale)),
            "shape_sd_%": 100 * float(d.std()),
            "shape_99_%": 100 * float(np.percentile(np.abs(d), 99)),
        }
    if kind == "atropos":
        x, y = (load(p / "labels.nii.gz").astype(np.int16) for p in (a, b))
        facts = {"labels_differ": int((x != y).sum())}
        for k, name in enumerate(("CSF", "GM", "WM"), 1):
            facts[f"dice_{name}"] = float(
                2 * ((x == k) & (y == k)).sum() / ((x == k).sum() + (y == k).sum())
            )
        inside = x > 0
        d = [
            np.abs(load(a / f"posterior_{k:02d}.nii.gz") - load(b / f"posterior_{k:02d}.nii.gz"))
            for k in (1, 2, 3)
        ]
        facts["posterior_mean"] = float(np.mean([v[inside].mean() for v in d]))
        facts["posterior_max"] = float(max(v.max() for v in d))
        return facts
    points = _points(case)
    sent = [reg.send(points, [p / "start.mat"], [True]) for p in (a, b)]
    landed = [reg.send(points, [p / "landed0GenericAffine.mat"], [True]) for p in (a, b)]
    out = {}
    for name, (p, q) in (("start_mm", sent), ("landed_mm", landed)):
        d = np.sqrt(((p - q) ** 2).sum(1))
        out |= {name: float(d.mean()), f"{name}_95": float(np.percentile(d, 95))}
    return out


def _points(case: str) -> np.ndarray:
    kind, run = CASES[case]
    where = (
        "anat/*_desc-brain_mask.nii.gz" if kind == "ai-head" else "func/*_desc-brain_mask.nii.gz"
    )
    return reg.points_of(reg.derivative(run, where))


def one(case: str, folder: Path) -> dict[str, float]:
    """How good a result is by itself (kept in ``fit.json``)."""
    kept = folder / "fit.json"
    if kept.exists():
        return json.loads(kept.read_text("utf-8"))
    kind = CASES[case][0]
    facts: dict[str, float] = {}
    if kind.startswith("n4"):
        _, even = regions(case)
        v = load(folder / "corrected.nii.gz")[even]
        q = np.percentile(v, (25, 50, 75))
        facts = {"evenness_%": 100 * float((q[2] - q[0]) / q[1] / 1.349)}
    elif kind.startswith("ai"):
        facts = land(case, folder)
    kept.write_text(json.dumps(facts), "utf-8")
    return facts


def land(case: str, folder: Path) -> dict[str, float]:
    """What a start is worth: the call's metric on every voxel at the start (ANTs' own antsRegistration, its first
    iteration's line), and where an affine registration from there ends (100 iterations on every voxel, ANTs')."""
    words = words_of(case)
    metric = words[words.index("-m") + 1]
    fixed, moving, bins = metric[metric.index("[") + 1 : -1].split(",")[:3]
    call = ["-d", "3", "-r", "[start.mat,0]", "-o", "landed", "-v", "1", "-t", "Affine[0.1]"]
    call += ["-m", f"Mattes[{fixed},{moving},1,{bins},None,1]", "-c", "[100,1e-7,10]"]
    call += ["-f", "1", "-s", "0vox"]
    if "-x" in words:
        call += ["-x", f"[{words[words.index('-x') + 1]},NULL]"]
    env = {
        **os.environ,
        "ANTS_RANDOM_SEED": "1",
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": os.environ.get("LANDING_THREADS", "8"),
    }
    program = str(ORACLES / "ants-2.6.5/bin/antsRegistration")
    p = subprocess.run(
        [program, *call], cwd=folder, env=env, capture_output=True, text=True, check=False
    )
    found = re.findall(r"DIAGNOSTIC, *\d+, *(\S+),", p.stdout)
    if not found:
        raise RuntimeError(f"{case}: no metric value: {p.stderr[-300:]}")
    return {
        "metric_at_the_start": float(found[0]),
        "metric_landed": min(map(float, found)),
    }


def table(cases: list[str], a: argparse.Namespace) -> None:
    everything = {}
    for case in cases:
        root = WORK / case
        done = sorted(p.parent for p in root.glob("*/run.json"))
        done = [p for p in done if json.loads((p / "run.json").read_text("utf-8"))["status"] == 0]
        ours = [p for p in done if p.name.startswith("ants")]
        rows = {}
        fits = {p.name: one(case, p) for p in ours}
        pairs = [pair(case, x, y) for x, y in itertools.combinations(ours, 2)]
        print(f"\n{case}: ANTs' runs: {' '.join(p.name for p in ours)}")
        if pairs:
            for key in pairs[0]:
                v = [p[key] for p in pairs]
                rows[key] = [min(v), float(np.mean(v)), max(v)]
                print(f"  {key:22} {min(v):11.5g} {np.mean(v):11.5g} {max(v):11.5g}")
        for key in next(iter(fits.values()), {}):
            v = [f[key] for f in fits.values()]
            rows[key] = [min(v), max(v)]
            print(f"  {key:22} {min(v):11.6g} to {max(v):.6g}")
        turned = [p for p in done if p.name.startswith("turned")]
        for tag in a.candidate or []:
            folder = root / tag
            alone = one(case, folder)
            got = [pair(case, folder, x) for x in ours]
            if turned:  # which voxels ANTs takes is chance here: the nearest run counts
                near = min([*ours, *turned], key=lambda x: pair(case, folder, x)["shape_sd_%"])
                facts = pair(case, folder, near)
                print(
                    f"  {tag}, nearest run {near.name}: "
                    + ", ".join(f"{k} {v:.5g}" for k, v in facts.items())
                )
            mine = {k: float(np.mean([g[k] for g in got])) for k in got[0]} | alone
            rows[tag] = mine
            print(f"  {tag}: " + ", ".join(f"{k} {v:.5g}" for k, v in mine.items()))
        everything[case] = rows
    if a.json:
        Path(a.json).write_text(json.dumps(everything, indent=1), "utf-8")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("what", choices=("cases", "words", "run", "table"))
    p.add_argument("case", nargs="*")
    p.add_argument("--tag")
    p.add_argument("--program")
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--seed", type=int, default=50495)
    p.add_argument("--perturb", type=int)
    p.add_argument("--edit", action="append", default=[])
    p.add_argument(
        "--turn", type=int, default=0, help="N4: the images turned a little in their headers"
    )
    p.add_argument("--again", action="store_true")
    p.add_argument(
        "--as-recorded", action="store_true", help="N4: without the mask of the voxels above 0"
    )
    p.add_argument("--candidate", nargs="*")
    p.add_argument("--json")
    a = p.parse_args()
    named = [c for c in CASES if not a.case or any(c == x or c.startswith(x + "-") for x in a.case)]
    if a.what == "cases":
        for case in named:
            words = words_of(case)
            files = [q for w in words for q in re.findall(r"/[^,\[\]]+", w)]
            gone = [q for q in files if not Path(q).exists()]
            print(case, "ready" if not gone else f"not there: {gone}")
    elif a.what == "words":
        for case in named:
            print(KINDS[CASES[case][0]][0], shlex.join(words_of(case)))
    elif a.what == "run":
        for case in named:
            run(case, a)
    else:
        table(named, a)


if __name__ == "__main__":
    main()
