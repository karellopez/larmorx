# SPDX-License-Identifier: Apache-2.0
"""What ANTs' 13 programs do and what larmorx does of it: docs/completeness/ants.md.

    python -P validation/investigations/completeness/ants.py --larmorx target/release/larmorx

Every row comes from the originals' source (tags/ANTs-v2.6.5, tags/ITK-v5.4.5), from the list
of image formats the oracle's build registers, from the parity suites' cases, or from a run of
both programs on a small image; see README.md beside this file. Run it in a memory box
(scripts/orchestration/boxed.sh).
"""

from __future__ import annotations

import argparse
import importlib
import re
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from completeness_probe import Run, run, state
from completeness_table import Row, render
from image_math_operands import OPERANDS

#: program -> (the parity suites whose cases run it, source files whose compared names are its)
PROGRAMS: dict[str, tuple[tuple[str, ...], tuple[str, ...]]] = {
    "ImageMath": (("ants_image_math",), ()),
    "ThresholdImage": (("ants_threshold_image",), ("ThresholdImage.cxx",)),
    "MultiplyImages": (("ants_multiply_images",), ("MultiplyImages.cxx",)),
    "SmoothImage": (("ants_smooth_image",), ("SmoothImage.cxx",)),
    "ResampleImage": (("ants_resample_image",), ("ResampleImage.cxx",)),
    "ResampleImageBySpacing": (
        ("ants_resample_image_by_spacing",),
        ("ResampleImageBySpacing.cxx",),
    ),
    "N4BiasFieldCorrection": (("ants_n4",), ("N4BiasFieldCorrection.cxx",)),
    "DenoiseImage": (("ants_denoise",), ("DenoiseImage.cxx",)),
    "Atropos": (("ants_atropos",), ("Atropos.cxx",)),
    "antsAI": (("ants_ai",), ("antsAI.cxx",)),
    "antsAffineInitializer": (("ants_affine_initializer",), ("antsAffineInitializer.cxx",)),
    "antsApplyTransforms": (
        ("ants_apply_transforms",),
        ("antsApplyTransforms.cxx", "../Utilities/antsUtilities.h", "make_interpolator_snip.tmpl"),
    ),
    "antsRegistration": (
        ("ants_registration", "ants_registration_corrections"),
        (
            "antsRegistration.cxx",
            "antsRegistrationTemplateHeader.h",
            "itkantsRegistrationHelper.h",
            "itkantsRegistrationHelper.hxx",
        ),
    ),
}
#: Programs whose options ANTs' CommandLineParser reads.
MENU = {
    "N4BiasFieldCorrection",
    "DenoiseImage",
    "Atropos",
    "antsAI",
    "antsApplyTransforms",
    "antsRegistration",
}
THREADS = {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1"}


def workspace() -> Path:
    for p in Path(__file__).resolve().parents:
        if (p / "oracles/ants-2.6.5/bin").is_dir():
            return p
    raise SystemExit("no workspace with oracles/ants-2.6.5 above this file")


# --- the originals' source ----------------------------------------------------------------------


def strings(expr: str) -> str:
    """The text of C++ string literals joined, as ``std::string("a") + std::string("b")``."""
    return "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', expr))


def without_comments(text: str) -> str:
    """The source with its ``//`` comments blanked (the lines keep their numbers): options a
    program declares only in a comment do not exist."""
    return re.sub(r"^\s*//.*$", "", text, flags=re.M)


def menu_options(text: str) -> list[tuple[str, str, int, list[str]]]:
    """(long, short, line, usages) of every option a program declares."""
    out = []
    for block in re.finditer(r"OptionType::New\(\);(.*?)parser->AddOption", text, re.S):
        body = block[1]
        long = re.search(r'SetLongName\("([^"]*)"\)', body)
        short = re.search(r"SetShortName\('(.)'\)", body)
        usages = [
            strings(u) for u in re.findall(r"SetUsageOption\(\s*\d+\s*,(.*?)\)\s*;", body, re.S)
        ]
        line = text.count("\n", 0, block.start()) + 1
        out.append((long[1] if long else "", short[1] if short else "", line, usages))
    return out


def compared_names(files: list[Path]) -> dict[str, str]:
    """name -> file:line of every string a program compares a word of its command line with."""
    out: dict[str, str] = {}
    for f in files:
        if not f.is_file():
            continue
        for n, line in enumerate(f.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            for m in re.finditer(
                r'==\s*(?:std::string\()?"([\w.-]+)"|strn?cmp\([^"]*"([\w.-]+)"', line
            ):
                name = m[1] or m[2]
                if name not in ("--help", "-h"):
                    out.setdefault(name, f"{f.name}:{n}")
    return out


def functions(text: str) -> dict[str, tuple[int, int, str]]:
    """name -> (first line, number of lines, body) of every ``f(int argc, char * argv[])``."""
    starts = [
        (m[1], text.count("\n", 0, m.start()) + 1, m.start())
        for m in re.finditer(
            r"^(\w+)\((?:unsigned )?int +(?:argc|itkNotUsed\(argc\)|/\*argc \*/), +char \*+ *(?:argv|/\*)",
            text,
            re.M,
        )
    ]
    ends = [s[2] for s in starts[1:]] + [len(text)]
    out = {}
    for (name, line, start), end in zip(starts, ends, strict=True):
        body = text[start:end]
        out[name] = (line, body.count("\n"), body)
    return out


def operations(ants: Path) -> list[tuple[str, tuple[int, ...], str, int, int]]:
    """(operation, dimensions, function, line, lines) from ImageMath's dispatch tables."""
    text = (ants / "Examples/ImageMath_Templates.hxx").read_text(encoding="utf-8")
    funcs = functions(text)
    tables: dict[str, tuple[int, ...]] = {
        "ImageMathHelperAll": (2, 3, 4),
        "ImageMathHelper2DOnly": (2,),
        "ImageMathHelper2DOr3D": (2, 3),
        "ImageMathHelper3DOr4D": (3, 4),
        "ImageMathHelper3DOnly": (3,),
        "ImageMathHelper4DOnly": (4,),
    }
    out: dict[str, tuple[tuple[int, ...], str, int, int]] = {}
    for table, dims in tables.items():
        for m in re.finditer(
            r'if \(operation == "([^"]+)"\)\s*\{\s*(?:return )?(\w+)<', funcs[table][2]
        ):
            line, lines, _ = funcs.get(m[2], (0, 0, ""))
            if m[1] not in out:
                out[m[1]] = (dims, m[2], line, lines)
    return [(k, *v) for k, v in out.items()]


def format_extensions(itk: Path, registry: Path) -> dict[str, tuple[list[str], list[str]]]:
    """image IO -> (read extensions, write extensions), for the IOs the build registers."""
    names = re.findall(r"(\w+)ImageIOFactoryRegister__Private,", registry.read_text())
    out: dict[str, tuple[list[str], list[str]]] = {}
    for name in dict.fromkeys(names):
        found = sorted(itk.glob(f"Modules/*/*/src/itk{name}ImageIO.cxx"))
        found += sorted(itk.glob(f"Modules/*/*/*/src/itk{name}ImageIO.cxx"))
        text = found[0].read_text(encoding="utf-8", errors="replace") if found else ""
        read = re.findall(r'AddSupportedReadExtension\("([^"]+)"\)', text)
        write = re.findall(r'AddSupportedWriteExtension\("([^"]+)"\)', text)
        for array, items in re.findall(r"(\w*[eE]xtensions)\[\]\s*=\s*\{(.*?)\}", text, re.S):
            exts = re.findall(r'"([^"]+)"', items)
            loop = re.search(rf"for \([^)]*: {array}\)\s*\{{(.*?)\}}", text, re.S)
            body = loop[1] if loop else ""
            if "ReadExtension" in body:
                read += exts
            if "WriteExtension" in body:
                write += exts
        if name == "MGH":  # it tests the names itself (CanReadFile, CanWriteFile)
            exts = sorted(set(re.findall(r'"(\.mg[hz]|\.mgh\.gz)"', text)))
            read, write = exts, exts
        out[name] = (list(dict.fromkeys(read)), list(dict.fromkeys(write)))
    return out


# --- the parity suites --------------------------------------------------------------------------


def case_words(program: str, failing: bool = False) -> list[list[str]]:
    """The command lines of the parity cases that compare a result of ``program``; with
    ``failing``, those of the cases both programs must reject."""
    out = []
    for name in PROGRAMS[program][0]:
        module = importlib.import_module(f"larmorx_validation.parity.{name}")
        suite = module.suite()
        for tier in ("full", "panel"):
            for case in suite.cases(tier):
                p = case.payload
                expect = getattr(p, "expect", "pass")
                fails = expect == "error" or getattr(p, "expect_error", False)
                if expect in ("divergence", "guard") or fails != failing:
                    continue
                if getattr(p, "program", program) != program:
                    continue
                words = list(getattr(p, "args", ()) or getattr(p, "raw", ()) or ())
                if not words and hasattr(p, "interpolation"):  # antsApplyTransforms' scenarios
                    words = ["-d", "3", "-i", p.image, "-r", p.reference, "-n", p.interpolation]
                    for path, invert in p.transforms:
                        words += ["-t", f"[{path},1]" if invert else path]
                    words += [*p.extra, "-o", "out.nii.gz"]
                if words:
                    out.append(words)
    return out


def option_values(words: list[str], long: str, short: str) -> Iterator[str]:
    """The values a command line gives an option (``--long v``, ``-s v``, ``-s [a, b]``)."""
    names = {n for n in (f"--{long}" if long else "", f"-{short}" if short else "") if n}
    i = 0
    while i < len(words):
        if words[i] in names:
            i += 1
            value = []
            while i < len(words) and not re.match(r"--?[A-Za-z]", words[i]):
                value.append(words[i])
                i += 1
            yield " ".join(value)
        else:
            i += 1


def parameters(value: str) -> list[str]:
    """The parameters in a value's outer brackets."""
    m = re.search(r"\[(.*)\]", value)
    if not m:
        return []
    out, depth, word = [], 0, ""
    for c in m[1]:
        if c == "," and depth == 0:
            out.append(word)
            word = ""
            continue
        depth += (c in "[{") - (c in "]}")
        word += c
    return [*out, word]


def usage_items(usage: str) -> list[str]:
    """The values one usage line names: ``2/3/4`` is three; a bracketed form is one."""
    if "[" in usage or "/" not in usage:
        return [usage]
    return [u.strip("()") for u in usage.split("/") if u.strip("()") not in ("", "...")]


def matches(item: str, value: str) -> bool:
    """Whether a case's value is the usage's form."""
    name = item.split("[")[0]
    if "[" in item:
        return value.startswith(name + "[") if name else value.startswith("[")
    literal = re.fullmatch(
        r"[A-Z][A-Za-z]+|true|false|\d+|u?char|short|int|float|double|default", name
    )
    if literal:
        return value.lower() == name.lower()
    return bool(value) and not value.startswith("[")


def menu_rows(program: str, ants: Path, cases: list[list[str]]) -> list[Row]:
    rows = []
    source = ants / "Examples" / f"{program}.cxx"
    text = without_comments(source.read_text(encoding="utf-8"))
    for long, short, line, usages in menu_options(text):
        label = " ".join(
            x for x in (f"-{short}" if short else "", f"--{long}" if long else "") if x
        )
        values = [v for w in cases for v in option_values(w, long, short)]
        where = f"{source.name}:{line}"
        if not usages:
            n = len(values)
            rows.append(_case_row(program, f"`{label}`", where, n))
        for usage in dict.fromkeys(usages):
            for item in usage_items(usage):
                hits = [v for v in values if matches(item, v)]
                rows.append(_case_row(program, f"`{label} {item}`", where, len(hits)))
                if "[" in item and hits:
                    # The parameters no case gives, each as unproven as such a value.
                    given = max(len(parameters(v)) for v in hits)
                    name = item.split("[")[0]
                    for k, parameter in enumerate(parameters(item)[given:], given + 1):
                        what = f"`{label} {name}[...]` parameter {k}: `{parameter}`"
                        rows.append(_case_row(program, what, where, 0))
    return rows


def _case_row(program: str, item: str, where: str, n: int) -> Row:
    state = "cases" if n else "no case"
    return Row(program, "options and values", item, where, state, f"{n} cases" if n else "")


def name_rows(program: str, ants: Path, cases: list[list[str]]) -> list[Row]:
    files = [ants / "Examples" / f for f in PROGRAMS[program][1]]
    text = "\n".join(" ".join(w) for w in cases).lower()
    rows = []
    for name, where in compared_names(files).items():
        # A file name's ending is met at the end of a name, any other word on its own.
        before = "" if name.startswith(".") else r"(?<![\w.])"
        n = len(re.findall(rf"{before}{re.escape(name.lower())}(?![\w.])", text))
        rows.append(
            Row(
                program,
                "names the source compares",
                f"`{name}`",
                where,
                "cases" if n else "no case",
                f"{n} uses" if n else "",
            )
        )
    return rows


def positional_rows(program: str, ants: Path, cases: list[list[str]]) -> list[Row]:
    """The arguments a program reads by position, and the numbers its ``switch`` knows."""
    source = ants / "Examples" / f"{program}.cxx"
    lines = source.read_text(encoding="utf-8").splitlines()
    seen: dict[int, tuple[int, str]] = {}
    known: dict[tuple[int, str], int] = {}
    current = 0
    variables: dict[str, int] = {}
    for n, line in enumerate(lines, 1):
        for m in re.finditer(r"(\w+)?\(?(?:std::string\()?\*?argv\[(\d)\]", line):
            seen.setdefault(int(m[2]), (n, m[1] or ""))
        if m := re.search(r"(\w+) = std::stoi\(argv\[(\d)\]\)", line):
            variables[m[1]] = int(m[2])
        if m := re.search(r"switch \((?:std::stoi\(argv\[(\d)\]\)|(\w+))\)", line):
            current = int(m[1]) if m[1] else variables.get(m[2], 0)
        if (m := re.match(r"\s*case (\d+):", line)) and current:
            known.setdefault((current, m[1]), n)
    rows = []
    for k, (n, how) in sorted(seen.items()):
        if k == 0:
            continue
        count = sum(len(w) >= k for w in cases)
        rows.append(_case_row(program, f"argument {k} ({how})", f"{source.name}:{n}", count))
    for (k, value), n in sorted(known.items()):
        count = sum(len(w) >= k and w[k - 1] == value for w in cases)
        rows.append(_case_row(program, f"argument {k} = {value}", f"{source.name}:{n}", count))
    return rows


# --- runs of both programs ----------------------------------------------------------------------


def command(program: str, dim: int, a: str, b: str, mask: str, ext: str) -> list[str]:
    """A small command line of ``program`` on images ``a`` and ``b``, writing ``{out}/o<ext>``."""
    d, out = str(dim), "{out}/o" + ext
    return {
        "ImageMath": [d, out, "m", a, "2"],
        "ThresholdImage": [d, a, out, "20", "70"],
        "MultiplyImages": [d, a, "2", out],
        "SmoothImage": [d, a, "1", out],
        "ResampleImage": [d, a, out, "x".join(["7"] * dim), "1", "0"],
        "ResampleImageBySpacing": [d, a, out, *["1.5"] * dim],
        "N4BiasFieldCorrection": ["-d", d, "-i", a, "-o", out, "-s", "1", "-c", "[2,0]"],
        "DenoiseImage": ["-d", d, "-i", a, "-o", out, "-r", "1"],
        "Atropos": [
            *("-d", d, "-a", a, "-x", mask),
            # (without -r 0 Atropos seeds its random numbers from the clock)
            *("-i", "KMeans[2]", "-c", "[1,0]", "-r", "0", "-o", out),
        ],
        "antsAI": [
            *("-d", d, "-m", f"Mattes[{a},{b},16]", "-t", "Rigid[0.1]", "-s", "[180,0.1]"),
            *("-c", "1", "-o", "{out}/o.mat"),
        ],
        "antsAffineInitializer": [d, a, b, "{out}/o.mat", "180", "0.1", "0", "1"],
        "antsApplyTransforms": ["-d", d, "-i", a, "-r", b, "-t", "identity", "-o", out],
        "antsRegistration": [
            *("-d", d, "-m", f"MeanSquares[{a},{b},1]", "-t", "Translation[0.1]", "-c", "2"),
            *("-s", "0", "-f", "1", "-o", "[{out}/o," + out + "]"),
        ],
    }[program]


def make_images(folder: Path) -> None:
    """Small images of each dimension and kind, as NIfTI."""
    rng = np.random.default_rng(20261223)
    for dim in (1, 2, 3, 4, 5):
        shape = (9, 10, 8, 6, 2)[:dim]
        x = rng.integers(1, 100, shape).astype(np.float32)
        affine = np.diag([1.0, 1.0, 1.0, 1.0])
        for name, data in (
            (f"scalar{dim}", x),
            (f"uint8-{dim}", x.astype(np.uint8)),
            (f"mask{dim}", (x > 5).astype(np.uint8)),
        ):
            nib.save(nib.Nifti1Image(data, affine), folder / f"{name}.nii.gz")
        if dim > 4:
            continue
        for kind, k, code in (("vector", dim, "vector"), ("tensor", 6, "symmetric matrix")):
            grid = shape + (1,) * (4 - dim)
            values = rng.integers(1, 100, (*grid, k)).astype(np.float32)
            img = nib.Nifti1Image(values, affine)
            img.header.set_intent(code, (3,) if kind == "tensor" else (), "")
            nib.save(img, folder / f"{kind}{dim}.nii.gz")


class Runner:
    """Runs a command line with the oracle and with larmorx, in folders of its own."""

    def __init__(self, oracle: Path, larmorx: Path, scratch: Path) -> None:
        self.oracle, self.larmorx, self.scratch = oracle, larmorx, scratch
        self.crmath = workspace() / "oracles/core-math-preload/libcrmath.so"

    def pair(self, job: int, program: str, args: list[str]) -> tuple[Run, str, str]:
        """The original's run, and the state and detail of the comparison. Where only the last
        bit of glibc's functions differs, the original runs again with correctly rounded ones
        (``scripts/build_crmath_preload.sh``)."""
        out = self.scratch / f"job{job}" / "out"
        original = [str(self.oracle / program), *args]
        a = run(original, out, THREADS)
        env = {**THREADS, "LARMORX_UPSTREAM_DEFECTS": "reproduce"}
        b = run([str(self.larmorx), "ants", program, *args], out, env)
        s, detail = state(a, b)
        if s == "differs" and a.wrote and self.crmath.is_file():
            rounded = run(original, out, {**THREADS, "LD_PRELOAD": str(self.crmath)})
            if rounded.files == b.files:
                s, detail = "same", "with correctly rounded maths preloaded into the original"
        return a, s, detail


def image_kind_rows(r: Runner, images: Path, pool: ThreadPoolExecutor) -> list[Row]:
    jobs = []
    for program in PROGRAMS:
        for dim in (1, 2, 3, 4, 5):
            for kind in ("scalar", "vector", "tensor"):
                if not (images / f"{kind}{dim}.nii.gz").is_file():
                    continue
                a = str(images / f"{kind}{dim}.nii.gz")
                args = command(program, dim, a, a, str(images / f"mask{dim}.nii.gz"), ".nii.gz")
                jobs.append((program, f"{dim}D {kind} image", args))
        if program == "antsApplyTransforms":
            for e, name in enumerate(
                ("scalar", "vector", "tensor", "time series", "multichannel", "five-dimensional")
            ):
                for dim in (2, 3, 4):
                    kind = {1: f"vector{dim}", 2: f"tensor{dim}", 5: "scalar5"}.get(e)
                    kind = kind or (f"scalar{dim + 1}" if e in (3, 4) else f"scalar{dim}")
                    a = str(images / f"{kind}.nii.gz")
                    ref = str(images / f"scalar{dim}.nii.gz")
                    args = command(program, dim, a, ref, "", ".nii.gz")
                    jobs.append((program, f"-e {e} ({name}), -d {dim}", [*args, "-e", str(e)]))
    results = pool.map(lambda j: r.pair(j[0], j[1][0], j[1][2]), enumerate(jobs))
    rows = []
    for (program, item, _), (a, s, detail) in zip(jobs, results, strict=True):
        rows.append(
            Row(program, "dimensions and image kinds", item, _did(a), s, detail),
        )
    return rows


def _did(a: Run) -> str:
    if a.wrote:
        return "writes " + ", ".join(a.files)
    return f"exit {a.code}" if a.code >= 0 else f"signal {-a.code}"


def format_rows(
    r: Runner,
    images: Path,
    formats: dict[str, tuple[list[str], list[str]]],
    pool: ThreadPoolExecutor,
) -> list[Row]:
    """Every extension written (ImageMath in 2D, 3D and 4D, in float and in unsigned char; the
    other programs once) and read back by every program."""
    rows: list[Row] = []
    jobs = []
    for io, (_, write) in formats.items():
        for ext in dict.fromkeys(e.lower() for e in write):
            for dim in (2, 3, 4):
                a = str(images / f"scalar{dim}.nii.gz")
                jobs.append(
                    (
                        "ImageMath",
                        f"{io} `{ext}`, {dim}D float",
                        ext,
                        dim,
                        [str(dim), "{out}/o" + ext, "m", a, "2"],
                    )
                )
                u = str(images / f"uint8-{dim}.nii.gz")
                jobs.append(
                    (
                        "ThresholdImage",
                        f"{io} `{ext}`, {dim}D (its own pixel type)",
                        ext,
                        dim,
                        [str(dim), u, "{out}/o" + ext, "20", "70"],
                    )
                )
    results = list(pool.map(lambda j: r.pair(1000 + j[0], j[1][0], j[1][4]), enumerate(jobs)))
    for (program, item, _ext, _dim, _), (a, s, detail) in zip(jobs, results, strict=True):
        rows.append(Row(program, "formats written", item, _did(a), s, detail))
    # The files the original wrote, read back by every program.
    made: list[tuple[str, str, int, Path]] = []
    folder = images / "formats"
    for k, ((program, _item, ext, dim, args), (a, *_)) in enumerate(
        zip(jobs, results, strict=True)
    ):
        io = _item.split()[0]
        if not a.wrote:
            continue
        # A name of its own per file: headers with separate data files name them.
        d = folder / f"f{k}"
        again = run([str(r.oracle / program), *args], d, THREADS)
        if again.wrote:
            made.append((io, ext, dim, d / f"o{ext}"))
    jobs2 = []
    done: set[tuple[str, str, int]] = set()
    for io, ext, dim, path in made:
        if (io, ext, dim) in done:
            continue
        done.add((io, ext, dim))
        for program in PROGRAMS:
            if program not in ("ImageMath",) and dim != (
                3 if (io, ext, 3) in {m[:3] for m in made} else 2
            ):
                continue
            mask = str(images / f"mask{dim}.nii.gz")
            args = command(program, dim, str(path), str(path), mask, ".nii.gz")
            jobs2.append((program, f"{io} `{ext}`, {dim}D", args))
    results = list(pool.map(lambda j: r.pair(5000 + j[0], j[1][0], j[1][2]), enumerate(jobs2)))
    for (program, item, _), (a, s, detail) in zip(jobs2, results, strict=True):
        rows.append(Row(program, "formats read", item, _did(a), s, detail))
    return rows


def _by_operation(cases: list[list[str]]) -> dict[tuple[str, int], int]:
    counts: dict[tuple[str, int], int] = {}
    for w in cases:
        if len(w) > 2 and w[0].isdigit():
            counts[w[2], int(w[0])] = counts.get((w[2], int(w[0])), 0) + 1
    return counts


def operation_rows(ants: Path, larmorx: Path, cases: list[list[str]]) -> list[Row]:
    counts = _by_operation(cases)
    failing = _by_operation(case_words("ImageMath", failing=True))
    rows = []
    for op, dims, function, line, lines in operations(ants):
        for dim in dims:
            p = subprocess.run(
                [
                    str(larmorx),
                    "ants",
                    "ImageMath",
                    str(dim),
                    "/nonexistent/o.nii.gz",
                    op,
                    "/nonexistent/i.nii.gz",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            text = p.stdout + p.stderr
            n = counts.get((op, dim), 0)
            if "not supported yet" in text or "not yet for" in text:
                s, detail = "missing", ""
            else:
                s, detail = ("cases", f"{n} cases") if n else ("no case", "")
                if not n and (k := failing.get((op, dim), 0)):
                    s = "both fail"
                    detail = (
                        f"{k} cases: ANTs fails whatever it is given; larmorx's default does it"
                    )
            where = f"ImageMath_Templates.hxx:{line}, {function}, {lines} lines"
            rows.append(Row("ImageMath", "operations", f"`{op}`, {dim}D", where, s, detail))
    return rows


def operation_images(folder: Path) -> dict[tuple[str, int], str]:
    """The operands of :data:`OPERANDS`, by their letter and dimension."""
    rng = np.random.default_rng(7)
    folder.mkdir()
    out: dict[tuple[str, int], str] = {}

    def save(letter: str, dim: int, data: np.ndarray, intent: str = "", stem: str = "") -> None:
        img = nib.Nifti1Image(data, np.eye(4))
        if intent:
            img.header.set_intent(intent, (3,) if "matrix" in intent else (), "")
        path = folder / f"{stem or letter + '-' + str(dim)}.nii.gz"
        nib.save(img, path)
        out[letter, dim] = str(path)

    for dim in (2, 3, 4):
        shape = (14, 13, 12, 9)[:dim]
        grid = shape + (1,) * (4 - dim)
        blocks = rng.integers(1, 4, tuple((n + 3) // 4 for n in shape))
        labels = blocks[np.ix_(*(np.arange(n) // 4 for n in shape))]
        mask = np.zeros(shape, np.float32)
        mask[tuple(slice(2, n - 2) for n in shape)] = 1
        for letter, data in (
            ("a", rng.uniform(1, 99, shape).astype(np.float32)),
            ("b", rng.uniform(1, 99, shape).astype(np.float32)),
            ("s", rng.uniform(1, 2, (3,) * dim).astype(np.float32)),
            ("m", mask),
            ("l", labels.astype(np.float32) * mask),
            ("k", np.roll(labels, 1, 0).astype(np.float32) * mask),
        ):
            save(letter, dim, data)
        save("v", dim, rng.normal(0, 0.3, (*grid, dim)).astype(np.float32), "vector")
        tensors = np.zeros((*grid, 6), np.float32)
        tensors[...] = rng.uniform(0, 0.2, tensors.shape)
        tensors[..., [0, 2, 5]] += 1  # NIfTI's lower triangle: the diagonal at 0, 2 and 5
        save("t", dim, tensors, "symmetric matrix")
    save("T", 3, np.asarray(nib.load(out["t", 3]).dataobj)[:, :, :, 0])
    for k, name in enumerate(("xx", "xy", "xz", "yy", "yz", "zz")):
        component = rng.uniform(0, 1, (14, 13, 12)).astype(np.float32)
        save(f"c{k}", 3, component, stem=f"component{name}")
    out["c", 3] = str(folder / "component")
    parameters = folder / "parameters.txt"
    parameters.write_text(
        "TI1 700\nTI2 1700\nAlpha 0.95\nLambda 0.9\nw 1\ntau 1.5\nR1a 0.606\nDeltaM 1\n",
        encoding="utf-8",
    )
    names = folder / "names.txt"
    names.write_text("one\ntwo\nthree\nfour\n", encoding="utf-8")
    points = folder / "points.txt"
    points.write_text("0 0 0 0\n1 2 3 1\n4 5 6 2\n0 0 0 0\n", encoding="utf-8")
    save("y", 2, (np.arange(14) // 5 + 1).astype(np.float32)[:, None])
    save("z", 2, rng.uniform(0, 9, (20, 14)).astype(np.float32))
    for dim in (2, 3, 4):
        out["V", dim], out["L", dim] = out["a", 3], out["l", 3]
        out["x", dim], out["r", dim], out["p", dim] = str(parameters), str(names), str(points)
    return out


def _ended(a: Run) -> str:
    return f"exit {a.code}" if a.code >= 0 else f"signal {-a.code}"


def original_operations(
    r: Runner, rows: list[Row], folder: Path, pool: ThreadPoolExecutor
) -> list[Row]:
    """What ANTs itself does with the operations larmorx does not have: each missing row again,
    with the result of a run."""
    images = operation_images(folder)
    jobs: list[tuple[int, list[str] | None]] = []
    before: dict[int, dict[str, str]] = {}
    for k, row in enumerate(rows):
        if row.state != "missing":
            continue
        op, dim = row.item.strip("`").split("`, ")[0], int(row.item[-2])
        if op not in OPERANDS:
            jobs.append((k, None))
            continue
        name, operands = OPERANDS[op]
        words = [
            re.sub(r"\{(\w)\}", lambda m, d=dim: images.get((m[1], d), "none"), w)
            for w in operands.split()
        ]
        program = str(r.oracle / "ImageMath")
        before[k] = {}
        if name.startswith("=l:"):
            name = name[3:]
            before[k] = {name: images["l", dim]}
        jobs.append((k, [program, str(dim), "{out}/" + name, op, *words]))

    def one(job: tuple[int, list[str] | None]) -> Run | None:
        k, argv = job
        if argv is None:
            return None
        return run(argv, r.scratch / f"op{k}" / "out", THREADS, before=before[k])

    out_rows = list(rows)
    for (k, _), result in zip(jobs, pool.map(one, jobs), strict=True):
        if result is None:
            what = "no command line for it in image_math_operands.py"
        elif result.files:
            what = "ANTs writes " + ", ".join(sorted(result.files))
            if result.code != 0:
                what += f", then ends with {_ended(result)}: {result.last}"
        elif result.code != 0:
            what = f"**ANTs fails on it**: {_ended(result)}: {result.last}"
        elif result.last:
            what = f"ANTs prints: {result.last}"
        else:
            what = "**ANTs writes and prints nothing**, exit 0"
        row = rows[k]
        out_rows[k] = Row(row.program, row.section, row.item, row.original, row.state, what)
    return out_rows


def help_only(ants: Path) -> list[Row]:
    """The operations ImageMath's help describes and its dispatch tables do not have."""
    text = (ants / "Examples/ImageMath.cxx").read_text(encoding="utf-8")
    text = re.sub(r"^#include.*$", "", text, flags=re.M)
    known = {op for op, *_ in operations(ants)}
    rows: dict[str, Row] = {}
    for m in re.finditer(r'"(?:\\n)? *(?:(\w+) *(?::|- )|Usage +: +(\w+))', text):
        name = m[1] or m[2]
        # Operations are written in capitals and small letters (FrobeniusNorm..., TimeSeries...).
        if name in known or len(re.findall(r"[A-Z][a-z]+", name)) < 2 or name == "ImageMath":
            continue
        if name in ("ImageDimension", "OutputImage", "RandomSample"):
            continue
        rows.setdefault(
            name,
            Row(
                "ImageMath",
                "operations named only by the help",
                f"`{name}`",
                f"ImageMath.cxx:{text.count(chr(10), 0, m.start()) + 1}",
                "both fail",
                "no dispatch table has it: 'not found or not supported', exit 1, in both",
            ),
        )
    return list(rows.values())


def refusals(repo: Path) -> list[str]:
    """The places where larmorx's own code answers "not supported", for the page's last part."""
    out = []
    for f in sorted((repo / "crates/larmorx-ants/src").rglob("*.rs")):
        for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            if re.search(
                r"not supported( yet)?|supported yet", line
            ) and not line.lstrip().startswith(("//", "assert")):
                text = strings(line)
                if text and ("larmorx" in text or "yet" in text):
                    out.append(f"- `{f.relative_to(repo)}:{n}`: {text[:160]}")
    return out


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("--larmorx", type=Path, required=True, help="the larmorx program")
    parser.add_argument("--out", type=Path, help="default: docs/completeness/ants.md")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--programs", nargs="*", default=list(PROGRAMS))
    parser.add_argument("--no-runs", action="store_true", help="the static rows only")
    a = parser.parse_args()
    ws = workspace()
    repo = Path(__file__).resolve().parents[3]
    ants, itk = ws / "tags/ANTs-v2.6.5", ws / "tags/ITK-v5.4.5"
    oracle = ws / "oracles/ants-2.6.5"
    registry = oracle / "ants-build/ITKFactoryRegistration/itkImageIOFactoryRegisterManager.h"
    formats = format_extensions(itk, registry)
    rows: list[Row] = []
    for program in PROGRAMS:
        cases = case_words(program)
        if program == "ImageMath":
            rows += operation_rows(ants, a.larmorx.resolve(), cases)
            rows += help_only(ants)
        elif program in MENU:
            rows += menu_rows(program, ants, cases)
        else:
            rows += positional_rows(program, ants, cases)
        rows += name_rows(program, ants, cases)
    if not a.no_runs:
        with tempfile.TemporaryDirectory(prefix="lx-complete-") as tmp:
            images = Path(tmp) / "images"
            images.mkdir()
            make_images(images)
            r = Runner(oracle / "bin", a.larmorx.resolve(), Path(tmp))
            with ThreadPoolExecutor(a.jobs) as pool:
                rows = original_operations(r, rows, Path(tmp) / "operands", pool)
                rows += image_kind_rows(r, images, pool)
                rows += format_rows(r, images, formats, pool)
    rows = [x for p in PROGRAMS for x in rows if x.program == p and p in a.programs]
    sections = list(dict.fromkeys(x.section for x in rows))
    rows.sort(key=lambda x: (list(PROGRAMS).index(x.program), sections.index(x.section)))
    commit = subprocess.run(
        ["git", "describe", "--always", "--dirty"],
        cwd=repo,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    intro = [
        "Everything ANTs 2.6.5's programs do (on ITK 5.4.5), beside what larmorx does of it. Made by",
        "`validation/investigations/completeness/ants.py` from the originals' source, the parity",
        f"suites' cases and runs of both programs; larmorx {commit}. Not edited by hand.",
        "",
        "The image formats are those the oracle's build registers: " + ", ".join(formats) + ".",
    ]
    text = render("ANTs: what is complete and what is not", intro, rows, [])
    text += (
        '\n## Where larmorx\'s code answers "not supported"\n\n' + "\n".join(refusals(repo)) + "\n"
    )
    out = a.out or repo / "docs/completeness/ants.md"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")
    done = sum(x.complete for x in rows)
    print(f"{out}: {len(rows)} items, {done} complete, {len(rows) - done} open")


if __name__ == "__main__":
    main()
