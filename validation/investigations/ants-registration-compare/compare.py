# SPDX-License-Identifier: Apache-2.0
"""antsRegistration's calls in fMRIPrep and larmorprepx, run by any program and compared (open: it holds nothing
of ANTs' source; ANTs is run as a black box). The measures and the limits: ``specs/antsRegistration.md``, section 7.

    python -P compare.py cases                       the cases, and whether their inputs are there
    python -P compare.py words CASE                  a case's arguments, one line
    python -P compare.py run CASE... --tag TAG [--program 'COMMAND'] [--threads 4] [--seed 50495] [--perturb K]
                             [--edit 'OLD=>NEW'] ...
    python -P compare.py judge CASE... --candidate TAG...      the table, then the rule's verdict
    python -P compare.py table CASE... [--candidate TAG...] [--pairs] [--json FILE]

``COMMAND`` is started with antsRegistration's own arguments behind it (``larmorx ants antsRegistration``; the default
is ANTs, the oracle's build), ``{threads}`` in it is the thread count, which it also gets as
``ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS``, with the seed as ``ANTS_RANDOM_SEED``. A tag that begins with ``ants`` is a
run of ANTs with the recorded settings: the table makes ANTs' own spread from all of a case's ``ants`` runs and lays every candidate beside it.
``--perturb K``: the moving image changed by at most half a unit of its last stored digit (K: the draw's seed).
``--edit``: a text of the case's words (``words``) replaced, to see what a setting does.
"""

import argparse
import itertools
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", Path(__file__).resolve().parents[7]))
ORACLES = Path(os.environ.get("LARMORX_ORACLES", WORKSPACE / "oracles"))
RUNS = ORACLES / "fmriprep-25.2.6"
WORK = Path(
    os.environ.get("ANTS_REGISTRATION_COMPARE", ORACLES / "inputs/ants-registration-compare")
)
TEMPLATE = ORACLES / "templateflow/tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-01"
#: The heads: an adult, a child of 3.5 years, large ventricles at 1.5 T, a stroke (its lesion left out by a mask).
HEADS = {
    "ds000005": "ds000005-sub-01",
    "ds000228": "ds000228-sub-pixar008",
    "ds002422": "ds002422-sub-02",
    "ds004884": "ds004884-sub-M2079",
}
#: The node of each kind of call in fMRIPrep's working folder.
NODES = {
    "norm": "anat_fit_wf/register_template_wf/_template_MNI152NLin2009cAsym/registration",
    "brain": "anat_fit_wf/brain_extraction_wf/norm",
    "bold": "bold_fit_wf/enhance_and_skullstrip_bold_wf/norm",
    "fmap": "bold_fit_wf/fmapreg_wf/coregister",
    "epi": "syn_preprocessing_*/epi2anat",
    "sdc": "fmap_preproc_wf/wf_auto_00000/syn",
}
CASES = {f"{kind}-{head}": (kind, run) for kind in ("norm", "brain") for head, run in HEADS.items()}
CASES |= {
    "bold-ds005454": ("bold", "ds005454-sub-16"),
    "bold-ds000228": ("bold", "ds000228-sub-pixar008"),
    "fmap-ds005454": ("fmap", "ds005454-sub-16"),
    "epi-ds000228": ("epi", "ds000228-sub-pixar008-noreconall-syn"),
    "sdc-ds000228": ("sdc", "ds000228-sub-pixar008-noreconall-syn"),
}


def folder_of(run: str) -> Path:
    return RUNS / (run if (RUNS / run).is_dir() else f"{run}-noreconall")


def derivative(run: str, pattern: str) -> Path:
    found = [p for p in sorted((folder_of(run) / "out").glob(f"sub-*/**/{pattern}"))]
    found = [p for p in found if "space-" not in p.name or "space-" in pattern]
    if not found:
        raise FileNotFoundError(f"{run}: no {pattern}")
    return found[0]


