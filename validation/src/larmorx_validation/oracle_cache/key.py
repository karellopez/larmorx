# SPDX-License-Identifier: Apache-2.0
"""The key of a run of an original program: a SHA-256 over everything its result depends on,
and nothing it does not.

The parts (``Prepared.parts``, kept readable in every entry):

- **the oracle**: the program's SHA-256 and the SHA-256 of every shared library it loads
  (``ldd``: glibc's ``libm`` decides the unmodified programs' maths); for a script, the build's
  (every file beside it); for a container, the image's SHA-256, the program's name and
  Apptainer's version;
- **the arguments**, with every path replaced: a file that exists is an **input**, named by its
  SHA-256 (with the files read beside it: ``.img`` for ``.hdr``, ``.BRIK`` for ``.HEAD``) and its
  suffix (programs choose a reader by it), never by its directory or name; a directory the run
  writes in (a declared output, the working directory, or a temporary directory the arguments
  name or will create a file in) is a **place**, named by its role (``{cwd}``, ``{out0}``,
  ``{d0}``, ...), with the path below it kept;
- **the environment that matters**: thread counts and seeds (``ITK_*``, ``NSLOTS``, ``OMP_*``,
  ``ANTS_*``), AFNI's and FSL's variables, ``LD_PRELOAD`` (by its files' SHA-256),
  ``LD_LIBRARY_PATH``, ``GLIBC_TUNABLES``, the locale, ``TZ``; ``HOME`` by its contents when it
  is a small directory (AFNI's runs use an empty one);
- **the machine**: the architecture and the CPU's model and flags (glibc picks its maths
  kernels by them), and the number of CPUs when the run's thread count is not set.

What is left out on purpose: the larmorx commit (the original does not depend on it), directory
and file names, ``PATH``, the time.
"""

from __future__ import annotations

import functools
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass, field, replace
from pathlib import Path

from larmorx_validation.oracle_cache.hashing import (
    directory_digest,
    sha256_content,
    sha256_file,
)

KEY_FORMAT = 1

