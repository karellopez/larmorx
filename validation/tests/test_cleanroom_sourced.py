# SPDX-License-Identifier: Apache-2.0
"""The clean-room audit and the scripts that a command reads in (``source env.sh``): their ``cd`` and variables stay in force, their texts
are those of the time of the call, and a script found nowhere is counted. Until 2026-12-27 a relative name after such a script was filed
under the agent's notes: 22 calls that had shown lines of a closed file were not recognised (docs/validation/clean-room-audit.md)."""

from __future__ import annotations

import argparse
import gzip
import json
import os
from pathlib import Path

import pytest
from larmorx_validation.cleanroom_audit import accesses as acc
from larmorx_validation.cleanroom_audit import cli, shell, sourced
from larmorx_validation.cleanroom_audit import restrictions as rs

WS, HOME = "/home/u/ws", "/home/u"
CTX = rs.Context(WS, HOME, (f"{HOME}/fsl",))
WT = f"{WS}/larmorx/.claude/worktrees/agent-a1"
NOTES = "/tmp/claude-1000/-home-u-ws/s1/scratchpad/chain-1"
ENV = f'N={NOTES}\nexport WT={WT}\nPY=python\nbox() {{ cd /elsewhere; $PY "$@"; }}\ncd $WT\n'


def shown(
    command: str, output: str = "", cwd: str = NOTES, env: str | None = ENV, own: dict | None = None
):
    """(operation, place, rule) of each access of a command, the chain's ``env.sh`` holding ``env``."""
    res = acc.call_accesses(
        "Bash", {"command": command}, output, cwd, CTX, {} if own is None else own,
        lambda p: (env, "unchanged file") if p == f"{NOTES}/env.sh" and env is not None else (None, "unknown"),
    )  # fmt: skip
    out = []
    for a in res.accesses:
        loc = rs.locate(a.path, CTX)
        out.append((a.op, loc.show(), rs.classify(loc, a.op).rule))
    return out, res.sourced


@pytest.mark.parametrize(
    "command",
    [
        f"source {NOTES}/env.sh; grep -n mri_ca_register docs/freesurfer/queue.toml | cut -c1-200",
        f". {NOTES}/env.sh && grep -n mri_ca_register docs/freesurfer/queue.toml",
        "source env.sh > /dev/null 2>&1; grep -n mri_ca_register docs/freesurfer/queue.toml",
        f"( source {NOTES}/env.sh; grep -n mri_ca_register docs/freesurfer/queue.toml )",
        f"source {NOTES}/env.sh; grep -n mri_ca_register $WT/docs/freesurfer/queue.toml",
        f"export A=1; if true; then source {NOTES}/env.sh; fi; grep -n mri_ca_register docs/freesurfer/queue.toml",
    ],
)
def test_a_relative_name_after_a_script_read_in_is_the_folders(command):
    """The real case: a closed file named relative to the folder that the script changed to."""
    found, how = shown(command)
    assert ("search", "docs/freesurfer/queue.toml", "R11") in found
    assert how == [(f"{NOTES}/env.sh", "unchanged file")]


def test_the_folder_changes_only_where_the_shell_changes_it():
    # run as a program, or read in inside a subshell: nothing stays
    for command in (f"bash {NOTES}/env.sh; cat docs/freesurfer/queue.toml", f"(source {NOTES}/env.sh); cat docs/freesurfer/queue.toml"):  # fmt: skip
        found, _ = shown(command)
        assert [r for op, _, r in found if op == "read"] == [None], command
    # a later cd wins, and a function's cd stays in the function
    found, _ = shown(f"source {NOTES}/env.sh; cd {NOTES}; cat docs/freesurfer/queue.toml")
    assert [r for op, _, r in found if op == "read"] == [None]
    st = shell.State("/a", HOME)
    list(shell.simple_commands("f() { cd /b; ls; }\ng() ( cd /c )\ncd d", st))
    assert st.cwd == "/a/d"


def test_an_unknown_script_is_counted_and_changes_nothing():
    found, how = shown(f"source {NOTES}/env.sh; cat docs/freesurfer/queue.toml", env=None)
    assert how == [(f"{NOTES}/env.sh", "unknown")] and [r for op, _, r in found if op == "read"] == [None]  # fmt: skip


def test_the_agents_own_script_with_its_edits():
    own: dict[str, str] = {}
    path = f"{NOTES}/env.sh"
    acc.call_accesses("Write", {"file_path": path, "content": "cd /nowhere\n"}, "", NOTES, CTX, own)
    acc.call_accesses("Edit", {"file_path": path, "old_string": "/nowhere", "new_string": WT}, "", NOTES, CTX, own)  # fmt: skip
    found, how = shown("source env.sh; cat docs/freesurfer/queue.toml", env="cd /wrong\n", own=own)
    assert ("read", "docs/freesurfer/queue.toml", "R11") in found and how == [(path, "its own")]


def test_a_script_that_reads_in_another_and_names_its_own_folder():
    texts = {
        f"{NOTES}/env.sh": f'source {WT}/scripts/orchestration/env.sh\ncd "$REPO"\n',
        f"{WT}/scripts/orchestration/env.sh": 'REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)\n',
    }
    res = acc.call_accesses("Bash", {"command": f"source {NOTES}/env.sh; cat docs/freesurfer/queue.toml"}, "", "/", CTX, {}, lambda p: (texts.get(p), "copy"))  # fmt: skip
    assert f"{WT}/docs/freesurfer/queue.toml" in [a.path for a in res.accesses if a.op == "read"]


