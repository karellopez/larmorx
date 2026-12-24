# SPDX-License-Identifier: Apache-2.0
"""The classic stream's small programs as black boxes (open probe): FreeSurfer 8.2.0's official programs against a
candidate, on calls and files drawn at random.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs, never
reads them. The behaviour it checks is ``specs/freesurfer-classic-small.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

``--program``:

- ``talairach_afd``: Talairach transforms near and far from the training set, their numbers written in many
  forms, thresholds, the listing, a training folder with other numbers;
- ``mri_matrix_multiply``: one to four matrices in register, MNI and plain files, some inverted, every option,
  one or two outputs;
- ``extract_talairach_avi_QA.awk`` (run by the system's ``awk``): made registration logs.

    python -P validation/investigations/freesurfer-classic-small-probe/compare.py --program mri_matrix_multiply \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_matrix_multiply' \\
        [--modes reproduce,fix] [--random <n>] [--seed <s>]

The cases people chose (each option, message and failure) are in ``validation/probes/fs-classic-small/``. Run it
boxed.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

AFD = "talairach_afd"
MUL = "mri_matrix_multiply"
AWK = "extract_talairach_avi_QA.awk"
TRAINING = ("TalairachingMean.adf", "TalairachingCovariance.adf", "TalairachingProbas.adf")


def number(rng: np.random.Generator, x: float) -> str:
    """A number in one of the forms C's ``scanf`` and ``atof`` read."""
    k = int(rng.integers(0, 12))
    form = int(rng.integers(0, 8))
    if form == 0:
        return f"{round(x)}"
    if form == 1:
        return f"{x:.{k}e}"
    if form == 2:
        return f"{x:+.{k}f}"
    if form == 3:
        return f"{x:.{k}E}"
    if form == 4 and abs(x) < 1:
        return f"{x:.6f}".replace("0.", ".", 1)
    return f"{x:.{k + 1}f}"


def row(rng: np.random.Generator, values) -> str:
    gap = str(rng.choice([" ", "  ", "\t", " \t "]))
    return str(rng.choice(["", " "])) + gap.join(number(rng, float(v)) for v in values)


def transform(rng: np.random.Generator) -> np.ndarray:
    """A head's transform, most often: a rotation of a few degrees, scales near 1.1, a shift."""
    far = rng.random() < 0.3
    m = np.eye(4)
    m[:3, :3] = np.diag(rng.normal(1.1, 0.4 if far else 0.08, 3)) + rng.normal(size=(3, 3)) * (
        0.3 if far else 0.04
    )
    m[:3, 3] = rng.normal(size=3) * 20
    return m


def xfm(rng: np.random.Generator, m: np.ndarray) -> str:
    comment = str(rng.choice(["% made\n", "%made by a probe\n%again\n", ""]))
    end = str(rng.choice([";\n", ";", " ;\n"]))
    return (
        f"MNI Transform File\n{comment}\nTransform_Type = Linear;\nLinear_Transform =\n"
        + "\n".join(row(rng, r) for r in m[:3])
        + end
    )


def register(rng: np.random.Generator, m: np.ndarray, subject: str) -> str:
    head = [subject, *(number(rng, x) for x in rng.uniform(0.1, 5, 3))]
    last = str(rng.choice(["round\n", "tkregister\n", ""]))
    return "\n".join([*head, *(row(rng, r) for r in m)]) + "\n" + last


def drawn_afd(rng: np.random.Generator) -> Case:
    subject = rng.random() < 0.25
    words = ["-subj", "subjects/one"] if subject else ["-xfm", "t.xfm"]
    if rng.random() < 0.7:
        words += [str(rng.choice(["-T", "-threshold", "-t"])), number(rng, rng.uniform(0, 0.6))]
    words += ["-V"] if rng.random() < 0.6 else []
    folder = rng.random() < 0.35
    words += ["-afd", "afd"] if folder else []
    text = xfm(rng, transform(rng))
    scale = [rng.normal(1, 0.05, 9), rng.uniform(0.8, 1.3), rng.random(400)]
    count = int(rng.integers(1, 260))

    def prepare(d: Path) -> None:
        at = d / ("subjects/one/mri/transforms/talairach.xfm" if subject else "t.xfm")
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text, encoding="utf-8")
        if not folder:
            return
        # the distribution's training set with other numbers
        home = blackbox.workspace() / FS_HOME / "fsafd"
        (d / "afd").mkdir()
        mean, cov, _ = ((home / f).read_text(encoding="utf-8").split() for f in TRAINING)
        numbers = [[float(w) for w in t if w[:1] in "-.0123456789"] for t in (mean[-9:], cov[-81:])]
        (d / "afd" / TRAINING[0]).write_text(
            " ".join(f"{x * s:.6f}" for x, s in zip(numbers[0], scale[0], strict=True)) + "\n",
            encoding="utf-8",
        )
        (d / "afd" / TRAINING[1]).write_text(
            "\n".join(
                " ".join(f"{x * scale[1]:.8f}" for x in numbers[1][9 * k : 9 * k + 9])
                for k in range(9)
            )
            + "\n",
            encoding="utf-8",
        )
        (d / "afd" / TRAINING[2]).write_text(
            f"# nrows {count}\n# ncols 1\n"
            + "\n".join(f"{x:.6f}" for x in scale[2][:count])
            + "\n",
            encoding="utf-8",
        )

    return Case("", words, prepare=prepare)