#: Variables in the key of every program (a name ending in ``_`` or ``*`` is a prefix): the
#: dynamic loader's and glibc's (they choose the code that runs), the locale and the time zone.
COMMON_ENV = (
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "GLIBC_TUNABLES",
    "MALLOC_",
    "LANG",
    "LANGUAGE",
    "LC_",
    "TZ",
)
#: The variables each family of programs reads, besides :data:`COMMON_ENV`. ITK also reads the
#: variables ``ITK_NUMBER_OF_THREADS_ENV_LIST`` names. AFNI's OpenMP runtime is GNU libgomp
#: (``ldd``): it reads ``OMP_*`` and ``GOMP_*``, not Intel's ``KMP_*``, which libraries imported
#: by the harness set in its own process (``KMP_DUPLICATE_LIB_OK``, ``KMP_INIT_AT_FORK``: under
#: pytest they kept every AFNI run from being found, 2026-10-24).
ENV_FAMILIES = {
    "itk": ("ITK_", "ANTS_", "NSLOTS"),
    "afni": ("AFNI_", "NIML_", "OMP_", "GOMP_", "HOME"),
    "fsl": ("FSL*", "OMP_", "GOMP_"),
    # A Python program (tedana's t2smap): its variables are all in FAMILY_ONLY_ENV, so a run
    # that names no family keeps its key.
    "python": (),
    # FreeSurfer's programs (larmorx_validation.freesurfer, 2026-11-12): all in FAMILY_ONLY_ENV
    "freesurfer": (),
    # Connectome Workbench's wb_command (2026-12-23): OpenMP's, which other families name too, so a run
    # that names no family keeps its key
    "workbench": ("OMP_", "GOMP_"),
}
#: The variables FreeSurfer 8.2.0's compiled programs and libraries read besides those its family
#: names below (since 2026-11-13): every name a ``getenv`` call of its C and C++ source spells
#: out (``validation/investigations/oracle-cache/freesurfer_env.py`` lists them again from the
#: source): its diagnostic settings (``DIAG*`` and ``diag``, ``DIAG_NO``, the debugging voxel
#: ``DIAGX`` ..., ``VDIAG1``), ``PROFILE``, ``IMAGE_SIZE``, ``XDEBUG``, its behaviour switches and
#: the temporary directory (``TMPDIR``, and ``TMP``, ``TEMP``, ``TEMPDIR``, which its choice of a
#: temporary folder reads after it). Left out: the user's, the machine's and the network's
#: (``USER``, ``LOGNAME``, ``USERNAME``, ``HOST``, ``HOSTNAME``, ``HOME``, ``PWD``, ``TERM``, the
#: proxies), which FreeSurfer writes only into provenance lines and logs the comparison leaves
#: out, or reads in code it does not compile. Like every variable of the key, each counts by its
#: value where it is set and is absent where it is not, so a run that sets none keeps its key.
_FREESURFER_READS = """
    DIAG* diag TMPDIR TMP TEMP TEMPDIR PROFILE IMAGE_SIZE XDEBUG VDIAG1 VDIAG2
    ATROPHY_SIMULATOR BEVIN_TESTING_dumpFacesAroundVertex BFILE_LITTLE_ENDIAN BRIGHTNESS
    BUILD_GCA_HISTO cpolv DCM2NIIXFSWRAPPER_DEBUG DEBUG DEBUG_BRAIN DEBUG_MRM DONT_COMPRESS DT
    E_CURV E_DIFFUSION EXIT_AFTER_INT FCURV flushing FREESUREFER_MRISPblur_old FV_SPHERE_IGNORE_VG
    GCA_LOG GCA_WRITE_CLASS GCAM_CHECK GCAM_WRITE_LABELS GCAM_WRITE_MEAN GCAM_WRITE_SAMPLES
    GCAM_YGRAD GCAM_YGRAD_AFTER GE_EVEN GE_ODD GLUT_VIDEO_RESIZE_CHANNEL GRADUNWARP_PRN_DEBUG
    GRADUNWARP_PRN_GRADCOEFF_ONLY GRADUNWARP_PRN_GRADCOEFF_READ GRADUNWARP_PRN_LEGENDRE
    GRADUNWARP_PRN_LEGENDRE_NORMFACT GRADUNWARP_PRN_SIEMENS_B GRADUNWARP_USE_GRADFILE
    IGNORE_FRAME_COUNT_CHECK JPEGMEM KILLIANY_SWAP logging MAG_POW MAG_SCALE MESA_PRIVATE_CMAP
    MESA_SWAP_HACK MGH_DCMUNPACK_IMAGELIST MGH_TAL MIN_GRAY MRI_DIR MRIS_check_vertexNeighbours
    MRIS_READVAL_FRAME MRIS_REGISTER_NEW_BEHAVIOR MRIS_SPHERE_NEW_BEHAVIOR mrisCompleteTopology_new
    MRISfindNeighborsAtVertex_new MRISfindNeighborsAtVertex_old MRISP_DEBUG
    MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT NCOLS_OVERRIDE NII_RESCALE_OFF NO_AVERAGE305 NO_SPHERE
    NROWS_OVERRIDE NSLICES_OVERRIDE ONLY_TRANSLATION QDEC_DONT_USE_HISTOGRAM_EDITOR
    QDEC_SKIP_WMPARC_STAT QDEC_WORKING_DIR RAN READ_NORMALS READ_VOLS REAL_RAS RF_WRITE_TRAINING
    SDCM_ISMOSAIC_OVERRIDE SHOW_NEG SIGMA SKIP_MRISHASH_TEST SOAP_STATS SPM_START_FRAME
    TAG_RAS_XFORM_DEBUG THIN_LINES TRIANGULARSURFACE_NOEXTRA_READ TRIANGULARSURFACE_NOEXTRA_WRITE
    UNPACK_MGH_DTI USE_AVERAGE305 USE_CACHED_CPOLV USE_FAST_SURF_SMOOTHER
    USE_GA_TOPOLOGY_CORRECTION USE_LAPLACE_GRAD USE_PARTIAL_VOLUME_STUFF
    USE_RANDOM_TOPOLOGY_CORRECTION USE_SIEMENSASCIITAG VOL_GEOM_THRESH VOLUME_IO_DEST_ORDER
    VOLUME_IO_SRC_ORDER WRITE_CONTROL_POINTS WRITE_ITER XML_CATALOG_FILES XML_DEBUG_CATALOG
    XML_MEM_BREAKPOINT XML_MEM_TRACE
"""
FREESURFER_READS = tuple(_FREESURFER_READS.split())
#: Variables in the key of a program of one family only, not of a run that names no family:
#: OpenBLAS's variables choose the kernels of FSL 6.0.7.23's matrix arithmetic
#: (``OPENBLAS_CORETYPE``: the last bits of its inverses and solves;
#: ``parity.fsl_versions.OPENBLAS_CORE``, since 2026-10-29), while the harness's own environment
#: sets ``OPENBLAS_CORETYPE`` for numpy (``scripts/orchestration/env.sh``), which no program of
#: the other families reads.
FAMILY_ONLY_ENV = {
    "fsl": ("OPENBLAS_",),
    # numpy's CPU dispatch (``NPY_DISABLE_CPU_FEATURES``: its float64 exp and log), OpenBLAS's
    # kernels and threads, the interpreter's own settings, argparse's width (``COLUMNS``: the
    # usage text of a refused command line) and tqdm's defaults (``TQDM_DISABLE``: no progress
    # bars) choose a Python program's results and messages (since 2026-11-08).
    "python": ("NPY_", "OPENBLAS_", "OMP_", "MKL_", "PYTHON*", "COLUMNS", "TQDM_"),
    # FreeSurfer's own variables (``FS_*``, ``FREESURFER_HOME``, ``SUBJECTS_DIR``: a place, by its
    # role), the MNI tools' its scripts may call, OpenMP's and ITK's threads, and ``PATH``: its tcsh
    # and Python scripts find the programs they run by it (since 2026-11-12, the replay tool); the
    # other variables its programs read (FREESURFER_READS, since 2026-11-13).
    "freesurfer": (
        "FS*",
        "FREESURFER*",
        "SUBJECTS_DIR",
        "MNI_",
        "MINC_",
        "PERL5LIB",
        "FUNCTIONALS_DIR",
        "LOCAL_DIR",
        "FIX_VERTEX_AREA",
        "OMP_",
        "GOMP_",
        "ITK_",
        "PATH",
        "PYTHON*",
        *FREESURFER_READS,
    ),
}


