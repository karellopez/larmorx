# SPDX-License-Identifier: Apache-2.0
"""The participant's cortex reconstructed: FreeSurfer's ``recon-all``, larmorx's own, on the pipeline's T1w reference and
with the pipeline's brain mask in the place of FreeSurfer's (docs/larmorprepx/design.md).

:func:`obtain` gives a participant's: the one in FreeSurfer's folder when it was made of the same images, or a new one, by
:func:`reconstruct`, kept there afterwards.

1. The first half: the head conformed, its bias field, Talairach's space, its intensities (``-autorecon1 -noskullstrip``).
2. :func:`put_brain`: the pipeline's brain where ``recon-all`` would have its own (``mri/brainmask.mgz``).
3. The second half: the atlas, the structures, the white matter, the surfaces, the parcels and the tables (``-gcareg
   -autorecon2 -autorecon3``), as the calls of :func:`second`, which run the same commands as one call would.
4. The surface in the middle of the cortex, which fMRIPrep adds to FreeSurfer's folder.

With a T2w or a FLAIR image the outer surface is placed once more by it (``-T2pial``, ``-FLAIRpial``), where the T1w hardly tells the
cortex from the dura and the vessels beside it.

:func:`reconstruct` is a stage that goes on where it stopped (:class:`.work.Steps`): what is kept is one of these calls.

Ported from sMRIPrep 0.19.2, fMRIPrep 25.2.6's (Apache-2.0, the NiPreps developers): ``workflows/surfaces.py``
(``init_surface_recon_wf``, ``init_autorecon_resume_wf``, ``_check_cw256``); niworkflows 1.15.2's
``interfaces/freesurfer.py`` (``detect_inputs``, ``inject_skullstripped``).

Corrected by default (``upstream_defects="reproduce"`` gives fMRIPrep's result):

- PIPE-113: a head with voxels under 0.95 mm is reconstructed with FreeSurfer's ``-hires``, which fMRIPrep says to the first call
  alone. The others then leave out what the option asks of them: the first surfaces keep the small triangles of the small voxels
  (0.5 mm² is what ``-hires`` makes of them).
"""

from __future__ import annotations

import gzip
import hashlib
import json
import logging
import os
import re
import shutil
import time
import uuid
from collections.abc import Sequence
from dataclasses import asdict, dataclass, replace
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import _core, _defects, _fetch, _replica
from larmorx.image import Image
from larmorx.pipelines.larmorprepx import surfaces
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx._lta import _grid
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.surfaces import HEMISPHERES, Reconstruction
from larmorx.pipelines.larmorprepx.tools import MissingToolError, Tool, port
from larmorx.pipelines.larmorprepx.work import RESULT, Busy, Done, Steps, Work, stage

__all__ = [
    "SECOND",
    "Call",
    "ToMake",
    "atlases",
    "check_folder",
    "contrast",
    "high_resolution",
    "is_ours",
    "memory",
    "obtain",
    "programs",
    "put_brain",
    "reconstruct",
    "second",
    "wide",
]

_LOGGER = logging.getLogger("larmorx.larmorprepx")


@dataclass(frozen=True)
class Call:
    """A call of ``recon-all``: ``what`` it does, its ``flags``, and whether the program can run the two ``hemispheres`` side by side
    in it (each then gets half of the threads)."""

    what: str
    flags: tuple[str, ...]
    hemispheres: bool = False


