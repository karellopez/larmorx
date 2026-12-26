# SPDX-License-Identifier: Apache-2.0
"""dcm2niix's evidence: three worked examples whose right answer is known without dcm2niix (a phantom's
mosaic of the public validation sets read by GDCM, a CT phantom under a tilted gantry placed by its
files' own positions, a made Philips PAR/REC phantom), each file's header and sidecar, what the checks
against the files themselves found, what is complete, and the record's cases.

No image of a person: the two public series show phantoms (dcm_qa and dcm_qa_ct, BSD 2-Clause), the
third is a formula (``validation/investigations/dcm2niix/made_phantom.py``)."""

from __future__ import annotations

import functools
import json
import re
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import present as present_
from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures import records
from larmorx_validation.parity import dcm2niix as suite

TOOL = "dcm2niix"
VERSION = "v1.0.20241211"
PROGRAM = f"dcm2niix {VERSION}"
PAGE = present_.Page("dcm2niix", "", VERSION, package="larmorx, Apache-2.0")
QA = "Chris Rorden's validation sets (github.com/neurolabusc)"

#: Each worked example: its series, the images shown (output id, label, the end of the file's name).
SERIES = {
    "mosaic": {
        "folder": f"{suite.PUBLIC}/dcm_qa/In/TotalReadoutTime/PF_PAT_POS_PFOV_PEres_INTERP_test2/"
        "NOPF_NOPAT_NOPOS_PERES100_ES0P59_BW2222_AP_0008",
        "outputs": [("image", "Image", "")],
    },
    "tilted-ct": {
        "folder": f"{suite.PUBLIC}/dcm_qa_ct/In/Philips/S21610/S3010",
        "outputs": [("scanned", "As scanned", ""), ("straight", "Set straight", "_Tilt_1")],
    },
    "par-coronal": {"folder": None, "outputs": [("image", "First volume", "")]},
}
MODES = ("fix", "reproduce")


# --------------------------------------------------------------------------------- the runs


def _compute(case: str, e: fcache.Entry) -> None:
    folder = SERIES[case]["folder"]
    if folder is None:
        source = suite.tool("made_phantom").write(e.dir / "in").parent
    else:
        source = suite.workspace() / folder
    for path in _files(source)[:3]:
        e.input(path.name, path)
    program = suite.workspace() / suite.PROGRAM / "bin/dcm2niix"
    call = ["-b", "y", "-z", "n", "-f", "image", "-o"]
    for name in ("original", *MODES):
        out = e.dir / name
        out.mkdir(exist_ok=True)
        for old in out.iterdir():
            old.unlink()
        env = {"HOME": str(out)}
        words = [str(program)]
        if name != "original":
            words = fcache.larmorx_cli("--n-threads", "1", "--upstream-defects", name, "dcm2niix")
        e.run(name, [*words, *call, str(out), str(source)], env=env)
    e.finish(
        command="dcm2niix -b y -z n -f image -o <out> <folder>",
        files=len(_files(source)),
        versions={"dcm2niix": f"{PROGRAM} (with its decoders for JPEG 2000 and JPEG-LS)"},
    )


def entry(ctx: core.Context, case: str) -> fcache.Entry:
    told = {
        "mosaic": "a phantom's EPI mosaic (dcm_qa)",
        "tilted-ct": "a CT phantom under a tilted gantry (dcm_qa_ct)",
        "par-coronal": "a made PAR/REC phantom, coronal slices called transverse",
    }[case]
    what = f"{told}: {PROGRAM} and larmorx in both modes"
    compute = functools.partial(_compute, case)
    return fcache.entry(ctx.figures_context(), TOOL, case, what, compute)


# ------------------------------------------------------------------- the files, read by others


def _files(folder: Path) -> list[Path]:
    """The images of a folder (beside them Philips' export keeps a list, DIRFILE)."""
    return sorted(p for p in folder.iterdir() if p.is_file() and p.name != "DIRFILE")


