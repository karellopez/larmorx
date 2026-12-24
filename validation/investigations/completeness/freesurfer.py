# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs: the completeness table (``docs/completeness/freesurfer.md``). A first form, for
``mri_convert``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source for the names; the page it writes holds
names, lines and results only).

Nothing is typed by hand but the values an option is tried with where its kind of value is not enough
(:data:`VALUES`):

- **options**: every name the parser of ``mri_convert.cpp`` compares (``strcmp(argv[i], "<name>")``), each alias a row; what it
  takes is read from the calls that follow (``get_ints``, ``get_floats``, ``get_string`` with their counts);
- **values**: every word the source compares with a string an option gave (``strcmp(StrLower(<variable>), "<word>")``);
- **formats**: every name ``string_to_type`` knows, written (``-ot <name>``) from a small volume and read back
  (``-it <name>``) from what FreeSurfer wrote.

Each row is one run of the official program and of the replica (``reproduce``) on the same small volume, compared as
the program's own probe compares them (:mod:`larmorx_validation.freesurfer.blackbox`: exit status, both streams, every
file); the states are ``completeness_table.py``'s. A row in *both fail* with a note *the value tried* says only that
both refuse that value alike.

    boxed.sh 12 python -P validation/investigations/completeness/freesurfer.py --larmorx <larmorx-freesurfer> \\
        [--jobs 3] [--out docs/completeness/freesurfer.md]
