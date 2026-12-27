# SPDX-License-Identifier: Apache-2.0
"""recon-all's recorded steps in the evidence of FreeSurfer's programs: what FreeSurfer 8.2.0 wrote in
its own run of recon-all (the recording: never computed twice), beside the replica
(``larmorx-freesurfer``) and the clean room (``larmorx``) run on the same step, its subject
directory rebuilt as it was before it (:mod:`larmorx_validation.freesurfer`); each output kept in the
figures cache with its command, threads and time.

The ports' programs: this checkout's release builds, or the files that ``LARMORX_EVIDENCE_REPLICA`` and ``LARMORX_EVIDENCE_CLEAN_ROOM``
name (a clean room that is still on its own branch: ``LARMORX_EVIDENCE_CLEAN_ROOM_COMMIT`` says
which commit it was built from; ``LARMORX_EVIDENCE_REPLICA_COMMIT`` the replica's). The rebuilt folders go to ``LARMORX_EVIDENCE_WORK`` (a short path:
several of FreeSurfer's programs stop at a file name of 256 bytes), and are removed."""

from __future__ import annotations

import os
import shutil
from dataclasses import dataclass
from pathlib import Path

from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures.core import git_commit, sha256

VERSION = "8.2.0"
ORIGINAL = f"FreeSurfer {VERSION}"


@dataclass(frozen=True)
class Side:
    """One run of a step: whose program, in which mode, on how many threads."""

    label: str  # the cache entry's name of the run, and of its folder
    who: str  # original, replica, clean-room
    threads: int = 1
    mode: str = "reproduce"  # the ports' --upstream-defects
    args: tuple[tuple[str, str], ...] = ()  # argument -> the one in its place (another seed)
    #: where FreeSurfer's output comes from: a recording ("" the entry's own), or a file kept of a
    #: run made for a specification (relative to ``oracles/``)
    recording: str = ""
    file: str = ""


def repo_file(repo: Path, path: str, holds: str = "") -> Path:
    """A file of the repository (one that ``holds`` a text); while a clean room is still on a branch of its
    own, the file of the checkout that ``LARMORX_EVIDENCE_OTHER_REPO`` names (its record, its judged
    trial)."""
    here = repo / path
    other = os.environ.get("LARMORX_EVIDENCE_OTHER_REPO")
    if here.is_file() and holds in here.read_text(encoding="utf-8"):
        return here
    return Path(other) / path if other else here


def recording(run: str):
    from larmorx_validation.evidence.common import oracles
    from larmorx_validation.freesurfer.recording import Recording

    return Recording(oracles() / "freesurfer-8.2.0" / "runs" / run)


def _replica(repo: Path) -> Path:
    p = os.environ.get("LARMORX_EVIDENCE_REPLICA")
    return Path(p) if p else repo / "crates-freesurfer/target/release/larmorx-freesurfer"


def _clean_room(repo: Path) -> Path:
    p = os.environ.get("LARMORX_EVIDENCE_CLEAN_ROOM")
    return Path(p) if p else repo / "target/release/larmorx"


def command(repo: Path, side: Side, argv: list[str]) -> tuple[list, dict]:
    """The command of a port's ``side`` for a step's arguments, and what its environment adds."""
    swap = dict(side.args)
    rest = [swap.get(a, a) for a in argv[1:]]
    settings = ["--n-threads", str(side.threads), "--upstream-defects", side.mode]
    if side.who == "replica":
        return [str(_replica(repo)), *settings, "freesurfer", argv[0], *rest], {}
    program = _clean_room(repo)
    if program.name == "larmorx":
        head = [str(program), *settings, "--implementation", "clean-room", "freesurfer"]
        return [*head, argv[0], *rest], {}
    # a clean room's own small program (its settings from the environment)
    own = {"LARMORX_UPSTREAM_DEFECTS": side.mode, "OMP_NUM_THREADS": str(side.threads)}
    return [str(program), argv[0], *rest], own


def versions(repo: Path, sides: list[Side]) -> dict[str, str]:
    out = {"original": f"FreeSurfer {VERSION} (its official build for Linux x86-64)"}
    who = {s.who for s in sides}
    if "replica" in who:
        commit = os.environ.get("LARMORX_EVIDENCE_REPLICA_COMMIT") or git_commit(repo)[:12]
        out["replica"] = (
            f"the replica: larmorx-freesurfer built from commit `{commit}` "
            f"(sha256 {sha256(_replica(repo))[:16]}…)"
        )
    if "clean-room" in who:
        commit = os.environ.get("LARMORX_EVIDENCE_CLEAN_ROOM_COMMIT") or git_commit(repo)[:12]
        out["clean-room"] = (
            f"the clean room: larmorx built from commit `{commit}` "
            f"(sha256 {sha256(_clean_room(repo))[:16]}…)"
        )
    return out