def _slices(folder: Path) -> list[dict]:
    """The files of a folder as GDCM reads them (SimpleITK): pixels, position, directions."""
    import SimpleITK as sitk

    out = []
    for path in _files(folder):
        reader = sitk.ImageFileReader()
        reader.SetImageIO("GDCMImageIO")
        reader.SetFileName(str(path))
        reader.LoadPrivateTagsOn()
        image = reader.Execute()

        def told(key: str, image=image) -> str:
            return image.GetMetaData(key).strip() if image.HasMetaDataKey(key) else ""

        def numbers(key: str, told=told) -> np.ndarray:
            return np.array([float(v) for v in told(key).split("\\")])

        out.append(
            {
                "pixels": sitk.GetArrayFromImage(image)[0],
                "position": numbers("0020|0032"),
                "directions": numbers("0020|0037").reshape(2, 3),
                "spacing": numbers("0028|0030"),
                "told": told,
            }
        )
    return out


def _affine(first: np.ndarray, columns: np.ndarray, rows: np.ndarray, step: np.ndarray):
    """The matrix from (column, row, slice) to the scanner (right, anterior, up), from DICOM's."""
    m = np.eye(4)
    m[:3] = np.stack([columns, rows, step, first], 1)
    return np.diag([-1.0, -1.0, 1.0, 1.0]) @ m


def _stack(slices: list[dict]) -> tuple[np.ndarray, np.ndarray]:
    """The slices of one series in space: the voxels (column, row, slice) and their matrix."""
    row, column = slices[0]["directions"]
    normal = np.cross(row, column)
    slices = sorted(slices, key=lambda s: float(normal @ s["position"]))
    places = np.array([s["position"] for s in slices])
    step = (places[-1] - places[0]) / (len(slices) - 1)
    if np.abs(places - (places[0] + np.arange(len(slices))[:, None] * step)).max() > 0.05:
        raise ValueError("slices that are not evenly spaced")
    mm = slices[0]["spacing"]  # rows' distance, columns' distance
    voxels = np.stack([s["pixels"] for s in slices], -1).transpose(1, 0, 2)
    return voxels, _affine(places[0], row * mm[1], column * mm[0], step)


