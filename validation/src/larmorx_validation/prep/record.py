# SPDX-License-Identifier: Apache-2.0
"""A recorded fMRIPrep run, opened as the files each of its anatomical nodes read and wrote.

The runs (``oracles/fmriprep-25.2.6/<run>``, ``docs/validation/oracle-runs.md``) kept their
working folders, so every node's input is on record: :meth:`Recorded.output` reads a node's own
report for the path it passed on (which may be its input's, when the node had nothing to do).
Everything is read only.
"""

from __future__ import annotations

import ast
import re
from functools import cached_property
from pathlib import Path

from larmorx_validation.parity.fmriprep_nodes import root, short
from larmorx_validation.stages.oracle import Node, OracleRun, read_node

__all__ = ["YARDSTICK", "Recorded", "again", "all_runs", "yardstick"]

#: The anatomies recorded again with 8, 2 and 1 threads for one program (2026-12-25), and three
#: participants with surfaces: a folder of its own, beside the runs every suite reads.
YARDSTICK = "fmriprep-25.2.6-yardstick"

#: The participants recorded twice, with other threads (the second for another field map): the
#: same images and the same anatomical options, so their difference is fMRIPrep's own spread.
TWICE = {
    "ds000228-sub-pixar008-noreconall": "ds000228-sub-pixar008-noreconall-syn",
    "ds002603-sub-01-noreconall": "ds002603-sub-01-noreconall-epi",
    "ds004884-sub-M2079-noreconall": "ds004884-sub-M2079-noreconall-syn",
    "ds004958-sub-fsm64ps-noreconall": "ds004958-sub-fsm64ps-noreconall-pepolar",
    "ds005003-sub-RS001-noreconall": "ds005003-sub-RS001-noreconall-syn",
    "ds005752-sub-ON01016-noreconall": "ds005752-sub-ON01016-noreconall-direct",
}


def all_runs() -> list[str]:
    """The recorded runs' names."""
    folder = root()
    if folder is None:
        return []
    return sorted(p.name for p in folder.iterdir() if (p / "work").is_dir())


def again(name: str) -> str | None:
    """The second recording of a run's participant, if there is one."""
    return TWICE.get(name)


def yardstick(participant: str) -> dict[int, Recorded]:
    """The recordings of a participant's anatomy (``ds000228-sub-pixar008``) made to see how much
    fMRIPrep's own result depends on its threads: by the threads of one program (8, 2, 1)."""
    base = root()
    folder = base.parent / YARDSTICK if base is not None else None
    if folder is None or not folder.is_dir():
        return {}
    found = sorted(
        folder.glob(f"{participant}-anat-omp*"), key=lambda p: -int(p.name.split("omp")[-1])
    )
    return {int(p.name.split("omp")[-1]): Recorded(p.name, folder) for p in found}


class Recorded:
    """One recorded run. ``name``: its folder's, or its start (``ds005003-sub-RS001``); ``folder``: where
    the runs are, if not among the ones every suite reads."""

    def __init__(self, name: str, folder: Path | None = None) -> None:
        folder = folder or root()
        if folder is None:
            raise FileNotFoundError("no recorded fMRIPrep runs (oracles/fmriprep-25.2.6)")
        full = name if (folder / name).is_dir() else f"{name}-noreconall"
        if not (folder / full).is_dir():
            raise FileNotFoundError(f"no recorded run {name}: {', '.join(all_runs())}")
        self.name = full
        self.short = short(full)
        self.run = OracleRun(folder / full)
        (self.subject,) = (self.run.work / "fmriprep_25_2_wf").glob("sub_*_wf")

    @property
    def threads(self) -> int:
        """The threads fMRIPrep gave one program."""
        m = re.search(r"--omp-nthreads (\d+)", self.run.arguments)
        return int(m[1]) if m else 1

    def node(self, path: str) -> Node:
        """A node by its path below the participant's workflow (``*`` allowed)."""
        found = sorted(self.subject.glob(path))
        if len(found) != 1:
            raise FileNotFoundError(f"{self.name}: {len(found)} nodes fit {path}")
        return read_node(self.run.work, found[0])

    def nodes(self, path: str) -> list[Node]:
        """A map node's items in their order."""
        found = self.subject.glob(f"{path}/mapflow/*")
        order = sorted(found, key=lambda p: int(re.search(r"(\d+)$", p.name)[1]))  # type: ignore[index]
        return [read_node(self.run.work, p) for p in order]

    def _paths(self, text: str) -> list[Path]:
        value = ast.literal_eval(text) if text.startswith(("[", "(")) else text
        return [Path(self.run.host(v)) for v in ([value] if isinstance(value, str) else value)]

    def input(self, node: Node, name: str) -> Path | None:
        text = node.inputs.get(name, "<undefined>")
        return None if text == "<undefined>" else self._paths(text)[0]

    def output(self, path: str, name: str = "out_file") -> Path:
        """The file a node passed on."""
        return self._paths(self.node(path).outputs[name])[0]

    def outputs(self, path: str, name: str = "out_file") -> list[Path]:
        """The files a map node passed on, one per item."""
        return [self._paths(n.outputs[name])[0] for n in self.nodes(path)]

    def file(self, path: str) -> Path:
        """A file of the working folder, by its path below the participant's workflow."""
        found = sorted(self.subject.glob(path))
        if len(found) != 1:
            raise FileNotFoundError(f"{self.name}: {len(found)} files fit {path}")
        return found[0]

    # -- the anatomy ------------------------------------------------------------------------

    @cached_property
    def t1w(self) -> list[Path]:
        """The participant's T1w images, in fMRIPrep's order."""
        node = self.node("anat_fit_wf/anat_template_wf/anat_ref_dimensions")
        return self._paths(node.inputs["anat_list"])

    @property
    def reference(self) -> Path:
        """The checked T1w reference: the brain extraction's input."""
        return self.output("anat_fit_wf/anat_validate")

    @property
    def lesion(self) -> Path | None:
        node = self.node("anat_fit_wf/register_template_wf/_template_*/registration")
        return self.input(node, "lesion_mask")

    @cached_property
    def bold_runs(self) -> list[str]:
        """The names of the participant's functional runs (``task_rest``)."""
        found = sorted(p.name for p in self.subject.glob("bold_*_wf"))
        return [n.removeprefix("bold_").removesuffix("_wf") for n in found]

    def derivative(self, pattern: str) -> Path:
        """One of the run's anatomical derivatives (``*_desc-brain_mask.nii.gz``), the native ones
        when the pattern names no space."""
        found = [
            p
            for p in (self.run.root / "out").rglob(pattern)
            if p.parent.name == "anat"
            and ("space-" in pattern or "_space-" not in p.name)
            and ("desc-" in pattern or "_desc-" not in p.name)
        ]
        if len(found) != 1:
            raise FileNotFoundError(f"{self.name}: {len(found)} derivatives fit {pattern}")
        return found[0]
