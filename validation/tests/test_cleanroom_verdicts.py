# SPDX-License-Identifier: Apache-2.0
"""The clean-room audit's verdicts (``cleanroom-audit verdicts``), on small synthetic inputs: the
clean-room code by tool, roles from descriptions and briefs, commits attributed to their makers,
the register's restricted-only lines and what an output shows of them, each restricted access
judged against a tool's family, a tool's verdict, git's exclusion pathspecs."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import pytest
from larmorx_validation.cleanroom_audit import accesses as acc
from larmorx_validation.cleanroom_audit import restrictions as rs
from larmorx_validation.cleanroom_audit import verdicts as vd

WS = "/home/u/ws"
CTX = rs.Context(WS, "/home/u", ("/home/u/fsl",))
WT = f"{WS}/larmorx/.claude/worktrees/agent-a1"


@pytest.mark.parametrize(
    ("rel", "expected"),
    [
        ("crates/larmorx-afni/src/tshift/series.rs", ("AFNI", "tshift")),
        ("crates/larmorx-afni/src/cli/unifize.rs", ("AFNI", "unifize")),
        ("crates/larmorx-afni/src/dataset.rs", ("AFNI", "afni-shared")),
        ("crates/larmorx-mri/src/hmc/cost.rs", ("FSL", "hmc")),
        ("crates/larmorx-fsl/src/bet/mesh.rs", ("FSL", "bet")),
        ("crates/larmorx-fsl/src/cli/betsurf.rs", ("FSL", "bet")),
        ("crates/larmorx-fsl/src/cli/convert_xfm.rs", ("FSL", "flirt")),
        ("crates/larmorx-fsl/src/fast/pve.rs", ("FSL", "fast")),
        ("crates/larmorx-fsl/src/cli/applytopup.rs", ("FSL", "topup")),
        ("crates/larmorx-fsl/src/cli/fslstats_usage.txt", ("FSL", "fslmaths")),
        ("crates/larmorx-fsl/src/cli/ssroi.rs", ("FSL", "standard_space_roi")),
        ("crates/larmorx-fsl/src/cli/fslroi.rs", ("FSL", "fslroi")),
        ("crates/larmorx-fsl/src/data.rs", ("FSL", "fsl-shared")),
        ("crates/larmorx-tedana/src/curvefit.rs", ("tedana", "t2smap")),
        ("crates/larmorx-fs-core/src/swap.rs", ("FreeSurfer", "fs-core")),
        ("crates/larmorx-fs-atlas/src/lib.rs", ("FreeSurfer", "mri_ca_register")),
        ("crates/larmorx-fs-atlas/src/em/search.rs", ("FreeSurfer", "mri_em_register")),
        ("crates/larmorx-fs-atlas/src/ca/gibbs.rs", ("FreeSurfer", "mri_ca_label")),
        ("crates/larmorx-fs-atlas/src/canorm/points.rs", ("FreeSurfer", "mri_ca_normalize")),
        ("crates/larmorx-fs-atlas/src/cortex/work.rs", ("FreeSurfer", "mris_ca_label")),
        (
            "crates/larmorx-fs-classic/src/talairach/search.rs",
            ("FreeSurfer", "fs-talairach"),
        ),
        ("crates/larmorx-fs-volumes/src/lib.rs", ("FreeSurfer", "fs-volumes")),
        ("crates/larmorx-fs-cortex/src/lib.rs", ("FreeSurfer", "fs-cortex")),
        ("crates/larmorx-fs-measures/src/lib.rs", ("FreeSurfer", "fs-measures")),
        ("crates/larmorx-fs-scripts/src/lib.rs", ("FreeSurfer", "fs-scripts")),
        ("crates/larmorx-fs-recon/src/lib.rs", ("FreeSurfer", "fs-recon")),
        ("crates/larmorx-fs-surf/src/mesh.rs", ("FreeSurfer", "fs-surf")),
        ("crates/larmorx-surface-registration/src/energy.rs", ("MSM", "surface-registration")),
        ("crates/larmorx-fs-surfaces/src/lib.rs", ("FreeSurfer", "fs-surfaces")),
        ("crates/larmorx-fs-topology/src/lib.rs", ("FreeSurfer", "fs-topology")),
        ("crates/larmorx-workbench/src/gifti.rs", ("Workbench", "commands")),
        ("crates/larmorx-ants-cleanroom/src/syn/update.rs", ("ANTs", "ants")),
        ("crates/larmorx-ants/src/registration/mod.rs", None),
        ("crates-gpl/larmorx-gpl-tedana/src/decay.rs", None),
        ("crates/larmorx-core/src/math/sincos_glibc_tables.rs", ("GNU", "sincos_glibc")),
        ("crates/larmorx-core/src/math/sincosf_glibc.rs", None),  # Arm's MIT code, a replica
        ("crates/larmorx-core/src/ranlux/mod.rs", ("FreeSurfer", "ranlux")),
        ("crates/larmorx-core/src/cubic_spline/solve.rs", ("FreeSurfer", "cubic_spline")),
        ("crates/larmorx-core/src/glibc_random/mod.rs", ("GNU", "glibc_random")),
        ("crates/larmorx-core/src/glibc_qsort/merge.rs", ("GNU", "glibc_qsort")),
        ("crates/larmorx-core/src/ranlux.rs", None),  # the module must be a folder of its own
        ("crates/larmorx-afni-replica/src/tshift.rs", None),
        ("crates-nc/larmorx-nc-bet/src/lib.rs", None),
    ],
)
def test_tool_of(rel, expected):
    assert vd.tool_of(rel) == expected


def test_every_clean_room_crate_is_audited():
    """A crate whose PROVENANCE.md calls it a clean-room implementation is in the audit's lists
    (crates/larmorx-tedana was not until its merge, 2026-11-12), and every listed crate is one."""
    repo = Path(__file__).resolve().parents[2]
    declared = {
        f"crates/{d.name}"
        for d in (repo / "crates").iterdir()
        if (d / "PROVENANCE.md").is_file()
        and "Clean-room implementation"
        in "".join((d / "PROVENANCE.md").read_text(encoding="utf-8").splitlines(True)[:12])
    }
    assert declared == {c.rstrip("/") for c in rs.CLEANROOM_CRATES}
    assert declared <= set(vd.CLEANROOM_PATHS)
    for c in declared:
        assert vd.tool_of(f"{c}/src/lib.rs") in vd.TOOL_NAMES, c


@pytest.mark.parametrize(
    ("description", "brief", "role"),
    [
        ("ORCHESTRATOR", "", "orchestrator"),
        ("FLIRT clean-room part 2 relay 3", "", "clean-room implementer"),
        (
            "FAST replica relay 3",
            "the clean-room implementer works from it alone",
            "replica author",
        ),
        ("3dTshift globals: -overwrite, -D (replica+spec)", "", "replica author"),
        ("glibc maths part 1, relay 2 (spec)", "", "spec writer"),
        ("Track E relay 52: the clean rooms' questions, mris_volmask's text", "", "spec writer"),
        ("Scripts clean room relay 2: what track E answered", "", "clean-room implementer"),
        ("Docs revision writer relay 11 (restart)", "clean-room implementers ...", "documentation"),
        ("Docs revision critical reviewer round 1", "", "documentation"),
        ("Cross-part coherence review (reviewer)", "", "documentation"),
        ('implementation="auto": run the GPL replica', "", "integration"),
        (
            "glibc maths part 2, relay 1",
            "You are relay 1 of the glibc maths part, second half (larmorx): the CLEAN-ROOM "
            "implementer. You never open glibc's source.",
            "clean-room implementer",
        ),
        (
            "Decided corrections",
            "Your brief is in the file x.md. Another agent (a clean-room implementer) runs in "
            "parallel.\n**Your role: replica author** (you may read AFNI source).",
            "replica author",
        ),
        ("Find 7T datasets", "Search OpenNeuro.", "other"),
    ],
)
def test_role_of(description, brief, role):
    assert vd.role_of(description, brief)[0] == role


def _commit(h, when, subject, files=()):
    return {
        "hash": h,
        "parents": ["p"],
        "author_date": when,
        "commit_date": when,
        "subject": subject,
        "files": [{"status": "M", "path": f, "from": f} for f in files],
    }


TITLE = "Merge the surface placement's clean room, relay 1: recon-all's three placements"


@pytest.mark.parametrize(
    ("command", "output", "made"),
    [
        # the title is the script's first argument, its third (after an empty one), or its last of several
        (f'bash commit.sh "{TITLE}"', f"0276c9223 {TITLE}\n", True),
        (f'cd x; bash $M/res.sh ac9ef8f6d "" "{TITLE}" 2>&1 | tail -5', f"ok\n0276c9223 {TITLE}\nend", True),
        (f"merge.sh --quiet abc notes/handoff.toml '{TITLE.replace(chr(39), '')}'", f"0276c9223 {TITLE.replace(chr(39), '')}", True),
        # not made: no commit in the output; a commit of another title; the hash alone; only a part of the title
        (f'bash $M/res.sh ac9ef8f6d "" "{TITLE}"', "CONFLICT\n", False),
        (f'bash $M/res.sh ac9ef8f6d "" "{TITLE}"', "0276c9223 Something else that was committed\n", False),
        (f'bash $M/res.sh ac9ef8f6d "" "{TITLE}"', "0276c9223\n", False),
        (f'bash $M/res.sh ac9ef8f6d "" "{TITLE}"', f"0276c9223 {TITLE} and more\n", False),
        # a list of commits printed beside a script, or by another command than the script's
        ("bash look.sh; git log --oneline -3", f"0276c9223 {TITLE}\n", False),
        (f'bash look.sh x; echo "{TITLE}"', f"0276c9223 {TITLE}\n", False),
        (f'grep "{TITLE}" notes.txt', f"0276c9223 {TITLE}\n", False),
    ],
)  # fmt: skip
def test_a_commit_made_by_a_script(command, output, made):
    """A script's commit counts where the call holds its whole title, wherever among the arguments, and
    the output holds the hash with that title."""
    assert (vd.script_commit(command, output) is not None) is made


def test_attribute_by_printed_hash_subject_and_time():
    commits = {
        "a" * 40: _commit("a" * 40, "2026-11-02T10:00:00+00:00", "printed one"),
        "b" * 40: _commit("b" * 40, "2026-11-02T11:00:00+00:00", "FLIRT: the search's grid"),
        "c" * 40: _commit("c" * 40, "2026-11-02T12:00:00+00:00", "x", ["crates/larmorx-fsl/a.rs"]),
        "d" * 40: _commit("d" * 40, "2026-11-02T13:00:00+00:00", "nobody"),
    }
    # The maker printed it right after; a later relay listed it in its own git log.
    printed = [
        {"hash": "aaaaaaa", "key": "s/agent-maker", "ts": "2026-11-02T10:00:03Z"},
        {"hash": "aaaaaaa", "key": "s/agent-later", "ts": "2026-11-02T10:20:00Z"},
    ]
    commands = [
        {
            "key": "s/agent-maker",
            "line": 5,
            "ts": "2026-11-02T10:00:01Z",
            "command": "git commit -q",
        },
        {
            "key": "s/agent-later",
            "line": 9,
            "ts": "2026-11-02T10:19:59Z",
            "command": "git commit -q",
        },
        {
            "key": "s/agent-subj",
            "line": 7,
            "ts": "2026-11-02T11:00:02Z",
            "command": 'git commit -qm "FLIRT: the search\'s grid"',
        },
        {
            "key": "s/agent-time",
            "line": 3,
            "ts": "2026-11-02T12:00:01Z",
            "command": "git commit -F m",
        },
        {
            "key": "s/agent-idle",
            "line": 4,
            "ts": "2026-11-02T12:00:00Z",
            "command": "git commit -F m",
        },
    ]
    edits = {"s/agent-time": [(vd.epoch("2026-11-02T11:30:00+00:00"), "crates/larmorx-fsl/a.rs")]}
    got = vd.attribute(commits, printed, commands, edits)
    assert (got["a" * 40]["maker"], got["a" * 40]["how"]) == ("s/agent-maker", "printed")
    assert (got["b" * 40]["maker"], got["b" * 40]["how"]) == ("s/agent-subj", "subject")
    assert (got["c" * 40]["maker"], got["c" * 40]["how"]) == ("s/agent-time", "time")
    assert got["d" * 40]["maker"] is None


def test_attribute_a_quiet_commit_that_another_agents_merge_printed():
    """Batches 170 and 171: an implementer's `git commit -q` printed nothing, and the orchestrator's
    merge printed its hash nine minutes later; the command that carries the subject names the maker."""
    subject = "larmorx-fs-core tests: a pattern beyond macOS's longest path"
    when = "2026-12-23T01:21:23Z"
    commits = {
        "d" * 40: {"commit_date": when, "subject": subject, "files": [{"path": "crates/x.rs"}]}
    }
    merge = {"key": "s/main", "line": 7, "ts": "2026-12-23T01:30:50Z", "result": ""}
    merge["command"] = (
        'git merge --no-ff -q -m "Merge the macOS fix" ddddddd && git log --oneline -3'
    )
    printed = [{"key": "s/main", "hash": "ddddddd", "ts": "2026-12-23T01:30:53Z", "line": 7}]
    quiet = {"key": "s/agent-maker", "line": 45, "ts": "2026-12-23T01:21:10Z", "result": ""}
    quiet["command"] = f'python fix.py; git commit -qam "{subject}"'
    got = vd.attribute(commits, printed, [merge, quiet], {})["d" * 40]
    assert (got["maker"], got["line"]) == ("s/agent-maker", 45)
    assert got["how"] == "subject, printed by another"
    # nobody else's command carries the subject: the printer stays the maker
    got = vd.attribute(commits, printed, [merge], {})["d" * 40]
    assert (got["maker"], got["how"]) == ("s/main", "printed")
    # the printer's own command carries it too: an edit of the printer's own is never passed on
    own = {**merge, "command": f'git commit -qam "{subject}" && git log --oneline -1'}
    own["ts"] = "2026-12-23T01:21:12Z"
    got = vd.attribute(commits, printed, [own, quiet], {})["d" * 40]
    assert (got["maker"], got["how"]) == ("s/main", "printed")
    # two others carry it: no guess
    third = {**quiet, "key": "s/agent-third"}
    got = vd.attribute(commits, printed, [merge, quiet, third], {})["d" * 40]
    assert (got["maker"], got["how"]) == ("s/main", "printed")
    # a command after the commit's date (somebody who repeats the subject) does not count
    late = {**quiet, "ts": "2026-12-23T01:29:00Z"}
    got = vd.attribute(commits, printed, [merge, late], {})["d" * 40]
    assert (got["maker"], got["how"]) == ("s/main", "printed")


def test_a_commit_made_by_a_script_of_the_agent(tmp_path):
    """Batch 174: ``wip.sh "<title>"`` commits and lists the commit; the call holds no ``git commit``."""
    title = "mris_sphere: the pull's part along the vertex's own normal taken out"
    h = "80b35e618" + "0" * 31
    commits = {h: _commit(h, "2026-12-24T03:24:28+00:00", title)}

    def transcript(name, *calls):
        rows = []
        for k, (command, output) in enumerate(calls):
            at = f"2026-12-24T03:24:2{k}Z"
            use = {
                "type": "tool_use",
                "name": "Bash",
                "id": f"{name}{k}",
                "input": {"command": command},
            }
            done = {"type": "tool_result", "tool_use_id": f"{name}{k}", "content": output}
            rows += [{"timestamp": at, "message": {"content": [b]}} for b in (use, done)]
        path = tmp_path / f"{name}.jsonl"
        path.write_text("".join(json.dumps(r) + "\n" for r in rows))
        return {"key": f"s/agent-{name}", "path": str(path), "bytes": path.stat().st_size}

    call, listed = f'$S/env.sh; $S/wip.sh "{title}"; ls', f"80b35e618 {title}\n/usr/bin/perf"
    maker = transcript("maker", (call, listed))
    # the title without the commit in the output, another commit's hash, the hash without the title
    others = [
        transcript("told", (f'$S/tell.sh "{title}"', "told")),
        transcript("other", (f'$S/wip.sh "{title}"', "1234567 something else entirely")),
        transcript("reader", ("$S/look.sh short", listed)),
    ]
    commands = vd.git_commands([maker, *others])
    assert [c["key"] for c in commands] == ["s/agent-maker"]
    got = vd.attribute(commits, [], commands, {})[h]
    # (by its nine-character name in the output, since 2026-12-25; before, by its title)
    assert (got["maker"], got["how"], got["line"]) == ("s/agent-maker", "printed", 1)
    assert vd.attribute(commits, [], vd.git_commands(others), {})[h]["maker"] is None


def test_attribute_from_a_hash_in_the_commit_command_output():
    commits = {"e" * 40: _commit("e" * 40, "2026-11-02T10:00:30+00:00", "WIP")}
    commands = [
        {
            "key": "s/agent-r5",
            "line": 2,
            "ts": "2026-11-02T10:00:00Z",  # the command started before its commit (a build first)
            "command": "cargo build && git commit -qm WIP && git log --oneline -1",
            "result": "WHEEL DONE\neeeeeee WIP",
        }
    ]
    got = vd.attribute(commits, [], commands, {})
    assert got["e" * 40]["maker"] == "s/agent-r5"


@pytest.mark.parametrize(
    ("printed", "made"),
    [
        ("1f7c9c7", True),
        ("1f7c9c7f9", True),
        ("1f7c9c7f9" + "0" * 31, True),
        ("1f7c9c7a1", False),  # another commit, the first seven characters the same
        ("1f7c9c7f9" + "1" * 31, False),
        ("1f7c9c", False),
        ("a1f7c9c7f9", False),
        ("1f7c9c7f9xyz", False),
    ],
)
def test_attribute_from_a_hash_of_any_length_in_the_output(printed, made):
    """git prints as many characters of a commit's name as the repository needs, nine in ours: a
    merge whose own output held "1f7c9c7f9" had no maker, as only seven were looked for."""
    h = "1f7c9c7f9" + "0" * 31
    commits = {
        h: {
            "subject": "Two chains of the surfaces joined",
            "commit_date": "2026-12-25T00:23:00+01:00",
            "files": [],
            "merge": True,
        }
    }
    line = f"Auto-merging x\n{printed} joined\n"
    commands = [
        {"key": "agent-a", "ts": "2026-12-24T23:23:00Z", "command": "git merge b", "result": line}
    ]
    got = vd.attribute(commits, [], [{**c, "subject": None, "line": 1} for c in commands], {})[h]
    assert (got["maker"], got["how"]) == (("agent-a", "printed") if made else (None, None))


def test_attribute_by_subject_from_a_command_that_started_before_its_commit():
    # 2026-11-08: a relay ran its wheel build and the formatters first, then `git commit -qm`, in
    # one background command 30 s before the commit's date; no hash was printed in the transcript
    commits = {
        "f" * 40: _commit("f" * 40, "2026-11-08T04:11:56+00:00", "3dvolreg original (WIP): x")
    }
    commands = [
        {
            "key": "s/agent-r3",
            "line": 1308,
            "ts": "2026-11-08T04:11:26Z",
            "command": 'wheel.sh; cargo fmt --all && git commit -q -m "3dvolreg original (WIP): x"',
        },
        {
            "key": "s/agent-other",
            "line": 4,
            "ts": "2026-11-08T03:30:00Z",  # 42 minutes before: too early even with the subject
            "command": 'git commit -q -m "3dvolreg original (WIP): x"',
        },
    ]
    got = vd.attribute(commits, [], commands, {})
    assert (got["f" * 40]["maker"], got["f" * 40]["how"]) == ("s/agent-r3", "subject")


REGISTER_V1 = """# Upstream defects
## Summary
| AFNI-26 † | 3dTshift | a failed write exits 0 |
## FSL: black-box findings (open to everyone)
### FSL-111 applyxfm4D reads uint8 images as signed bytes
## Restricted: AFNI 3dTshift (source-derived)
### AFNI-26 † A failed write exits 0 — (e)
- **What:** the writer's status is dropped by the routine that opens the output file.
"""
REGISTER_V2 = REGISTER_V1 + "- **larmorx:** both implementations exit 1 by default (the replica).\n"


def test_register_lines_and_what_an_output_shows():
    reg = vd.register_lines([REGISTER_V1, REGISTER_V2])
    assert (
        "- **What:** the writer's status is dropped by the routine that opens the output file."
        in reg
    )
    assert not any("FSL-111" in n for n in reg)  # the open section
    assert not any("| AFNI-26 †" in n for n in reg)  # the summary row is open
    out = (
        "7:### AFNI-26 † A failed write exits 0 — (e)\n"
        "docs/findings/upstream-defects.md:9:- **larmorx:** both implementations exit 1 by default "
        "(the replica).\n"
        "     3\t| AFNI-26 † | 3dTshift | a failed write exits 0 |\n"
    )
    hits = vd.printed_register_lines(out, reg)
    assert [vd.is_heading(x) for _, x in hits] == [True, False]
    assert {s for s, _ in hits} == {"Restricted: AFNI 3dTshift (source-derived)"}


@pytest.mark.parametrize(
    ("section", "family"),
    [
        ("Restricted: AFNI 3dvolreg (source-derived)", "AFNI"),
        ("Restricted: FSL mcflirt (source-derived)", "FSL"),
        ("Restricted: tedana t2smap (source-derived)", "tedana"),
    ],
)
def test_section_family(section, family):
    assert vd.section_family(section) == family


def _access(**kw):
    base = {
        "rule": "R10",
        "family": "FSL",
        "category": "restricted",
        "op": "read",
        "in_force": True,
        "show": "crates-nc/x.rs",
    }
    return {**base, **kw}


@pytest.mark.parametrize(
    ("access", "family", "level", "relevant"),
    [
        (_access(), "FSL", "content", True),
        (_access(), "AFNI", "content", False),  # another family's replica
        (_access(op="search"), "FSL", "scope", True),
        (_access(op="script-path"), "FSL", "possible", True),
        (_access(category="restricted-names", op="list"), "FSL", "names", True),
        (_access(category="restricted-build", op="build"), "FSL", "build", True),
        (_access(category="replica-build-output", op="exec"), "FSL", "replica-run", True),
        (_access(category="replica-build-output", op="copy"), "FSL", "build-cache", True),
        (_access(in_force=False), "FSL", "content", False),
        (_access(rule="R11", family="AFNI/FSL"), "FSL", "content", True),
        (_access(rule="R17", family="all"), "GNU", "content", True),
        (_access(family="AFNI/tedana"), "tedana", "content", True),  # crates-gpl
        (_access(rule="R07", family="tedana"), "FSL", "content", False),
    ],
)
def test_judge_levels_and_families(access, family, level, relevant):
    j = vd.judge(access, family, {}, vd.part_kind)
    assert (j.level, j.relevant) == (level, relevant)


def test_judge_material_written_by_clean_room_implementers():
    roles = {"s/agent-cr": "clean-room implementer", "s/agent-rep": "replica author"}
    clean = _access(rule="R18", family="all", writers=["s/agent-cr"])
    assert vd.judge(clean, "FSL", roles, vd.part_kind).level == "clean-writer"
    dirty = _access(rule="R18", family="all", writers=["s/agent-cr", "s/agent-rep"])
    j = vd.judge(dirty, "FSL", roles, vd.part_kind)
    assert (j.level, j.relevant) == ("content", True)
    part = _access(rule="R13", family="all", part="2026-10-30-cleanroom-bet-part1")
    assert vd.judge(part, "FSL", roles, vd.part_kind).level == "clean-writer"
    other = _access(rule="R13", family="all", part="2026-11-01-fsl-flirt-part1")
    assert vd.judge(other, "FSL", roles, vd.part_kind).relevant


def _agent(role, restricted=(), register=()):
    return {
        "description": "x",
        "role": role,
        "touches": 1,
        "commits": [],
        "restricted": list(restricted),
        "register": list(register),
    }


def test_verdict_separates_implementers_from_other_roles():
    seen = {
        **_access(),
        "level": "content",
        "relevant": True,
        "when": "before or during",
        "ts": "t",
    }
    late = {**seen, "when": "after"}
    names = {**seen, "level": "names"}
    assert vd.verdict({"agents": [_agent("clean-room implementer")]})["status"] == "clean"
    assert vd.verdict({"agents": [_agent("clean-room implementer", [late])]})["status"] == "clean"
    v = vd.verdict({"agents": [_agent("clean-room implementer", [names])]})
    assert v["status"] == "clean, with notes" and v["notes"] == {"R10/names/relevant": 1}
    assert vd.verdict({"agents": [_agent("clean-room implementer", [seen])]})["status"] == "review"
    v = vd.verdict({"agents": [_agent("clean-room implementer"), _agent("orchestrator", [seen])]})
    assert v["status"].startswith("clean (implementers)")
    assert v["other_roles"][0]["relevant_content_before"] == 1
    heading = {"when": "before or during", "relevant": True, "body_lines": 0, "ts": "t"}
    v = vd.verdict({"agents": [_agent("clean-room implementer", register=[heading])]})
    assert v["status"] == "clean, with notes"


def test_git_exclusion_pathspecs_are_not_accesses():
    res = acc.call_accesses(
        "Bash",
        {
            "command": "git diff a5ccbb0 HEAD -- crates ':!crates/larmorx-afni-replica' ':(exclude)x'"
        },
        "",
        WT,
        CTX,
    )
    shown = [rs.locate(a.path, CTX).show() for a in res.accesses]
    assert shown == ["crates"]


def test_a_merge_counts_only_with_an_edit_of_its_own(tmp_path):
    def git(*args, ok=True):
        who = ["-c", "user.name=a", "-c", "user.email=a@b", "-c", "commit.gpgsign=false"]
        p = subprocess.run(["git", *who, *args], cwd=tmp_path, capture_output=True, text=True)
        assert p.returncode == 0 or not ok, p.stderr
        return p.stdout.strip()

    def write(path, text):
        f = tmp_path / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")

    def commit(message):
        git("add", "-A")
        git("commit", "-q", "-m", message)

    core, atlas = "crates/larmorx-fs-core/src/a.rs", "crates/larmorx-fs-atlas/src/b.rs"
    git("init", "-q", "-b", "main")
    write(core, "".join(f"line {i}\n" for i in range(40)))
    write(atlas, "one\n")
    commit("base")
    # Two clean rooms' work, in two crates and in two places of one file, joined by git alone.
    git("checkout", "-q", "-b", "side")
    write(atlas, "one\ntwo\n")
    write(core, "".join(f"line {i}\n" for i in range(40)) + "the side's\n")
    commit("side")
    git("checkout", "-q", "main")
    write(core, "main's\n" + "".join(f"line {i}\n" for i in range(40)))
    commit("main")
    git("merge", "-q", "--no-edit", "side")
    assert vd.merge_edits(tmp_path) == []
    joined = git("rev-parse", "HEAD")
    subjects = {c["subject"] for c in vd.git_commits(tmp_path).values()}
    assert subjects == {"base", "side", "main"}
    # A conflict solved with a line of the merger's own is listed, with that line counted.
    git("checkout", "-q", "-b", "other")
    write(atlas, "one\nthree\n")
    commit("other")
    git("checkout", "-q", "main")
    write(atlas, "one\nfour\n")
    commit("main again")
    git("merge", "-q", "--no-edit", "other", ok=False)
    write(atlas, "one\nfive\n")
    commit("merge by hand")
    (edit,) = vd.merge_edits(tmp_path)
    assert edit["hash"] == git("rev-parse", "HEAD")
    assert edit["files"] == [atlas]
    # An edit slipped into a merge without a conflict is listed too.
    git("checkout", "-q", "-b", "third")
    write(core, "third's\n")
    commit("third")
    git("checkout", "-q", "main")
    write("README.md", "x\n")
    commit("main, outside")
    git("merge", "-q", "--no-commit", "--no-ff", "third")
    write(core, "third's\nand the merger's\n")
    commit("merge with an extra line")
    subjects = [m["subject"] for m in vd.merge_edits(tmp_path)]
    assert subjects == ["merge with an extra line", "merge by hand"]
    commits = vd.git_commits(tmp_path)
    assert joined not in commits
    assert {"merge with an extra line", "merge by hand"} <= {c["subject"] for c in commits.values()}


def test_a_commit_at_the_end_of_a_long_command_is_read(tmp_path):
    # 2026-12-22: a script of 4,377 characters whose commit stood at 4,245 left its commit without a maker.
    command = "echo x\n" * 2000 + 'git commit -q -m "the last line"'
    use = {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": command}}
    line = {"timestamp": "2026-12-22T18:35:02.000Z", "message": {"content": [use]}}
    f = tmp_path / "agent-a1.jsonl"
    f.write_text(json.dumps(line) + "\n", encoding="utf-8")
    (got,) = vd.git_commands([{"key": "s/agent-a1", "bytes": 1, "path": str(f)}])
    assert "the last line" in got["command"]


@pytest.mark.parametrize(
    ("area", "rel", "op", "closed"),
    [
        ("workspace", "tags/ANTs-v2.6.5/Examples/antsRegistration.cxx", "read", True),
        ("workspace", "tags/ITK-v5.4.5/Modules/Core/Common/include/itkMath.h", "read", True),
        ("workspace", "tags/ITKAdaptiveDenoising/include/x.hxx", "search-hit", True),
        ("workspace", "ANTs/Examples/antsAI.cxx", "read", True),
        ("workspace", "oracles/ants-2.6.5-src/itk-build/x.h", "read", True),
        ("workspace", "tags/freesurfer-8.2.0/AntsN4BiasFieldCorrectionFs/x.cpp", "read", True),
        ("scratch", "s/x/ants-specs-1/clone/crates/larmorx-registration/src/syn.rs", "read", True),
        ("larmorx", "crates/larmorx-ants/src/n4_bias_field_correction.rs", "read", True),
        ("larmorx", "crates/larmorx-image/src/n4.rs", "diff-shown", True),
        ("url", "https://github.com/ANTsX/ANTs/blob/master/Examples/antsAI.cxx", "web", True),
        ("url", "https://itk.org/Doxygen/html/itkMath_8h_source.html", "web", True),
        ("larmorx", "docs/findings/ants-syn.md", "read", True),
        ("larmorx", "docs/findings/itk-resampling.md", "search-hit", True),
        (
            "larmorx",
            "validation/investigations/ants-registration-spec-check/model.py",
            "read",
            True,
        ),
        # open to them: the program itself, its manual, our file formats, the specification, licences
        ("workspace", "oracles/ants-2.6.5/bin/antsRegistration", "exec", False),
        (
            "url",
            "https://github.com/ANTsX/ANTs/wiki/Anatomy-of-an-antsRegistration-call",
            "web",
            False,
        ),
        ("larmorx", "crates/larmorx-io/src/lib.rs", "read", False),
        ("larmorx", "crates/larmorx-ants/Cargo.toml", "read", False),
        ("larmorx", "crates/larmorx-ants-cleanroom/src/lib.rs", "read", False),
        ("larmorx", "specs/antsRegistration.md", "read", False),
        ("larmorx", "docs/findings/upstream-defects.md", "read", False),
        ("larmorx", "docs/findings/ants-registration-clean-room.md", "read", False),
        (
            "larmorx",
            "validation/investigations/ants-registration-compare/compare.py",
            "read",
            False,
        ),
    ],
)
def test_ants_is_closed_to_ants_clean_rooms(area, rel, op, closed):
    cls = rs.closed_to_ants(area, rel, op)
    assert (cls is not None) == closed
    if closed:
        assert (cls.rule, cls.family) == ("R20", "ANTs")
        r = {"category": cls.category, "rule": "R20", "family": "ANTs", "op": op, "in_force": True}
        assert vd.judge(r, "ANTs", {}, vd.part_kind).relevant
        assert not vd.judge(r, "FreeSurfer", {}, vd.part_kind).relevant  # open to every other agent


def test_ants_source_keeps_its_open_category():
    """What the scan writes for ANTs' source is as before: only the verdict on an ANTs clean room asks."""
    loc = rs.locate(f"{WS}/tags/ANTs-v2.6.5/Examples/antsAI.cxx", CTX)
    assert rs.classify(loc, "read").category == "permissive-source"
    loc = rs.locate(f"{WS}/larmorx/crates/larmorx-ants/src/ai.rs", CTX)
    assert rs.classify(loc, "read").category == "repo"