def words_of(case: str) -> list[str]:
    """The recorded arguments, their files where they lie on this machine; ``-v 1`` added (it changes no result:
    the log then holds every iteration)."""
    kind, run = CASES[case]
    root = folder_of(run)
    deep = "" if kind in ("norm", "brain", "epi", "sdc") else "*/"
    nodes = sorted(root.glob(f"work/fmriprep_*_wf/sub_*_wf/{deep}{NODES[kind]}/command.txt"))
    if not nodes:
        raise FileNotFoundError(f"{case}: no recorded node")
    text = nodes[0].read_text("utf-8")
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

    words = shlex.split(re.sub(r"(?<![\w/])/[^\s,\]]+", host, text))[1:]
    at = words.index("--transform")
    # one word per option value, as a program receives them from nipype's shell line
    return [w for w in words[:at] if w != "-v"] + words[at:] + ([] if "-v" in words else ["-v"])


def missing(words: list[str]) -> list[str]:
    return [w for w in words if w.startswith("/") and not Path(w.rstrip(",")).exists()]


def moving_of(words: list[str]) -> str:
    at = words.index("--metric")
    return words[at + 3].rstrip(",")


def perturbed(source: Path, seed: int, out: Path) -> Path:
    """The image with noise of at most half a unit of its last stored digit where it is not 0."""
    import nibabel as nb

    image = nb.load(source)
    kind = image.get_data_dtype()
    data = np.asarray(image.dataobj, dtype=np.float32)
    rng = np.random.default_rng(seed)
    slope = image.header.get_slope_inter()[0] or 1.0
    unit = np.float32(slope) if kind.kind in "iu" else np.spacing(np.abs(data))
    data += (
        np.where(data != 0, rng.random(data.shape, np.float32) - 0.5, 0).astype(np.float32) * unit
    )
    header = image.header.copy()
    header.set_data_dtype(np.float32)
    header.set_slope_inter(1, 0)
    nb.save(nb.Nifti1Image(data, image.affine, header), out)
    return out


def run(case: str, a: argparse.Namespace) -> None:
    folder = WORK / case / a.tag
    if (folder / "run.json").exists() and not a.again:
        print(f"{case} {a.tag}: there already", flush=True)
        return
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    words = words_of(case)
    if gone := missing(words):
        raise SystemExit(f"{case}: not there: {gone}")
    if a.perturb is not None:
        old = moving_of(words)
        new = str(perturbed(Path(old), a.perturb, folder / "moving_perturbed.nii"))
        words = [w.replace(old, new) for w in words]
    for edit in a.edit:
        old, new = edit.split("=>")
        text = "\0".join(words)
        parts = old.replace(" ", "\0"), new.replace(" ", "\0")
        if parts[0] not in text:
            raise SystemExit(f"{case}: no {old!r} in its words")
        words = text.replace(*parts).split("\0")
    program = a.program.replace("{threads}", str(a.threads))
    env = {**os.environ, "ANTS_RANDOM_SEED": str(a.seed)}
    env |= {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(a.threads), "NSLOTS": str(a.threads)}
    for v in ("LD_PRELOAD",):
        env.pop(v, None)
    if a.preload:
        env["LD_PRELOAD"] = a.preload
    load, start = os.getloadavg()[0], time.perf_counter()
    with open(folder / "log.txt", "w", encoding="utf-8") as log:
        p = subprocess.Popen(
            [*shlex.split(program), *words], cwd=folder, env=env, stdout=log, stderr=log
        )
        _, status, used = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    seconds = time.perf_counter() - start
    (folder / "moving_perturbed.nii").unlink(missing_ok=True)
    facts = {
        "case": case,
        "tag": a.tag,
        "program": program.replace(str(WORKSPACE), "<workspace>"),
        "threads": a.threads,
        "seed": a.seed,
        "perturb": a.perturb,
        "edits": a.edit,
        "status": p.returncode,
        "seconds": round(seconds, 2),
        "cpu_seconds": round(used.ru_utime + used.ru_stime, 1),
        "peak_mib": round(used.ru_maxrss / 1024),
        "load_before": round(load, 1),
    }
    (folder / "run.json").write_text(json.dumps(facts, indent=1), "utf-8")
    print(
        f"{case} {a.tag}: status {p.returncode}, {seconds:.0f} s at {a.threads} threads, "
        f"{facts['peak_mib']} MiB, load {load:.1f}",
        flush=True,
    )


