# SPDX-License-Identifier: Apache-2.0
"""Parity of ``larmorx ants <program>`` with ANTs 2.6.5's own binaries: the shared harness.

Every suite of an ANTs image program (ImageMath, ThresholdImage, MultiplyImages, SmoothImage,
ResampleImageBySpacing, ...) is a list of :class:`AntsCase` and a call to :func:`make_suite`.
For each case the harness:

1. resolves the arguments: ``{out}`` (and ``{out2}``, ...) are output files, a separate one
   for each program (``{out:o.mha}``: one of that name); ``{in:<catalog path>}`` is a ``larmorx-testdata`` file;
   ``{gen:<name>}`` a generated input (:mod:`larmorx_validation.parity.ants_inputs`);
   ``{tmp}`` the case's temporary directory;
2. runs the ANTs binary (``LARMORX_ANTS_BIN``, else the workspace's
   ``oracles/ants-2.6.5/bin``, built by ``scripts/build_ants_oracle.sh``) and
   ``larmorx ants <program>`` (in-process, through the Python console entry point) on the
   same inputs, with ``ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS`` set for both, larmorx with
   ANTs' defects reproduced (``LARMORX_UPSTREAM_DEFECTS=reproduce``, D13);
3. compares what they wrote, read with nibabel (a reader independent of both):
   - the **header**, field by field from the raw 348 bytes (every field must match; the
     report says whether all bytes do); a text output (``.txt``, ``.csv``) byte for byte;
   - the **data**: type, shape and every value (bit for bit; NaN equals NaN). A case passes
     only when the values are bit-identical, unless it declares ``tolerance_ulps`` (the
     largest distance in units in the last place) with the reason; the number of differing
     values, the largest difference and the largest distance in ulps are always reported;
   - the **affine** (as nibabel reads it), and **stdout** when ``stdout=True``;
4. runs larmorx once more in its default mode (the defects corrected) and reports what the
   corrections changed and which defects they named (:mod:`~larmorx_validation.parity.defects`).

A case ends as ``both-error`` when neither program produces its outputs (ANTs exits non-zero,
crashes, or exits 0 without writing, as ImageMath does after printing an error). Where ANTs'
output depends on memory it never wrote (``undefined_values``), larmorx fills that part
deterministically: everything else is compared, the values are not.

**Adding cases** (another filter group): write a module with a list of :class:`AntsCase`
(for ImageMath, ``parity/ants_image_math/<group>.py`` with ``CASES``; register it in that
package's ``GROUPS``), or a new suite module calling :func:`make_suite` and registered in
``larmorx_validation/__main__.py`` and ``tests/parity/test_ants_programs.py``. Inputs that
need building go in :mod:`~larmorx_validation.parity.ants_inputs` with ``@builder``.
"""

from __future__ import annotations

import contextlib
import functools
import io
import os
import re
import subprocess
import tempfile
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from larmorx_validation.parity import ants_inputs, defects
from larmorx_validation.parity.harness import (
    BOTH_ERROR,
    EXPECTED,
    PASS,
    SKIPPED,
    Case,
    CaseResult,
    Check,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)
from larmorx_validation.report import table

ORACLE = "oracles/ants-2.6.5/bin"
#: Threads for both programs (ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS).
THREADS = 4
AFFINE_ATOL = 1e-6
#: The largest difference from ANTs as built, relative to its largest value, of a case whose
#: values go through the platform's maths library (``AntsCase.maths``): double and float.
MATHS_RTOL = {"f8": 1e-13, "f4": 1e-6}
#: The check of a correction against a result known independently (``AntsCase.fix_expect``).
FIX_EXPECT = "D13 correction: the known result"


@functools.cache
def ants_bin() -> Path | None:
    """The directory of the ANTs oracle binaries: ``LARMORX_ANTS_BIN``, else the workspace's
    ``oracles/ants-2.6.5/bin``. ``None`` if neither has ``ImageMath``."""
    if env := os.environ.get("LARMORX_ANTS_BIN"):
        return Path(env)
    for parent in Path(__file__).resolve().parents:
        candidate = parent / ORACLE
        if (candidate / "ImageMath").is_file():
            return candidate
    return None


@functools.cache
def ants_version() -> str:
    """What the oracle build records (``BUILD_INFO.txt``): ANTs and ITK commits, compiler."""
    b = ants_bin()
    if b is None:
        return "not found"
    info = b.parent / "BUILD_INFO.txt"
    if info.is_file():
        text = info.read_text(encoding="utf-8")
        ants = re.search(r"ANTs: .*?\(([0-9a-f]{7,})", text)
        itk = re.search(r"ITK: .*?\(([0-9a-f]{7,})", text)
        compiler = re.search(r"compiler: (.*)", text)
        return (
            f"ANTs v2.6.5 ({ants.group(1)[:10] if ants else '?'}) on ITK v5.4.5 "
            f"({itk.group(1)[:10] if itk else '?'}), {compiler.group(1) if compiler else ''}"
        ).strip(", ")
    return str(b)