#: Files programs write into ``HOME`` and never read (left out of its digest): AFNI's crash log
#: and log file.
WRITTEN_IN_HOME = (".afni.crashlog", ".afni.log")


def env_names(family: str | None) -> tuple[str, ...]:
    """The variables in the key of a program of ``family`` (``None``: of any family)."""
    if family is None:
        return COMMON_ENV + tuple(n for names in ENV_FAMILIES.values() for n in names)
    return COMMON_ENV + ENV_FAMILIES[family] + FAMILY_ONLY_ENV.get(family, ())


def env_matters(name: str, family: str | None = None, env: dict[str, str] | None = None) -> bool:
    """Whether the variable ``name`` is part of the key of a program of ``family``."""
    for n in env_names(family):
        if name == n or (n.endswith(("_", "*")) and name.startswith(n.rstrip("*"))):
            return True
    listed = (env or {}).get("ITK_NUMBER_OF_THREADS_ENV_LIST", "")
    return family in (None, "itk") and name in listed.split(":")


#: Characters that separate paths inside an argument (``MI[a,b,1,32]``, ``-x [m1,m2]``,
#: ``x.nii.gz[0..3]``, ``@file.1D``, ``--name=value``).
_SPLIT = re.compile(r"""([\s,\[\];=:@'"(){}<>|]+)""")

#: Known file suffixes, longest first (the reader a program picks).
SUFFIXES = (
    ".nii.gz",
    ".img.gz",
    ".hdr.gz",
    ".gipl.gz",
    ".BRIK.gz",
    ".1D.dset",
    ".niml.dset",
    ".nii",
    ".hdr",
    ".img",
    ".HEAD",
    ".BRIK",
    ".mha",
    ".mhd",
    ".nrrd",
    ".nhdr",
    ".h5",
    ".hdf5",
    ".mat",
    ".txt",
    ".csv",
    ".json",
    ".1D",
    ".mgz",
    ".mgh",
    ".gii",
    ".tfm",
    ".xfm",
    ".vtk",
    ".par",
)
_AFNI_VIEW = re.compile(r"(\+(?:orig|tlrc|acpc)(?:\.(?:HEAD|BRIK)(?:\.gz)?)?)$")


def suffix(name: str) -> str:
    """The part of a file name a program reads its format from: ``.nii.gz``, ``+orig.HEAD``,
    ``.mat``; else the last suffix."""
    if m := _AFNI_VIEW.search(name):
        return m.group(1)
    lower = name.lower()
    for s in SUFFIXES:
        if lower.endswith(s.lower()) and len(name) > len(s):
            return name[-len(s) :]
    return Path(name).suffix


def companions(path: Path) -> list[Path]:
    """The files a program reads beside ``path`` without being told: an Analyze or NIfTI pair's
    other half, an AFNI dataset's ``.BRIK`` (``.gz``), a Stimulate header's ``.sdt``, and for a
    MetaImage or NRRD header, which names its data files inside, every raw file of its folder."""
    name = path.name
    stems = []
    for main, others in (
        (".hdr", (".img", ".img.gz")),
        (".hdr.gz", (".img.gz", ".img")),
        (".img", (".hdr",)),
        (".img.gz", (".hdr.gz", ".hdr")),
        (".HEAD", (".BRIK", ".BRIK.gz")),
        (".spr", (".sdt",)),
    ):
        if name.endswith(main):
            stems += [path.with_name(name[: -len(main)] + o) for o in others]
    if name.endswith((".mhd", ".nhdr")):
        raw = (".raw", ".zraw", ".raw.gz")
        stems += sorted(p for p in path.parent.iterdir() if p.name.endswith(raw))
    return [p for p in stems if p.is_file()]