FIRST = Call("the head conformed", ("-noskullstrip", "-noT2pial", "-noFLAIRpial"))
#: ``-gcareg -autorecon2 -autorecon3``, cut where a stop costs little (the replica: three quarters of an hour).
SECOND = (
    Call("the atlas laid on the head", ("-gcareg", "-canorm")),
    Call("the atlas fitted to the brain", ("-careg",)),
    Call("the structures labelled", ("-calabel",)),
    Call("the white matter", ("-normalization2", "-maskbfs", "-segmentation", "-fill")),
    Call("the first surfaces", ("-tessellate", "-smooth1", "-inflate1", "-qsphere"), True),
    Call("their handles and holes mended", ("-fix",), True),
    Call("the white surface", ("-autodetgwstats", "-white-preaparc", "-cortex-label")),
    Call("the surface inflated", ("-smooth2", "-inflate2", "-curvHK"), True),
    Call("the spheres", ("-sphere",), True),
    Call("the spheres laid on the average folds", ("-surfreg",)),
    Call("the first parcels", ("-jacobian_white", "-avgcurv", "-cortparc"), True),
    Call("the final surfaces", ("-white", "-pial")),
    Call("the ribbon", ("-curvstats", "-cortribbon")),
    Call("the other parcels", ("-cortparc2", "-cortparc3", "-pctsurfcon"), True),
    Call(
        "the labels in the volume and the tables",
        (
            *("-hyporelabel", "-apas2aseg", "-aparc2aseg", "-wmparc"),
            *("-parcstats", "-parcstats2", "-parcstats3", "-segstats"),
        ),
    ),
    Call("the labels of known areas", ("-balabels",), True),
)
#: The same steps for the clean room, some minutes in all: it runs side by side whatever can, over the whole of a call, and nothing beside
#: the atlas' fit, so one cut after that costs no time.
_FIT = 2
SECOND_SIDE_BY_SIDE = (
    Call(SECOND[_FIT - 1].what, tuple(f for c in SECOND[:_FIT] for f in c.flags)),
    Call(
        "the structures, the surfaces, the parcels and the tables",
        tuple(f for c in SECOND[_FIT:] for f in c.flags),
    ),
)

#: About how much memory :func:`reconstruct` takes at its peak (GB), all of its programs together: measured. (The replica of ``recon-all``
#: keeps what its programs used until the call ends: its peak is in the tables at the end.)
MEMORY = {"clean-room": 2.0, "replica": 5.0}
#: The longest name of a participant's folder in which FreeSurfer's own programs still work (bytes).
LONGEST = 165
#: In a reconstruction of larmorprepx's: what it was made of, and by what.
RECORD = "scripts/larmorprepx.json"


def second(implementation: str) -> tuple[Call, ...]:
    """The calls of the second half, for the port of ``recon-all`` that runs."""
    return SECOND if implementation == "replica" else SECOND_SIDE_BY_SIDE


def memory(settings: Settings) -> float:
    """:data:`MEMORY` of the port that runs."""
    return MEMORY[port("freesurfer", "recon-all", settings)[0]]


def programs() -> list[tuple[str, str, str]]:
    """The programs :func:`reconstruct` runs, and what for (:func:`.tools.check`; what ``recon-all`` starts besides: :func:`atlases`)."""
    return [
        ("freesurfer", "recon-all", "the cortex reconstructed"),
        ("freesurfer", "mris_expand", "the surface in the middle of the cortex"),
    ]


def contrast(t2w: Sequence[Path], flair: Sequence[Path]) -> tuple[Path | None, Path | None]:
    """niworkflows' ``detect_inputs``: the T2w image, or else the FLAIR image, that refines the outer surface: the first of its
    kind, when its voxels are under 1.2 mm."""

    def fine(images: Sequence[Path]) -> Path | None:
        good = bool(images) and bool(_sizes(images[0]).max() < np.float32(1.2))
        return images[0] if good else None

    first = fine(t2w)
    return first, None if first is not None else fine(flair)


def _larmorx() -> str:
    """larmorx's own program, which ``recon-all``'s replica starts for one step (``talairach_avi``): beside this Python, whose
    environment need not be activated, or on the ``PATH``. :class:`.tools.MissingToolError` when it is nowhere."""
    beside = os.pathsep.join(_replica.search_dirs())
    found = (shutil.which("larmorx", path=beside) if beside else None) or shutil.which("larmorx")
    if found is None:
        raise MissingToolError(
            "recon-all starts the program larmorx, which is neither beside this Python "
            f"({beside}) nor on the PATH: it comes with pip install larmorx"
        )
    return found


def _recon_all(
    words: Sequence[str | os.PathLike[str]], subjects: Path, *, home: Path, settings: Settings
) -> None:
    """``recon-all``, run as :func:`larmorx.freesurfer.recon_all` runs it, with ``FREESURFER`` too, which FreeSurfer's
    set-up script sets beside ``FREESURFER_HOME`` and without which some of its scripts end (FS-1995, with ``"reproduce"``);
    the replica also gets the place of larmorx's own program."""
    from larmorx.freesurfer import _run

    implementation, _ = port("freesurfer", "recon-all", settings)
    folders = {"SUBJECTS_DIR": subjects, "FREESURFER_HOME": home, "FREESURFER": home}
    variables = {name: os.fspath(folder) for name, folder in folders.items()}
    if implementation == "replica":
        variables["LARMORX_BIN"] = _larmorx()
    _run.run_chosen(
        "recon-all",
        [os.fspath(w) for w in words],
        _run.choose("recon-all", implementation),
        upstream_defects=settings.upstream_defects,
        cwd=os.fspath(subjects),
        n_threads=settings.n_threads,
        settings=variables,
        above=2,
    )