# ------------------------------------------------------------------------------------------------
# The measures


def outputs(case: str, folder: Path) -> tuple[list[Path], list[bool], list[Path], list[bool]]:
    """The way from the fixed image's points to the moving image's (``antsApplyTransforms``' list), and back."""
    kind = CASES[case][0]
    if kind == "norm":
        a, b = (folder / f"ants_t1_to_mni{x}Composite.h5" for x in ("", "Inverse"))
        return [a], [False], [b], [False]
    if kind == "brain":
        affine = folder / "anat_to_template0GenericAffine.mat"
        fields = [folder / f"anat_to_template1{x}Warp.nii.gz" for x in ("", "Inverse")]
        return [fields[0], affine], [False, False], [affine, fields[1]], [True, False]
    if kind == "sdc":
        fields = [folder / f"fmap_syn0{x}Warp.nii.gz" for x in ("", "Inverse")]
        return [fields[0]], [False], [fields[1]], [False]
    affine = folder / "transform0GenericAffine.mat"
    return [affine], [False], [affine], [True]


def brain_of(case: str) -> tuple[Path, Path | None]:
    """The brain in the moving image's space, and in the fixed image's (where the recordings hold one)."""
    kind, run = CASES[case]
    if kind in ("norm", "brain"):
        moving = derivative(run, "anat/*_desc-brain_mask.nii.gz")
        return moving, Path(f"{TEMPLATE}_desc-brain_mask.nii.gz") if kind == "norm" else None
    return derivative(run, "func/*_desc-brain_mask.nii.gz"), None


def points_of(mask: Path, step: float = 3.0) -> np.ndarray:
    import nibabel as nb

    image = nb.load(mask)
    data = np.asarray(image.dataobj)
    every = np.maximum(np.rint(step / np.sqrt((image.affine[:3, :3] ** 2).sum(0))).astype(int), 1)
    ijk = np.stack(np.nonzero(data[:: every[0], :: every[1], :: every[2]]), axis=1) * every
    return ijk @ image.affine[:3, :3].T + image.affine[:3, 3]


def send(points: np.ndarray, files: list[Path], invert: list[bool]) -> np.ndarray:
    from larmorx import ants

    return ants.apply_transforms_to_points(
        points, [str(f) for f in files], invert=invert, coordinates="ras"
    )


def summary(d: np.ndarray) -> list[float]:
    return [float(d.mean()), float(np.percentile(d, 95)), float(d.max())]


def folds(case: str, folder: Path) -> dict[str, float]:
    """The forward field's Jacobian determinant (central differences) over the voxels where it moves anything."""
    from larmorx.transforms import itk

    kind = CASES[case][0]
    if kind not in ("norm", "brain", "sdc"):
        return {}
    if kind == "norm":
        way = itk.read(folder / "ants_t1_to_mniComposite.h5")
        t = next(x for x in way if "Displacement" in x.name)
        fixed = np.asarray(t.fixed_parameters)
        size, spacing = fixed[:3].astype(int), fixed[6:9]
        direction = fixed[9:].reshape(3, 3)
        field = np.asarray(t.parameters, np.float32).reshape(*size[::-1], 3).transpose(2, 1, 0, 3)
    else:
        import nibabel as nb

        image = nb.load(outputs(case, folder)[0][0])
        field = np.asarray(image.dataobj, np.float32).reshape(*image.shape[:3], 3)
        spacing = np.sqrt((image.affine[:3, :3] ** 2).sum(0))
        # NIfTI's axes are RAS, the vectors are ITK's (LPS)
        direction = np.diag([-1.0, -1.0, 1.0]) @ (image.affine[:3, :3] / spacing)
    j = np.empty((*(n - 2 for n in field.shape[:3]), 3, 3), np.float32)
    for axis in range(3):
        cut = [slice(1, -1)] * 3
        up, down = list(cut), list(cut)
        up[axis], down[axis] = slice(2, None), slice(None, -2)
        j[..., axis] = (field[tuple(up)] - field[tuple(down)]) / (2 * spacing[axis])
    det = np.linalg.det(
        j @ np.linalg.inv(direction).astype(np.float32) + np.eye(3, dtype=np.float32)
    )
    moved = np.abs(field[1:-1, 1:-1, 1:-1]).max(-1) > 1e-3
    return {
        "folded_voxels": int((det[moved] <= 0).sum()),
        "jacobian_min": float(det[moved].min()),
        "jacobian_max": float(det[moved].max()),
        "jacobian_sd_log": float(np.log(np.maximum(det[moved], 1e-3)).std()),
    }


