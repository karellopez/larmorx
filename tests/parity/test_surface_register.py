# SPDX-License-Identifier: Apache-2.0
"""larmorx's own surface registration on a surface as large as a large head's: its memory and its
threads. It copies no program, so nothing is compared with an original here; what MSM needs on a
real head (fMRIPrep's image, its call) stands beside the limit
(``docs/validation/surface-register.md``, "Memory and time")."""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

import pytest

drawn = pytest.importorskip("larmorx_validation.difftest.tools.surface_register")

if not sys.platform.startswith("linux"):
    pytest.skip("the peak is /usr/bin/time's", allow_module_level=True)

#: The most a call may need (MiB). MSM: 531 to 584 on hemispheres of 149,000 vertices.
LIMIT = {6: 200, 7: 480}


@pytest.fixture(scope="module")
def files(tmp_path_factory) -> tuple[Path, list[str]]:
    """A person of 262,146 vertices (twice a usual head's) and a standard as large, as GIFTI files."""
    d = tmp_path_factory.mktemp("surface register")
    x = drawn.Person({"seed": 5, "mesh": 7, "standard": 7, "finest": 6, "bend": 0.1, "turn": 1})
    one = ("gifti", "GIFTI_ENCODING_B64GZ", "CortexLeft")
    own = drawn.write(d / "own", (x.points * 100, x.faces), x.own[0], *one)
    standard = drawn.write(d / "standard", x.standard, x.theirs[0], *one)
    names = ("--sphere", "--map", "--reference-sphere", "--reference-map")
    words = zip(names, (*own, *standard), strict=True)
    return d, [w for name, path in words for w in (name, str(path))]


def moved(files, threads: int, *more: str) -> tuple[bytes, float]:
    d, words = files
    out = d / f"moved-{threads}{''.join(more)}.surf.gii"
    command = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "surface", "register"]
    command = ["/usr/bin/time", "-v", *command, *words, *more, "--out", str(out)]
    p = subprocess.run(command, capture_output=True, text=True, check=False)
    assert p.returncode == 0, p.stderr[-600:]
    peak = re.search(r"Maximum resident set size \(kbytes\): (\d+)", p.stderr)
    return out.read_bytes(), int(peak[1]) / 1024


def test_its_memory_and_one_answer_for_every_thread_count(files):
    first, peak = moved(files, 1)
    peaks = {1: peak}
    for threads in (2, 4, 8):
        again, peaks[threads] = moved(files, threads)
        assert again == first, f"{threads} threads"
    assert max(peaks.values()) < LIMIT[6], peaks


def test_the_finest_mesh_of_all(files):
    _, peak = moved(files, 4, "--finest=7")
    assert peak < LIMIT[7]