@dataclass(frozen=True)
class AntsCase:
    """One invocation of an ANTs program, compared with larmorx's.

    ``args`` are the program's arguments with placeholders (see the module docstring).
    ``expect`` is ``"pass"``, ``"error"`` (both must fail), ``"divergence"`` (ANTs succeeds,
    larmorx refuses on purpose, ``reason`` says why) or ``"guard"`` (beyond any machine,
    ANTS-162: only larmorx's default runs, and must refuse before allocating; :func:`guard`). ``tolerance_ulps`` allows values that are
    not bit-identical, up to that many units in the last place, with ``reason`` explaining
    the cause. ``undefined_values`` says why ANTs' values depend on memory it never wrote:
    they are then not compared (the rest is). ``silent_ok`` lists the defects the fix pass
    may name without changing the outputs (a notice about a condition, such as an ignored
    option, whose effect the comparison cannot see). ``one_mode`` lists the defects only one
    mode meets, because another defect's correction takes a different path there.
    ``fix_expect`` checks a correction against a result known independently (a phantom whose
    correct output another implementation, or the original where the defect does not arise,
    gives): called with the fix pass's resolved arguments, its outputs and the case's temporary
    directory (ANTs' outputs in ``ants/``), it returns ``(passed, detail, value)``.
    """

    id: str
    category: str
    description: str
    program: str
    args: tuple[str, ...]
    tier: str = "smoke"
    expect: str = "pass"
    tolerance_ulps: int | None = None
    reason: str = ""
    stdout: bool = False
    #: Compare standard error too (larmorx's notices of defects aside), and both texts of a call
    #: both programs refuse: menus and messages.
    stderr: bool = False
    outputs: tuple[str, ...] = ("{out}",)
    files: tuple[tuple[str, str], ...] = field(default=())  # (name, text) written to {tmp}
    #: Files a program reads and writes over: (name, placeholder), copied into each program's own
    #: output folder before it runs and named ``{out:name}`` in the arguments.
    copies: tuple[tuple[str, str], ...] = ()
    undefined_values: str = ""
    #: Why ANTs' result for this case changes from run to run (its runs are then never kept in
    #: the oracle cache); ``undefined_values`` implies it.
    nondeterministic: str = ""
    silent_ok: tuple[str, ...] = ()
    one_mode: tuple[str, ...] = ()
    #: ITK calls ``exp``, ``log``, ``sin`` or ``cos`` for this case, which glibc rounds otherwise
    #: than larmorx now and then: the values must be bit-identical to ANTs with CORE-MATH's
    #: functions preloaded (:func:`crmath_preload`), and within :data:`MATHS_RTOL` of ANTs as built.
    maths: bool = False
    #: Whether a program whose result depends on its thread count (N4, DenoiseImage) runs its
    #: thread band where the result differs from ANTs as built; the data panel's tier measures
    #: it on one call of each kind of node (:mod:`~larmorx_validation.parity.ants_threaded`).
    band: bool = True
    #: ANTs' thread count, where it must be another than :data:`THREADS` (the blob detector crashes
    #: with more than one, ANTS-60).
    ants_threads: int | None = None
    #: Both programs run in their own output folder: ANTs writes files into the working one
    #: (``MatchBlobs``' tables, ANTS-234).
    own_folder: bool = False
    fix_expect: Callable[[list[str], list[Path], Path], tuple[bool, str, object]] | None = field(
        default=None, compare=False
    )


def cases_for(tier: str, all_cases: Sequence[AntsCase]) -> list[Case]:
    return [Case(c.id, c.category, c.description, c) for c in all_cases if in_tier(c.tier, tier)]


# ------------------------------------------------------------------------------------------------
# Running


def _resolve(arg: str, tmp: Path, outdir: Path) -> str:
    def sub(m: re.Match[str]) -> str:
        key = m.group(1)
        if key.startswith("out:"):
            # An output named as the original call names it (fMRIPrep's nodes).
            return str(outdir / key[4:])
        if key.startswith("out"):
            return str(outdir / f"{key}.nii.gz")
        if key == "tmp":
            return str(tmp)
        if key.startswith("in:"):
            import larmorx_testdata as td

            return str(td.get(key[3:]))
        if key.startswith("gen:"):
            return str(ants_inputs.path(key[4:]))
        if key.startswith("missing:"):
            return str(tmp / key[8:])
        raise KeyError(f"unknown placeholder {{{key}}}")

    return re.sub(r"\{([^{}]+)\}", sub, arg)


def _own_folder(c, tmp: Path, name: str) -> Path:
    """A new output folder, with the files the case's program writes over (``copies``)."""
    import shutil

    outdir = tmp / name
    outdir.mkdir()
    for target, source in getattr(c, "copies", ()):
        shutil.copyfile(_resolve(source, tmp, outdir), outdir / target)
    return outdir


def _env(threads: int | None = None) -> dict[str, str]:
    threads = THREADS if threads is None else threads
    return {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads)}


@functools.cache
def crmath_preload() -> Path | None:
    """``libcrmath.so``, glibc's ``expf``/``logf``/``exp``/``log``/``sin``/``cos``/``sincos``/
    ``sinf``/``cosf``/``sincosf`` replaced by CORE-MATH's correctly rounded functions
    (``scripts/build_crmath_preload.sh``):
    ``LARMORX_CRMATH_PRELOAD``, else the workspace's ``oracles/core-math-preload``. ``None``
    if neither exists."""
    if env := os.environ.get("LARMORX_CRMATH_PRELOAD"):
        return Path(env)
    for parent in Path(__file__).resolve().parents:
        candidate = parent / "oracles/core-math-preload/libcrmath.so"
        if candidate.is_file():
            return candidate
    return None