def local_correlation(x: np.ndarray, y: np.ndarray, inside: np.ndarray, box: int = 9) -> float:
    from scipy.ndimage import uniform_filter

    a, b = uniform_filter(x, box), uniform_filter(y, box)
    xy = uniform_filter(x * y, box) - a * b
    xx, yy = uniform_filter(x * x, box) - a * a, uniform_filter(y * y, box) - b * b
    varies = inside & (xx > 1e-3 * xx.max()) & (yy > 1e-3 * yy.max())
    return float((xy[varies] ** 2 / (xx[varies] * yy[varies])).mean())


def template(name: str) -> Path:
    """A file of the template at 2 mm (the test-data catalog's)."""
    import larmorx_testdata as td

    space = "tpl-MNI152NLin2009cAsym"
    return Path(td.get(f"templateflow/{space}/{space}_res-02_{name}.nii.gz"))


def laid(case: str, folder: Path) -> tuple[dict[str, float], dict[str, np.ndarray]]:
    """What a normalisation does to the head: fMRIPrep's own T1w and tissues laid on the template at 2 mm."""
    from larmorx import ants
    from larmorx.pipelines.larmorprepx._images import read

    kind, run = CASES[case]
    if kind != "norm":
        return {}, {}
    files, invert, _, _ = outputs(case, folder)
    head = template("T1w")
    inside = np.asarray(read(template("desc-brain_mask")).data) > 0

    def lay(path: Path) -> np.ndarray:
        got = ants.apply_transforms(path, head, [str(f) for f in files], invert=invert, n_threads=4)
        return np.asarray(got.data, np.float32)

    tissues, facts = {}, {}
    for name in ("GM", "WM", "CSF"):
        mine = lay(derivative(run, f"anat/*_label-{name}_probseg.nii.gz")) > 0.5
        theirs = np.asarray(read(template(f"label-{name}_probseg")).data) > 0.5
        tissues[name] = np.packbits(mine)
        facts[f"dice_template_{name}"] = float(
            2 * (mine & theirs).sum() / (mine.sum() + theirs.sum())
        )
    t1w = lay(derivative(run, "anat/*_desc-preproc_T1w.nii.gz"))
    theirs = np.asarray(read(head).data, np.float32)
    brain = lay(derivative(run, "anat/*_desc-brain_mask.nii.gz")) > 0.5
    facts["dice_template_brain"] = float(2 * (brain & inside).sum() / (brain.sum() + inside.sum()))
    facts["local_correlation"] = local_correlation(t1w * brain, theirs * inside, inside)
    return facts, tissues


def carried_mask(case: str, folder: Path) -> tuple[dict[str, float], dict[str, np.ndarray]]:
    """What the brain extraction's and the BOLD mask's calls are for: the template's brain laid on the moving image."""
    from larmorx import ants
    from larmorx.pipelines.larmorprepx._images import read

    kind = CASES[case][0]
    if kind not in ("brain", "bold"):
        return {}, {}
    source = Path(f"{TEMPLATE}_label-brain_probseg.nii.gz")
    if kind == "brain":
        source = (
            ORACLES
            / "templateflow/tpl-OASIS30ANTs/tpl-OASIS30ANTs_res-01_label-brain_probseg.nii.gz"
        )
    _, _, files, invert = outputs(case, folder)
    final = brain_of(case)[0]
    got = ants.apply_transforms(source, final, [str(f) for f in files], invert=invert, n_threads=4)
    mine, theirs = np.asarray(got.data) > 0.5, np.asarray(read(final).data) > 0
    dice = float(2 * (mine & theirs).sum() / (mine.sum() + theirs.sum()))
    return {"dice_final_mask": dice}, {"mask": np.packbits(mine)}