def _table() -> dict[str, tuple[int, str]]:
    """The files of FreeSurfer 8.2.0's that ``recon-all``'s classic stream reads, by their places in its folder: size and SHA-256
    (larmorx's table of the files from outside)."""
    rows = (row for _, family, *_, files in _core.assets_table() if family == "freesurfer" for row in files)  # fmt: skip
    return {name: (size, digest) for name, size, digest, *_ in rows}


def _others(home: Path) -> list[str]:
    """Which of those files ``home`` does not hold, or holds in another version."""

    def right(file: Path, size: int, digest: str) -> bool:
        try:
            if file.stat().st_size != size:
                return False
            with file.open("rb") as f:
                return hashlib.file_digest(f, "sha256").hexdigest() == digest
        except OSError:
            return False

    return [name for name, (size, digest) in _table().items() if not right(home / name, size, digest)]  # fmt: skip


def atlases(settings: Settings, contrast: bool = False) -> Path:
    """A folder laid out as FreeSurfer 8.2.0's, with the atlases, the tables and the average participant that ``recon-all`` reads:
    ``FREESURFER_HOME`` when all of them are there in that version, so that every computer gets the same answer; else larmorx's data cache,
    into which those that are not there are fetched, once (``larmorx fetch freesurfer`` brings them ahead).

    :class:`.tools.MissingToolError` when they cannot be had, or when a program that ``recon-all``'s replica starts is not there: larmorx's
    own, and with a T2w or FLAIR image (``contrast``) ``tkregister2_cmdl``'s replica."""
    implementation, _ = port("freesurfer", "recon-all", settings)
    if implementation == "replica":
        if contrast and _replica.find("freesurfer", "tkregister2_cmdl") is None:
            known = _replica.registry()["freesurfer", "tkregister2_cmdl"]
            raise MissingToolError(
                f"recon-all with a T2w or FLAIR image starts tkregister2_cmdl, which is not installed: {known.install}; "
                "or leave the image out (--ignore t2w flair)"
            )
        _larmorx()
    if said := os.environ.get("FREESURFER_HOME"):
        others = _others(Path(said))
        if not others:
            return Path(said)
        more = f" and {len(others) - 1} more files" if len(others) > 1 else ""
        _LOGGER.info(
            "FREESURFER_HOME lacks %s%s of FreeSurfer 8.2.0's, or has another version: larmorx's own copies are read", others[0], more
        )  # fmt: skip
    try:
        folders = set(_fetch.fetch_sets(["freesurfer"], say=_LOGGER.info).values())
    except _fetch.FetchError as exc:
        raise MissingToolError(
            f"recon-all reads FreeSurfer's atlases and its average participant: {exc}\n"
            "(--fs-no-reconall processes the volume alone, without them)"
        ) from exc
    (home,) = folders
    return home


def _version() -> str:
    """What those files are, in a few letters."""
    said = "".join(f"{name} {digest}\n" for name, (_, digest) in sorted(_table().items()))
    return hashlib.sha256(said.encode()).hexdigest()[:16]


def check_folder(work: Path, subject: str, settings: Settings) -> None:
    """Before an hour's work in the working folder ``work``: with ``"reproduce"`` FreeSurfer's programs end, as FreeSurfer's do, where a
    file's name has some 215 bytes or more (FS-1571), and the longest below a participant's folder has 45. ``ValueError`` then."""
    folder = work / f"{reconstruct.stage_name}-{'0' * 12}" / subject  # type: ignore[attr-defined]
    length = len(os.fsencode(folder))
    if settings.reproduce and length > LONGEST:
        raise ValueError(
            f"with --upstream-defects reproduce FreeSurfer's programs end in folders with names this long ({folder}: {length} "
            f"bytes, {LONGEST} at most): choose a shorter working folder (-w)"
        )


def high_resolution(image: Path) -> bool:
    """niworkflows' ``detect_inputs``: every voxel's side is shorter than 0.95 mm."""
    return bool(_sizes(image).max() < np.float32(1 - 0.05))  # (numpy 2 compares in 32 bits)


def wide(image: Path) -> bool:
    """sMRIPrep's ``_check_cw256``: the image is longer than 256 mm somewhere, FreeSurfer's own box."""
    shape = np.array(read(image).shape[:3])
    return bool(np.any(shape * _sizes(image) > 256))