def case_never(c) -> str:
    """Why the original's runs of case ``c`` are never kept in the oracle cache (``""``: they
    may be): the case says the original varies (``nondeterministic``), its values depend on
    memory the original never wrote (``undefined_values``), or its texts name a defect whose
    result varies (:data:`larmorx_validation.oracle_cache.policy.VARYING_DEFECTS`)."""
    from larmorx_validation.oracle_cache.policy import never_for

    if why := getattr(c, "nondeterministic", ""):
        return why
    if getattr(c, "copies", ()):
        return "the program writes over its inputs"
    if why := getattr(c, "undefined_values", ""):
        return f"the original's values depend on memory it never wrote ({why[:120]})"
    return never_for(c.description, c.reason)


def _run_ants(
    program: str,
    args: list[str],
    threads: int | None = None,
    *,
    correctly_rounded: bool = False,
    never: str = "",
    cwd: Path | None = None,
) -> tuple[int, str, str]:
    """Run an ANTs program (in the folder ``cwd``); with ``correctly_rounded``, with :func:`crmath_preload` preloaded
    (ITK then calls correctly rounded ``exp``, ``log``, ``sin``, ``cos`` as larmorx does).
    Through the oracle cache (:mod:`larmorx_validation.oracle_cache`); ``never`` says why this
    run must always run (:func:`case_never`)."""
    from larmorx_validation import oracle_cache

    env = _env(threads)
    if correctly_rounded:
        lib = crmath_preload()
        if lib is None:
            raise FileNotFoundError("libcrmath.so (scripts/build_crmath_preload.sh)")
        env["LD_PRELOAD"] = str(lib)
    argv = [str(ants_bin() / program), *args]
    policy = oracle_cache.Policy(threads=oracle_cache.itk_threads(env), never=never, family="itk")
    limit = run_timeout()
    p = oracle_cache.run(
        argv, env=env, cwd=cwd, policy=policy, timeout=limit, runner="ants-programs"
    )
    if p.timed_out:
        raise subprocess.TimeoutExpired(argv, limit)
    return p.returncode, p.stdout, p.stderr


def run_timeout() -> float:
    """The seconds a run of the original may take: 30 minutes, or what a heavy random case
    allows (``LARMORX_PARITY_RUN_TIMEOUT``, set by ``difftest --heavy``'s judge: the first
    night's ``ants-n4:20261025:777`` swapped past 30 minutes in the heavy box)."""
    try:
        return max(1800.0, float(os.environ.get("LARMORX_PARITY_RUN_TIMEOUT", "1800")))
    except ValueError:
        return 1800.0


def _run_larmorx(
    program: str,
    args: list[str],
    threads: int | None = None,
    *,
    mode: str = defects.REPRODUCE,
    cwd: Path | None = None,
) -> tuple[int, str, str]:
    """Run ``larmorx ants <program>`` in-process (in the folder ``cwd``); ``mode`` is D13's
    ``LARMORX_UPSTREAM_DEFECTS``: ``reproduce`` for the comparison with ANTs. ``threads``:
    :data:`THREADS` unless given (read when called, so a caller may lower it). It runs under the
    address-space limit ANTs runs under (:mod:`larmorx_validation.address_space`), so an output
    grid that cannot be allocated is refused alike on every machine (``difftest/allocation-
    refused``: larmorx reproducing ANTs attempts the allocation)."""
    from larmorx.cli import run
    from larmorx_validation import address_space

    threads = THREADS if threads is None else threads
    out, err = io.StringIO(), io.StringIO()
    previous = os.environ.get("ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS")
    os.environ["ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS"] = str(threads)
    try:
        with (
            address_space.limited(),
            defects.mode(mode),
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(err),
            contextlib.chdir(cwd or "."),
        ):
            code = run(["larmorx", "ants", program, *args])
    finally:
        if previous is None:
            del os.environ["ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS"]
        else:
            os.environ["ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS"] = previous
    return code, out.getvalue(), err.getvalue()


def printed(text: str) -> str:
    """Standard output as compared: stripped, with what no port can know written alike: the
    addresses and the build directory in a printed ITK exception (ANTs prints one when it
    catches it, ANTS-28; larmorx writes 0x0 and ``<ITK source>``)."""
    text = re.sub(r"\b0x[0-9a-f]+\b", "0x…", text.strip())
    return re.sub(r"(?m)^File: .*?/Modules/", "File: …/Modules/", text)


def _last_line(text: str, tmp: Path) -> str:
    lines = [ln.strip() for ln in text.strip().splitlines() if ln.strip()]
    line = lines[-1] if lines else ""
    return line.replace(str(tmp), "<tmp>")[:300]


def _exit_text(code: int) -> str:
    if code < 0:
        return f"killed by signal {-code}"
    return f"exit {code}"


#: Public names for other suites (``ants_n4`` runs ANTs at several thread counts).
resolve_arg = _resolve
run_ants = _run_ants
run_larmorx = _run_larmorx


# ------------------------------------------------------------------------------------------------
# Comparing


def raw_header(path: Path) -> np.ndarray:
    """The 348-byte NIfTI-1 header as stored, as a structured array (nibabel's layout)."""
    import gzip

    import nibabel as nib

    with path.open("rb") as f:
        magic = f.read(2)
    opener = gzip.open if magic == b"\x1f\x8b" else open
    with opener(path, "rb") as f:
        block = f.read(348)
    return np.frombuffer(block, dtype=nib.nifti1.header_dtype)[0]