def _original(
    e: fcache.Entry, run: str, step: str, side: Side, inputs: dict, outputs: dict
) -> None:
    """FreeSurfer's own output of the step, from the run that made it."""
    from larmorx_validation.evidence.common import oracles
    from larmorx_validation.freesurfer.files import same_result

    here = recording(run).select(step)
    rec = recording(side.recording or run)
    st = rec.select(step)
    for rel in inputs.values():
        mine, theirs = here.before[rel], st.before[rel]
        if mine != theirs and not same_result(rec.blob(theirs), recording(run).blob(mine))[0]:
            raise ValueError(f"{rel}: another input in {rec.name} than in {run}")
    swap = dict(side.args)
    argv = [swap.get(a, a).replace(rec.subjects_dir, "<subjects>") for a in st.argv]
    done = fcache.Run(
        side.label, argv, {"OMP_NUM_THREADS": str(side.threads)}, st.exit, round(st.seconds, 2)
    )
    (e.dir / side.label).mkdir(exist_ok=True)
    for name, rel in outputs.items():
        src = oracles() / side.file / Path(rel).name if side.file else rec.blob(st.after()[rel])
        shutil.copyfile(src, e.dir / side.label / name)
        e.input(
            f"{side.label}/{name} ({'a run kept for the specification' if side.file else 'recorded: ' + rec.name})",
            src,
        )
    if side.file:
        done.seconds = 0.0  # not timed
    e.runs.append(done)


def compute(
    run: str, step: str, sides: list[Side], inputs: dict[str, str], outputs: dict[str, str]
):
    """The function that fills a cache entry (``fcache.entry``): the step ``step`` ("mri_normalize",
    "mri_normalize:2") of the recording ``run``: FreeSurfer's output as recorded, the ports run;
    ``inputs`` and ``outputs``: name -> the file, relative to the subject's folder."""

    def go(e: fcache.Entry) -> None:
        from larmorx_validation.freesurfer import replay

        rec = recording(run)
        st = rec.select(step)
        work = Path(os.environ.get("LARMORX_EVIDENCE_WORK") or e.dir / "work")
        repo = e.ctx.repo
        shown: list[str] = []
        for s in sides:
            if s.who == "original":
                _original(e, run, step, s, inputs, outputs)
        ports = [s for s in sides if s.who != "original"]
        for n in sorted({s.threads for s in ports}):
            dest = work / f"{e.case}-t{n}"
            shutil.rmtree(dest, ignore_errors=True)
            rb = replay.rebuild(rec, st, dest, threads=n)
            if not shown:
                shown = list(rb.argv)
                for name, rel in inputs.items():
                    src = rb.subject_dir / rel
                    (e.dir / "in").mkdir(exist_ok=True)
                    shutil.copyfile(src, e.dir / "in" / name)
                    e.input(name, e.dir / "in" / name)
            for s in [s for s in ports if s.threads == n]:
                for rel in outputs.values():
                    (rb.subject_dir / rel).unlink(missing_ok=True)
                argv, own = command(repo, s, rb.argv)
                keep = {k: v for k, v in rb.env.items() if not k.startswith("LARMORX_")}
                r = e.run(s.label, argv, env={**keep, **own}, unset=[k for k in os.environ if k not in keep],
                          cwd=rb.cwd)  # fmt: skip
                # the entry's record keeps what decides a result, not a session's every variable
                r.env = {k: v for k, v in r.env.items() if k.startswith(("OMP_", "FS_OMP", "LARMORX_"))}  # fmt: skip
                (e.dir / s.label).mkdir(exist_ok=True)
                for name, rel in outputs.items():
                    shutil.copyfile(rb.subject_dir / rel, e.dir / s.label / name)
            shutil.rmtree(dest)
        e.runs.sort(key=lambda r: [s.label for s in sides].index(r.label))
        e.finish(
            versions=versions(repo, sides),
            recording=run,
            step=st.label,
            step_argv=[Path(a).name if a.startswith("/") else a for a in shown],
            load=os.getloadavg()[0],
        )

    return go


def seconds(info: dict) -> dict[str, float]:
    return {r["label"]: r["seconds"] for r in info["runs"]}


def surface(path: Path):
    """A FreeSurfer triangle surface: its vertices (float32) and faces, as stored."""
    import numpy as np

    raw = Path(path).read_bytes()
    assert raw[:3] == b"\xff\xff\xfe", path
    at = raw.index(b"\n\n", 3) + 2
    nv, nf = (int(x) for x in np.frombuffer(raw, ">i4", 2, at))
    v = np.frombuffer(raw, ">f4", 3 * nv, at + 8).reshape(nv, 3).astype("<f4")
    f = np.frombuffer(raw, ">i4", 3 * nf, at + 8 + 12 * nv).reshape(nf, 3).astype("<i4")
    return v, f


def curvature(path: Path):
    """A FreeSurfer curvature file's values, as stored (float32)."""
    import numpy as np

    raw = Path(path).read_bytes()
    assert raw[:3] == b"\xff\xff\xff", path
    n = int(np.frombuffer(raw, ">i4", 1, 3)[0])
    return np.frombuffer(raw, ">f4", n, 15).astype("<f4")