def _sizes(image: Path) -> np.ndarray:
    header = read(image).header
    assert header is not None
    return np.asarray(header.pixdim[1:4], dtype=np.float32)


# ------------------------------------------------------------------------------------------------


def put_brain(head: Path, brain: Path, folder: Path, settings: Settings) -> None:
    """niworkflows' ``inject_skullstripped``: ``head`` (``T1.mgz``) where the pipeline's ``brain`` is above zero, by the nearest
    voxel, as ``brainmask.auto.mgz`` and ``brainmask.mgz`` in ``folder``.

    ``brain``: the T1w inside its mask. (Its own darkest voxels are zero too and are left out, 0.1 to 0.4 % of three heads'
    masks: vessels and fluid, none as bright as the cortex.)"""
    from larmorx.niworkflows.sampling import resample_img_nearest

    stripped = read(brain)
    inside = (np.asanyarray(stripped.data) > 0).astype(np.uint8)
    shape, affine = _grid(head)
    there = resample_img_nearest(
        Image(inside, stripped.affine, stripped.header), affine, shape,
        nilearn_version=settings.versions.nilearn, scipy_version=settings.versions.scipy, **settings.tool,
    )  # fmt: skip
    raw = gzip.decompress(head.read_bytes())
    count = int(np.prod(shape))
    if raw[20:24] != b"\0\0\0\0":  # (the type's code: bytes)
        raise ValueError(f"{head}: a volume of bytes was expected")
    values = np.frombuffer(raw, np.uint8, count, 284).reshape(shape, order="F")
    values = values * (np.asarray(there.data) > 0)
    # the header as nibabel writes it for an image with these axes
    size = np.sqrt((affine[:3, :3] ** 2).sum(axis=0))
    centre = affine @ np.array([*(np.array(shape) / 2.0), 1.0])
    axes = np.concatenate([size, (affine[:3, :3] / size).T.ravel(), centre[:3]]).astype(">f4")
    header = raw[:24] + bytes(4) + raw[28:30] + axes.tobytes() + bytes(194)
    whole = header + values.astype(np.uint8).tobytes(order="F") + bytes(20)
    packed = gzip.compress(whole, compresslevel=6, mtime=0)
    for name in ("brainmask.auto.mgz", "brainmask.mgz"):
        (folder / name).write_bytes(packed)