def header_differences(a: np.ndarray, b: np.ndarray) -> list[str]:
    """The header fields whose bytes differ, with both values."""
    out = []
    for name in a.dtype.names:
        if a[name].tobytes() != b[name].tobytes():
            out.append(
                f"{name}: ANTs {np.asarray(a[name]).tolist()}, larmorx {np.asarray(b[name]).tolist()}"
            )
    return out


def _canonical_bits(x: np.ndarray) -> np.ndarray:
    x = np.ascontiguousarray(x)
    if x.dtype.kind == "f":
        x = np.where(np.isnan(x), np.array(np.nan, dtype=x.dtype), x)
        return x.view(f"u{x.dtype.itemsize}")
    return x


def ulps(a: np.ndarray, b: np.ndarray) -> int:
    """Largest distance in units in the last place between two float arrays (NaN pairs and
    equal values count 0)."""
    if a.dtype.kind != "f" or a.size == 0:
        return 0
    it = np.int64 if a.dtype.itemsize == 8 else np.int32
    ia = np.ascontiguousarray(a).view(it).astype(np.int64)
    ib = np.ascontiguousarray(b).view(it).astype(np.int64)
    ia = np.where(ia < 0, np.iinfo(it).min - ia, ia)
    ib = np.where(ib < 0, np.iinfo(it).min - ib, ib)
    d = np.abs(ia - ib)
    d = np.where(np.isnan(a) & np.isnan(b), 0, d)
    return int(d.max())


#: Values compared at a time (:func:`value_differences`): the comparison of two outputs of
#: billions of voxels needs the two outputs and a few chunks, not several float64 copies of
#: them (random testing, 2026-10-25: the heavy case ``ants-resample-image:20261025:556``, two
#: outputs of 6·10⁹ voxels, was stopped at 24 GiB + 48 GiB of swap by its comparison).
COMPARE_CHUNK = 1 << 22


def value_differences(a, b) -> tuple[int, float, float, int]:
    """The values that differ between two arrays of one shape and type (their bits, every NaN
    alike), the largest absolute difference, that over the largest finite magnitude of ``a``,
    and the largest distance in ulp, computed :data:`COMPARE_CHUNK` values at a time (the same
    numbers as on the whole arrays). ``a`` and ``b`` are arrays, or :class:`StoredValues` of
    files too large to load (read twice, a chunk at a time)."""
    chunks_a = a.chunks if isinstance(a, StoredValues) else _array_chunks(a)
    chunks_b = b.chunks if isinstance(b, StoredValues) else _array_chunks(b)
    counts = [
        int(np.count_nonzero(_canonical_bits(x) != _canonical_bits(y)))
        for x, y in zip(chunks_a(), chunks_b(), strict=True)
    ]
    n = sum(counts)
    if n == 0:
        return 0, 0.0, 0.0, 0
    max_abs, scale, max_ulp = 0.0, 0.0, 0
    for (x, y), k in zip(zip(chunks_a(), chunks_b(), strict=True), counts, strict=True):
        xf = x.astype(np.float64)
        finite = np.abs(xf[np.isfinite(xf)])
        if finite.size:
            scale = max(scale, float(finite.max()))
        if k == 0:
            continue
        yf = y.astype(np.float64)
        with np.errstate(invalid="ignore"):
            d = np.abs(xf - yf)
        d = np.where(np.isnan(xf) & np.isnan(yf), 0.0, d)
        d = np.where(np.isnan(d), np.inf, d)
        max_abs = max(max_abs, float(d.max()))
        max_ulp = max(max_ulp, ulps(x, y))
    return n, max_abs, max_abs / (scale or 1.0), max_ulp


def _array_chunks(x: np.ndarray):
    flat = np.ascontiguousarray(x).reshape(-1)
    return lambda: (flat[i : i + COMPARE_CHUNK] for i in range(0, flat.size, COMPARE_CHUNK))


#: Outputs of more values than this are compared from their files, a chunk at a time, without
#: loading them (each would otherwise be held whole, twice with larmorx's run in the process).
STREAM_VALUES = 1 << 28


class StoredValues:
    """The voxel values of a NIfTI file as stored (``get_unscaled``), read a chunk of
    :data:`COMPARE_CHUNK` values at a time from the file (gzip or not): an output of billions
    of voxels compared without loading it."""

    def __init__(self, path: Path, image) -> None:
        # The image's array proxy knows where its values start (the header's vox_offset may
        # read 0 once loaded) and how they are stored.
        proxy = image.dataobj
        self.path = Path(path)
        self.dtype = np.dtype(proxy.dtype)
        self.shape = tuple(int(n) for n in proxy.shape)
        self.size = int(np.prod(self.shape, dtype=np.int64))
        self.offset = int(proxy.offset)

    def chunks(self):
        import gzip

        with self.path.open("rb") as f:
            magic = f.read(2)
        opener = gzip.open if magic == b"\x1f\x8b" else open
        with opener(self.path, "rb") as f:
            f.seek(self.offset)
            left = self.size
            while left:
                k = min(left, COMPARE_CHUNK)
                block = f.read(k * self.dtype.itemsize)
                if len(block) != k * self.dtype.itemsize:
                    raise ValueError(f"{self.path}: the file ends before its {self.size} values")
                yield np.frombuffer(block, dtype=self.dtype)
                left -= k


