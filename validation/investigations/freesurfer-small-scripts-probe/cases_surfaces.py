# SPDX-License-Identifier: Apache-2.0
"""The calls of ``vertexvol``, ``pctsurfcon`` and ``defect2seg`` (open probe, as ``cases.py``): most with stand-ins of the
programs they run, the calls ``real*`` with FreeSurfer's own on a small made subject. The behaviour is ``specs/vertexvol.md``'s,
``specs/pctsurfcon.md``'s and ``specs/defect2seg.md``'s."""

from __future__ import annotations

from pathlib import Path

import numpy as np
from cases import STAND_IN, WITH, Call
from cases_longitudinal import mgz

MAKES = {
    "mris_calc": "@2",
    "mris_convert": "last",
    "mri_vol2surf": "--o",
    "mri_concat": "--o",
    "mri_segstats": "--sum",
    "mri_label2label": "last",
    "mri_label2vol": "@7",
    "mris_defects_pointset": "@6",
}


def surface_stand_ins(d: Path) -> None:
    (d / "bin").mkdir(parents=True, exist_ok=True)
    for name, makes in MAKES.items():
        at = d / "bin" / name
        at.write_text(STAND_IN.replace("@MAKES@", makes), encoding="utf-8")
        at.chmod(0o755)


def S(name, words, files=None, older=None, env=None) -> Call:
    return Call(name, words, files or {}, older or {}, {**WITH, **(env or {})}, surface_stand_ins)


def ball(passes: int = 3) -> tuple[np.ndarray, np.ndarray]:
    """The octahedron's faces halved ``passes`` times, on the sphere of radius 1."""
    p = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    points = [np.array(q, float) for q in p]
    faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
    for _ in range(passes):
        between: dict[tuple[int, int], int] = {}

        def middle(a: int, b: int, between=between) -> int:
            k = (min(a, b), max(a, b))
            if k not in between:
                m = points[a] + points[b]
                points.append(m / np.sqrt((m * m).sum()))
                between[k] = len(points) - 1
            return between[k]

        faces = [
            f
            for a, b, c in faces
            for ab, bc, ca in [(middle(a, b), middle(b, c), middle(c, a))]
            for f in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))
        ]
    return np.array(points), np.array(faces)


def made_subject(d: Path) -> None:
    """``s1``: two balls a hemisphere (white 9 mm, pial 11 to 12 mm), their area, thickness, cortex label, ``aparc``, a
    ``rawavg`` that falls off from the centre."""
    from nibabel.freesurfer import write_annot, write_geometry, write_morph_data

    p, f = ball()
    grid = np.indices((32, 32, 32)).reshape(3, -1).T - 16.0
    affine = np.array([[-1.0, 0, 0, 16], [0, 0, 1, -16], [0, -1, 0, 16], [0, 0, 0, 1]])
    r = np.sqrt((grid**2).sum(1)).reshape(32, 32, 32)
    mgz(d / "s1/mri/rawavg.mgz", np.clip(140 - 6 * r, 0, 255).round(), 0, affine=affine)
    mgz(d / "s1/mri/orig.mgz", np.clip(140 - 6 * r, 0, 255).round(), 0, affine=affine)
    for k in ("surf", "label", "stats", "scripts"):
        (d / "s1" / k).mkdir(parents=True, exist_ok=True)
    for h in ("lh", "rh"):
        white, pial = 9 * p, p * (11 + (p[:, 2:] > 0.3))
        surf = d / "s1/surf"
        for name, x in (("white", white), ("pial", pial)):
            write_geometry(surf / f"{h}.{name}", x, f, create_stamp="made", volume_info=None)
            t = x[f]
            face = np.sqrt((np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]) ** 2).sum(1)) / 2
            area = np.zeros(len(p))
            for c in range(3):
                np.add.at(area, f[:, c], face / 3)
            write_morph_data(surf / f"{h}.area{'' if name == 'white' else '.pial'}", area.astype("f4"), len(f))  # fmt: skip
        write_morph_data(surf / f"{h}.thickness", np.sqrt(((pial - white) ** 2).sum(1)).astype("f4"), len(f))  # fmt: skip
        kept = np.nonzero(p[:, 0] > -0.8)[0]
        rows = "".join(f"{i}  {9 * p[i, 0]:.3f}  {9 * p[i, 1]:.3f}  {9 * p[i, 2]:.3f} 0.0000000000\n" for i in kept)  # fmt: skip
        (d / f"s1/label/{h}.cortex.label").write_text(f"#!ascii label  , from subject s1 vox2ras=TkReg\n{len(kept)}\n{rows}", encoding="utf-8")  # fmt: skip
        write_annot(d / f"s1/label/{h}.aparc.annot", (p[:, 1] > 0).astype(int), np.array([[25, 5, 25, 0], [220, 20, 100, 0]]), ["unknown", "upper"], fill_ctab=True)  # fmt: skip


