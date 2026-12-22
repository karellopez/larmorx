# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_make_uchar`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_make_uchar.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes and transform files made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`); the seconds of the last line are masked. No
run is stored in the oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
import shutil
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    compare,
    compare_lines,
    folder,
    times,
)
from larmorx_validation.parity.freesurfer_mri_info import draw_axes, recorded
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-make-uchar"
PROGRAM = "mri_make_uchar"
#: The defects by which FreeSurfer answers from memory that is not the file's, or crashes where the
#: library's clean room ends with an error in both modes.
MEMORY = ("FS-308", "FS-309", "FS-504", "FS-307", "FS-310", "FS-167")


def mask(text: str) -> str:
    """The time taken hidden."""
    return re.sub(r"took \d+ minutes and \d+ seconds", "took * minutes and * seconds", text)


MORE = {"mask": mask}


def xfm(rows: str) -> str:
    return f"MNI Transform File\n% a comment\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n"


def lta(kind: int, matrices, means, sigmas) -> str:
    text = f"type      = {kind}\nnxforms   = {len(matrices)}\n"
    for m, c, s in zip(matrices, means, sigmas, strict=True):
        rows = "\n".join(" ".join(f"{v:.9g}" for v in r) for r in m)
        text += (
            f"mean      = {c[0]:.4f} {c[1]:.4f} {c[2]:.4f}\nsigma     = {s:.4f}\n1 4 4\n{rows}\n"
        )
    side = "volume info\nvalid = 1\nfilename = x.mgz\nvolume = 8 8 8\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n"
    return text + ("src " + side + "dst " + side) * len(matrices)


def transforms() -> dict[str, str]:
    turn = np.array(
        [[1.1, 0.05, -0.02, 2], [-0.04, 1.02, 0.1, -3], [0.03, -0.08, 1.15, 1.5], [0, 0, 0, 1]]
    )
    other = turn * 0.9 + np.eye(4) * 0.1
    return {
        "id.xfm": xfm("1 0 0 0\n0 1 0 0\n0 0 1 0"), "tal.xfm": xfm("1.1 0.05 -0.02 2\n-0.04 1.02 0.1 -3\n0.03 -0.08 1.15 1.5"), "far.xfm": xfm("1 0 0 500\n0 1 0 0\n0 0 1 0"),
        "zero.xfm": xfm("0 0 0 0\n0 0 0 0\n0 0 0 0"), "nan.xfm": xfm("1 0 0 0\n0 nan 0 0\n0 0 1 0"), "big.xfm": xfm("1e9 0 0 0\n0 1e9 0 0\n0 0 1e9 0"), "short.xfm": xfm("1 0 0 0\n0 1 0 0"),
        "wrong.xfm": "hello\n", "ras.lta": lta(1, [turn], [(0, 0, 0)], [1]), "vox.lta": lta(0, [turn], [(1, 2, 3)], [10000]),
        "two.lta": lta(1, [turn, other], [(-5, 0, 0), (5, 2, 0)], [4, 6]), "three.lta": lta(0, [turn, other, np.eye(4)], [(0, 0, 0), (40, 0, 0), (0, 90, 9)], [1, 1, 2]),
        "sigma0.lta": lta(1, [turn], [(3, -4, 5.5)], [0]), "none.lta": lta(1, [], [], []), "line.lta": "type = 1\n", "t.dat": "bert\n1\n1\n0.1\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n",
    }  # fmt: skip


AXIAL = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
SAGITTAL = ((0, 1, 0), (0, 0, -1), (-1, 0, 0))


def blob(rng: np.random.Generator, shape, top: float = 100) -> np.ndarray:
    """A bright middle in noise."""
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape[:3]], indexing="ij"))
    v = top * np.exp(-2 * (grid**2).sum(0)) + rng.normal(size=shape[:3]) * top / 12
    return np.stack([v * (f + 1) for f in range(shape[3] if len(shape) > 3 else 1)], axis=-1)