def affine_difference(a: np.ndarray, b: np.ndarray) -> float:
    """The largest difference between two affines, equal infinities and NaNs counting 0
    (ANTs writes an infinite spacing and a NaN origin for an image of one voxel per axis,
    ANTS-29)."""
    a, b = np.asarray(a, np.float64), np.asarray(b, np.float64)
    with np.errstate(invalid="ignore"):
        d = np.abs(a - b)
    d = np.where((a == b) | (np.isnan(a) & np.isnan(b)), 0.0, d)
    return float(np.where(np.isnan(d), np.inf, d).max())


#: Outputs that are text: compared byte for byte, not as images.
TEXT_SUFFIXES = (".txt", ".csv")


def is_text(path: Path) -> bool:
    return path.suffix.lower() in TEXT_SUFFIXES


def first_difference(a: str, b: str) -> str:
    """The first line two texts differ in."""
    for n, (x, y) in enumerate(zip(a.splitlines(), b.splitlines(), strict=False), 1):
        if x != y:
            return f"line {n}: ANTs {x[:200]!r}, larmorx {y[:200]!r}"
    return f"ANTs {len(a.splitlines())} lines, larmorx {len(b.splitlines())}"


def compare_outputs(
    checks: CheckList,
    ants_path: Path,
    lx_path: Path,
    label: str,
    tolerance_ulps: int | None,
    undefined_values: str = "",
) -> None:
    """Compare two output files (header, type, shape, values, affine); with
    ``undefined_values`` (why ANTs' values are undefined), everything but the values."""
    import nibabel as nib

    from larmorx_validation.parity import ants_format_files

    prefix = f"{label}: " if label else ""
    if ants_format_files.is_format(ants_path):
        same, detail = ants_format_files.difference(ants_path, lx_path)
        checks(
            f"{prefix}file (its compressed parts opened)",
            same,
            metric="identical",
            value=detail if same else "no",
            threshold="the content",
            detail=detail,
        )
        return
    if is_text(ants_path):
        same = ants_path.read_bytes() == lx_path.read_bytes()
        a_text, b_text = (
            p.read_text(encoding="utf-8", errors="replace") for p in (ants_path, lx_path)
        )
        checks(
            f"{prefix}text file (every byte)",
            same,
            metric="identical",
            value=str(same),
            threshold="True",
            detail="" if same else first_difference(a_text, b_text),
        )
        return
    ha, hb = raw_header(ants_path), raw_header(lx_path)
    differing = header_differences(ha, hb)
    checks(
        f"{prefix}header (every field)",
        not differing,
        metric="fields differing",
        value=len(differing),
        threshold=0,
        detail="; ".join(differing),
    )
    a_img, b_img = nib.load(ants_path), nib.load(lx_path)
    if max(np.prod(a_img.shape, dtype=np.int64), np.prod(b_img.shape, dtype=np.int64)) > (
        STREAM_VALUES
    ):
        a, b = StoredValues(ants_path, a_img), StoredValues(lx_path, b_img)
    else:
        a = np.asanyarray(a_img.dataobj.get_unscaled())
        b = np.asanyarray(b_img.dataobj.get_unscaled())
    checks(
        f"{prefix}data type",
        a.dtype == b.dtype,
        metric="dtype",
        value=str(b.dtype),
        threshold=str(a.dtype),
    )
    checks(f"{prefix}shape", a.shape == b.shape, detail=f"ANTs {a.shape}, larmorx {b.shape}")
    affine_diff = affine_difference(a_img.affine, b_img.affine)
    checks(
        f"{prefix}affine",
        affine_diff <= AFFINE_ATOL,
        metric="max |diff| (mm)",
        value=f"{affine_diff:.1e}",
        threshold=f"{AFFINE_ATOL:g}",
    )
    if a.shape != b.shape or a.dtype != b.dtype:
        return
    if undefined_values:
        checks.add(
            Check(
                f"{prefix}values not compared",
                True,
                metric="undefined in ANTs",
                value=value_differences(a, b)[0],
                threshold="reported",
                detail=undefined_values,
            )
        )
        checks.add(
            Check(
                f"{prefix}header bytes identical",
                True,
                metric="identical",
                value=str(not differing),
                threshold="reported",
            )
        )
        return
    n, max_abs, rel, max_ulp = value_differences(a, b)
    detail = f"{n} of {a.size} values differ" + (
        f"; max |diff| {max_abs:.3g} ({rel:.1e} of max |ANTs|), at most {max_ulp} ulp" if n else ""
    )
    if tolerance_ulps is None:
        checks(
            f"{prefix}values (bit-identical)",
            n == 0,
            metric="values differing",
            value=n,
            threshold=0,
            detail=detail,
        )
    else:
        checks(
            f"{prefix}values (within tolerance)",
            max_ulp <= tolerance_ulps,
            metric="max distance (ulp)",
            value=max_ulp,
            threshold=tolerance_ulps,
            detail=detail,
        )
    checks.add(
        Check(
            f"{prefix}bit-identical",
            True,
            metric="values differing",
            value=n,
            threshold="reported",
            detail="identical" if n == 0 else detail,
        )
    )
    checks.add(
        Check(
            f"{prefix}header bytes identical",
            True,
            metric="identical",
            value=str(not differing),
            threshold="reported",
        )
    )