"""

from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import re
import shutil
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer import blackbox
from larmorx_validation.freesurfer.blackbox import Case, Probe
from larmorx_validation.oracle_cache.store import workspace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from completeness_table import Row, render

SOURCE = "tags/freesurfer-8.2.0"
#: What an option is tried with, by its name without dashes, where a number or a file name at random says little.
VALUES = {
    "reorder": "1 -3 2", "r": "1 -3 2", "reorder4": "1 2 3 4", "r4": "1 2 3 4", "shift": "1 0 2",
    "left-right-mirror": "lh", "left-right-keep": "rh", "left-right-swap-label-table": "x.txt x.txt",
    "in_type": "mgz", "it": "mgz", "out_type": "nii", "ot": "nii", "template_type": "mgz", "tt": "mgz",
    "out_data_type": "short", "odt": "short", "resample_type": "nearest", "rt": "nearest",
    "in_orientation": "LIA", "out_orientation": "RAS", "in_like": "mask.mgz", "il": "mask.mgz", "io": "LIA", "oo": "RAS",
    "reslice_like": "like.mgz", "rl": "like.mgz", "like": "like.mgz", "template_info": "",
    "apply_transform": "t.xfm", "at": "t.xfm", "T": "t.xfm", "apply_inverse_transform": "t.xfm", "ait": "t.xfm",
    "in_i_size": "2", "in_j_size": "2", "in_k_size": "2", "slice-crop": "2 5", "crop": "6 5 4", "cropsize": "6 5 4",
    "out_i_count": "9", "out_j_count": "9", "out_k_count": "9", "oni": "9", "onj": "9", "onk": "9", "oic": "9",
    "ojc": "9", "okc": "9", "frame": "0", "f": "0", "frame_rate": "2", "fsubsample": "0 1 1", "nskip": "1",
    "ndrop": "1", "nth": "0", "mid-frame": "", "upsample": "2", "downsample2": "", "fwhm": "3", "scale": "2",
    "threads": "2", "color_file": "lut.txt", "ctab": "lut.txt", "split": "", "erode-seg": "1",
    "dil-seg-mask": "mask.mgz", "dil-seg": "1", "cutends": "2", "slice-bias": "0.1", "smooth_parcellation": "",
    "in_stats_table": "", "mra": "", "vote": "", "conform_size": "2", "cs": "2", "conform-voxsize": "2",
}  # fmt: skip
#: Values that decide what the small volume can show for the words of ``-rt`` and ``-odt`` (a resampling).
WITH = {"resample_type": ["-vs", "1.5", "1.5", "1.5"], "out_data_type": ["-ns", "1"]}


@dataclasses.dataclass(frozen=True)
class Block:
    """One branch of the parser: its names, its line, what it takes, the variables its strings go to."""

    names: tuple[str, ...]
    line: int
    takes: tuple[str, ...]
    variables: tuple[str, ...]


def blocks(text: str) -> list[Block]:
    """The parser's branches, in the source's order."""
    marks = [m for m in re.finditer(r"(?:else )?if\s*\(\s*strcmp\(argv\[i\],", text)]
    out = []
    for k, m in enumerate(marks):
        end = marks[k + 1].start() if k + 1 < len(marks) else m.start() + 1500
        part = text[m.start() : end]
        head = part[: part.index("{")] if "{" in part else part
        names = tuple(dict.fromkeys(re.findall(r'strcmp\(argv\[i\],\s*"([^"]+)"', head)))
        takes: list[str] = []
        for kind, n in re.findall(r"get_(int|float)s\(argc, argv, &i, [^,]+, (\d+)\)|XX", part):
            takes += [kind] * int(n)
        strings = re.findall(r"get_string\(argc, argv, &i, ([\w\[\]]+)\)", part)
        # (the calls' order: strings after numbers happens in no branch that mixes them)
        takes += ["string"] * len(strings)
        out.append(Block(names, text.count("\n", 0, m.start()) + 1, tuple(takes), tuple(strings)))
    return out


def words_of(b: Block, name: str) -> list[str]:
    given = VALUES.get(name.lstrip("-"))
    if given is not None:
        return given.split()
    return [{"int": "1", "float": "1.5", "string": "x.txt"}[t] for t in b.takes]


#: Values tried after an option whose own ones FreeSurfer refuses (the parser takes some of them by hand:
#: ``argv[i + 1]``).
OTHERS = (["2"], ["x.txt"], ["2", "2"], ["2", "2", "2"], ["x.txt", "x.txt"])


def inputs(ws: Path, d: Path) -> None:
    """A volume of 10 x 9 x 8 voxels and two frames, another grid, a transform, a table of numbers and one of colours."""
    rng = np.random.default_rng(1)
    aff = np.array([[-2.0, 0, 0, 10], [0, 0, 2.5, -10], [0, -2.0, 0, 9], [0, 0, 0, 1]])
    two = rng.integers(0, 200, (10, 9, 8, 2)).astype(np.float32)
    nb.save(nb.MGHImage(two, aff), str(d / "two.mgz"))
    nb.save(nb.MGHImage(two[..., 0], aff), str(d / "in.mgz"))
    nb.save(nb.MGHImage((two[..., 0] > 90).astype(np.uint8), aff), str(d / "mask.mgz"))
    like = np.diag([1.5, 1.5, 3.0, 1.0])
    like[:3, 3] = (-9, -9, -9)
    nb.save(nb.MGHImage(np.zeros((12, 12, 6), np.uint8), like), str(d / "like.mgz"))
    (d / "x.txt").write_text("1 0 0 1\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", encoding="utf-8")
    (d / "lut.txt").write_text("0 Unknown 0 0 0 0\n1 One 9 8 7 0\n", encoding="utf-8")
    (d / "t.xfm").write_text(
        "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n"
        " 1 0 0 1.5\n 0 1 0 0\n 0 0 1 -2;\n",
        encoding="utf-8",
    )


def mask(text: str) -> str:
    return re.sub(r"PlatformVersion: \S+", "PlatformVersion: V", text)


#: Options after which the program prints what its memory held: only the exit status is compared, and the run not stored.
MEMORY = ("--upsample",)
#: Diagnostic settings: the official program is never given them (its licence check would print the licence file).
REFUSED = ("--diag", "--diag-debug")
PROBE = Probe(
    program="mri_convert", cases=lambda *_: [], inputs={"small": inputs}, mask=mask, refused=REFUSED
)


def judge(
    a: argparse.Namespace, ws: Path, given: Path, words: list[str], keep: Path | None = None
) -> tuple[str, str]:
    """The state of one call and its detail; ``keep``: FreeSurfer's output files copied there."""
    if words[0].lower() in REFUSED:
        return (
            "no case",
            "a diagnostic setting, never given to the official program: written from the source",
        )
    memory = words[0] in MEMORY
    case = Case("row", words, memory=memory)
    with tempfile.TemporaryDirectory(dir=a.work) as t:
        root = Path(t)
        sides = []
        for cand in (
            None,
            [
                str(a.larmorx),
                "--n-threads",
                "1",
                "--upstream-defects",
                "reproduce",
                "freesurfer",
                "mri_convert",
            ],
        ):
            sides.append(blackbox.run_side(PROBE, case, cand, given, root, ws, timeout=120))
        fs, lx = sides
        if keep is not None:
            for name, p in fs[4].items():
                (keep / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(p, keep / name)
        diffs = [d for _, d in blackbox.differences(case, "reproduce", fs, lx, PROBE)]
        if not diffs:
            if fs[0] == 0 and fs[4]:
                return "same", "its report holds memory: the exit status compared" if memory else ""
            last = [ln for ln in (fs[2] + fs[1]).splitlines() if ln.strip()]
            how = f"exit {fs[0]}: {last[-1].strip()[:90] if last else ''}"
            return ("same", "writes no file, as FreeSurfer") if fs[0] == 0 else ("both fail", how)
        said = lx[2] + lx[1]
        if m := re.search(r"[^\n]*(?:not ported yet|not supported)[^\n]*", said):
            return "refused", m[0].strip()[:160]
        if fs[0] == 0 and lx[0] != 0:
            return "fails", f"exit {lx[0]}: {diffs[0][:160]}"
        return "differs", "; ".join(diffs)[:220]


def judge_option(
    a: argparse.Namespace, ws: Path, given: Path, words: list[str], section: str
) -> tuple[str, str, list[str]]:
    """:func:`judge`, with other values while FreeSurfer refuses the option's: the first it takes, else the first tried."""
    refused = ("both fail", "differs")
    first = (*judge(a, ws, given, words), words)
    if section != "options" or first[0] not in refused:
        return first
    for other in OTHERS:
        w = [words[0], *other, *words[-2:]]
        got = (*judge(a, ws, given, w), w)
        if got[0] not in refused:
            return got
    return first


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--larmorx", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--out", type=Path)
    a = ap.parse_args()
    a.larmorx = a.larmorx.resolve()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    src = (ws / SOURCE / "mri_convert/mri_convert.cpp").read_text(
        encoding="utf-8", errors="replace"
    )
    kinds = (ws / SOURCE / "utils/mri_identify.cpp").read_text(encoding="utf-8", errors="replace")
    a.work = ws / "oracles/inputs/completeness-mri-convert"
    shutil.rmtree(a.work, ignore_errors=True)
    given = a.work / "small"
    given.mkdir(parents=True)
    inputs(ws, given)
    todo: list[tuple[str, str, str, list[str]]] = []
    parsed = blocks(src)
    taken: dict[str, Block] = {}
    for b in parsed:
        for v in b.variables:
            taken.setdefault(v, b)
        for name in b.names:
            source = (
                "two.mgz"
                if re.search(r"frame|^-f$|skip|drop|mid|split|sub|4$|nth|fwhm", name)
                else "in.mgz"
            )
            todo.append(("options", f"`{name}`" + (f" ({', '.join(b.takes)})" if b.takes else ""),
                         f"mri_convert.cpp:{b.line}", [name, *words_of(b, name), source, "out.mgz"]))  # fmt: skip
    for m in re.finditer(r'strcmp\((?:StrLower\()?(\w+)\)?, "(\w+)"\) == 0', src):
        var, word = m[1], m[2]
        opt = next((b for v, b in taken.items() if v.startswith(var.replace("_string", ""))), None)
        if opt is None or var == "argv":
            continue
        line = src.count("\n", 0, m.start()) + 1
        extra = WITH.get(var.replace("_string", ""), [])
        todo.append(("values", f"`{opt.names[-1]} {word}`", f"mri_convert.cpp:{line}",
                     [opt.names[-1], word, *extra, "in.mgz", "out.mgz"]))  # fmt: skip
    body = kinds[kinds.index("int string_to_type(") : kinds.index("/* end string_to_type() */")]
    first = kinds.count("\n", 0, kinds.index("int string_to_type(")) + 1
    names = [
        (m[1], first + body.count("\n", 0, m.start()))
        for m in re.finditer(r'strcmp\(ls, "(\w+)"\)', body)
    ]
    rows: list[Row] = []
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for (section, item, where, _), (state, detail, words) in zip(
            todo, pool.map(lambda t: judge_option(a, ws, given, t[3], t[0]), todo), strict=True
        ):
            tried = " ".join(words[:-2])
            rows.append(
                Row(
                    "mri_convert",
                    section,
                    item,
                    where,
                    state,
                    f"{detail} (tried: `{tried}`)" if state != "same" else detail,
                )
            )

        def formats(n: tuple[str, int]) -> list[Row]:
            name, line = n
            back = Path(tempfile.mkdtemp(dir=a.work))
            shutil.copytree(given, back / "in")
            w = judge(a, ws, given, ["-ot", name, "in.mgz", f"out.{name}"], keep=back / "in")
            out = [Row("mri_convert", "written", f"`-ot {name}`", f"mri_identify.cpp:{line}", *w)]
            if any((back / "in").glob("out*")):
                r = judge(a, ws, back / "in", ["-it", name, f"out.{name}", "back.mgz"])
            else:
                r = (
                    ("both fail", "nothing to read: FreeSurfer writes none")
                    if w[0] == "both fail"
                    else ("no case", "nothing to read")
                )
            out.append(Row("mri_convert", "read", f"`-it {name}`", f"mri_identify.cpp:{line}", *r))
            shutil.rmtree(back)
            return out

        pairs = list(pool.map(formats, names))
    rows += [p[0] for p in pairs] + [p[1] for p in pairs]
    shutil.rmtree(a.work)
    page = render(
        "FreeSurfer: what is complete and what is not",
        ["What FreeSurfer 8.2.0's programs do, beside what larmorx's replicas do of it. A first form: `mri_convert`. Made by",
         "`validation/investigations/completeness/freesurfer.py` from the original's source and runs of both programs on one",
         "small volume. Not edited by hand. *both fail* says how the original refuses the value tried."],
        rows,
        ["Formats that are only read (DICOM, Siemens, GE, Bruker, AFNI, ...) show here as what `-it` does with a file FreeSurfer",
         "wrote; their own files are the programs' probes' (`docs/validation/freesurfer-*.md`)."],
    )  # fmt: skip
    if a.out:
        a.out.parent.mkdir(parents=True, exist_ok=True)
        a.out.write_text(page, encoding="utf-8")
    else:
        print(page)
    done = sum(r.complete for r in rows)
    print(f"mri_convert: {len(rows)} items, {done} complete, {len(rows) - done} open")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