class Uncacheable(Exception):
    """A run the cache cannot key or store faithfully (the reason is the message)."""


def temp_root() -> Path:
    return Path(tempfile.gettempdir()).resolve()


def under(path: Path, root: Path) -> bool:
    try:
        path.relative_to(root)
    except ValueError:
        return False
    return True


# ------------------------------------------------------------------------------------------------
# The oracle's identity


@functools.cache
def _shared_libraries(binary: str, ld_library_path: str) -> tuple[tuple[str, str], ...]:
    """``(soname, SHA-256)`` of every shared library ``binary`` loads (``ldd``)."""
    env = {k: v for k, v in os.environ.items() if k not in ("LD_PRELOAD", "LD_LIBRARY_PATH")}
    if ld_library_path:
        env["LD_LIBRARY_PATH"] = ld_library_path
    ldd = shutil.which("ldd")
    if ldd is None:
        return ()
    p = subprocess.run([ldd, binary], capture_output=True, text=True, env=env, check=False)
    libs = []
    for line in p.stdout.splitlines():
        line = line.strip()
        m = re.match(r"(\S+) => (\S+) \(0x[0-9a-f]+\)", line) or re.match(
            r"(/\S+) \(0x[0-9a-f]+\)", line
        )
        if not m:
            continue
        name, path = (m.group(1), m.group(2)) if m.lastindex == 2 else (m.group(1), m.group(1))
        target = Path(path)
        if target.is_file():
            libs.append((Path(name).name, sha256_file(target.resolve())))
    return tuple(sorted(libs))


def program_identity(binary: Path, env: dict[str, str]) -> dict:
    """The oracle's identity: the program's SHA-256, its shared libraries' (and, for a script,
    every file of its build directory)."""
    resolved = binary.resolve()
    identity: dict = {"program": binary.name, "sha256": sha256_file(resolved)}
    with resolved.open("rb") as f:
        script = f.read(2) == b"#!"
    if script:
        build = {
            p.name: sha256_file(p)
            for p in sorted(resolved.parent.iterdir())
            if p.is_file() and p != resolved
        }
        identity["build"] = hashlib.sha256(json.dumps(build, sort_keys=True).encode()).hexdigest()
    else:
        libs = _shared_libraries(str(resolved), env.get("LD_LIBRARY_PATH", ""))
        identity["libraries"] = dict(libs)
    return identity


@functools.cache
def apptainer_version() -> str:
    exe = shutil.which("apptainer")
    if exe is None:
        return "not found"
    p = subprocess.run([exe, "--version"], capture_output=True, text=True, check=False)
    return p.stdout.strip()


def image_identity(image: Path, program: str) -> dict:
    return {
        "image": image.name,
        "image_sha256": sha256_file(image.resolve()),
        "program": program,
        "apptainer": apptainer_version(),
    }


@functools.cache
def machine() -> dict:
    """The architecture and the CPU (model and flags: glibc chooses its kernels by them)."""
    model, flags = platform.processor() or platform.machine(), ""
    try:
        for line in Path("/proc/cpuinfo").read_text(encoding="utf-8").splitlines():
            if line.startswith("model name") and model == (
                platform.processor() or platform.machine()
            ):
                model = line.split(":", 1)[1].strip()
            if line.startswith("flags") and not flags:
                flags = " ".join(sorted(line.split(":", 1)[1].split()))
    except OSError:
        pass
    return {
        "arch": platform.machine(),
        "cpu": model,
        "flags": hashlib.sha256(flags.encode()).hexdigest()[:16],
    }


# ------------------------------------------------------------------------------------------------
# Paths in the arguments


@dataclass(frozen=True)
class Input:
    """A file the run reads: where it is, its bytes' SHA-256 (its blob), its suffix, the files
    read beside it (``(suffix, SHA-256, path)``), and its content's identity in the key
    (:func:`~larmorx_validation.oracle_cache.hashing.sha256_content`)."""

    path: Path
    sha256: str
    suffix: str
    companions: tuple[tuple[str, str, Path], ...]
    content: str
    companions_content: tuple[str, ...] = ()
    #: the argument as written when it named the file relative to the working directory
    relative: str | None = None
    #: the argument as written, by its place, when it named the file by a path that is not
    #: normal (``{d0}/sub/../x.nii``: the program prints it so)
    written: str | None = None
    #: its number, when an argument names it by a pattern (``prior%02d.nii.gz``: Atropos'
    #: priors), not by its path
    series: int | None = None