def run_case(case: Case, checks: CheckList) -> None:
    c: AntsCase = case.payload
    if ants_bin() is None:
        raise Outcome(SKIPPED, "the ANTs 2.6.5 oracle was not found (LARMORX_ANTS_BIN)")
    with tempfile.TemporaryDirectory(prefix="lx-ants-") as tmp_name:
        tmp = Path(tmp_name)
        for name, text in c.files:
            (tmp / name).write_text(text, encoding="utf-8")
        if c.expect == "guard":
            # Beyond the memory at hand (ANTS-162): only larmorx's default runs, and must stop.
            guard(c, tmp, checks)
            return
        results = {}
        for tool, runner in [
            ("ants", functools.partial(_run_ants, threads=c.ants_threads, never=case_never(c))),
            ("larmorx", _run_larmorx),
        ]:
            outdir = _own_folder(c, tmp, tool)
            args = [_resolve(a, tmp, outdir) for a in c.args]
            outputs = [Path(_resolve(o, tmp, outdir)) for o in c.outputs]
            code, out, err = runner(c.program, args, cwd=outdir if c.own_folder else None)
            produced = code == 0 and all(o.exists() for o in outputs)
            results[tool] = (code, out, err, outputs, produced)
        a_code, a_out, a_err, a_outputs, a_ok = results["ants"]
        l_code, l_out, l_err, l_outputs, l_ok = results["larmorx"]
        summary = (
            f"ANTs {_exit_text(a_code)}: {_last_line(a_err or a_out, tmp)}; "
            f"larmorx {_exit_text(l_code)}: {_last_line(l_err or l_out, tmp)}"
        )
        if c.expect == "divergence":
            ok = a_ok and not l_ok
            checks("ANTs succeeds and larmorx refuses", ok, detail=summary)
            if ok and fix_pass(c, tmp, checks, results["larmorx"]):
                raise Outcome(EXPECTED, c.reason)
            return
        refused = not a_ok and not l_ok
        # (A program that stops in the middle of its work has printed as far as it got: compared only
        # where ``stderr`` asks for the whole text of a refusal.)
        if c.stdout and (c.stderr or not refused):
            # Each program writes in its own folder, whose name it may print.
            a_text = printed(_in_own_folder(a_out, tmp / "ants"))
            l_text = printed(_in_own_folder(l_out, tmp / "larmorx"))
            _same_text(checks, "stdout", a_text, l_text)
        if c.stderr:
            said = "\n".join(x for x in l_err.splitlines() if "upstream defect" not in x)
            a_text = printed(_in_own_folder(a_err, tmp / "ants"))
            l_text = printed(_in_own_folder(said, tmp / "larmorx"))
            _same_text(checks, "stderr", a_text, l_text)
        if refused:
            if c.stderr and not all(x.passed for x in checks.checks):
                return
            if fix_pass(c, tmp, checks, results["larmorx"]):
                raise Outcome(BOTH_ERROR, summary)
            return
        checks("both succeed", a_ok and l_ok, detail=summary)
        if c.expect == "error":
            checks("both reject the arguments", False, detail="expected an error from both")
        if not (a_ok and l_ok):
            return
        if c.maths:
            compare_maths(c, tmp, checks, a_outputs, l_outputs)
        else:
            for i, (pa, pl) in enumerate(zip(a_outputs, l_outputs, strict=True)):
                label = "" if len(a_outputs) == 1 else f"output {i + 1}"
                compare_outputs(checks, pa, pl, label, c.tolerance_ulps, c.undefined_values)
        fix_pass(c, tmp, checks, results["larmorx"])


def _same_text(checks: CheckList, stream: str, ants: str, larmorx: str) -> None:
    same = ants == larmorx
    checks(stream, same, detail="" if same else f"ANTs {ants!r}, larmorx {larmorx!r}")


def _in_own_folder(text: str, folder: Path) -> str:
    """Standard output with the program's own output folder written alike."""
    return text.strip().replace(f"{folder}{os.sep}", "<out>/")


def _numbers(path: Path) -> np.ndarray:
    """Every number of a text output."""
    text = path.read_text(encoding="utf-8")
    return np.array(re.findall(r"(?<![\w.])[-+]?\d+(?:\.\d+)?(?:e[-+]?\d+)?(?![\w.])", text), float)


def compare_maths(
    c: AntsCase, tmp: Path, checks: CheckList, a_outputs: list[Path], l_outputs: list[Path]
) -> None:
    """A case whose values go through the maths library (``AntsCase.maths``): ANTs as built within
    :data:`MATHS_RTOL`, ANTs with CORE-MATH's functions bit for bit (header, type, shape and all)."""
    for i, (pa, pl) in enumerate(zip(a_outputs, l_outputs, strict=True)):
        prefix = "" if len(a_outputs) == 1 else f"output {i + 1}: "
        x, y = (_numbers(q) if is_text(q) else _values(q) for q in (pa, pl))
        same = x.shape == y.shape and (is_text(pa) or x.dtype == y.dtype)
        n, _max_abs, rel, max_ulp = value_differences(x, y) if same else (y.size, 0.0, np.inf, 0)
        limit = MATHS_RTOL.get(f"{x.dtype.kind}{x.dtype.itemsize}", 0.0)
        checks(
            f"{prefix}values against ANTs as built (its maths library)",
            rel <= limit,
            metric="max |diff| / max |ANTs|",
            value=f"{rel:.1e}",
            threshold=f"{limit:g}",
            detail=f"{n} of {y.size} values differ" + (f", at most {max_ulp} ulp" if n else ""),
        )
    if crmath_preload() is None:
        checks("ANTs with CORE-MATH", False, detail="libcrmath.so was not found")
        return
    outdir = _own_folder(c, tmp, "ants-core-math")
    args = [_resolve(a, tmp, outdir) for a in c.args]
    outputs = [Path(_resolve(o, tmp, outdir)) for o in c.outputs]
    code, _out, err = _run_ants(c.program, args, correctly_rounded=True, never=case_never(c))
    done = code == 0 and all(o.exists() for o in outputs)
    checks("ANTs with CORE-MATH succeeds", done, detail=_last_line(err, tmp))
    if not done:
        return
    for i, (pa, pl) in enumerate(zip(outputs, l_outputs, strict=True)):
        label = "with CORE-MATH" if len(outputs) == 1 else f"output {i + 1}, with CORE-MATH"
        compare_outputs(checks, pa, pl, label, None, c.undefined_values)


