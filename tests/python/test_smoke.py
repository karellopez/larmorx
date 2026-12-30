# SPDX-License-Identifier: Apache-2.0
"""Smoke tests of the installed package: import, version and command lines."""

import importlib.metadata
import os
import shutil
import subprocess
import sys
import sysconfig

import pytest
from packaging.requirements import Requirement

import larmorx
from larmorx import _core
from larmorx.cli import own_program, run
from larmorx.pipelines.larmorprepx import cli as prep_cli

VERSION = importlib.metadata.version("larmorx")


def script(name: str) -> str:
    """Path of an installed console script (with ``.exe`` on Windows)."""
    path = shutil.which(name, path=sysconfig.get_path("scripts"))
    assert path is not None, f"console script {name!r} is not installed"
    return path


def run_process(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, capture_output=True, text=True, encoding="utf-8", check=False)


def test_version_matches_distribution_metadata():
    assert larmorx.__version__ == VERSION
    assert _core.__version__ == VERSION


@pytest.mark.parametrize("name", ["larmorx", "lx"])
def test_cli_prints_version(name):
    result = run_process(script(name), "--version")
    assert result.returncode == 0, result.stderr
    assert result.stdout == f"larmorx {VERSION}\n"


def test_lx_help_uses_its_own_name():
    result = run_process(script("lx"), "--help")
    assert result.returncode == 0, result.stderr
    assert "Usage: lx [options] <family> <tool>" in result.stdout


def test_cli_unknown_command_is_a_usage_error():
    result = run_process(script("larmorx"), "no-such-family")
    assert result.returncode == 2
    assert result.stdout == ""
    assert "unknown command 'no-such-family'" in result.stderr


def test_python_m_larmorx():
    result = run_process(sys.executable, "-m", "larmorx", "--version")
    assert result.returncode == 0, result.stderr
    assert result.stdout == f"larmorx {VERSION}\n"


def test_command_line_loads_only_the_core():
    """The command line imports the Rust core and nothing of the Python API (memory,
    2026-10-30: ``larmorx._replica``'s imports cost it about 2.3 MiB), and its replica search
    directories are ``larmorx._replica.search_dirs()``."""
    code = (
        "import sys, larmorx.cli as c; d = c._search_dirs(); "
        "print(sorted(m for m in sys.modules if m.startswith(('larmorx._replica', 'numpy')))); "
        "import larmorx._replica as r; print(d == r.search_dirs())"
    )
    result = run_process(sys.executable, "-c", code)
    assert result.returncode == 0, result.stderr
    assert result.stdout.split("\n")[:2] == ["[]", "True"]


def test_cli_run_writes_through_sys_streams(capsys):
    assert run(["larmorx", "--version"]) == 0
    assert capsys.readouterr().out == f"larmorx {VERSION}\n"


def test_larmorprepx_prints_version():
    result = run_process(script("larmorprepx"), "--version")
    assert result.returncode == 0, result.stderr
    assert result.stdout == f"larmorprepx {VERSION}\n"


def test_larmorprepx_says_where_the_surfaces_come_from(capsys):
    """The command says so before it does anything."""
    assert prep_cli.main([]) == 2
    err = capsys.readouterr().err
    assert "--fs-no-reconall leaves them out" in err and prep_cli.ROADMAP in err
    result = run_process(script("larmorprepx"), "--help")
    assert result.returncode == 0 and "--fs-no-reconall leaves them out" in " ".join(
        result.stdout.split()
    ), result


def test_prep_extra_matches_the_checked_modules():
    requires = [Requirement(req) for req in importlib.metadata.requires("larmorx") or []]
    prep = {req.name for req in requires if req.marker and req.marker.evaluate({"extra": "prep"})}
    assert prep == set(prep_cli.PREP_MODULES)


def test_a_program_of_its_own_is_this_larmorx(tmp_path):
    """recon-all's clean room starts larmorx again, without this process's variables: not another larmorx that is installed."""
    env = {k: v for k, v in os.environ.items() if k != "PYTHONPATH"}
    command = [*own_program().split("\x1f"), "--version"]
    done = subprocess.run(
        command, env=env, cwd=tmp_path, capture_output=True, text=True, check=True
    )
    assert done.stdout == f"larmorx {VERSION}\n"
    here = os.path.dirname(os.path.dirname(os.path.abspath(larmorx.__file__)))
    assert repr(here) in command[3]