def real(name: str, *words: str, env=None) -> Call:
    return Call(name, list(words), {}, {}, env or {}, made_subject)


ONE = {
    "s1/surf/lh.area": "a",
    "s1/surf/lh.area.pial": "p",
    "s1/surf/lh.white": "w",
    "s1/surf/lh.pial": "p",
    "s1/surf/lh.thickness": "t",
    "s1/label/lh.cortex.label": "l",
}
MADE = {**ONE, "s1/surf/lh.area.mid": "m", "s1/surf/lh.volume": "v"}
LEFT = ["--s", "s1", "--lh"]


def less(files: dict[str, str], *names: str) -> dict[str, str]:
    return {k: v for k, v in files.items() if k.rpartition("/")[2] not in names}


VERTEX_VOLUME = [
    Call("none", []),
    Call("help", ["--s", "s1", "--help"]),
    Call("version", ["--version"]),
    Call("help-inside", ["--s", "my-help"]),
    Call("no-value", ["--lh", "--s"]),
    Call("unknown", ["--s", "s1", "-lh", "more"]),
    Call("no-subject", ["--lh"]),
    Call("no-hemisphere", ["--s", "s1"]),
    Call("no-such-subject", LEFT),
    S("no-surf", LEFT, {"s1/": ""}),
    S("all", LEFT, ONE),
    S("right-only-left-there", ["--s", "s1", "--rh"], ONE),
    S("both-words", ["--s", "s1", "--rh", "--lh"], ONE),
    S("made-already", LEFT, MADE, dict.fromkeys(ONE, 2)),
    S("made-at-the-same-time", LEFT, MADE),
    S("newer-label", LEFT, MADE, {k: 2 for k in MADE if "cortex" not in k}),
    S("newer-area", LEFT, MADE, {k: 2 for k in MADE if not k.endswith("lh.area")}),
    S("newer-white", LEFT, MADE, {k: 2 for k in MADE if not k.endswith("lh.white")}),
    S("newer-thickness", LEFT, MADE, {k: 2 for k in MADE if not k.endswith("lh.thickness")}),
    S("no-label", LEFT, less(ONE, "lh.cortex.label")),
    S("no-label-made-already", LEFT, less(MADE, "lh.cortex.label"), dict.fromkeys(ONE, 2)),
    S("no-area-made-already", LEFT, less(MADE, "lh.area"), dict.fromkeys(ONE, 2)),
    S("no-th3", [*LEFT, "--no-th3"], ONE),
    S("no-th3-made-already", [*LEFT, "--no-th3"], MADE, dict.fromkeys(ONE, 2)),
    S("no-th3-then-th3", [*LEFT, "--no-th3", "--th3"], ONE),
    S("output", [*LEFT, "--o", "lh.other"], ONE),
    S("output-made-already", [*LEFT, "--o", "lh.other"], {**MADE, "s1/surf/lh.other": "o"}, dict.fromkeys(ONE, 2)),
    S("output-folder", [*LEFT, "--o", "../stats/lh.other"], {**ONE, "s1/stats/": ""}),
    S("output-absolute", [*LEFT, "--o", "@DIR@/lh.other"], ONE),
    S("output-absolute-no-th3", [*LEFT, "--o", "/none/lh.other", "--no-th3"], ONE),
    S("ending", LEFT, {**ONE, **{f"{k}.gii": v for k, v in ONE.items()}}, env={"FS_GII": ".gii"}),
    S("ending-no-th3", [*LEFT, "--no-th3"], {**ONE, **{f"{k}.gii": v for k, v in ONE.items()}}, env={"FS_GII": ".gii"}),
    S("no-effect", [*LEFT, "--log", "l.log", "--nolog", "--no-log", "--tmp", "t", "--tmpdir", "u", "--cleanup", "--nocleanup"], ONE),
    S("relative-folder", LEFT, ONE, env={"SUBJECTS_DIR": "."}),
    S("subject-slash", ["--s", "s1/", "--lh"], ONE),
    S("first-fails", LEFT, ONE, env={"FAIL": "mris_calc:1"}),
    S("second-fails", LEFT, ONE, env={"FAIL": "mris_calc:2"}),
    S("third-fails", [*LEFT, "--no-th3"], ONE, env={"FAIL": "mris_calc:3"}),
    S("convert-fails", LEFT, ONE, env={"FAIL": "mris_convert"}),
    real("real", "--s", "s1", "--lh"),
    real("real-right", "--s", "s1", "--rh"),
    real("real-no-th3", "--s", "s1", "--lh", "--no-th3"),
    real("real-output-without-hemisphere", "--s", "s1", "--lh", "--o", "other"),
]  # fmt: skip

