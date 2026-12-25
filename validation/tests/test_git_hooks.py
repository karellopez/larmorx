# SPDX-License-Identifier: Apache-2.0
"""The commit guard ``scripts/orchestration/git-hooks/pre-commit``: a file that holds this computer's or its account's name is
refused in a commit of its own and in a merge that brings it itself; a merge of what its parents hold is let through."""

import getpass
import os
import shutil
import subprocess
from pathlib import Path

import pytest

HOOK = Path(__file__).resolve().parents[2] / "scripts/orchestration/git-hooks/pre-commit"
pytestmark = pytest.mark.skipif(
    os.name != "posix" or shutil.which("git") is None or len(getpass.getuser()) < 4,
    reason="a POSIX shell, git and an account's name of four letters or more",
)


def git(at: Path, *words: str, code: int | None = 0) -> subprocess.CompletedProcess[str]:
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    who = ["-c", "user.name=somebody", "-c", "user.email=somebody@example.org", "-c", "commit.gpgsign=false"]  # fmt: skip
    r = subprocess.run(["git", *who, *words], cwd=at, env=env, capture_output=True, text=True)
    assert code is None or r.returncode == code, r.stdout + r.stderr
    return r


@pytest.fixture
def repository(tmp_path: Path) -> Path:
    """Two branches: ``main``, and ``other``, whose commit holds the name already (made before the guard was there)."""
    at = tmp_path / "with blank"
    at.mkdir()
    git(at, "init", "-q", "-b", "main")
    git(at, "config", "core.hooksPath", str(at / ".git/hooks"))
    (at / "a.txt").write_text("one\n", "utf-8")
    git(at, "add", "-A")
    git(at, "commit", "-q", "-m", "first")
    git(at, "checkout", "-q", "-b", "other")
    (at / "from other.txt").write_bytes(named())
    git(at, "add", "-A")
    git(at, "commit", "-q", "-m", "other's")
    git(at, "checkout", "-q", "main")
    (at / "b.txt").write_text("two\n", "utf-8")
    git(at, "add", "-A")
    git(at, "commit", "-q", "-m", "second")
    shutil.copy(HOOK, at / ".git/hooks/pre-commit")
    (at / ".git/hooks/pre-commit").chmod(0o755)
    return at


def named() -> bytes:
    """A surface's tag as FreeSurfer writes it, binary bytes around it."""
    return b"\xff\xff\xfe\0ProgramName: x  User: " + getpass.getuser().encode() + b"  \0\x01\n"


def test_a_commit_of_a_file_with_the_name_is_refused(repository):
    (repository / "out").write_bytes(named())
    git(repository, "add", "-A")
    r = git(repository, "commit", "-q", "-m", "x", code=1)
    assert "commit refused" in r.stderr and "  out\n" in r.stderr
    (repository / "out").write_text("nothing\n", "utf-8")
    git(repository, "add", "-A")
    git(repository, "commit", "-q", "-m", "x")


def test_a_merge_is_looked_at_for_what_it_brings_itself(repository):
    git(repository, "merge", "--no-ff", "--no-commit", "-q", "other")
    (repository / "left lying.txt").write_bytes(named())
    git(repository, "add", "-A")
    r = git(repository, "commit", "-q", "-m", "merge", code=1)
    # (its own file alone: the other's commit was looked at when it was made)
    assert "left lying.txt" in r.stderr and "from other.txt" not in r.stderr
    git(repository, "rm", "-q", "--cached", "left lying.txt")
    git(repository, "commit", "-q", "-m", "merge")
    assert len(git(repository, "log", "-1", "--format=%P").stdout.split()) == 2


def test_a_merge_that_changes_a_file_of_both_sides_is_looked_at(repository):
    git(repository, "merge", "--no-ff", "--no-commit", "-q", "other")
    (repository / "a.txt").write_bytes(b"one\n" + named())
    git(repository, "add", "-A")
    assert "a.txt" in git(repository, "commit", "-q", "-m", "merge", code=1).stderr