def fill(where: Path) -> None:
    rng = np.random.default_rng(9)
    for d in ("dir", "dir.mgz"):
        (where / d).mkdir()
    for name, text in transforms().items():
        (where / name).write_text(text, newline="")
    shape = (12, 14, 10)
    v = blob(rng, shape)
    holes = v.copy()
    holes[3, 4, 5], holes[6, 7, 5], holes[0, 0, 0] = np.nan, np.inf, -np.inf
    big = {"voxel": (9, 8, 10)}
    files = {
        "float.mgz": mgh.mgh(v, **big), "bytes.mgz": mgh.mgh(abs(v), kind=mgh.UCHAR, **big), "short.mgz": mgh.mgh(v * 20 - 300, kind=mgh.SHORT, **big),
        "int.mgz": mgh.mgh(v * 1000, kind=mgh.INT, **big), "ushort.mgz": mgh.mgh(abs(v) * 300, kind=mgh.USHRT, **big), "holes.mgz": mgh.mgh(holes, **big),
        "frames.mgz": mgh.mgh(blob(rng, (8, 9, 7, 3)), voxel=(12, 12, 14)), "axial.mgz": mgh.mgh(v, axes=AXIAL, **big), "sag.mgz": mgh.mgh(v[:5, :4, :3], axes=SAGITTAL, voxel=(20, 20, 20)),
        "norot.mgz": mgh.mgh(v[:4, :3, :5], good=0), "flat.mgz": mgh.mgh(np.full((5, 6, 7), 7.0)), "zeros.mgz": mgh.mgh(np.zeros((5, 6, 7)), kind=mgh.UCHAR),
        "neg.mgz": mgh.mgh(v - 60, **big), "small.mgz": mgh.mgh(v[3:6, 3:6, 3:6]), "one.mgz": mgh.mgh(np.full((1, 1, 1), 50.0)), "tiny.mgz": mgh.mgh(v / 1e4, **big),
        "huge.mgz": mgh.mgh(v * 1e6, **big), "obl.mgz": mgh.mgh(v, axes=((-0.98, 0.1, 0.17), (0.17, 0.05, -0.98), (-0.1, 0.99, 0.03)), centre=(4, -10, 12), **big),
        "zerosize.mgz": mgh.mgh(v, voxel=(0, 1, 1)), "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n", "tags.mgz": mgh.mgh(v, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")], **big),
        "cplx.mgz": mgh.mgh(np.ones((3, 4, 5)), kind=7),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)


VOLUMES = [
    "float",
    "bytes",
    "short",
    "int",
    "ushort",
    "holes",
    "frames",
    "axial",
    "sag",
    "norot",
    "flat",
    "zeros",
    "neg",
    "small",
    "one",
    "tiny",
    "huge",
    "obl",
    "zerosize",
    "tags",
]
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, the usage, unknown options, options without a value", [
        "", "float.mgz", "--version", "--version --version", "--version float.mgz", "-u", "-?", "-U", "--help", "-", "-x", "--foo", "-1", "-n", "-n -N", "-f", "-w", "-r", "-h", "-v", "-F", "-W", "-R",
        "-f 0.05 -u", "-f abc -w '' -r 12 -u", "-f 0.5x -w 1e -r inf -?", "-f ' .5' -w .e1 -r +3. -u", "-f 0x1p-3 -w nan -r -nan -u", "-f 1 -f 2 -u", "-f -u -u", "float.mgz tal.xfm", "bytes.mgz tal.xfm",
        "missing.mgz tal.xfm", "-h h.txt -v v.mgz float.mgz tal.xfm", "float.mgz tal.xfm out.mgz more -u", "-notused float.mgz tal.xfm out.mgz", "''", "'' tal.xfm out.mgz", "float.mgz '' out.mgz"]),
    "volumes": ("every kind of volume with two transforms", [f"{v}.mgz {t} out.mgz" for v in VOLUMES for t in ("tal.xfm", "id.xfm")] + ["FS_LEAVE_NANS=1 holes.mgz tal.xfm out.mgz"]),
    "transforms": ("every kind of transform", [
        f"{v}.mgz {t} out.mgz" for v in ("float", "bytes", "small", "axial", "tags") for t in (*transforms(), "missing.xfm", "missing.lta", "missing.dat", "missing", "dir", "id.xfm@lta")]),
    "options": ("the percentiles, the radius, the two files", [
        *(f"{o} {v}.mgz tal.xfm out.mgz" for v in ("float", "bytes") for o in ("-r 0", "-r -5", "-r 20", "-r 33.3", "-r 61.7", "-r 1000", "-r 1e9", "-r inf", "-r nan", "-f 0.1", "-f 0", "-f -1", "-f 0.9", "-f nan",
          "-w 0.5", "-w 0.01", "-w 1", "-w 2", "-w nan", "-f 0.2 -w 0.7 -r 45")),
        *(f"-h {h} -v {v} {i}.mgz tal.xfm out.mgz" for i in ("float", "frames", "zeros") for h, v in (("h.txt", "v.mgz"), ("no/h.txt", "v.mgh"), ("h.txt", "no/v.mgz"), ("dir", "v.nii"), ("h", "v.foo"))),
        "-H h.txt -V v.mgz -R 40 float.mgz tal.xfm out.mgz", "-h h.txt -h h2.txt float.mgz tal.xfm out.mgz"]),
    "files": ("the inputs and outputs that cannot be read or written, and in place", [
        *(f"{v} tal.xfm out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "tal.xfm", "cplx.mgz", "float.nosuch")), *(f"float.mgz tal.xfm {o}" for o in ("float.mgz", "out.mgh", "out.nii", "out.nii.gz",
          "no/out.mgz", "dir.mgz", "dir", "out.foo", "out", "''")), "bytes.mgz id.xfm bytes.mgz", "axial.mgz tal.xfm no/out.mgz", "-v no/v.mgz axial.mgz tal.xfm out.mgz", "sag.mgz tal.xfm no/x.mgz"]),
}  # fmt: skip

