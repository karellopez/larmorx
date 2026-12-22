# SPDX-License-Identifier: Apache-2.0
"""``talairach_avi``: the Talairach registration of recon-all's classic stream (FreeSurfer 8.2.0).

The affine transform from a head's scanner coordinates to MNI305's. The head, blurred, is
registered to the 711-2C atlas (the average of 305 heads in MNI305 space, Washington University's)
by the cosine of the two images over the atlas's brain mask: two grids of translations, a rigid
search, then three affine ones (Buckner et al. 2004, "A unified approach for morphometric and
functional data analysis in young, old, and demented adults using automated atlas-based head size
normalization", NeuroImage 23:724-738). recon-all takes its estimate of the total intracranial
volume from the transform's determinant.

FreeSurfer's ``talairach_avi`` runs Washington University's 4dfp tools, whose terms forbid
reproducing their source, so it has a clean room only (``crates/larmorx-fs-classic``, Apache-2.0,
written from ``specs/freesurfer-talairach.md``, itself written from black-box runs and public
documents): ``implementation="replica"`` raises ``NotImplementedError``. On six heads its transforms
are 0.004 to 0.009 mm from FreeSurfer's on average over the brain, less than FreeSurfer's own
change when the input's last bit does (``docs/validation/freesurfer-talairach.md``).

The atlas and its mask (two files of 67 MB) are FreeSurfer's data, which larmorx does not ship:
they are read from ``$FREESURFER_HOME/average`` when FreeSurfer is installed, else downloaded once
from FreeSurfer's public server into larmorx's data cache (``LARMORX_DATA_DIR``, else the user's
cache folder), and checked against their SHA-256 at every use.
"""

from __future__ import annotations

import os
import tempfile
from dataclasses import dataclass
from typing import Any

import numpy as np

from larmorx import _defects, _replica
from larmorx._defects import UpstreamDefectsName
from larmorx._replica import ImplementationName
from larmorx.freesurfer import _run

__all__ = ["TalairachResult", "talairach_avi"]

#: The default atlas (``--atlas``).
_ATLAS = "711-2C_as_mni_average_305"

#: recon-all's estimated total intracranial volume is this (mm³) over the transform's determinant.
_ETIV_SCALE = 1948106.0


@dataclass(frozen=True)
class TalairachResult:
    """What ``talairach_avi`` found and wrote.

    Attributes
    ----------
    xfm
        The transform, 4 × 4: from the image's scanner coordinates (RAS+, mm) to MNI305's, with the
        six decimals of the ``.xfm`` file.
    voxel_map
        The registration's voxel map, 4 × 4: from the atlas's voxels to the image's as stored
        (``..._t4_vox2vox.txt``, with its file's decimals).
    eta
        The final similarity of the head and the atlas (their cosine over the atlas's mask, at most
        1), which recon-all's quality check reads from the log (about 0.97 for a good match).
    curvatures
        How sharply the similarity falls off along each of the twelve affine parameters (100,000
        times the second-order coefficient), which recon-all's quality check reads too.
    log
        The program's log.
    lta
        The same transform as an LTA file (FreeSurfer's format), its text.
    files
        The files written, by what they hold (``"xfm"``, ``"lta"``, ``"voxel_map"``, ``"log"``),
        when ``xfm`` was given; empty otherwise.
    implementation
        What computed them (:class:`larmorx.Implementation`: larmorx's clean room).
    """

    xfm: np.ndarray
    voxel_map: np.ndarray
    eta: float
    curvatures: tuple[int, ...]
    log: str
    lta: str
    files: dict[str, str]
    implementation: _replica.Implementation

    @property
    def etiv(self) -> float:
        """The estimated total intracranial volume (mm³) as recon-all computes it: 1,948,106 over
        the determinant of :attr:`xfm`'s linear part."""
        m = [[float(v) for v in row] for row in self.xfm[:3, :3]]
        det = (
            m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
        )
        return _ETIV_SCALE / det