def guard(c: AntsCase, tmp: Path, checks: CheckList, threads: int | None = None) -> None:
    """A case beyond any machine (``expect="guard"``, ANTS-162): ANTs and larmorx's
    ``reproduce`` would fill the machine, so neither runs; larmorx's default must stop before
    allocating, naming ANTS-162 and the memory it would need."""
    outdir = _own_folder(c, tmp, "larmorx-fix")
    args = [_resolve(a, tmp, outdir) for a in c.args]
    folder = outdir if c.own_folder else None
    code, out, err = _run_larmorx(c.program, args, threads, mode=defects.FIX, cwd=folder)
    text = (err or out).replace(str(tmp), "<tmp>").strip()
    checks(
        "larmorx refuses before allocating (ANTS-162)",
        code != 0 and "(ANTS-162)" in text and "GiB" in text,
        detail=f"exit {code}: {text[-600:]}",
    )


def fix_pass(
    c: AntsCase,
    tmp: Path,
    checks: CheckList,
    reproduced: tuple,
    threads: int | None = None,
) -> bool:
    """D13: larmorx's default (``fix``) on the case's arguments, compared with its
    ``reproduce`` run (``reproduced``: exit code, stdout, stderr, outputs, produced): the
    defects named, and what the corrections changed (values, headers, exit code, files,
    stdout). Returns whether the check passed."""
    from larmorx_validation.parity import ants_format_files

    r_code, r_out, r_err, r_outputs, r_ok = reproduced
    outdir = _own_folder(c, tmp, "larmorx-fix")
    args = [_resolve(a, tmp, outdir) for a in c.args]
    outputs = [Path(_resolve(o, tmp, outdir)) for o in c.outputs]
    code, out, err = _run_larmorx(c.program, args, threads, mode=defects.FIX)
    ok = code == 0 and all(o.exists() for o in outputs)
    other = []
    if code != r_code:
        other.append(f"exit {r_code} -> {code}")
    if ok != r_ok:
        other.append("outputs written" if ok else "outputs not written")
    change = defects.Change(0, 0, 0.0)
    if ok and r_ok:
        if c.stdout and _in_own_folder(out, outdir) != _in_own_folder(r_out, tmp / "larmorx"):
            other.append("stdout")
        for fixed, rep_ in zip(outputs, r_outputs, strict=True):
            if ants_format_files.is_format(fixed):
                if not ants_format_files.difference(rep_, fixed)[0]:
                    other.append(f"content of {fixed.name}")
                continue
            if is_text(fixed):
                if fixed.read_bytes() != rep_.read_bytes():
                    other.append(f"text of {fixed.name}")
                continue
            fields = [
                d.split(":")[0] for d in header_differences(raw_header(rep_), raw_header(fixed))
            ]
            if fields:
                other.append(f"header {', '.join(fields)}")
            change = change + defects.Change.of(_values(fixed), _values(rep_))
    entries = defects.notices_in(err)
    # A run that ends with an error in both modes has no output a correction could show in.
    failed = entries if code != 0 and r_code != 0 else ()
    check = defects.add_fix_check(
        checks,
        entries,
        change,
        other_changes="; ".join(other),
        silent_ok=(*c.silent_ok, *failed),
    )
    if c.fix_expect is not None:
        if ok:
            passed, detail, value = c.fix_expect(args, outputs, tmp)
        else:
            passed, detail, value = False, f"the fix pass wrote nothing (exit {code})", None
        checks.add(
            Check(
                FIX_EXPECT,
                passed,
                metric="against the known correct result",
                value=value,
                threshold="the known result",
                detail=detail,
            )
        )
    both = ok and r_ok
    named = [e for e in entries if e not in c.one_mode]
    if both and named != [e for e in defects.notices_in(r_err) if e not in c.one_mode]:
        checks(
            "D13 notices in both modes",
            False,
            detail=f"fix: {entries}; reproduce: {defects.notices_in(r_err)}",
        )
        return False
    return check.passed


def known_summary(results: list[CaseResult]) -> list[str]:
    """The report line of the corrections checked against a result known independently
    (``AntsCase.fix_expect``)."""
    known = [(r.case, ch) for r in results for ch in r.checks if ch.name == FIX_EXPECT]
    if not known:
        return []
    return [
        f"- **Corrections against a result known independently** ({FIX_EXPECT}): "
        f"{sum(ch.passed for _, ch in known)} of {len(known)} cases give exactly it: "
        + "; ".join(f"`{case}` ({ch.detail})" for case, ch in known)
    ]


def _values(path: Path) -> np.ndarray:
    import nibabel as nib

    values = np.asanyarray(nib.load(path).dataobj.get_unscaled())
    if values.dtype.fields:
        # Colours (RGB24): their bytes.
        return np.stack([values[name] for name in values.dtype.names], -1)
    return values