CONTRAST_FILES = {"s1/surf/": "", "s1/scripts/": "", "s1/stats/": "", "s1/mri/rawavg.mgz": "r", "s1/mri/nu.mgz": "n", "other.mgz": "o"}  # fmt: skip
LTA = "type      = 1\nnxforms   = 1\nsubject s2\nfscale 0.1\n"
SUBJECT = ["--s", "s1"]
CONTRAST = [
    Call("none", []),
    Call("help", [*SUBJECT, "--help"]),
    Call("version", ["--s", "s1", "--version", "--help"]),
    Call("no-value", ["--fsvol"]),
    Call("unknown", [*SUBJECT, "--both", "x"]),
    Call("no-subject", ["--no-mask"]),
    Call("no-such-subject", SUBJECT),
    S("no-volume", SUBJECT, {"s1/": ""}),
    Call("no-such-mov", ["--mov", "x.mgz", "--reg", "y.lta"]),
    Call("no-such-reg", ["--reg", "y.lta", "--mov", "x.mgz"]),
    S("all", SUBJECT, CONTRAST_FILES),
    S("a-log-before", SUBJECT, {**CONTRAST_FILES, "s1/scripts/pctsurfcon.log": "before\n", "s1/scripts/pctsurfcon.log.old": "long before\n"}),
    S("subject-slash", ["--s", "s1/"], CONTRAST_FILES),
    S("fsvol", [*SUBJECT, "--fsvol", "nu", "--b", "nu.pct"], CONTRAST_FILES),
    S("mov", [*SUBJECT, "--mov", "other.mgz", "--fsvol", "none"], CONTRAST_FILES),
    S("reg-lta", ["--mov", "other.mgz", "--reg", "r.lta"], {**CONTRAST_FILES, "s2/surf/": "", "s2/scripts/": "", "s2/stats/": "", "r.lta": LTA}),
    S("reg-dat", ["--mov", "other.mgz", "--reg", "r.dat"], {**CONTRAST_FILES, "r.dat": "s1\n1\n1\n0.15\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\nround\n"}),
    S("reg-then-subject", ["--reg", "r.lta", "--s", "s1"], {**CONTRAST_FILES, "r.lta": LTA}),
    S("reg-two-words", ["--reg", "r.dat"], {**CONTRAST_FILES, "r.dat": "s1 and more\n1\n"}),
    S("reg-empty", ["--reg", "r.dat"], {**CONTRAST_FILES, "r.dat": ""}),
    S("left", [*SUBJECT, "--lh-only", "--no-mask", "--pial", "--neg", "--nearest", "--nolog"], CONTRAST_FILES),
    S("right", [*SUBJECT, "--no-lh", "--pos", "--trilin", "--mgz"], CONTRAST_FILES),
    S("neither", [*SUBJECT, "--no-lh", "--no-rh"], CONTRAST_FILES),
    S("distances", [*SUBJECT, "--lh-only", "--gm-proj-abs", "0.5", "--wm-proj-abs", "2", "--nii.gz"], CONTRAST_FILES),
    S("fraction", [*SUBJECT, "--lh-only", "--gm-proj-frac", "0.5"], CONTRAST_FILES),
    S("both-ways", [*SUBJECT, "--gm-proj-frac", "0.5", "--gm-proj-abs", "1"], CONTRAST_FILES),
    S("tmp", [*SUBJECT, "--lh-only", "--tmp", "@DIR@/new/t"], CONTRAST_FILES),
    S("no-cleanup-one-side", [*SUBJECT, "--rh-only", "--tmpdir", "@DIR@/t", "--nocleanup"], CONTRAST_FILES),
    S("no-scripts-folder", SUBJECT, {k: v for k, v in CONTRAST_FILES.items() if "scripts" not in k}),
    S("no-surf-folder", SUBJECT, {k: v for k, v in CONTRAST_FILES.items() if "surf" not in k}),
    S("first-fails", [*SUBJECT, "--tmp", "@DIR@/t"], CONTRAST_FILES, env={"FAIL": "mri_vol2surf:1"}),
    S("second-side-fails", [*SUBJECT, "--tmp", "@DIR@/t"], CONTRAST_FILES, env={"FAIL": "mri_vol2surf:4"}),
    S("concat-fails", [*SUBJECT, "--tmp", "@DIR@/t"], CONTRAST_FILES, env={"FAIL": "mri_concat"}),
    S("statistics-fail", [*SUBJECT, "--tmp", "@DIR@/t"], CONTRAST_FILES, env={"FAIL": "mri_segstats"}),
    real("real", "--s", "s1", "--tmp", "@DIR@/t"),
    real("real-pial", "--s", "s1", "--lh-only", "--pial", "--no-mask", "--neg", "--gm-proj-abs", "1", "--tmp", "@DIR@/t"),
]  # fmt: skip

