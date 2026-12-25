# SPDX-License-Identifier: Apache-2.0
"""Running a command of ``wb_command`` for the wrappers of ``lx.workbench``."""

from __future__ import annotations

import os
import shutil
import tempfile
import warnings
from collections.abc import Iterator, Sequence
from contextlib import contextmanager

import numpy as np

from larmorx import _core, _defects, _replica
from larmorx._replica import Implementation
from larmorx.image import Image
from larmorx.workbench._files import Metric, MetricLike, PathLike, Surface, SurfaceLike

TOOL = "wb_command"


class Call:
    """One call: a folder of its own for the files, the arguments, and what the program said."""

    def __init__(
        self, implementation: str, upstream_defects: str, n_threads: int, provenance: bool
    ) -> None:
        _defects.check(upstream_defects)
        if n_threads < 0:
            raise ValueError("n_threads must be 0 (every logical CPU) or a number of threads")
        self._selected = _replica.select("workbench", TOOL, implementation)
        self._any = _replica.implementation_name(implementation, warn=False) == "auto"
        self._defects = upstream_defects
        self._threads = n_threads
        self._provenance = provenance
        self._folder = ""
        self.implementation: Implementation = (
            _replica.CLEAN_ROOM if self._selected is None else self._selected.implementation()
        )
        self.log = ""

    @contextmanager
    def folder(self) -> Iterator[None]:
        """The call's temporary folder."""
        with tempfile.TemporaryDirectory(prefix="larmorx_workbench_") as folder:
            self._folder = folder
            yield

    def metric(self, metric: MetricLike, name: str) -> str:
        """An input metric as a file's name."""
        if isinstance(metric, np.ndarray):
            metric = Metric(metric)
        if isinstance(metric, Metric):
            metric.save(os.path.join(self._folder, name))
            return name
        return self.path(metric)

    def surface(self, surface: SurfaceLike, name: str) -> str:
        """An input surface as a file's name."""
        if isinstance(surface, Surface):
            surface.save(os.path.join(self._folder, name))
            return name
        return self.path(surface)

    def grid(self, image: PathLike | Image, name: str) -> str:
        """A volume whose grid counts, not its values, as a file's name."""
        if isinstance(image, Image):
            shape = (*image.shape, 1, 1)[:3]
            whole = os.path.join(self._folder, name)
            Image(np.zeros(shape, np.uint8), image.affine).save(whole)
            return name
        return self.path(image)

    def volume(self, image: PathLike | Image, name: str) -> str:
        """An input volume with its values as a file's name."""
        if isinstance(image, Image):
            image.save(os.path.join(self._folder, name))
            return name
        return self.path(image)

    def text(self, content: str, name: str) -> str:
        """A text as a file's name."""
        with open(os.path.join(self._folder, name), "w", encoding="utf-8", newline="\n") as f:
            f.write(content)
        return name

    @staticmethod
    def path(path: PathLike) -> str:
        """An existing file, by its whole name."""
        whole = os.path.abspath(os.fspath(path))
        if not os.path.exists(whole):
            raise FileNotFoundError(f"no such file: {os.fspath(path)}")
        return whole

    def run(self, command: str, args: Sequence[str]) -> None:
        """Runs ``wb_command -<command> <args>``; the original's defects it met become warnings."""
        words = [f"-{command}", *args]
        if not self._provenance:
            words.append("-disable-provenance")
        if self._selected is None:
            said = self._clean_room(command, words)
        else:
            said = _replica.run(
                self._selected,
                words,
                cwd=self._folder,
                n_threads=self._threads,
                upstream_defects=self._defects,
            ).stderr
        lines = []
        for line in said.splitlines(keepends=True):
            notice = _defects.parse_line(line)
            if notice is None:
                lines.append(line)
            else:
                warnings.warn(notice, stacklevel=4)
        self.log = "".join(lines)

    def _clean_room(self, command: str, words: list[str]) -> str:
        """Runs the clean room, in this process; what it said."""
        if f"-{command}" not in _core.workbench_commands():
            if self._any:
                # (raises: it is not installed, and says how to install it)
                _replica.select("workbench", TOOL, "replica")
            raise NotImplementedError(
                f"larmorx's clean room of wb_command has no -{command} yet: implementation must be "
                "'auto' or 'replica'"
            )
        code, _, said = _core.workbench_run(words, self._folder, self._threads, self._defects)
        if code != 0:
            raise ValueError(f"wb_command -{command}: {said.rpartition('ERROR: ')[2].strip()}")
        return said

    def keep(self, name: str, out: PathLike | None) -> str:
        """The output file, copied to ``out`` when it is given; its whole name in the folder."""
        whole = os.path.join(self._folder, name)
        if out is not None:
            shutil.copyfile(whole, out)
        return whole
