# SPDX-License-Identifier: Apache-2.0
"""What a run of larmorprepx was asked for, handed to every stage (docs/larmorprepx/design.md).

:class:`Settings` is an argument like any other: no stage reads a global configuration or an
environment variable. :class:`Versions` says whose arithmetic the ported Python steps follow
where releases of numpy, SciPy or nilearn differ: the newest by default,
:data:`FMRIPREP_25_2_6` to compare with fMRIPrep's recorded runs.
"""

from __future__ import annotations

import random
from dataclasses import dataclass, field
from typing import Any, Literal

from larmorx._defects import UpstreamDefectsName

__all__ = ["FMRIPREP_25_2_6", "Settings", "Versions", "ants_seed"]


@dataclass(frozen=True)
class Versions:
    """The releases whose behaviour the ported Python steps reproduce."""

    niworkflows: str = "1.15.4"
    nilearn: str = "0.14.1"
    numpy: str = "2.5.4"
    scipy: str = "1.18.1"
    pandas: str = "3.0.6"
    sdcflows: str = "2.17.1"
    fmriprep: str = "25.2.7"


#: The releases in fMRIPrep 25.2.6's image.
FMRIPREP_25_2_6 = Versions(
    niworkflows="1.15.2",
    nilearn="0.11.1",
    numpy="2.2.6",
    scipy="1.15.2",
    pandas="2.2.3",
    sdcflows="2.15.1",
    fmriprep="25.2.6",
)


def ants_seed(master_seed: int) -> int:
    """fMRIPrep's seed for ANTs (``config.seeds``): the first number Python's generator draws
    after ``random.seed(master_seed)``, 1 to 65536 (``ANTS_RANDOM_SEED``)."""
    return random.Random(master_seed).randint(1, 65536)


@dataclass(frozen=True)
class Settings:
    """How to run the stages.

    ``implementation``
        ``"clean-room"`` (the default: the same result on every computer, whatever is
        installed) or ``"replica"`` (the exact replicas of the packages with their own
        licences).
    ``upstream_defects``
        ``"fix"`` or ``"reproduce"`` (fMRIPrep's result, its defects included).
    ``n_threads``
        The threads one tool may use. It never changes a result.
    ``random_seed``
        fMRIPrep's ``--random-seed``, 0 unless given: two runs of one command are equal.
    ``sloppy``
        fMRIPrep's ``--sloppy``: fast registration settings, for tests only.
    ``versions``
        Whose arithmetic the ported Python steps follow.
    """

    implementation: Literal["clean-room", "replica"] = "clean-room"
    upstream_defects: UpstreamDefectsName = "fix"
    n_threads: int = 1
    random_seed: int = 0
    sloppy: bool = False
    versions: Versions = field(default_factory=Versions)

    def __post_init__(self) -> None:
        if self.implementation not in ("clean-room", "replica"):
            raise ValueError(
                f"implementation must be 'clean-room' or 'replica', not {self.implementation!r}"
            )
        if self.upstream_defects not in ("fix", "reproduce"):
            raise ValueError(
                f"upstream_defects must be 'fix' or 'reproduce', not {self.upstream_defects!r}"
            )
        if self.n_threads < 1:
            raise ValueError(f"n_threads must be at least 1, not {self.n_threads}")

    @property
    def reproduce(self) -> bool:
        return self.upstream_defects == "reproduce"

    @property
    def ants_seed(self) -> int:
        return ants_seed(self.random_seed)

    @property
    def tool(self) -> dict[str, Any]:
        """The keyword arguments every larmorx function takes."""
        return {"n_threads": self.n_threads, "upstream_defects": self.upstream_defects}

    def key(self) -> dict[str, Any]:
        """What can change a result (a stage's cache key): everything but the threads."""
        v = self.versions
        return {
            "implementation": self.implementation,
            "upstream_defects": self.upstream_defects,
            "random_seed": self.random_seed,
            "sloppy": self.sloppy,
            "versions": [
                v.niworkflows,
                v.nilearn,
                v.numpy,
                v.scipy,
                v.pandas,
                v.sdcflows,
                v.fmriprep,
            ],
        }