def test_a_scripts_text_is_that_of_the_calls_time(tmp_path):
    f = tmp_path / "env.sh"
    f.write_text("cd /now\n", encoding="utf-8")
    os.utime(f, (sourced.epoch("2026-12-20T00:00:00Z"),) * 2)
    s = sourced.Sourced({str(f): [("2026-12-10T00:00:00Z", "cd /first\n"), ("2026-12-12T00:00:00Z", "cd /second\n")]})  # fmt: skip
    assert s.text(str(f), "2026-12-21T00:00:00Z") == ("cd /now\n", "unchanged file")
    assert s.text(str(f), "2026-12-13T00:00:00Z") == ("cd /second\n", "written before")
    assert s.text(str(f), "2026-12-11T00:00:00Z") == ("cd /first\n", "written before")
    assert s.text(str(f), "2026-12-01T00:00:00Z") == ("cd /now\n", "file of today")
    assert s.text(str(tmp_path / "none.sh"), "2026-12-21T00:00:00Z") == (None, "unknown")
    # a worktree that is gone: the main checkout's own file
    (tmp_path / "larmorx" / "scripts").mkdir(parents=True)
    (tmp_path / "larmorx" / "scripts" / "env.sh").write_text("A=1\n", encoding="utf-8")
    gone = tmp_path / "larmorx" / ".claude" / "worktrees" / "agent-a9" / "scripts" / "env.sh"
    assert s.text(gone.as_posix(), "2026-12-21T00:00:00Z") == ("A=1\n", "main checkout")


def call(k: int, name: str, inp: dict, out: str = "") -> list[dict]:
    ts = f"2026-12-26T10:00:{k:02d}.000Z"
    return [
        {"type": "assistant", "uuid": f"a{k}", "timestamp": ts, "cwd": "/", "message": {"content": [{"type": "tool_use", "id": f"t{k}", "name": name, "input": inp}]}},
        {"type": "user", "uuid": f"u{k}", "timestamp": ts, "message": {"content": [{"type": "tool_result", "tool_use_id": f"t{k}", "content": out}]}},
    ]  # fmt: skip


def test_the_whole_scan_knows_what_another_agent_wrote(tmp_path):
    """One agent writes the script (and mends it), another reads it in: the second one's relative name is found."""
    root = tmp_path / "root"
    sub = root / "s1" / "subagents"
    sub.mkdir(parents=True)
    env = f"{NOTES}/larmorx-test-env.sh"
    first = [
        *call(1, "Bash", {"command": f"cat > {env} <<'EOF'\ncd /old\nEOF"}),
        *call(2, "Edit", {"file_path": env, "old_string": "/old", "new_string": WT}),
    ]
    second = call(
        5, "Bash", {"command": f"source {env}; sed -n 1,5p docs/freesurfer/queue.toml"}, "x"
    )
    third = call(6, "Bash", {"command": f"source {NOTES}/larmorx-test-gone.sh; ls"}, "x")
    for name, rows in (("agent-a1", first), ("agent-a2", [*second, *third])):
        (sub / f"{name}.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")  # fmt: skip
    (root / "s1.jsonl").write_text(json.dumps({"type": "user", "message": {"content": "x"}}) + "\n", encoding="utf-8")  # fmt: skip
    out = tmp_path / "out"
    args = argparse.Namespace(out=str(out), root=[str(root)], workspace=WS, home=HOME, jobs=1)
    assert cli.scan(args) == 0
    with gzip.open(out / "access" / "s1__agent-a2.jsonl.gz", "rt", encoding="utf-8") as f:
        rows = [json.loads(line) for line in f]
    assert [(r["op"], r["rel"], r["rule"]) for r in rows if r["op"] == "read"] == [("read", "docs/freesurfer/queue.toml", "R11")]  # fmt: skip
    gaps = json.loads((Path(out) / "summary.json").read_text(encoding="utf-8"))["gaps"]
    assert gaps["sourced_scripts_written_before"] == 1 and gaps["sourced_scripts_unknown"] == 1


def test_a_line_in_anothers_notes_makes_no_folder_its_own(tmp_path):
    """An agent that adds a line to another chain's notes still reads another's notes; the folder where it made a file is its own."""
    sub = tmp_path / "root" / "s1" / "subagents"
    sub.mkdir(parents=True)
    base = NOTES.rsplit("/", 1)[0]
    first = call(1, "Write", {"file_path": f"{base}/chain-b/NOTES.md", "content": "x"})
    second = [
        *call(3, "Bash", {"command": f"echo done >> {base}/chain-b/NOTES.md"}),
        *call(4, "Bash", {"command": f"tail -5 {base}/chain-b/NOTES.md"}, "x"),
        *call(5, "Write", {"file_path": f"{base}/chain-c/NOTES.md", "content": "y"}),
        *call(6, "Bash", {"command": f"tail -5 {base}/chain-c/NOTES.md"}, "y"),
    ]
    for name, rows in (("agent-a1", first), ("agent-a2", second)):
        (sub / f"{name}.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")  # fmt: skip
    out = tmp_path / "out"
    args = argparse.Namespace(out=str(out), root=[str(tmp_path / "root")], workspace=WS, home=HOME, jobs=1)  # fmt: skip
    assert cli.scan(args) == 0
    with gzip.open(out / "access" / "s1__agent-a2.jsonl.gz", "rt", encoding="utf-8") as f:
        rows = [json.loads(line) for line in f]
    assert [(r["checkout"], r["rule"]) for r in rows if r["op"] == "read"] == [("chain-b", "R18"), ("chain-c", None)]  # fmt: skip