# -------------------------------------------------------------------------- the pages' parts

#: Every run's name on a page, in the guide's order: the original, the replica, the clean room.
PORT_OF = {"original": "original", "replica": "replica", "clean-room": "clean-room"}
PACKAGE = {
    "replica": "`larmorx-freesurfer`, FreeSurfer's licence",
    "clean-room": "`larmorx`, Apache-2.0",
}


def threads(n: int) -> str:
    return f"{n} thread{'' if n == 1 else 's'}"


def label(program: str, side: Side) -> tuple[str, str]:
    """A panel's name and its second line."""
    if side.who == "original":
        return f"FreeSurfer {program} {VERSION}", f"the official build, {threads(side.threads)}"
    name = side.who.replace("-", " ")
    mode = "`fix` (the default)" if side.mode == "fix" else "`reproduce`"
    return name, f"{PACKAGE[side.who]} · {mode} · {threads(side.threads)}".replace("`", "")


def original_name(program: str) -> str:
    return f"FreeSurfer {program} {VERSION}"


def comparisons(program: str, sides: list[Side], main: str) -> list[dict]:
    """The comparisons of one step's runs with FreeSurfer's (``main``: its run's label), each port
    with itself, and FreeSurfer with itself."""
    out = []
    by = {s.label: s for s in sides}
    fs = original_name(program)

    def add(a: str, b: str, kind: str, text: str, role: str) -> None:
        out.append({"id": f"{a}-{b}", "a": a, "b": b, "kind": kind, "label": text,
                    "role_label": role, "port": PORT_OF[by[a].who], "links": []})  # fmt: skip

    for who in ("replica", "clean-room"):
        name = who.replace("-", " ")
        runs = [s for s in sides if s.who == who]
        for s in runs:
            add(s.label, main, "main", f"{name} ({s.mode}, {threads(s.threads)}) − {fs}",
                f"the {name} against the original")  # fmt: skip
    for who in ("replica", "clean-room"):
        name = who.replace("-", " ")
        runs = [s for s in sides if s.who == who]
        fix = next((s for s in runs if s.mode == "fix"), None)
        rep = [s for s in runs if s.mode == "reproduce"]
        if fix and rep:
            add(fix.label, rep[0].label, "check", f"{name}: fix − reproduce",
                f"the {name} against itself: `fix` and `reproduce`".replace("`", ""))  # fmt: skip
        for s in rep[1:]:
            add(s.label, rep[0].label, "check",
                f"{name}: {threads(s.threads)} − {threads(rep[0].threads)}",
                f"the {name} against itself: {s.threads} and {threads(rep[0].threads)}")  # fmt: skip
    for s in sides:
        if s.who == "original" and s.label != main and not s.args:
            add(s.label, main, "variability",
                f"{fs}: {threads(s.threads)} − {threads(by[main].threads)}",
                f"the original against itself: {s.threads} and {threads(by[main].threads)}")  # fmt: skip
    return out


GROUPS = (
    ("The replica against the original", ("main", "replica")),
    ("The clean room against the original", ("main", "clean-room")),
    ("The replica against itself: fix and reproduce", ("check", "replica")),
    ("The clean room against itself: fix and reproduce, thread counts", ("check", "clean-room")),
    ("The original against itself: the yardstick", ("variability", "original")),
)


def order(panels: list[dict], diffs: list[dict], extra: list | None = None) -> dict:
    groups = []
    for title, (kind, port) in GROUPS:
        ids = [d["id"] for d in diffs if d["kind"] == kind and d["port"] == port]
        if ids:
            groups.append([title, ids])
    groups += extra or []
    return {
        "panels": [p["id"] for p in panels],
        "diffs": [i for _t, ids in groups for i in ids],
        "groups": groups,
    }


def exact_verdicts(diffs: list[dict], same: dict[str, bool], what: str, program: str) -> None:
    """The verdicts of a step whose ports give FreeSurfer's values: decided by the metrics."""
    for d in diffs:
        if d["kind"] == "variability":
            d["verdict"] = None
            d["reason"] = (
                f"The same values on both thread counts: {program} does not depend on them here."
                if same[d["id"]]
                else "FreeSurfer's own runs differ here."
            )
        elif same[d["id"]]:
            d["verdict"] = "bit-identical"
            d["reason"] = f"The same values, every one, in {what}."
        else:
            d["verdict"] = "open"
            d["reason"] = f"The values of {what} differ; see the metrics."


def cases_of(record: dict, impl: str) -> list[dict]:
    """The cases of a record as the case explorer lists them: a comparison suite's (``results``)
    or a replica's (``cases``: id, category, description, command, verdict, reason, checks)."""
    out = []
    for r in record.get("cases") or []:
        out.append({"id": r["id"], "category": r["category"], "description": r["description"],
                    "command": r.get("command", ""), "results": {impl: {
                        "outcome": r["outcome"], "verdict": r["verdict"], "checks": r["checks"],
                        "reason": r.get("reason", "")}}})  # fmt: skip
    return out