def drawn_multiply(rng: np.random.Generator) -> Case:
    fsl = rng.random() < 0.3
    words = ["-v"] if rng.random() < 0.4 else []
    words += ["-fsl"] if fsl else []
    words += ["-bin"] if rng.random() < 0.1 else []
    words += ["-s", "bert"] if rng.random() < 0.3 else []
    files: dict[str, str] = {}
    for k in range(int(rng.integers(1, 5))):
        ending = "fsl" if fsl else str(rng.choice(["dat", "reg", "xfm"]))
        m = transform(rng)
        name = f"m{k}.{ending}"
        if ending == "xfm":
            files[name] = xfm(rng, m)
        elif ending == "fsl":
            files[name] = "\n".join(row(rng, r) for r in m) + "\n"
        else:
            files[name] = register(rng, m, str(rng.choice(["one", "sub-01", "fsaverage"])))
        words += ["-iim" if rng.random() < 0.35 else "-im", name]
    for k in range(int(rng.integers(1, 3))):
        ending = (
            "fsl"
            if fsl
            else str(rng.choice(["dat", "xfm", "xfm", "txt"], p=[0.45, 0.25, 0.25, 0.05]))
        )
        words += ["-om", f"o{k}.{ending}"]

    def prepare(d: Path) -> None:
        for name, text in files.items():
            (d / name).write_text(text, encoding="utf-8")

    return Case("", words, prepare=prepare)


def drawn_awk(rng: np.random.Generator) -> Case:
    logs = [f"log{k}" for k in range(int(rng.integers(1, 3)))]
    text = {}
    for name in logs:
        lines = []
        for _ in range(int(rng.integers(1, 6))):
            lines.append("parameters of the registration")
            if rng.random() < 0.8:
                lines.append("second partial in parameter space")
            for _ in range(int(rng.integers(0, 5))):
                n = 6 if rng.random() < 0.85 else int(rng.integers(1, 9))
                lines.append(row(rng, rng.normal(size=n) * 10.0 ** int(rng.integers(0, 6))))
            if rng.random() < 0.7:
                lines.append(f"eta,q  {number(rng, rng.random())} {number(rng, rng.normal() * 9)}")
        text[name] = "\n".join(lines) + "\n"

    def prepare(d: Path) -> None:
        for name, t in text.items():
            (d / name).write_text(t, encoding="utf-8")

    return Case("", logs, prepare=prepare)


def nothing(ws: Path, d: Path) -> None:
    """Every file of a case is drawn with it."""


def _probe(program: str, drawn, **kw) -> Probe:
    def cases(n: int, seed: int) -> list[Case]:
        return [blackbox.random_case(PROBES[program], k) for k in range(seed, seed + n)]

    return Probe(program=program, cases=cases, inputs={"small": nothing}, drawn=drawn, **kw)


PROBES = {
    AFD: _probe(AFD, drawn_afd),
    MUL: _probe(MUL, drawn_multiply),
    AWK: _probe(AWK, drawn_awk, command=("awk", "-f", f"@FS@/bin/{AWK}")),
}
TALAIRACH_AFD, MATRIX_MULTIPLY, AVI_QA = PROBES[AFD], PROBES[MUL], PROBES[AWK]

if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] != "--program" or sys.argv[2] not in PROBES:
        sys.exit(f"--program first: {', '.join(PROBES)}")
    chosen = PROBES[sys.argv[2]]
    del sys.argv[1:3]
    sys.exit(blackbox.main(chosen, __doc__))