@stage("reconall", version=2, goes_on=True)
def reconstruct(
    t1w: Path,
    brain: Path,
    *,
    subject: str,
    submillimetre: bool = True,
    t2w: Path | None = None,
    flair: Path | None = None,
    out_dir: Path,
    settings: Settings,
) -> Reconstruction:
    """FreeSurfer's reconstruction of the head ``t1w`` (the reference before its bias field is taken out), its ``brain`` (the
    T1w inside the mask) from the pipeline, in ``out_dir/<subject>``.

    ``submillimetre``: with ``-hires`` when the voxels are that small (fMRIPrep's ``--no-submm-recon`` leaves it out).
    ``t2w``, ``flair``: a raw image that refines the outer surface (:func:`contrast` chooses it). With two threads or more
    whatever can go side by side does (the replica: the two hemispheres). A folder ``out_dir`` in which this was stopped is gone on with."""
    out = Path(out_dir)
    home = atlases(settings, t2w is not None or flair is not None)
    if t2w is not None and flair is not None:
        raise ValueError("the outer surface is refined by a T2w or by a FLAIR image, not by both")
    implementation, tool = port("freesurfer", "recon-all", settings)
    calls = second(implementation)
    pial = ("-T2pial",) if t2w is not None else ("-FLAIRpial",) if flair is not None else ()
    fine = submillimetre and high_resolution(t1w)
    size = (("-hires",) if fine else ()) + (("-cw256",) if wide(t1w) else ())
    _stopped(out / subject)
    of = {
        "t1w": t1w,
        "brain": brain,
        "contrast": [t2w, flair],
        "calls": [[c.what, *c.flags] for c in (FIRST, *calls)],
        "more": [*size, *pial],
        "settings": settings.key(),
        "program": [tool.port, tool.package, tool.version],
        "atlases": _version(),
    }
    steps = Steps(out / "steps.json", out / subject, of, apart=("scripts",))
    count = len(calls) + 3

    def call(c: Call, more: Sequence[str | Path] = ()) -> None:
        n = settings.n_threads
        side = implementation == "replica" and c.hemispheres and n > 1
        threads = ["-openmp", str(n // 2 if side else n), *(["-parallel"] if side else [])]
        words = ["-s", subject, "-no-v8", *threads, *more, *c.flags]
        _recon_all(words, out, home=home, settings=settings)

    def first() -> None:
        more: list[str | Path] = ["-i", t1w, "-autorecon1", *size]
        if fine:
            # FreeSurfer's advice for small voxels; recon-all keeps the file for its other calls
            expert = out / "expert.opts"
            expert.write_text("mris_inflate -n 50\n", encoding="utf-8", newline="\n")
            more += ["-expert", expert]
        more += ["-T2", t2w] if t2w is not None else []
        more += ["-FLAIR", flair] if flair is not None else []
        call(FIRST, more)

    again: tuple[str, ...] = ()
    if fine:
        again = () if settings.reproduce else ("-hires",)
        detail = f"{Path(t1w).name}: voxels under 0.95 mm; -hires is said to "
        detail += "recon-all's first call alone, as fMRIPrep does" if settings.reproduce else "all of recon-all's calls (fMRIPrep: the first alone)"  # fmt: skip
        _defects.warn([("PIPE-113", "sMRIPrep init_surface_recon_wf", settings.upstream_defects, detail)])  # fmt: skip

    mri = out / subject / "mri"
    todo = [(FIRST.what, first)]
    todo.append(("the pipeline's brain", lambda: put_brain(mri / "T1.mgz", brain, mri, settings)))
    for c in calls:
        more = (*again, *pial) if "-pial" in c.flags else again
        todo.append((c.what, lambda c=c, more=more: call(c, more)))
    todo.append(("the middle surface", lambda: _middle(out / subject, settings)))
    assert len(todo) == count
    _average(home, out)
    for i, (what, step) in enumerate(todo, 1):
        steps.run(f"recon-all, {i} of {count}: {what}", step)
    average = out / "fsaverage"
    if average.is_symlink():  # recon-all's link to FreeSurfer's folder
        average.unlink()
    elif average.is_dir():
        shutil.rmtree(average)
    named = ("recon-all", "mris_expand")
    tools = tuple(port("freesurfer", name, settings)[1] for name in named)
    return replace(surfaces.reconstruction(out / subject), tools=tools)


# ------------------------------------------------------------------------------------------------
# FreeSurfer's folder


@dataclass(frozen=True)
class ToMake:
    """A reconstruction to make: its ``place``, FreeSurfer's folder of the participant (``<SUBJECTS_DIR>/sub-01``);
    ``submillimetre``: :func:`reconstruct`'s."""

    place: Path
    submillimetre: bool = True


def is_ours(place: Path) -> bool:
    """Whether larmorprepx made the reconstruction in ``place``."""
    return _record(place)[0] is not None


def _record(place: Path) -> tuple[str | None, tuple[Tool, ...]]:
    """Of a reconstruction of ours: the key of the images, the options and the settings it was made of, and what made it."""
    try:
        said = json.loads((place / RECORD).read_text(encoding="utf-8"))
        return str(said["MadeOf"]), tuple(Tool(**t) for t in said["Tools"])
    except (OSError, ValueError, KeyError, TypeError):
        return None, ()


def _spent(record: Path) -> tuple[float, float | None] | None:
    """How long a reconstruction took and how much memory it held (GB), from the record beside it or the stage's own result; of one that was stopped and
    went on, all of its steps."""
    try:
        said = {k.lower(): v for k, v in json.loads(record.read_text(encoding="utf-8")).items()}
        seconds, memory = float(said["seconds"]), said.get("memory")
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return None
    try:
        steps = json.loads((record.parent / "steps.json").read_text(encoding="utf-8"))["steps"]
        seconds = max(seconds, round(sum(float(s["seconds"]) for s in steps), 1))
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return seconds, None if memory is None else float(memory)


def obtain(
    what: ToMake,
    t1w: Path,
    brain: Path,
    work: Work,
    settings: Settings,
    *,
    t2w: Path | None = None,
    flair: Path | None = None,
) -> Reconstruction:
    """The reconstruction of the head ``t1w`` with its ``brain``, in ``what.place``: made now (:func:`reconstruct`), unless the one
    that is there was made of the same. One of ours that was made of other images, or with other options, is set aside
    under another name, never removed, as somebody may have worked on it."""
    words: dict[str, Any] = {"subject": what.place.name, "submillimetre": what.submillimetre}
    words |= {k: v for k, v in (("t2w", t2w), ("flair", flair)) if v is not None}
    key = work.key(reconstruct, (t1w, brain), {**words, "settings": settings})
    before, tools = _record(what.place)
    if before == key and work.reuse:
        _LOGGER.info("reconall: there already (%s)", what.place)
        name = reconstruct.stage_name  # type: ignore[attr-defined]
        seconds, memory = _spent(what.place / RECORD) or _spent(work.folder / f"{name}-{key[:12]}" / RESULT) or (0.0, None)  # fmt: skip
        options = {"subject": what.place.name, "submillimetre": what.submillimetre}
        work.history.append(Done(name, what.place, True, seconds, memory, options))
        return replace(surfaces.reconstruction(what.place), tools=tools)
    made = work.run(reconstruct, t1w, brain, **words, settings=settings)
    what.place.parent.mkdir(parents=True, exist_ok=True)
    partial = what.place.with_name(f".{what.place.name}.{uuid.uuid4().hex[:6]}")
    try:
        shutil.copytree(made.folder, partial, symlinks=True)
        record = {"Name": "larmorprepx", "MadeOf": key, "Tools": [asdict(t) for t in made.tools]}
        if (spent := _spent(work.history[-1].folder / RESULT)) is not None:
            record |= {"Seconds": spent[0], "Memory": spent[1]}
        text = json.dumps(record, indent=2) + "\n"
        (partial / RECORD).write_text(text, encoding="utf-8", newline="\n")
        if what.place.exists():
            if before is None:
                raise FileExistsError(f"{what.place} appeared meanwhile, and larmorprepx did not make it")  # fmt: skip
            aside = what.place.with_name(f"{what.place.name}.{time.strftime('%Y%m%d-%H%M%S')}")
            what.place.rename(aside)
            _LOGGER.warning(
                "%s was made of another T1w or brain mask, or with other options: it is %s now",
                what.place, aside.name,
            )  # fmt: skip
        partial.rename(what.place)
    except BaseException:
        shutil.rmtree(partial, ignore_errors=True)
        raise
    return replace(surfaces.reconstruction(what.place), tools=made.tools)


# ------------------------------------------------------------------------------------------------


def _middle(folder: Path, settings: Settings) -> None:
    """fMRIPrep's ``surf/?h.midthickness``."""
    made = surfaces.reconstruction(folder)
    beside = folder / "tmp" / "middle"
    beside.mkdir(parents=True, exist_ok=True)
    for _, h in HEMISPHERES:
        path, _ = surfaces._middle(made, h, beside, settings)
        path.replace(folder / "surf" / path.name)
    beside.rmdir()


def _average(home: Path, out: Path) -> None:
    """On Windows, where not every account may make the link that ``recon-all`` lays to the average participant: the files that are read
    there, copied beside the participant."""
    if os.name != "nt":
        return
    for name in _table():
        if name.startswith("subjects/fsaverage/"):
            to = out / Path(name).relative_to("subjects")
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(home / name, to)


def _stopped(folder: Path) -> None:
    """Before the work goes on in ``folder``: the marks of a ``recon-all`` that was stopped are taken away;
    :class:`.work.Busy` when it runs still (its larmorprepx was killed, and the program was not)."""
    for mark in (folder / "scripts").glob("IsRunning*"):
        found = re.search(r"PROCESSID\s+(\d+)", mark.read_text(encoding="utf-8", errors="replace"))
        # (the clean room runs in this process: a mark with its number is of a call of it that failed)
        if found and int(found[1]) != os.getpid() and _runs(int(found[1])):
            raise Busy(
                f"recon-all (process {found[1]}) works in {folder} still: wait until it ends, or stop it "
                f"(if that process is another program, delete {mark})"
            )
        mark.unlink()


def _runs(process: int) -> bool:
    """Whether there is a process of this number."""
    if os.name != "nt":
        try:
            os.kill(process, 0)
        except ProcessLookupError:
            return False
        except PermissionError:
            return True
        return True
    import ctypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)  # type: ignore[attr-defined]
    handle = kernel.OpenProcess(0x00100000, False, process)  # SYNCHRONIZE
    if not handle:
        return False
    waiting = kernel.WaitForSingleObject(handle, 0) == 0x102  # WAIT_TIMEOUT: it has not ended
    kernel.CloseHandle(handle)
    return bool(waiting)