DEFECTS = {
    "s1/scripts/": "", "s1/label/": "",
    **{f"s1/surf/{h}.{n}": n for h in ("lh", "rh") for n in ("orig.nofix", "defect_labels")},
    "s1/mri/orig.mgz": "o", "s1/mri/aseg.presurf.mgz": "a", "t.mgz": "t",
}  # fmt: skip
L4 = ["--lh", "s1/surf/lh.orig.nofix", "s1/surf/lh.defect_labels", "lh.points", "10"]
R4 = ["--rh", "s1/surf/rh.orig.nofix", "s1/surf/rh.defect_labels", "rh.points", "20"]
TO = ["--o", "out/seg.mgz", "--t", "t.mgz", "--tmp", "@DIR@/tmp1"]
DEFECT_SEGMENTATION = [
    Call("none", []),
    Call("help", ["--help"]),
    Call("version", ["--version"]),
    Call("no-value", ["--o"]),
    Call("three-values", ["--lh", "a", "b", "c"]),
    Call("unknown", ["--s", "s1", "--both"]),
    Call("no-such-subject", ["--s", "s9"]),
    S("no-surface-words", TO, DEFECTS),
    S("no-template", ["--o", "o.mgz", *L4], DEFECTS),
    S("missing-surface", [*TO, "--lh", "x", "y", "z", "1"], DEFECTS),
    S("subject", ["--s", "s1", "--tmp", "@DIR@/tmp1"], DEFECTS),
    S("subject-cortex", ["--s", "s1", "--cortex", "--tmp", "@DIR@/tmp1"], DEFECTS),
    S("subject-left", ["--subject", "s1", "--lh-only", "--cortex", "--tmp", "@DIR@/tmp1"], DEFECTS),
    S("subject-right", ["--s", "s1", "--rh-only", "--cortex", "--no-cortex", "--tmp", "@DIR@/tmp1"], DEFECTS),
    S("subject-log", ["--s", "s1", "--log", "my.log", "--tmp", "@DIR@/tmp1"], DEFECTS),
    S("both", [*TO, *L4, *R4], DEFECTS),
    S("right-first", [*TO, *R4, *L4], DEFECTS),
    S("right-alone", [*TO, *R4, "--nolog"], DEFECTS),
    S("own-log", [*TO, *L4, "--log", "my.log"], DEFECTS),
    S("cleanup-after-tmp", [*TO, *L4, "--cleanup"], {**DEFECTS, "tmp1/mine": "m"}),
    S("cortex-fails", ["--s", "s1", "--cortex", "--tmp", "@DIR@/tmp1"], DEFECTS, env={"FAIL": "mri_label2label"}),
    S("volume-fails", ["--s", "s1", "--tmp", "@DIR@/tmp1"], DEFECTS, env={"FAIL": "mri_label2vol:2"}),
    S("points-fail", ["--s", "s1", "--tmp", "@DIR@/tmp1"], DEFECTS, env={"FAIL": "mris_defects_pointset"}),
    S("ending", ["--s", "s1", "--lh-only", "--tmp", "@DIR@/tmp1"], {**DEFECTS, "s1/surf/lh.orig.nofix.gii": "g", "s1/surf/lh.defect_labels.gii": "g"}, env={"FS_GII": ".gii"}),
]  # fmt: skip

CALLS: dict[str, list[Call]] = {
    "vertexvol": VERTEX_VOLUME,
    "pctsurfcon": CONTRAST,
    "defect2seg": DEFECT_SEGMENTATION,
}