def dense_metric(case: str, folder: Path) -> dict[str, float]:
    """How well a linear call's result fits: the call's own last metric on every voxel of its last grid (ANTs' own
    program started at the result and stopped after one iteration, whose line gives the value it started from)."""
    if CASES[case][0] in ("norm", "brain", "sdc"):
        return {}
    words = words_of(case)
    last = len(words) - 1 - words[::-1].index("--transform")
    tail = [w for w in words[last:] if w != "-v"]
    at = tail.index("--metric")
    names = [
        w.rstrip(",") for w in tail[at + 1 : at + 6]
    ]  # Mattes[ fixed, moving, weight, bins, ...
    at = tail.index("--convergence")
    levels = tail[at + 2].rstrip(",").count("x") + 1
    start = str(outputs(case, folder)[0][0])
    call = ["-d", "3", "-r", f"[{start},0]", "-o", str(folder / "fit"), "-v", "-t", "Rigid[0.1]"]
    call += ["-m", f"{names[0]}{names[1]},{names[2]},1,{names[4]},None,1]"]
    call += ["-c", "[1,1e-9,10]", "-u", "1"]
    for option in ("--smoothing-sigmas", "--shrink-factors"):
        value = tail[tail.index(option) + 1]
        unit = re.sub(r"[\d.x]", "", value.replace("vox", "")) if "mm" in value else ""
        unit = unit or ("vox" if "vox" in value else "")
        value = value.removesuffix("mm").removesuffix("vox").split("x")[levels - 1]
        call += [option, value + unit]
    for option in ("--masks", "--winsorize-image-intensities"):
        if option in tail:
            at = tail.index(option)
            call += [option, "".join(tail[at + 1 : at + 5])]
    env = {**os.environ, "ANTS_RANDOM_SEED": "1", "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "4"}
    ants = str(ORACLES / "ants-2.6.5/bin/antsRegistration")
    p = subprocess.run(
        [ants, *call], cwd=folder, env=env, capture_output=True, text=True, check=False
    )
    found = re.search(r"DIAGNOSTIC, *1, *(\S+),", p.stdout)
    for made in folder.glob("fit*"):
        made.unlink()
    if not found:
        raise RuntimeError(f"{case}: no metric value: {p.stderr[-300:]}")
    return {"metric_on_every_voxel": float(found[1])}


def measured(case: str, folder: Path) -> dict:
    """The run's own measures, kept beside it (the points' places as numbers)."""
    kept, places = folder / "measures.json", folder / "points.npz"
    if (
        kept.exists()
        and places.exists()
        and places.stat().st_mtime > (folder / "run.json").stat().st_mtime
    ):
        return json.loads(kept.read_text("utf-8"))
    forward, fi, back, bi = outputs(case, folder)
    moving, fixed = brain_of(case)
    points = points_of(moving)
    there = send(points, back, bi)
    again = send(there, forward, fi)
    save = {"back": there}
    facts = {
        "points": len(points),
        "round_trip_mm": summary(np.linalg.norm(again - points, axis=1)),
    }
    if fixed is not None:
        save["forward"] = send(points_of(fixed), forward, fi)
    facts |= folds(case, folder)
    facts |= dense_metric(case, folder)
    tissues = {}
    for what in (laid, carried_mask):
        more, maps = what(case, folder)
        facts |= more
        tissues |= maps
    np.savez(places, **save, **{f"tissue_{k}": v for k, v in tissues.items()})
    kept.write_text(json.dumps(facts, indent=1), "utf-8")
    return facts


def apart(x: Path, y: Path) -> dict:
    a, b = np.load(x / "points.npz"), np.load(y / "points.npz")
    out = {"back_mm": summary(np.linalg.norm(a["back"] - b["back"], axis=1))}
    if "forward" in a:
        out["forward_mm"] = summary(np.linalg.norm(a["forward"] - b["forward"], axis=1))
    count = np.array([bin(i).count("1") for i in range(256)])
    for name in ("GM", "WM", "CSF", "mask"):
        if (k := f"tissue_{name}") in a:
            p, q = a[k], b[k]
            out[f"dice_{name}"] = float(2 * count[p & q].sum() / (count[p].sum() + count[q].sum()))
    return out


def spread(rows: list[dict]) -> dict[str, list[float]]:
    """Of the pairs' means, 95th percentiles and overlaps: the smallest, the average and the largest."""
    out = {}
    for name in rows[0]:
        first = [r[name] for r in rows]
        parts = {name: first}
        if isinstance(first[0], list):
            parts = {f"{name} mean": [v[0] for v in first], f"{name} 95 %": [v[1] for v in first]}
        out |= {k: [min(v), float(np.mean(v)), max(v)] for k, v in parts.items()}
    return out


def table(case: str, candidates: list[str], every: bool = False) -> dict:
    base = WORK / case
    done = [p for p in sorted(base.glob("*")) if (p / "run.json").exists()]
    done = [p for p in done if json.loads((p / "run.json").read_text("utf-8"))["status"] == 0]
    ants_runs = [p for p in done if p.name.startswith("ants")]
    others = [p for p in done if p.name in candidates]
    facts = {p.name: measured(case, p) for p in ants_runs + others}
    print(f"\n### {case}\n")
    one = (
        [k for k in next(iter(facts.values())) if k not in ("points", "round_trip_mm")]
        if facts
        else []
    )
    print("| " + " | ".join(["Run", "s", "threads", "MiB", "round trip mm", *one]) + " |")
    print("|---|---:|---:|---:|---:|" + "---:|" * len(one))
    for p in ants_runs + others:
        r, f = json.loads((p / "run.json").read_text("utf-8")), facts[p.name]
        cells = [f"{f[k]:.4f}" if isinstance(f[k], float) else str(f[k]) for k in one]
        trip = f"{f['round_trip_mm'][0]:.3f}, {f['round_trip_mm'][1]:.3f}"
        first = [p.name, f"{r['seconds']:.0f}", str(r["threads"]), str(r["peak_mib"]), trip]
        print("| " + " | ".join(first + cells) + " |")
    pairs = {f"{x.name} : {y.name}": apart(x, y) for x, y in itertools.combinations(ants_runs, 2)}
    groups = {"ANTs among itself": list(pairs.values())} if pairs else {}
    for y in others:
        rows = {f"{y.name} : {x.name}": apart(x, y) for x in ants_runs}
        groups[f"{y.name} from ANTs' runs"] = list(rows.values())
        pairs |= rows
    band = {name: spread(rows) for name, rows in groups.items() if rows}
    if band:
        columns = list(next(iter(band.values())))
        print(
            f"\n| Apart ({len(ants_runs)} runs of ANTs): least, average, most | "
            + " | ".join(columns)
            + " |"
        )
        print("|---|" + "---:|" * len(columns))
        for name, row in band.items():
            print(
                f"| {name} | "
                + " | ".join(", ".join(f"{v:.3f}" for v in row[c]) for c in columns)
                + " |"
            )
    if every:
        for name, row in pairs.items():
            print(name, json.dumps(row))
    return {"runs": facts, "pairs": pairs, "band": band}


#: The limits (the specification's 7.2): PLAN.md 11.3's millimetres and overlaps, and how far below ANTs' worst run
#: a measure of the fit may lie.
MEAN_MM, P95_MM, OVERLAP, FIT = 0.2, 0.5, 0.97, 0.002


def judge(case: str, name: str, got: dict) -> list[tuple[bool, str]]:
    """The rule of the specification's 7.2 for one candidate: every check, whether it holds, in words."""
    kind = CASES[case][0]
    ants_runs = [v for k, v in got["runs"].items() if k.startswith("ants")]
    mine, away = got["runs"][name], got["band"][f"{name} from ANTs' runs"]
    own = got["band"].get("ANTs among itself", {})
    checks = []

    def check(holds: bool, text: str) -> None:
        checks.append((bool(holds), text))

    def near(side: str) -> bool:
        mean, high = (away[f"{side} {k}"][1] for k in ("mean", "95 %"))
        limits = [
            max(v, own[f"{side} {k}"][2]) if own else v
            for v, k in ((MEAN_MM, "mean"), (P95_MM, "95 %"))
        ]
        text = f"{side.split('_')[0]}: {mean:.3f} mm from ANTs' runs, 95 %: {high:.3f}"
        holds = mean <= limits[0] and high <= limits[1]
        if kind in ("norm", "brain", "sdc"):
            check(holds, f"{text} (at most {limits[0]:.3f}, {limits[1]:.3f})")
        return holds

    sides = [near(k) for k in ("back_mm", "forward_mm") if f"{k} mean" in away]
    if kind in ("bold", "fmap", "epi"):
        values = [r["metric_on_every_voxel"] for r in ants_runs]
        value, average = mine["metric_on_every_voxel"], float(np.mean(values))
        best, worst = min(values), max(values)
        text = f"its metric on every voxel {value:.4f} (ANTs: worst {worst:.4f}, average {average:.4f}, best {best:.4f})"
        check(value <= worst + 5e-5, text)
        check(
            all(sides) or value <= best,
            "as near as ANTs' runs to each other, or a better fit than any of them",
        )
    for k in ("dice_GM", "dice_WM", "dice_CSF", "dice_mask"):
        if k in away and kind != "bold":
            least = min(OVERLAP, own[k][0]) if own else OVERLAP
            check(
                away[k][1] >= least,
                f"{k} with ANTs' results {away[k][1]:.4f} (at least {least:.4f})",
            )
    for k in mine:
        if k.startswith(("dice_template", "dice_final")) or k == "local_correlation":
            low = min(r[k] for r in ants_runs)
            check(mine[k] >= low - FIT, f"{k} {mine[k]:.4f} (ANTs' lowest {low:.4f}, less {FIT})")
    if "folded_voxels" in mine:
        most = max(r["folded_voxels"] for r in ants_runs)
        check(
            mine["folded_voxels"] <= most,
            f"{mine['folded_voxels']} folded voxels (ANTs' most: {most})",
        )
        trip = max(r["round_trip_mm"][1] for r in ants_runs)
        check(
            mine["round_trip_mm"][1] <= 1.5 * trip,
            f"there and back: 95 % within {mine['round_trip_mm'][1]:.3f} mm (ANTs: {trip:.3f})",
        )
    return checks


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("what", choices=("cases", "words", "run", "table", "judge"))
    p.add_argument("cases", nargs="*")
    p.add_argument("--tag")
    p.add_argument("--program", default=str(ORACLES / "ants-2.6.5/bin/antsRegistration"))
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--seed", type=int, default=50495)
    p.add_argument("--perturb", type=int)
    p.add_argument("--edit", action="append", default=[])
    p.add_argument("--preload", help="a library for LD_PRELOAD (CORE-MATH's, a profiler)")
    p.add_argument("--again", action="store_true", help="run a case whose folder is there")
    p.add_argument("--candidate", action="append", default=[])
    p.add_argument("--pairs", action="store_true", help="every pair's row too")
    p.add_argument("--json", type=Path)
    a = p.parse_args()
    if a.what == "cases":
        for case in CASES:
            gone = missing(words_of(case))
            print(f"{case}: {'ready' if not gone else f'not there: {gone}'}")
        return
    for case in a.cases:
        if case not in CASES:
            sys.exit(f"no case {case}: {', '.join(CASES)}")
    if a.what == "words":
        print(shlex.join(words_of(a.cases[0])))
    elif a.what == "run":
        if not a.tag:
            sys.exit("--tag: a name for the run's folder")
        for case in a.cases:
            run(case, a)
    else:
        out = {case: table(case, a.candidate, a.pairs) for case in a.cases}
        if a.what == "judge":
            print("\n## The verdict\n")
            for name in a.candidate:
                fine = True
                for case, got in out.items():
                    if name not in got["runs"]:
                        print(f"{name}, {case}: no run")
                        fine = False
                        continue
                    checks = judge(case, name, got)
                    missed = [text for holds, text in checks if not holds]
                    fine &= not missed
                    print(
                        f"{name}, {case}: {len(checks) - len(missed)} of {len(checks)} checks hold"
                    )
                    print("".join(f"    MISSED {text}\n" for text in missed), end="")
                print(f"{name}: {'PASS' if fine else 'FAIL'}\n")
        if a.json:
            a.json.write_text(json.dumps(out, indent=1), "utf-8")


if __name__ == "__main__":
    main()