@dataclass
class Prepared:
    """A run made path-independent: the key's parts, and how the run's paths map to them."""

    parts: dict
    #: (placeholder name, absolute path) of every place, in order.
    places: list[tuple[str, Path]]
    #: the input files, in order (``{in0}``, ``{in1}``, ...)
    inputs: list[Input]
    #: the arguments with placeholders (``{in0}``, ``{out0}/x.nii.gz``)
    template: list[str]
    #: places watched for outputs: name -> (path, recursive)
    watched: dict[str, tuple[Path, bool]] = field(default_factory=dict)
    #: the places that are files (a declared output file), not directories
    files: set[str] = field(default_factory=set)
    #: the environment's variables that matter, as ``verify`` sets them again: paths as
    #: placeholders, ``LD_PRELOAD`` as written, ``HOME`` as ``{home}``
    rerun_env: dict[str, str] = field(default_factory=dict)
    #: ``HOME`` when it is in the key (a small directory of the run's, AFNI's): its path in the
    #: messages is replaced like a place's
    home: Path | None = None
    #: the empty folders of the places (by their roles), for ``verify`` to make again
    empty: list[str] = field(default_factory=list)

    def role_of(self, path: Path) -> str | None:
        """``{place}/rest`` of a path inside a directory place (the longest), or ``None``."""
        best = None
        for name, p in self.places:
            if name in self.files:
                continue
            if (path == p or under(path, p)) and (best is None or len(str(p)) > len(str(best[1]))):
                best = (name, p)
        if best is None:
            return None
        rest = path.relative_to(best[1]).as_posix()
        return "{" + best[0] + "}" + ("" if rest == "." else "/" + rest)

    def watch_roles(self) -> list[tuple[str, bool]]:
        """The watched directories as ``verify`` finds them again: inside a place by its role,
        elsewhere as written."""
        return [(self.role_of(path) or str(path), r) for path, r in self.watched.values()]

    @functools.cached_property
    def key(self) -> str:
        blob = json.dumps(self.parts, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
        return hashlib.sha256(blob.encode()).hexdigest()


#: A printf pattern of a number in a file name (``prior%02d.nii.gz``, ``post%d.nii``): the
#: program reads the files it names (Atropos' ``PriorProbabilityImages[3,prior%02d.nii.gz,w]``).
_PRINTF = re.compile(r"%(0?)(\d*)d")
#: The most files of one pattern the key counts (Atropos' classes: a few).
_SERIES_MAX = 1000


def series(pattern: Path) -> list[tuple[int, Path]]:
    """The existing files a printf pattern names (``prior%02d.nii.gz``: ``prior01.nii.gz``,
    ...), by their numbers, in order; ``[]`` when the name holds no pattern (or several)."""
    name = pattern.name
    found = _PRINTF.findall(name)
    if len(found) != 1 or "%" in _PRINTF.sub("", name) or not pattern.parent.is_dir():
        return []
    m = _PRINTF.search(name)
    assert m is not None
    regex = re.compile(re.escape(name[: m.start()]) + r" *(\d+)" + re.escape(name[m.end() :]))
    out = []
    with os.scandir(pattern.parent) as it:
        for entry in it:
            hit = regex.fullmatch(entry.name)
            if hit and entry.is_file() and name % int(hit.group(1)) == entry.name:
                out.append((int(hit.group(1)), Path(entry.path)))
    return sorted(out)[:_SERIES_MAX]


class _Mapper:
    """Assigns placeholders to the paths of one run."""

    def __init__(self, cwd: Path | None, outputs: Sequence[Path], text: Sequence[str] = ()):
        self.places: list[tuple[str, Path]] = []
        self.inputs: list[Input] = []
        self._input_index: dict[Path, int] = {}
        self.watched: dict[str, tuple[Path, bool]] = {}
        self.files: set[str] = set()
        self.dirs: set[str] = set()
        self.home: Path | None = None
        self.cwd = cwd
        self.tmp = temp_root()
        #: the text the program reads in a path (``policy.path_text``) ...
        self.text = tuple(text)
        #: ... and where it was found in a path the key replaces: argument -> texts
        self.found: dict[int, set[str]] = {}
        if cwd is not None:
            self._place("cwd", cwd, recursive=True)
        else:
            # The process's own directory: a file the run writes there (a relative name) makes
            # it impossible to store.
            self.watched["w-cwd"] = (Path.cwd(), False)
        for i, out in enumerate(outputs):
            out = Path(out).absolute()
            if out.is_dir():
                self._place(f"out{i}", out, recursive=True)
            else:
                # a file the run writes: the file is the place; its directory is watched too
                # (a place of its own, so that whatever else the run writes there is named)
                self._place(f"out{i}", out, recursive=False, file=True)
                self._place(f"out{i}p", out.parent, recursive=False)

    def _place(self, name: str, path: Path, *, recursive: bool, file: bool = False) -> str:
        path = Path(os.path.abspath(path))
        for existing, p in self.places:
            if p == path:
                return existing
        self.places.append((name, path))
        if file:
            self.files.add(name)
        watch = path.parent if file else path
        if not any(w == watch and r for w, r in self.watched.values()):
            self.watched[name] = (watch, recursive)
        return name

    def _input(self, path: Path) -> str:
        path = Path(os.path.abspath(path))
        if path not in self._input_index:
            if under(path, self.tmp) and path.parent != self.tmp:
                # the run may write it (or beside it): its directory is a place, watched
                self._place(f"d{sum(n.startswith('d') for n, _ in self.places)}", path.parent,
                            recursive=False)  # fmt: skip
            comps = tuple((suffix(c.name), sha256_file(c), c) for c in companions(path))
            self._input_index[path] = len(self.inputs)
            self.inputs.append(
                Input(
                    path,
                    sha256_file(path),
                    suffix(path.name),
                    comps,
                    sha256_content(path),
                    tuple(sha256_content(c) for _s, _h, c in comps),
                )
            )
        return f"in{self._input_index[path]}"

    def env_value(self, value: str) -> tuple[str, str]:
        """A variable's value in the key (an existing file by its content, a path inside a
        place by its role) and as ``verify`` sets it again (files as written)."""
        pieces = _SPLIT.split(value)
        key, rerun = [], []
        for i, piece in enumerate(pieces):
            if i % 2 or not piece.startswith("/"):
                key.append(piece)
                rerun.append(piece)
                continue
            path = Path(os.path.abspath(piece))
            if path.is_file():
                key.append(f"<{path.name} {sha256_content(path)}>")
                rerun.append(piece)
            elif (role := self._role(path)) is not None:
                key.append(role)
                rerun.append(role)
            else:
                key.append(piece)
                rerun.append(piece)
        return "".join(key), "".join(rerun)

    def _role(self, path: Path) -> str | None:
        """``{place}/rest`` for a path inside a place (the longest place first)."""
        best = None
        for name, p in self.places:
            if (path == p or under(path, p)) and (best is None or len(str(p)) > len(str(best[1]))):
                best = (name, p)
        if best is None:
            return None
        rest = path.relative_to(best[1]).as_posix()
        return "{" + best[0] + "}" + ("" if rest == "." else "/" + rest)

    def _watch(self, directory: Path) -> None:
        """Watch ``directory`` for the files the run writes (unless a watch covers it)."""
        for w, recursive in self.watched.values():
            if w == directory or (recursive and under(directory, w)):
                return
        self.watched[f"w{len(self.watched)}"] = (directory, False)

    def _note_directories(self, target: Path, anchor: Path) -> None:
        """The directories that exist between ``target``'s place and ``target`` (``verify``
        makes them again; they are in the key: a run writing into a missing directory is not
        one writing into a directory that exists)."""
        best = None
        for name, p in self.places:
            if (anchor == p or under(anchor, p)) and (
                best is None or len(str(p)) > len(str(best[1]))
            ):
                best = (name, p)
        if best is None:
            return
        d = anchor
        while d != best[1] and under(d, best[1]):
            self.dirs.add("{" + best[0] + "}/" + d.relative_to(best[1]).as_posix())
            d = d.parent

    def token(self, text: str, index: int = 0) -> str:
        """One path-like piece of argument ``index``, with its path replaced; the text the
        program reads in it (:attr:`text`) is noted where the key replaces it."""
        out = self._token(text)
        if out != text and (seen := {t for t in self.text if t in text}):
            self.found.setdefault(index, set()).update(seen)
        return out

    def _token(self, text: str) -> str:
        if not text:
            return text
        relative = not text.startswith("/")
        if text.startswith(("/dev/", "/proc/")):
            # a stream or a device, not a file with a content: /dev/stdout is a regular file when
            # the harness's own output goes to one
            return text
        if not relative:
            path = Path(text)
        elif self.cwd is not None or os.sep in text or Path(text).suffix:
            path = (self.cwd or Path.cwd()) / text
            if not path.is_file() and self.cwd is None:
                return text  # a relative name, no working directory: kept as written
        else:
            return text
        if not path.is_file():
            # files named by a pattern (Atropos' prior%02d.nii.gz) are inputs, by their content
            # and number; the pattern stays in the arguments like any path the run may write
            for n, f in series(Path(os.path.abspath(path))):
                k = int(self._input(f)[2:])
                self.inputs[k] = replace(self.inputs[k], series=n)
        if path.is_file():
            name = self._input(path)
            i = int(name[2:])
            if relative:
                self.inputs[i] = replace(self.inputs[i], relative=text)
            elif os.path.normpath(text) != text and (written := self._as_written(text)):
                self.inputs[i] = replace(self.inputs[i], written=written)
            return "{" + name + "}"
        # A directory the run may write in, or a path it may create.
        target = Path(os.path.abspath(path))
        anchor = target if target.is_dir() else _existing_ancestor(target)
        role = self._role(target)
        temporary = anchor is not None and under(anchor, self.tmp) and anchor != self.tmp
        if role is None and not relative and temporary:
            # a temporary directory: a place of its own
            n = sum(name.startswith("d") for name, _ in self.places)
            self._place(f"d{n}", anchor, recursive=False)
            role = self._role(target)
        if role is not None and anchor is not None:
            self._watch(anchor)
            self._note_directories(target, anchor)
            return text if relative else role
        if not relative and anchor is not None and len(anchor.parts) > 3:
            # Elsewhere: kept as written, but watched: a file the run writes there makes it
            # impossible to store (the cache could not put it back).
            self._watch(anchor)
        return text

    def _as_written(self, text: str) -> str | None:
        """``{place}`` and the rest of ``text`` as written, for the longest place it starts
        with (``None``: none)."""
        best = None
        for name, p in self.places:
            if name in self.files:
                continue
            if text.startswith(str(p) + "/") and (best is None or len(str(p)) > len(str(best[1]))):
                best = (name, p)
        return None if best is None else "{" + best[0] + "}" + text[len(str(best[1])) :]

    def argument(self, arg: str, index: int = 0) -> str:
        """Argument ``index`` with its paths replaced. A path with blanks in it (``/tmp/x/with
        blank/in.nii``) is one path where the joined pieces name an existing file or directory,
        or a file in an existing directory (until 2026-10-28 its pieces were taken apart, and
        the file it named was not an input: machine-move-proof.md)."""
        pieces = _SPLIT.split(arg)
        out, i = [], 0
        while i < len(pieces):
            if i % 2:
                out.append(pieces[i])
                i += 1
                continue
            j = self._blanks(pieces, i)
            out.append(self.token("".join(pieces[i : j + 1]), index))
            i = j + 1
        return "".join(out)

    def _blanks(self, pieces: list[str], i: int) -> int:
        """The last piece of the longest path starting at piece ``i`` whose pieces are joined by
        blanks only (``i`` itself when there is none)."""
        first = pieces[i]
        if not (first.startswith("/") or os.sep in first):
            return i

        def at(text: str) -> Path:
            return Path(text) if text.startswith("/") else (self.cwd or Path.cwd()) / text

        # a piece that names something by itself is never joined to a path the run may create
        alone = at(first).exists()
        best = i
        k = i + 2
        while k < len(pieces) and pieces[k - 1].isspace() and pieces[k]:
            path = at("".join(pieces[i : k + 1]))
            if path.exists() or (not alone and path.parent.is_dir()):
                best = k
            k += 2
        return best


def _existing_ancestor(path: Path) -> Path | None:
    for parent in path.parents:
        if parent.is_dir():
            return parent
    return None


@functools.cache
def _real_home() -> str:
    try:
        import pwd

        return pwd.getpwuid(os.getuid()).pw_dir
    except (ImportError, KeyError):  # pragma: no cover - not POSIX
        return str(Path.home())


def _env_part(
    env: dict[str, str], mapper: _Mapper, family: str | None
) -> tuple[dict[str, str], dict[str, str]]:
    """The environment's part of the key (the variables a program of ``family`` reads), and the
    same variables as ``verify`` sets them."""
    out, rerun = {}, {}
    for name in sorted(env):
        if not env_matters(name, family, env):
            continue
        value = env[name]
        if name == "HOME":
            home = Path(value)
            if os.path.abspath(value) == os.path.abspath(_real_home()) or not home.is_dir():
                continue  # the user's home: not part of the key (AFNI's runs set an empty one)
            digest = directory_digest(home, ignore=WRITTEN_IN_HOME)
            if digest is None:
                raise Uncacheable(f"HOME ({value}) is a large directory, not hashed")
            out[name] = f"<directory {digest}>"
            rerun[name] = "{home}"
            mapper.home = Path(os.path.abspath(value))
        else:
            out[name], rerun[name] = mapper.env_value(value)
    return out, rerun


def prepare(
    oracle: dict,
    args: Sequence[str],
    env: dict[str, str],
    *,
    cwd: Path | None = None,
    outputs: Sequence[Path] = (),
    threads_known: bool = True,
    family: str | None = None,
    extra: dict | None = None,
    inputs: Sequence[Path] = (),
    text: Sequence[str] = (),
) -> Prepared:
    """The key's parts of running the oracle ``oracle`` (``program_identity`` or
    ``image_identity``) with ``args`` in ``env``; ``family`` names the variables that matter
    (:data:`ENV_FAMILIES`; ``None``: every family's); ``inputs`` the files the program reads
    without the arguments naming them (after the named ones, in the order given); ``text`` what
    the program may read in a path's text (``policy.path_text``): where a path the key replaces
    by its role holds it, the key keeps it (``parts["text"]``, only then: every other run keeps
    its key)."""
    mapper = _Mapper(Path(os.path.abspath(cwd)) if cwd is not None else None, outputs, text)
    template = [mapper.argument(str(a), i) for i, a in enumerate(args)]
    for path in inputs:
        if not Path(path).is_file():
            raise Uncacheable(f"an input that is not a file: {path}")
        mapper._input(Path(path))
    env_part, rerun_env = _env_part(env, mapper, family)
    parts = {
        "format": KEY_FORMAT,
        "oracle": oracle,
        "args": template,
        "inputs": [
            {
                "content": i.content,
                "suffix": i.suffix,
                **(
                    {
                        "companions": dict(
                            zip((c[0] for c in i.companions), i.companions_content, strict=True)
                        )
                    }
                    if i.companions
                    else {}
                ),
                # a path not written normally (a/sub/../x) is printed so: its shape counts
                **(
                    {"spelled": i.written[: len(i.written) - len(i.path.name)] + "{name}"}
                    if i.written
                    else {}
                ),
                # a file named by a pattern, by its number (prior%02d.nii.gz: 1, 2, ...)
                **({"series": i.series} if i.series is not None else {}),
            }
            for i in mapper.inputs
        ],
        "env": env_part,
        "cwd": "{cwd}" if cwd is not None else None,
        "directories": sorted(mapper.dirs),
        "machine": machine() | ({} if threads_known else {"cpus": _cpus()}),
    }
    empty, closed = _folders(mapper)
    if closed:  # only then: every other run keeps its key
        parts["closed"] = closed
    if mapper.found:
        parts["text"] = {str(i): sorted(t) for i, t in sorted(mapper.found.items())}
    if extra:
        parts["extra"] = extra
    return Prepared(
        parts,
        mapper.places,
        mapper.inputs,
        template,
        mapper.watched,
        mapper.files,
        rerun_env,
        mapper.home,
        empty,
    )


def _folders(mapper: _Mapper) -> tuple[list[str], list[str]]:
    """Of the run's own folders (its working directory and those its suite declares, everything
    below them): the empty ones, which no input names, and the ones it may not write into (a run
    that cannot write its output is not the run that can: until 2026-12-24 they shared a key)."""
    empty, closed = [], []
    roots = [
        p
        for n, p in mapper.places
        if n not in mapper.files and mapper.watched.get(n, ("", False))[1]
    ]
    for root in roots:
        for d, folders, names in os.walk(root):
            path = Path(d)
            if any(r != root and r == path for r in roots):
                folders.clear()  # a place of its own
                continue
            if not folders and not names and path != root:
                empty.append(mapper._role(path) or d)
            if not os.access(d, os.W_OK):
                closed.append(mapper._role(path) or d)
    return sorted(set(empty)), sorted(set(closed))


def _cpus() -> int:
    try:
        return len(os.sched_getaffinity(0))
    except AttributeError:  # pragma: no cover - not Linux
        return os.cpu_count() or 1


__all__ = [
    "COMMON_ENV",
    "ENV_FAMILIES",
    "KEY_FORMAT",
    "Input",
    "Prepared",
    "Uncacheable",
    "apptainer_version",
    "companions",
    "env_matters",
    "env_names",
    "image_identity",
    "machine",
    "prepare",
    "program_identity",
    "series",
    "suffix",
    "temp_root",
]