def talairach_avi(
    image: Any,
    xfm: str | os.PathLike[str] | None = None,
    *,
    atlas: str = _ATLAS,
    log: str | os.PathLike[str] | None = None,
    atlas_dir: str | os.PathLike[str] | None = None,
    download: bool = True,
    implementation: ImplementationName = "auto",
    upstream_defects: UpstreamDefectsName = "fix",
    n_threads: int = 1,
) -> TalairachResult:
    """FreeSurfer's ``talairach_avi``: the affine transform of the head ``image`` to MNI305.

    ``image`` (``--i``) is a path or an in-memory image; recon-all gives ``orig_nu.mgz``, the head
    corrected for intensity non-uniformity, not skull-stripped. ``.mgh`` and ``.mgz`` files are
    read as they are; any other is loaded (:func:`larmorx.load`) and its first volume used.

    ``xfm`` (``--xfm``) writes FreeSurfer's files: the transform there, ``<xfm>.lta``, and beside it
    the voxel map and the log ``talairach_avi.log`` (``log``, ``--log``: another file); its folder
    is created. Without it nothing is written.

    ``atlas`` (``--atlas``) names another target image, a 4dfp image (``<atlas>.4dfp.img`` and
    ``.4dfp.ifh``) in the folder of the atlases, ``atlas_dir`` (by default where FreeSurfer's are:
    ``$FREESURFER_HOME/average``, else larmorx's data cache); the mask is always
    ``711-2B_as_mni_average_305_mask``, on the atlas's grid. ``download=False`` never fetches
    FreeSurfer's atlas: a missing one is an error that says where it comes from.

    The result does not depend on ``n_threads`` (0: every logical CPU). ``implementation`` is
    ``"auto"`` or ``"clean-room"``, the only one there is (``"replica"``: ``NotImplementedError``,
    module docstring).

    A run that fails raises :class:`RuntimeError` with the program's messages (an image of zeros, a
    file that is not a volume, a missing atlas), a download that fails
    :class:`larmorx._fetch.FetchError` (a ``RuntimeError``), a missing input ``FileNotFoundError``.
    """
    _defects.check(upstream_defects)
    _run.check_implementation("talairach_avi", implementation)
    n = int(n_threads)
    if n < 0:
        raise ValueError(f"n_threads must be 0 (all) or positive, not {n_threads}")
    if not atlas:
        raise ValueError("atlas must name a 4dfp image, not be empty")
    if log is not None and xfm is None:
        raise ValueError("log names a file beside xfm's: give xfm too")
    with tempfile.TemporaryDirectory(prefix="larmorx-talairach-") as tmp:
        # (never in the run's own folder, where FreeSurfer deletes the voxel map: FS-1738)
        out = "out/talairach.xfm" if xfm is None else os.path.abspath(os.fspath(xfm))
        args = ["--i", _run.volume(image, tmp), "--xfm", out]
        if atlas != _ATLAS:
            args += ["--atlas", atlas]
        if log is not None:
            args += ["--log", os.path.abspath(os.fspath(log))]
        _run.run(
            "talairach_avi",
            args,
            upstream_defects=upstream_defects,
            cwd=tmp,
            n_threads=n,
            atlas_dir=None if atlas_dir is None else os.path.abspath(os.fspath(atlas_dir)),
            download=download,
        )
        out = os.path.join(tmp, out)
        folder = os.path.dirname(out)
        files = {
            "xfm": out,
            "lta": out + ".lta",
            "voxel_map": os.path.join(folder, f"talsrcimg_to_{atlas}_t4_vox2vox.txt"),
            "log": os.path.join(folder, "talairach_avi.log")
            if log is None
            else os.path.abspath(os.fspath(log)),
        }
        text = {}
        for what, path in files.items():
            with open(path, encoding="utf-8", errors="replace") as f:
                text[what] = f.read()
    eta, curvatures = _quality(text["log"])
    linear = text["xfm"].split("Linear_Transform =", 1)[1].replace(";", " ")
    rows = [line for line in text["voxel_map"].splitlines() if not line.startswith("#")]
    return TalairachResult(
        xfm=_matrix(linear),
        voxel_map=_matrix(" ".join(rows)),
        eta=eta,
        curvatures=curvatures,
        log=text["log"],
        lta=text["lta"],
        files={} if xfm is None else files,
        implementation=_replica.CLEAN_ROOM,
    )


def _matrix(text: str) -> np.ndarray:
    """The first twelve numbers of ``text`` as the first three rows of a 4 × 4 matrix."""
    m = np.eye(4)
    m[:3] = np.array([float(v) for v in text.split()[:12]]).reshape(3, 4)
    return m


def _quality(log: str) -> tuple[float, tuple[int, ...]]:
    """The last similarity and the last curvatures of a log, as recon-all's quality check reads
    them (columns of fixed width)."""
    lines = log.splitlines()
    eta = float([line for line in lines if line.startswith("eta,q")][-1][5:13])
    at = max(i for i, line in enumerate(lines) if line.startswith("100000*second partial"))
    numbers = [line[i : i + 10] for line in lines[at + 1 : at + 3] for i in range(0, 60, 10)]
    return eta, tuple(int(v.strip().rstrip(".")) for v in numbers)