def _mosaic(one: dict) -> np.ndarray:
    """A mosaic's tiles as a volume, in the order and direction of the NIfTI file's voxels: the
    first tile first, the last row first."""
    n = int(re.sub(r"\D", "", one["told"]("0019|100a")) or 0)
    side = int(np.ceil(np.sqrt(n)))
    rows, columns = (s // side for s in one["pixels"].shape)
    tiles = [
        one["pixels"][r * rows : (r + 1) * rows, c * columns : (c + 1) * columns]
        for r in range(side)
        for c in range(side)
    ][:n]
    return np.stack(tiles, -1).transpose(1, 0, 2)[:, ::-1]


def _par(folder: Path) -> tuple[np.ndarray, np.ndarray]:
    """The first dynamic scan of the made file: its voxels, and the matrix its lines and nibabel's formula
    give (``check_foreign.places``; the slices along the direction their positions advance in)."""
    check, made = suite.tool("check_foreign"), suite.tool("made_foreign")
    path = next(folder.glob("*.PAR"))
    told, lines = made.rows(path)
    its = [
        (n, x) for n, x in enumerate(lines) if x["dynamic"] == 1
    ]  # (the voxels lie in the lines' order)
    its.sort(key=lambda x: x[1]["slice"])
    x, y, _ = lines[0]["size"]
    stored = np.fromfile(path.with_suffix(".REC"), "<i2").reshape(-1, y, x)
    step = np.subtract(its[-1][1]["position"], its[0][1]["position"])
    unit = step / np.linalg.norm(step)
    mm = np.array(suite.tool("made_phantom").scan().mm)
    first, last = (check.places(told, line, (x, y), mm, unit) for _, line in (its[0], its[-1]))
    m = first.copy()
    m[:3, 2] = (last[:3, 3] - first[:3, 3]) / (len(its) - 1)
    return np.stack([stored[n] for n, _ in its], -1).transpose(1, 0, 2), m


# ---------------------------------------------------------------------- one grid for all images


def _grid_of(boxes: list[tuple[np.ndarray, tuple]], mm: float) -> tuple[np.ndarray, tuple]:
    """A grid of the scanner's coordinates that holds the images: its matrix and shape. (Its points lie
    off the images' own, so that no point is as near to two voxels.)"""
    corners = [
        m[:3, :3] @ np.array(c) + m[:3, 3]
        for m, shape in boxes
        for c in np.ndindex(2, 2, 2)
        for c in [np.array(c) * (np.array(shape[:3]) - 1)]
    ]
    low = np.floor(np.min(corners, 0) / mm) * mm + 0.0317
    size = np.ceil((np.max(corners, 0) - low) / mm).astype(int) + 1
    m = np.diag([mm, mm, mm, 1.0])
    m[:3, 3] = low
    return m, tuple(int(v) for v in size)


def _placed(voxels: np.ndarray, affine: np.ndarray, grid, outside: float) -> np.ndarray:
    """An image on the grid: at each point its nearest voxel's value."""
    m, shape = grid
    back = np.linalg.inv(affine) @ m
    out = np.full(shape, outside, voxels.dtype)
    i, j = np.meshgrid(np.arange(shape[0]), np.arange(shape[1]), indexing="ij")
    for k in range(shape[2]):
        at = [np.rint(b[0] * i + b[1] * j + b[2] * k + b[3]).astype(int) for b in back[:3]]
        inside = np.ones(i.shape, bool)
        for a, n in zip(at, voxels.shape, strict=False):
            inside &= (a >= 0) & (a < n)
        out[..., k][inside] = voxels[at[0][inside], at[1][inside], at[2][inside]]
    return out


# ---------------------------------------------------------------------------------- examples

COLUMNS = {
    "truth": ("input", "The files, placed as they say"),
    "original": ("original", PROGRAM),
    "reproduce": ("larmorx", "replica, reproduce"),
    "fix": ("larmorx", "replica, fix (the default)"),
}
SUBS = {
    "original": "as built, with its decoders",
    "reproduce": "larmorx, Apache-2.0, the program's defects kept",
    "fix": "larmorx, Apache-2.0",
}


def _load(e: fcache.Entry, name: str, case: str) -> dict[str, tuple[np.ndarray, np.ndarray]]:
    import nibabel as nib

    out = {}
    for oid, _, end in SERIES[case]["outputs"]:
        image = nib.load(e.dir / name / f"image{end}.nii")
        voxels = np.asanyarray(image.dataobj)
        out[oid] = (voxels[..., 0] if voxels.ndim == 4 else voxels, image.affine)
    return out


def _comparisons() -> list[dict]:
    d = common.d
    return [
        d("original-truth", "original", "truth", "main", "", ""),
        d("reproduce-original", "reproduce", "original", "main", "", ""),
        d("fix-original", "fix", "original", "main", "", ""),
        d("fix-truth", "fix", "truth", "main", "", ""),
    ]


LABELS = {
    "original-truth": (f"{PROGRAM} − the files", "the original against the known answer"),
    "reproduce-original": (f"replica (reproduce) − {PROGRAM}", "the replica against the original"),
    "fix-original": (f"replica (fix) − {PROGRAM}", "the replica against the original"),
    "fix-truth": ("replica (fix) − the files", "the replica against the known answer"),
}
GROUPS = [
    ("The original against the known answer", ["original-truth"]),
    ("The replica against the original", ["reproduce-original", "fix-original"]),
    ("The replica against the known answer", ["fix-truth"]),
]


def _same(x: dict) -> bool:
    return all(m["identical"] for m in x["metrics"].values())


def _example(ctx: core.Context, case: str, texts: dict) -> dict:
    import nibabel as nib

    from larmorx_validation.evidence import example as exm
    from larmorx_validation.evidence import words

    e = entry(ctx, case)
    info = e.info()
    folder = SERIES[case]["folder"]
    source = suite.workspace() / folder if folder else e.dir / "in"
    images = {name: _load(e, name, case) for name in ("original", *MODES)}
    outputs = [{"id": o, "label": label, "unit": ""} for o, label, _ in SERIES[case]["outputs"]]
    slices = _slices(source) if folder else []
    if case == "mosaic":
        truth = _mosaic(slices[0])
        voxels, affine = images["original"]["image"]
        image = nib.Nifti1Image(voxels, affine)
        show = np.ones(voxels.shape, bool)
        truth = truth.astype(voxels.dtype)
        full = {name: {o: v for o, (v, _) in its.items()} for name, its in images.items()}
        for name in MODES:
            if not np.array_equal(images[name]["image"][1], affine):
                raise AssertionError(f"{case}: {name} places the image elsewhere")
    else:
        voxels, affine = _stack(slices) if folder else _par(source)
        boxes = [(affine, voxels.shape)]
        boxes += [(m, v.shape) for name in ("original", "fix") for v, m in images[name].values()]
        grid = _grid_of(boxes, 1.5 if case == "tilted-ct" else 2.5)
        outside = float(min(voxels.min(), 0))
        truth = _placed(voxels.astype("<i2"), affine, grid, outside)
        full = {
            name: {o: _placed(v.astype("<i2"), m, grid, outside) for o, (v, m) in its.items()}
            for name, its in images.items()
        }
        image = nib.Nifti1Image(truth, grid[0])
        show = np.ones(truth.shape, bool)
    shown = core.Grid.around(image, show, margin=0)
    ex = exm.Example(ctx, shown, show)
    ex.add(exm.Panel("truth", "input", COLUMNS["truth"][1], texts["truth"], {"all": truth}))
    for name in ("original", "reproduce", "fix"):
        role, label = COLUMNS[name]
        ex.add(exm.Panel(name, role, label, SUBS[name], full[name]))
    diffs = _comparisons()
    common.compare_all(ex, diffs, outputs)
    by = {x["id"]: x for x in diffs}
    if not _same(by["reproduce-original"]):
        raise AssertionError(f"{case}: reproduce is not the program's image")
    for x in diffs:
        same = _same(x)
        x["verdict"] = "bit-identical" if same else "d13"
        x["reason"] = texts["reasons"].get(x["id"]) or (
            "The same values, every one of them." if same else ""
        )
        if x["id"] == "original-truth" and not same:
            x["verdict"] = None
            x["kind"] = "variability"
        if x["id"] == "fix-truth" and not same:
            x["verdict"], x["kind"] = None, "check"
        if x["verdict"] is None:
            del x["verdict"]
        elif not x["reason"]:
            raise AssertionError(f"{case}: {x['id']} has no reason")
    # (The crosshair: a place in the scanner, or the image's middle.)
    at = [n // 2 for n in ex.grid.shape]
    if "at" in texts:
        at = ex.grid.display_index(tuple(int(v) for v in _voxel(texts["at"], image)))
    default = {
        "output": outputs[-1]["id"],
        "plane": texts["plane"],
        "voxel": at,
        "panels": ["truth", "original", "reproduce", "fix"],
        "diffs": ["original-truth", "fix-truth"],
        "compare": {"a": "original", "b": "fix"},
    }
    out = common.finish(
        ctx, ex, diffs, outputs, default=default, window_panel="truth",
        input_windows={"truth": "brain"}, caption=texts["caption"],
    )  # fmt: skip
    for o in outputs:
        for w in o["windows"]:  # (no brain here)
            w["label"] = w["label"].replace("brain", "image")
    doc = {
        "id": case,
        "title": texts["title"],
        "summary": texts["summary"],
        "facts": [
            {"label": "Data", "text": texts["data"].format(files=info["files"])},
            {"label": "Command", "text": f"`{info['command']}`"},
            {"label": "Shown", "text": texts["shown"]},
            {
                "label": "Programs",
                "text": f"{info['versions']['dcm2niix']}; larmorx at commit "
                f"`{info['larmorx_commit'][:12]}`",
            },
        ],
        "metrics_note": texts.get("metrics_note"),
        "tables": [*_header_table(e, case), *_sidecar_table(e, case)],
        "provenance": common.provenance(
            info, f"{TOOL}/{case}", [{"dataset": texts["dataset"], "licence": texts["licence"]}]
        ),
        **out,
    }
    ports = {"truth": "input", "reproduce": "replica", "fix": "replica"}
    names = {p.id: (p.label, p.sub) for p in ex.panels}
    words.example(
        doc, ports=ports, panels=names, diffs=LABELS, groups=GROUPS, shows=words.link_ids(texts["shows"]),
        verdicts=texts["verdicts"],
    )  # fmt: skip
    return doc


def _voxel(at: tuple, image) -> np.ndarray:
    return np.rint(np.linalg.inv(image.affine) @ np.array([*at, 1.0]))[:3]


# ------------------------------------------------------------------------ headers and sidecars


def _shown(v) -> str:
    v = np.asarray(v)
    if v.dtype.kind == "S":
        return v.tobytes().split(b"\0")[0].decode("latin-1")
    if v.dtype.kind == "f":
        return ", ".join(f"{float(x):.7g}" for x in v.ravel())
    return ", ".join(str(x) for x in v.ravel())


def _row(name: str, texts: list[str], why: str = "") -> dict:
    a, r, f = texts
    if r != a:
        raise AssertionError(f"{name}: reproduce gives {r!r}, the program {a!r}")
    mark = "the same"
    verdict = "bit-identical" if f == a else "d13"
    cells = [{"text": a or "—"}, {"text": mark}, {"text": mark if f == a else f or "—"}]
    return {
        "head": f"`{name}`",
        "cells": [*cells, {"verdict": verdict}],
        **({"sub": why} if why else {}),
    }


def _apart(tid: str, title: str, what: str, rows: list[dict], note: str) -> list[dict]:
    """A table of what the replica's default writes otherwise, and one of what is the same in every run, behind one
    line that opens (``what``: the rows' name)."""
    cols = [what.capitalize(), PROGRAM, "replica, reproduce", "replica, fix", "Verdict"]
    same = [x for x in rows if x["cells"][-1].get("verdict") == "bit-identical"]
    other = [x for x in rows if x not in same]
    out = []
    if other:
        out.append(common.table(tid, f"{title}: what differs by default", cols, other, note=note))
    if same:
        t = common.table(f"{tid}-same", f"{title}: what is the same", cols, same, note="" if other else note)  # fmt: skip
        many = f"{len(same)} {what}{'' if len(same) == 1 else 's'}"
        t["fold"] = f"**{many}**: the replica's value is the program's, in both modes."
        out.append(t)
    return out


def _header_table(e: fcache.Entry, case: str) -> list[dict]:
    """Every field of the header that holds something, by the three runs."""
    import nibabel as nib

    end = SERIES[case]["outputs"][-1][2]
    its = [nib.load(e.dir / n / f"image{end}.nii").header for n in ("original", "reproduce", "fix")]
    rows = []
    for name in its[0].structarr.dtype.names:
        texts = [_shown(h.structarr[name]) for h in its]
        if any(t.strip("0., ") for t in texts):
            rows.append(_row(name, texts))
    return _apart(
        f"{case}-header",
        "The NIfTI header, the replica against the original"
        + (" (the image set straight)" if end else ""),
        "field",
        rows,
        note="Every field that holds something, read by nibabel.",
    )


#: Keys that name the place of a scan or the people who made it: compared, not shown.
PLACE = ("Institution", "DeviceSerial", "StationName", "StudyDescription", "ProcedureStep")


def _sidecar_table(e: fcache.Entry, case: str) -> list[dict]:
    """Every key of the BIDS sidecar, by the three runs."""
    its = [
        json.loads((e.dir / n / "image.json").read_text("utf-8"))
        for n in ("original", "reproduce", "fix")
    ]
    keys = list(dict.fromkeys(k for x in its for k in x))
    own = {"ConversionSoftware", "ConversionSoftwareVersion"}  # each program's own name
    place = [k for k in keys if k.startswith(PLACE)]
    if any(x.get(k) != its[0].get(k) for k in place for x in its):
        raise AssertionError(f"{case}: a key of the scanner's place differs")
    keys = [k for k in keys if k not in place]
    rows = []
    for key in keys:
        texts = [
            common.clip(json.dumps(x[key], ensure_ascii=False), 36) if key in x else "" for x in its
        ]
        if key in own:
            cells = [
                {"text": texts[0]},
                {"text": texts[1]},
                {"text": texts[2]},
                {"text": "its own name"},
            ]
            rows.append({"head": f"`{key}`", "cells": cells})
            continue
        rows.append(_row(key, texts))
    return _apart(
        f"{case}-sidecar",
        "The BIDS sidecar, the replica against the original",
        "key",
        rows,
        note="Every key of the three files (—: not there)"
        + (
            f"; {len(place)} more, that name the scanner's place, are the same in all three"
            if place
            else ""
        )
        + ".",
    )


# ------------------------------------------------------------------------------------- the page


def _markdown_table(text: str, after: str) -> list[list[str]]:
    """The rows of the first table behind ``after`` in a document of the repository."""
    lines = text[text.index(after) :].splitlines()
    first = next(i for i, x in enumerate(lines) if x.startswith("|"))
    rows = []
    for x in lines[first:]:
        if not x.startswith("|"):
            break
        rows.append([c.strip() for c in x.strip("|").split("|")])
    return [rows[0], *rows[2:]]


def _truth_table(ctx: core.Context) -> dict:
    """What the checks against the files themselves count, by default (the findings' own table)."""
    its = _markdown_table(
        (ctx.repo / "docs/findings/dcm2niix-foreign.md").read_text("utf-8"),
        "How the truth is known",
    )
    rows = [{"head": r[0], "cells": [{"text": r[2]}, {"text": r[1]}]} for r in its[1:]]
    return common.table(
        "truth",
        "Right by the files themselves: the original and the replica by default",
        ["Checked", PROGRAM, "replica, fix"],
        rows,
        note="Philips PAR/REC files by nibabel's formula, ECAT 7 files by nibabel's reader, coded series by the "
        "voxels they were made of; the tools: `check_foreign.py` and `made_codecs.py`.",
    )


def _complete_table(ctx: core.Context) -> dict:
    """What is complete, a row for each section of ``docs/completeness/dcm2niix.md``."""
    text = (ctx.repo / "docs/completeness/dcm2niix.md").read_text("utf-8")
    rows = []
    for name, done, all_ in re.findall(
        r"^### dcm2niix: (.+) \((\d+) of (\d+) complete\)$", text, re.M
    ):
        rows.append({"head": name[0].upper() + name[1:], "cells": [{"text": all_}, {"text": done}]})
    if not rows:
        raise ValueError("docs/completeness/dcm2niix.md holds no section")
    return common.table(
        "complete",
        "What is complete, item by item",
        ["What", {"label": "Items", "num": True}, {"label": "Complete", "num": True}],
        rows,
        note="Each item proved by runs of both programs on small made files, in `reproduce`: the exit status, "
        "every line printed and every byte of every file.",
    )


CATEGORIES = {
    "public": "public validation sets",
    "made": "made DICOM series",
    "samples": "nibabel's PAR files",
    "foreign": "made PAR/REC and ECAT 7 files",
    "codecs": "made JPEG 2000 and JPEG-LS series",
    "command": "the command line",
    "function": "the Python function",
    "difftest": "random testing's permanent cases",
}


def _counted(m: dict) -> str:
    """What a case's runs gave, in words."""
    if m.get("same"):
        text = f"{m['same']:,} calls: every line, file and exit status the program's"
    elif m.get("runs"):
        text = f"{m['runs']:,} runs" + (f", {m['files']:,} files" if m.get("files") else "")
        text += ": every file and every line the program's"
    else:
        text = "every file and every line the program's"
    apart = [
        f"{m[key]:,} {what}"
        for key, what in (
            ("the program crashed", "where the program crashes"),
            ("crashed", "where the program crashes"),
            ("hang on memory it never set", "whose answer hangs on memory it never set"),
            ("never set", "whose answer hangs on memory it never set"),
        )
        if m.get(key)
    ]
    text += f"; counted apart: {' and '.join(apart)}" if apart else ""
    if m.get("corrected"):
        text += f". By default {m['corrected']:,} of the runs are corrected, each named"
    if m.get("slices"):
        text += (
            f"; {m['slices at their place']:,} of {m['slices']:,} slices lie where their file says"
        )
    if m.get("series with their own voxels"):
        text += "; every image holds the voxels it was made of"
    return text


def _cases(ctx: core.Context, rec) -> list[dict]:
    told = {}
    for t in rec.tables:
        for r in t.rows:
            case = records.strip_code(r.get("Case", ""))
            what = next((r[c] for c in ("What it tests", "Description") if c in r), "")
            if case and what:
                told[case] = what.replace("`", "")
    out = []
    for r in rec.results:
        verdict = common.outcome_verdict(r)
        m = r.get("measured", {})
        if verdict is None:
            verdict = ("bit-identical", _counted(m))
        out.append(
            {
                "id": r["case"],
                "category": r["category"],
                "description": told.get(r["case"], ""),
                "command": "",
                "results": {
                    "port": {
                        "outcome": r["status"],
                        "verdict": verdict[0],
                        "checks": f"{r['checks_passed']}/{r['checks_total']}",
                        "reason": common.clip(verdict[1], 400),
                    }
                },
            }
        )
    common.difftest_descriptions(ctx.repo, out, TOOL)
    return out


TEXTS = {
    "mosaic": {
        "title": "A phantom's mosaic, tile by tile",
        "summary": "Siemens scanners keep a whole volume of an EPI series in one picture, its slices as tiles. "
        "One such file of the public sets, converted by both programs, beside the same file read by GDCM, "
        "another library, its tiles put into a volume by the evidence's own code.",
        "truth": "read by GDCM (SimpleITK), its tiles as slices",
        "data": f"dcm_qa, of {QA}, BSD 2-Clause: series 8, a ball filled with liquid; {{files}} file, "
        "720 × 720 pixels, 60 tiles of 90 × 90",
        "dataset": "dcm_qa (github.com/neurolabusc/dcm_qa)",
        "licence": "BSD 2-Clause",
        "shown": "the file's own voxels, all of them",
        "plane": "axial",
        "caption": "a slice of the ball, squeezed where the magnetic field bends the picture.",
        "reasons": {
            "original-truth": "The original's voxels are the file's.",
            "reproduce-original": "The same file, byte for byte.",
            "fix-original": "Nothing in this image to correct: the same voxels and the same header.",
            "fix-truth": "The replica's voxels are the file's.",
        },
        "shows": "Both programs put every tile where it belongs: the image, its header and its place are the same, "
        "bit for bit, and its voxels are those another library reads. Every key of the sidecar is the same too, "
        "by default as well, but the two that name the converter.",
        "verdicts": ["fix-original"],
    },
    "tilted-ct": {
        "title": "A CT phantom under a tilted gantry",
        "summary": "A CT scanner can lean its ring: the slices are then parallel, but not stacked at right angles. "
        "dcm2niix writes the series twice, as scanned, and with each slice moved so that they stack straight. "
        "Each DICOM file tells where its slice lies, so the right answer is known.",
        "truth": "read by GDCM (SimpleITK), each slice at its own position",
        "data": f"dcm_qa_ct, of {QA}, BSD 2-Clause: series 301, a skull phantom scanned by Paul Morgan "
        "(Nottingham) on a Philips Ingenuity CT; {files} files of 512 × 512 pixels",
        "dataset": "dcm_qa_ct (github.com/neurolabusc/dcm_qa_ct)",
        "licence": "BSD 2-Clause",
        "shown": "all images on one 1.5 mm grid of the scanner's coordinates, at each point the nearest voxel of the "
        "image, placed by its own header: an image whose header is wrong lies wrong",
        "plane": "sagittal",
        "at": (4.0, -80.0, 760.0),
        "caption": "the block and the bars inside the skull are straight.",
        "reasons": {
            "original-truth": "DCM-47 and DCM-55: the slices' distance is that along the slices' normal in an "
            "image whose slices lean, and the image set straight is moved off its place.",
            "fix-original": "DCM-47 and DCM-55 corrected: the images lie where the files say.",
            "fix-truth": "As scanned: every value at its place. Set straight: the slices' rows are moved by parts "
            "of a pixel, so values are interpolated along edges.",
        },
        "metrics_note": "The set-straight image cannot hold the files' own values: rows moved by a part of a pixel "
        "are interpolated, by both programs alike.",
        "shows": "In `reproduce` the replica gives both of dcm2niix's images, bit for bit. By default it corrects "
        "where they lie: the original puts the image it sets straight 80 mm below the phantom's place "
        "and squeezes the one as scanned by 4 % (DCM-55, DCM-47); the replica's images lie on the files' "
        "own positions.",
        "verdicts": ["fix-original"],
    },
    "par-coronal": {
        "title": "A Philips PAR/REC scan whose slices are called by the wrong name",
        "summary": "Philips scanners export a text file (PAR) and the voxels (REC). Release 11 calls the slices of a "
        "coronal scan transverse, though the positions it writes advance from front to back. A made phantom, "
        "three volumes written as such a scanner writes them, has a known answer at every point.",
        "truth": "the lines' own positions and nibabel's formula",
        "data": "a made phantom (`made_phantom.py`): no person, no scanner; 2 files, 3 volumes of 32 slices of "
        "80 × 80 pixels, turned by 10°",
        "dataset": "made by validation/investigations/dcm2niix/made_phantom.py",
        "licence": "Apache-2.0",
        "shown": "all images on one 2.5 mm grid of the scanner's coordinates, at each point the nearest voxel of the "
        "image, placed by its own header; the first of three volumes",
        "plane": "sagittal",
        "at": (-0.5, 0.0, 45.0),
        "caption": "the small ellipsoid is the phantom's front, and the bar inside points to its top.",
        "reasons": {
            "original-truth": "DCM-109: turned by the word, not by the positions; every voxel but the middle "
            "lies wrong.",
            "fix-original": "DCM-109 corrected: the image is turned as its slices' positions say.",
            "fix-truth": "Every voxel at the place its line tells.",
        },
        "shows": "In `reproduce` the replica gives dcm2niix's image, bit for bit: the phantom is tipped forward, its "
        "top in front and its front below. By default the replica believes the positions (DCM-109), and every voxel lies where the "
        "file says. It also keeps the repetition time, 2 s, which dcm2niix loses for every PAR file of several "
        "volumes (DCM-104).",
        "verdicts": ["fix-original"],
    },
}


def export(ctx: core.Context) -> dict:
    rec = records.load(ctx.repo, TOOL)
    cases = _cases(ctx, rec)
    impl = common.implementation(
        cases, "port", "larmorx (port)", "port", f"docs/validation/{TOOL}.md", "experimental"
    )
    impl["agreement"] = core.agreement(common.flat_verdicts(cases, "port"), list(CATEGORIES))
    examples = [_example(ctx, case, TEXTS[case]) for case in SERIES]
    doc = {
        "schema": 1,
        "tool": TOOL,
        "title": "dcm2niix",
        "provenance": {
            "exporter": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
            "records": rec.source(),
            "benchmarks": [],
            "cache": [fcache.provenance(entry(ctx, case)) for case in SERIES],
            "command": f"python -m larmorx_validation evidence {TOOL} --site <site>",
        },
        "implementations": [impl],
        "cases": cases,
        "cases_total": len(cases),
        "speed": None,
        "tables": [_truth_table(ctx), _complete_table(ctx)],
        "examples": examples,
        "fold_same": True,  # equal comparisons behind one line, tables as lists on a narrow page
    }
    impl |= {  # (as present.implementation, for a software of one program)
        "title": f"Agreement, replica against the original: `dcm2niix` {VERSION}",
        "label": f"replica against the original: {PROGRAM} (standard comparison)",
        "comparison": "standard comparison",
        "short": "replica",
        "port": "replica",
    }
    return present_.finish(PAGE, doc, labels=CATEGORIES)
