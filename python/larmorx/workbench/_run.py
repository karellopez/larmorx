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

from larmorx import _defects, _replica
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
        selected = _replica.select("workbench", TOOL, implementation)
        if selected is None:
            raise NotImplementedError(
                "larmorx has no clean room of wb_command yet: implementation must be 'auto' or "
                "'replica'"
            )
        self._selected = selected
        self._defects = upstream_defects
        self._threads = n_threads
        self._provenance = provenance
        self._folder = ""
        self.implementation: Implementation = selected.implementation()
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
        options = [] if self._provenance else ["-disable-provenance"]
        process = _replica.run(
            self._selected,
            [f"-{command}", *args, *options],
            cwd=self._folder,
            n_threads=self._threads,
            upstream_defects=self._defects,
        )
        lines = []
        for line in process.stderr.splitlines(keepends=True):
            notice = _defects.parse_line(line)
            if notice is None:
                lines.append(line)
            else:
                warnings.warn(notice, stacklevel=4)
        self.log = "".join(lines)

    def keep(self, name: str, out: PathLike | None) -> str:
        """The output file, copied to ``out`` when it is given; its whole name in the folder."""
        whole = os.path.join(self._folder, name)
        if out is not None:
            shutil.copyfile(whole, out)
        return whole