#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (40, 1), "standard": (800, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume ``r.mgz`` and a transform ``r.xfm`` in the folder, and a line with them."""
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT, mgh.USHRT]))
    shape = (*rng.integers(1, 18, 3), rng.integers(1, 3))
    data = blob(rng, shape, float(rng.choice([1, 100, 200, 3000])))
    if kind in (mgh.UCHAR, mgh.USHRT):
        data = abs(data) % 256 if kind == mgh.UCHAR else abs(data)
    axes = mgh.CORONAL if rng.random() < 0.7 else draw_axes(rng)
    voxel, centre = rng.uniform(3, 14, 3), rng.normal(size=3) * 15
    mgh.write(where / "r.mgz", mgh.mgh(data, kind=kind, axes=axes, voxel=voxel, centre=centre))
    m = np.eye(3) * rng.uniform(0.8, 1.3, 3) + rng.normal(size=(3, 3)) * 0.1
    rows = "\n".join(
        " ".join(f"{v:.8f}" for v in (*r, t))
        for r, t in zip(m, rng.normal(size=3) * 12, strict=True)
    )
    (where / "r.xfm").write_text(xfm(rows))
    options = [
        f"-r {rng.uniform(5, 90):.2f}",
        f"-f {rng.uniform(0, 0.3):.3f}",
        f"-w {rng.uniform(0.5, 1):.3f}",
        "-h h.txt",
        "-v v.mgz",
    ]
    return " ".join(
        [
            *(str(o) for o in rng.choice(options, rng.integers(0, 4), replace=False)),
            "r.mgz r.xfm",
            str(rng.choice(["out.mgz", "r.mgz", "out.nii"])),
        ]
    )


def run_recorded(head: Path, checks: CheckList) -> None:
    """The real call's transform on the head's volumes: its input, a float volume, is not kept, so
    the conformed volume scaled as the step before scales it stands for it."""
    import gzip
    import struct

    mri = head / "mri"
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    ratio = float(m.group(1)) if (m := re.search(r"mris_calc -o \S+ \S+ mul (\S+)", log)) else 1.05

    def files(where: Path) -> None:
        whole = gzip.decompress((mri / "orig.mgz").read_bytes())
        n = 256**3
        data = (
            np.frombuffer(whole, np.uint8, n, 284).astype(np.float32) * np.float32(ratio)
        ).astype(">f4")
        head = whole[:20] + struct.pack(">i", 3) + whole[24:284]
        (where / "nu.mgh").write_bytes(head + data.tobytes() + whole[284 + n :])
        for name in ("orig.mgz", "T1.mgz"):
            shutil.copy(mri / name, where / name)

    xfm_ = mri / "transforms" / "talairach.xfm"
    with folder(files) as at:
        for line in (
            f"nu.mgh {xfm_} nu.mgh",
            f"orig.mgz {xfm_} out.mgz",
            f"-h h.txt -v v.mgz -r 60 T1.mgz {xfm_} out.mgz",
        ):
            problem, how = compare(PROGRAM, line, at, mask=mask, memory=MEMORY)
            checks(
                line.replace(str(xfm_), "<xfm>"),
                not problem and how == "the same",
                detail=f"{problem or how}"[:900],
            )


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "recorded":
        run_recorded(Path(what), checks)
        return
    how: Counter[str] = Counter()
    wrong, n = [], 0
    with folder(fill) as at:
        if kind == "lines":
            n = len(LINES[what][1])
            wrong = compare_lines(PROGRAM, LINES[what][1], at, how, mask=mask, memory=MEMORY)
        else:
            n, seed = what
            rng = np.random.default_rng(seed)
            for _ in range(n):
                line = draw(rng, at.where)
                at.freeze()
                wrong += compare_lines(PROGRAM, [line], at, how, mask=mask, memory=MEMORY)
    checks(
        f"{n} lines",
        not wrong,
        metric="count",
        value=len(wrong),
        threshold=0,
        detail="; ".join(wrong[:5])[:2000],
    )
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(
        "how they compare",
        True,
        metric="lines",
        value=how["the same"],
        threshold="reported",
        detail=counts,
    )


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in LINES.items()]
    for t, (count, seed) in RANDOM.items():
        if in_tier(t, tier):
            out.append(
                Case(
                    f"random-{t}",
                    "random",
                    f"{count} seeded volumes, transforms and options",
                    ("random", (count, seed)),
                )
            )
    heads = recorded()
    if tier == "smoke":
        heads = [h for h in heads if "classic" in str(h) and "1thread" not in str(h)][:3]
    for head in heads:
        out.append(
            Case(
                f"calls-{head.parent.parent.name}",
                "recorded",
                "mri_nu_correct.mni's call on a recorded head",
                ("recorded", str(head)),
            )
        )
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    lines = sum(len(v) for _, v in LINES.values())
    return [
        f"**Compared:** {lines} chosen lines (every option, kind of volume and transform, and the failures), seeded volumes with seeded "
        "transforms and options, and `mri_nu_correct.mni`'s call on the recorded heads: exit status, both streams and every file written.",
        *times(PROGRAM),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_make_uchar: the clean room",
        tool="larmorx freesurfer mri_make_uchar (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_make_uchar, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_make_uchar.md` and runs of FreeSurfer's program. The real call's input, a volume of floats "
        "between two steps, is not kept by recon-all: the conformed volume scaled as the step before scales it stands for it.",
        highlights=highlights,
    )