# ------------------------------------------------------------------------------------------------
# Reporting


def _identical(r: CaseResult) -> bool:
    return any(ch.name.endswith("bit-identical") for ch in r.checks) and all(
        ch.value == 0 for ch in r.checks if ch.name.endswith("bit-identical")
    )


def _headers_identical(r: CaseResult) -> bool:
    return all(ch.value == "True" for ch in r.checks if ch.name.endswith("header bytes identical"))


def highlights(results: list[CaseResult]) -> list[str]:
    compared = [r for r in results if r.status == PASS]
    with_data = [r for r in compared if any(ch.name.endswith("bit-identical") for ch in r.checks)]
    identical = [r for r in with_data if _identical(r)]
    lines = [
        f"**Bit-identical: {len(identical)} of {len(with_data)} passing cases** produce exactly "
        "the values ANTs writes; "
        f"{sum(map(_headers_identical, with_data))} of {len(with_data)} also write exactly its "
        "header bytes.",
    ]
    rest = [r for r in with_data if not _identical(r)]
    if rest:
        lines.append(
            "Not bit-identical (each within its declared tolerance; the cause is in the case's "
            "reason): " + ", ".join(f"`{r.case}`" for r in rest) + "."
        )
    undefined = [
        r for r in compared if any(ch.name.endswith("values not compared") for ch in r.checks)
    ]
    if undefined:
        lines.append(
            "Values not compared, as ANTs' depend on memory it never wrote (larmorx reproduces "
            "the rest: exit code, header, type, shape, affine): "
            + ", ".join(f"`{r.case}`" for r in undefined)
            + "."
        )
    lines += defects.summary(results)
    lines += known_summary(results)

    def worst(rs: list[CaseResult]) -> str:
        values = [
            int(ch.value)
            for r in rs
            for ch in r.checks
            if ch.name.endswith("bit-identical") and isinstance(ch.value, int)
        ]
        return str(max(values)) if values else "–"

    rows = []
    for category in sorted({r.category for r in results}):
        rs = [r for r in results if r.category == category]
        passing = [r for r in rs if r.status == PASS]
        rows.append(
            (
                category,
                len(rs),
                sum(r.status == PASS for r in rs),
                sum(r.status == BOTH_ERROR for r in rs),
                sum(r.status == EXPECTED for r in rs),
                sum(map(_identical, passing)),
                worst(passing),
            )
        )
    lines += [
        "",
        table(
            (
                "Category",
                "Cases",
                "Pass",
                "Both error",
                "Expected divergence",
                "Bit-identical",
                "Most values differing",
            ),
            rows,
        ),
    ]
    return lines


def make_suite(
    name: str,
    title: str,
    tool: str,
    all_cases: Callable[[], Sequence[AntsCase]],
    notes: str = "",
    *,
    panel: Callable[[], Sequence[AntsCase]] | None = None,
) -> Suite:
    """A parity suite over ``all_cases()``; ``panel`` gives the data panel's cases (the panel
    tier: fMRIPrep's calls on every oracle run, :mod:`~larmorx_validation.parity.fmriprep_nodes`,
    and the panel's images), whose record lists every node of the program in the oracle runs."""
    program = title.split()[0]

    def cases() -> list[AntsCase]:
        return [*all_cases(), *(panel() if panel is not None else ())]

    def lines(results: list[CaseResult]) -> list[str]:
        from larmorx_validation.parity import fmriprep_nodes

        return highlights(results) + fmriprep_nodes.record_lines(program, results)

    return Suite(
        name=name,
        title=title,
        tool=tool,
        reference=f"{title} from {ants_version()}, the binary built by "
        "`scripts/build_ants_oracle.sh`",
        thresholds=[
            ("Exit status", "both produce their outputs, or neither does"),
            ("Header", "every field of the 348-byte header identical"),
            ("Data type and shape", "identical"),
            ("Affine (as nibabel reads it)", f"max |diff| ≤ {AFFINE_ATOL:g} mm"),
            (
                "Values",
                "bit-identical, unless the case declares a tolerance in ulps with its cause",
            ),
            ("stdout (where compared)", "identical text"),
        ],
        cases=lambda tier: cases_for(tier, cases()),
        run_case=run_case,
        packages=("nibabel",),
        highlights=lines,
        notes=(
            "Both programs get the same arguments and files; ANTs runs as its own binary and "
            "larmorx in-process through its Python console entry point, both with "
            f"`ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS={THREADS}`, larmorx with ANTs' defects "
            "reproduced (`LARMORX_UPSTREAM_DEFECTS=reproduce`; its default corrects them, and "
            "the D13 fix pass reports what that changes). Outputs are read with nibabel "
            "(values as stored, before `scl_slope`) and the headers from their raw bytes. "
            "Inputs named `gen:<name>` are built by `larmorx_validation.parity.ants_inputs`. "
            + notes
        ).strip(),
    )


__all__ = [
    "FIX_EXPECT",
    "THREADS",
    "AntsCase",
    "affine_difference",
    "ants_bin",
    "ants_version",
    "case_never",
    "cases_for",
    "compare_outputs",
    "crmath_preload",
    "fix_pass",
    "header_differences",
    "highlights",
    "known_summary",
    "make_suite",
    "raw_header",
    "resolve_arg",
    "run_ants",
    "run_case",
    "run_larmorx",
    "ulps",
]
