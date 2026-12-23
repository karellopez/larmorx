# SPDX-License-Identifier: Apache-2.0
"""Wave 3.5's programs as whole programs: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

One module per program beside this one (``mrisp_paint.py``, ...) describes it in a :class:`Spec`
and calls :func:`main`; the commands are the same for all:

``--golden [--compare <larmorx-freesurfer>]``: the official program (run by name through the
oracle-output cache, one thread) on the golden cases' inputs, written by the port's example
``fs_<program>_golden``, hashed as the golden test hashes the port's run: the value to record.
With ``--compare`` each case is also run by the port (``reproduce``) and compared: status, masked
streams, outputs' digests.

``--real <larmorx-freesurfer> [--threads N]``: calls on the recorded runs' own files
(``Spec.calls``): the official program (through the cache) against the port in both modes (status,
streams, outputs), and the outputs of a recorded call against the run's own.

``--extra <larmorx-freesurfer>``: the cases the golden test cannot hold (Linux only).

``--time <larmorx-freesurfer>``: ``Spec.time_calls``, FreeSurfer's program (run directly,
uncached) and the port alternating in each round at the same thread count (1, 4, 8), each call's
median over the rounds, summed.

No case sets a diagnostic level: :func:`safe` refuses ``DIAG`` and ``DIAG_NO`` in the environment
and the options a program's Spec names (the diagnostic vertex).
"""

from __future__ import annotations

import argparse
import dataclasses
import difflib
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"


@dataclasses.dataclass
class Call:
    """One call on a recorded run: a form's name, the arguments, the files it needs (path in the
    case's folder: the SHA-256 of a recorded file, or a path of this machine), the folder it runs in
    and the outputs compared; ``recorded``: the run's own outputs (path: SHA-256), if it is one."""

    form: str
    args: list[str]
    files: dict[str, str | Path]
    outputs: list[str]
    cwd: str = "scripts"
    recorded: dict[str, str] = dataclasses.field(default_factory=dict)
    env: dict[str, str] = dataclasses.field(default_factory=dict)


@dataclasses.dataclass
class Spec:
    """A program: its name, its calls on a run (``calls(record, number of the run)``), the calls
    timed, the extra cases (name, arguments; the inputs those of the golden cases) with what the
    default does there, the options refused, the digest of an output (its bytes by default) and,
    for a program whose default differs in the last bits (its correctly rounded C library
    functions), the numbers an output holds (:func:`curvature_values`)."""

    program: str
    calls: Callable[[Path, int], list[Call]]
    time_calls: Callable[[Path], list[Call]]
    time_runs: list[str]
    extra: list[tuple[str, list[str]]] = dataclasses.field(default_factory=list)
    #: files an extra case needs beyond the golden inputs: its name and its folder
    extra_inputs: Callable[[str, Path], None] = lambda name, folder: None
    refused: Callable[[str], bool] = lambda a: False
    digest: Callable[[Path], str] = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    values: Callable[[Path], np.ndarray] | None = None
    #: A tcsh script (its streams hold the date, process numbers, the machine): the calls on the
    #: recorded runs compared by status and outputs, the extra cases' streams masked as the golden's.
    script: bool = False
    #: The name of the cases (their folder, the example), when it is not the program's.
    name: str = ""

    @property
    def tag(self) -> str:
        return "fs-" + (self.name or self.program).replace("_", "-")

    @property
    def example(self) -> str:
        return f"fs_{(self.name or self.program).replace('-', '_')}_golden"


def curvature_values(p: Path) -> np.ndarray:
    """The values of a curvature file (the new binary format)."""
    b = p.read_bytes()
    if b[:3] != b"\xff\xff\xff":
        raise ValueError(f"{p}: not a new-format curvature file")
    return np.frombuffer(b[15:], ">f4").astype(np.float64)


def values(p: Path) -> np.ndarray:
    """The numbers of an output: a curvature file's values, or every number of a text's lines (the
    volatile ones, a time or the machine's name, left out by ``Spec.digest``'s caller)."""
    b = p.read_bytes()
    if b[:3] == b"\xff\xff\xff":
        return curvature_values(p)
    text = "\n".join(x for x in b.decode("utf-8", "replace").splitlines()
                     if not x.startswith(VOLATILE))  # fmt: skip
    words = re.findall(r"(?<![\w.])[-+]?\d+(?:\.\d+)?(?:e[-+]\d+)?(?![\w.])", text)
    return np.array([float(w) for w in words])


#: The lines of a statistics table that differ in every run.
VOLATILE = ("# CreationTime", "# sysname", "# hostname", "# machine", "# user", "# cmdline",
            "# SUBJECTS_DIR", "# AnnotationFileTimeStamp")  # fmt: skip


def text_digest(p: Path) -> str:
    """The SHA-256 of a statistics table without the lines of :data:`VOLATILE` but their names."""
    b = p.read_bytes()
    if b[:3] == b"\xff\xff\xff":
        return hashlib.sha256(b).hexdigest()
    lines = [next((v for v in VOLATILE if x.startswith(v)), x)
             for x in b.decode("utf-8", "replace").splitlines()]  # fmt: skip
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


def steps(record: Path, program: str) -> list[dict]:
    """The recorded steps of ``program``, in order."""
    return [json.loads(p.read_text(encoding="utf-8"))
            for p in sorted((record / "steps").glob(f"*-{program}.json"))]  # fmt: skip


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def plain(err: str) -> str:
    return "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))


def untimed(out: str) -> str:
    """Standard output without the lines that give a time, the working folder or the memory peak."""
    times = ("Time ", "exec_time_sec ", "cwd ", "#VMPC# ")
    return "".join(x for x in out.splitlines(True) if not x.startswith(times))


def resolved(env: dict[str, str], d: Path) -> dict[str, str]:
    """The environment with ``<case>`` in its values replaced by the case's folder."""
    return {k: v.replace("<case>", str(d)) for k, v in env.items()}


def fresh(d: Path) -> Path:
    if d.exists():
        shutil.rmtree(d)
    return d


class Harness:
    def __init__(self, spec: Spec, jobs: int):
        self.spec, self.jobs = spec, jobs
        ws = workspace()
        if ws is None:
            raise SystemExit("no workspace with oracles/")
        self.ws = ws
        self.exe = ws / FS_HOME / "bin" / spec.program
        self.env = {"PATH": f"{self.exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
                    "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", "USER": "probe",
                    **freesurfer_env()}  # fmt: skip
        self.runs = ws / "oracles" / "freesurfer-8.2.0" / "runs"
        self.root = ws / "oracles" / "inputs" / spec.tag

    # the official program and the port

    def safe(self, env: dict[str, str], args: list[str]) -> None:
        for k in ("DIAG", "DIAG_NO"):
            if k in env:
                raise SystemExit(f"refused: {k} is set")
        for a in args:
            if self.spec.refused(a):
                raise SystemExit(f"refused: {a} (a diagnostic option)")

    def official(self, args, env, d: Path, runner: str, policy=POLICY, cwd: Path | None = None):
        self.safe(env, args)
        done = oracle_cache.run(
            [self.spec.program, *args], env=env, cwd=cwd or d, outputs=[d], policy=policy,
            timeout=7200, runner=f"{self.spec.tag}-{runner}",
            inputs=sorted(p for p in d.rglob("*") if p.is_file()),
        )  # fmt: skip
        return status(done.returncode), done.stdout, done.stderr

    def port(self, port: Path, mode: str, threads: int, args, env, cwd: Path):
        p = subprocess.run(
            [str(port), "--n-threads", str(threads), "--upstream-defects", mode, "freesurfer",
             self.spec.program, *args],
            env=env, cwd=cwd, capture_output=True, text=True, timeout=7200, check=False,
        )  # fmt: skip
        return status(p.returncode), p.stdout, p.stderr

    # the golden cases' example

    def build(self) -> None:
        env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
        subprocess.run(
            ["cargo", "build", "--release", "-p", "larmorx-freesurfer-cortex", "--example",
             self.spec.example, "-j", str(self.jobs), "--manifest-path", str(MANIFEST)],
            check=True, env=env,
        )  # fmt: skip
        for row in self.example("env").splitlines():
            k, _, v = row.partition("=")
            self.env[k] = v

    def example(self, *args: object) -> str:
        exe = REPO / "crates-freesurfer" / "target" / "release" / "examples" / self.spec.example
        return subprocess.run([exe, *map(str, args)], check=True, capture_output=True,
                              text=True).stdout  # fmt: skip

    def masked(self, root: Path, tag: str, out: str, err: str) -> str:
        (root / f"{tag}.out").write_text(out, encoding="utf-8")
        (root / f"{tag}.err").write_text(err, encoding="utf-8")
        return self.example("mask", root / f"{tag}.out", root / f"{tag}.err")

    # the commands

    def golden(self, port: Path | None) -> int:
        root = fresh(self.root / "golden")
        (root / "in").mkdir(parents=True)
        self.example("inputs", root / "in")
        h = hashlib.sha256()
        bad = 0
        for line in self.example("cases").splitlines():
            k, args, outs, changes = line.split("\t")
            args, outs = args.split(), outs.split()
            env = dict(self.env)
            for change in changes.split():  # (NAME=value, or -NAME: not set)
                name, _, v = change.partition("=")
                if change.startswith("-"):
                    env.pop(change[1:], None)
                else:
                    env[name] = v

            def result(d: Path, tag: str, rc: int, so: str, se: str, outs=outs):
                text = self.masked(root, tag, so, se).rstrip("\n")
                digests = [f"{n} {self.example('digest', d / n).strip()}" for n in outs]
                return rc, text, digests

            d = root / f"case-{k}"
            shutil.copytree(root / "in", d)
            want = result(d, f"case-{k}", *self.official(args, env, d, "golden"))
            h.update(f"case {k} {want[0]}\n{want[1]}\n".encode())
            for x in want[2]:
                h.update(f"{x}\n".encode())
            line = f"case {k}: exit {want[0]}, {' '.join(args)[:60]}"
            if port is not None:
                p = root / f"port-{k}"
                shutil.copytree(root / "in", p)
                got = result(p, f"port-{k}", *self.port(port, "reproduce", 1, args, env, p))
                bad += got != want
                line += " SAME" if got == want else f" DIFF (port exit {got[0]})"
                if got != want:
                    for side, x in (("official", want), ("port", got)):
                        (root / f"diff-{k}.{side}").write_text(x[1] + "\n" + "\n".join(x[2]) + "\n")
            print(line, flush=True)
        print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
        if port is not None:
            print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
        return 1 if bad else 0

    def lay_out(self, record: Path, call: Call, d: Path) -> None:
        """The call's files in ``d``, its working folder and its outputs' folders."""
        (d / call.cwd).mkdir(parents=True, exist_ok=True)
        for rel, src in call.files.items():
            dst = d / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            if isinstance(src, Path):
                shutil.copyfile(src, dst)
            else:
                shutil.copyfile(record / "blobs" / src[:2] / src, dst)

    def as_recorded(self, record: Path, p: Path, sha: str) -> bool:
        """Whether an official output is the recorded file, by the program's digest."""
        blob = record / "blobs" / sha[:2] / sha
        return p.exists() and self.spec.digest(p) == self.spec.digest(blob)

    def real(self, port: Path, threads: int) -> int:
        policy = dataclasses.replace(POLICY, threads=threads) if threads != 1 else POLICY
        work = self.root / f"real-t{threads}"
        bad = total = fix_same = recorded = recorded_same = 0
        largest = (0.0, 0.0)
        relative = 0.0
        runs = [p for p in sorted(self.runs.iterdir()) if (p / "record" / "steps").is_dir()]
        for n, run_dir in enumerate(runs):
            record = run_dir / "record"
            for call in self.spec.calls(record, n):
                got = {}
                where = work / run_dir.name / call.form.replace(" ", "-")
                e = {**self.env, **call.env, "OMP_NUM_THREADS": str(threads)}
                for side in ("official", "reproduce", "fix"):
                    d = fresh(where / side)
                    self.lay_out(record, call, d)
                    own = resolved(e, d)
                    if side == "official":
                        rc, so, se = self.official(call.args, own, d, "real", policy, d / call.cwd)
                    else:
                        rc, so, se = self.port(port, side, threads, call.args, own, d / call.cwd)
                    if self.spec.script:
                        so = se = ""
                    digests = {o: self.spec.digest(d / o) if (d / o).exists() else "absent"
                               for o in call.outputs}  # fmt: skip
                    got[side] = (rc, untimed(so), plain(se), digests)
                total += 1
                ok = got["official"] == got["reproduce"]
                fix = got["official"] == got["fix"]
                bad += not ok
                fix_same += fix
                how = "the same" if fix else "differs"
                if not fix and all(got["official"][k] == got["fix"][k] for k in (0, 3)):
                    how = "the same files, other messages"
                elif not fix and self.spec.values and got["official"][0] == got["fix"][0]:
                    diff, scale = 0.0, 0.0
                    for o in call.outputs:
                        x, y = (self.spec.values(where / side / o) for side in ("official", "fix"))
                        if x.shape != y.shape:
                            diff = float("inf")
                            continue
                        if not x.size:
                            continue
                        d, top = (float(np.nanmax(np.abs(v))) for v in (x - y, x))
                        diff, scale = max(diff, d), max(scale, top)
                        if call.recorded and top:
                            relative = max(relative, d / top)
                    how = f"within {diff:.2g} of values up to {scale:.2g}"
                    if call.recorded:
                        largest = max(largest, (diff, scale))
                rec = ""
                if call.recorded:
                    recorded += 1
                    same = all(self.as_recorded(record, where / "official" / o, s)
                               for o, s in call.recorded.items())  # fmt: skip
                    recorded_same += same
                    rec = f"; == the run's file {same}"
                print(f"{run_dir.name} {call.form}: {'SAME' if ok else 'DIFF'} (exit "
                      f"{got['official'][0]}; the default {how})"
                      f"{rec}", flush=True)  # fmt: skip
                if ok:
                    shutil.rmtree(where)
        print(f"REAL {total - bad} of {total} same; the default {fix_same}; the runs' files "
              f"{recorded_same} of {recorded}")  # fmt: skip
        if largest[0]:
            print(
                f"the default's largest difference {largest[0]:.3g} (values up to {largest[1]:.3g}; "
                f"at most {relative:.2g} of a file's largest; the recorded calls)"
            )
        ok = bad == 0 and recorded_same == recorded
        print("REAL-PASS" if ok else "REAL-FAIL")
        return 0 if ok else 1

    def extra(self, port: Path) -> int:
        root = fresh(self.root / "extra")
        (root / "in").mkdir(parents=True)
        self.example("inputs", root / "in")
        bad = 0
        for name, args in self.spec.extra:
            got = {}
            for side in ("official", "reproduce", "fix"):
                # (names of one length: what a crash leaves of standard output holds the folder)
                d = root / f"{name}-{side:_<9}"
                shutil.copytree(root / "in", d)
                self.spec.extra_inputs(name, d)
                laid = {p for p in d.rglob("*") if p.is_file()}
                if side == "official":
                    rc, so, se = self.official(args, self.env, d, "extra")
                else:
                    rc, so, se = self.port(port, side, 1, args, self.env, d)
                if self.spec.script:
                    so, se = self.masked(root, f"{name}-{side}", so, se), ""
                made = {
                    n: self.spec.digest(d / n)
                    for n in sorted(
                        str(p.relative_to(d)) for p in d.rglob("*") if p.is_file() and p not in laid
                    )
                }
                # (a log named after the minute)
                minute = re.compile(r"\.Y\d{4}\.M\d\d\.D\d\d\.H\d\d\.M\d\d")
                got[side] = (
                    rc,
                    *(
                        minute.sub(".<minute>", x.replace(str(d), "<folder>"))
                        for x in (untimed(so), plain(se), str(made))
                    ),
                )
                print(f"{name} {side}: exit {rc}", flush=True)
            same = got["official"] == got["reproduce"]
            bad += not same
            print(f"{name}: {'SAME' if same else 'DIFF'}; the default "
                  f"{'differs' if got['fix'] != got['reproduce'] else 'is the same'}")  # fmt: skip
            if not same:
                for a, b in zip(got["official"], got["reproduce"], strict=True):
                    if a != b:
                        lines = [str(x).splitlines() for x in (a, b)]
                        print(*list(difflib.unified_diff(*lines, lineterm="", n=0))[:40], sep="\n")
        print("EXTRA-PASS" if bad == 0 else f"EXTRA-FAIL {bad}")
        return 1 if bad else 0

    def timing(self, port: Path, counts: list[int], rounds: int, out_json: Path | None) -> int:
        work = fresh(self.root / "time")
        calls = []
        for run in self.spec.time_runs:
            record = self.runs / run / "record"
            for call in self.spec.time_calls(record):
                d = work / f"{run}-{call.form.replace(' ', '-')}"
                self.lay_out(record, call, d)
                self.safe(call.env, call.args)
                calls.append((f"{run} {call.form}", d, call))
        result = {}
        for n in counts:
            sides = {
                "freesurfer": [str(self.exe)],
                "port": [str(port), "--n-threads", str(n), "freesurfer", self.spec.program],
            }
            times = {side: {name: [] for name, _, _ in calls} for side in sides}
            exits_ok = True
            for _ in range(rounds):
                for name, d, call in calls:
                    e = {**self.env, **resolved(call.env, d), "OMP_NUM_THREADS": str(n)}
                    # (a program's own option for its threads: the count timed, on both sides)
                    args = [str(n) if k and call.args[k - 1] == "--threads" else a
                            for k, a in enumerate(call.args)]  # fmt: skip
                    for side, argv in sides.items():
                        for o in call.outputs:  # (a program may refuse an output that exists)
                            (d / o).unlink(missing_ok=True)
                        t0 = time.perf_counter()
                        p = subprocess.run([*argv, *args], cwd=d / call.cwd, env=e,
                                           capture_output=True, check=False)  # fmt: skip
                        times[side][name].append(time.perf_counter() - t0)
                        exits_ok &= p.returncode == 0
            med = {s: {k: statistics.median(v) for k, v in t.items()} for s, t in times.items()}
            tot = {s: sum(m.values()) for s, m in med.items()}
            faster = all(med["port"][k] <= med["freesurfer"][k] for k in med["port"])
            result[str(n)] = {"calls": len(calls), "rounds": rounds, "medians": med, "total": tot,
                              "port_faster_every_call": faster, "exits_ok": exits_ok}  # fmt: skip
            print(f"TOTAL t{n}: {len(calls)} calls; FreeSurfer {tot['freesurfer']:.2f} s, port "
                  f"{tot['port']:.2f} s; every call faster {faster}; exits ok {exits_ok}",
                  flush=True)  # fmt: skip
        if out_json:
            out_json.write_text(json.dumps(result, indent=1), encoding="utf-8")
        shutil.rmtree(work)
        return 0


def main(spec: Spec, argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=f"{spec.program}: the official program and the port")
    ap.add_argument("--jobs", type=int, default=3, help="cargo's jobs for the golden example")
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    ap.add_argument("--compare", type=Path, help="the port's larmorx-freesurfer, case by case")
    ap.add_argument("--real", type=Path, help="the port's larmorx-freesurfer for the recorded runs")
    ap.add_argument("--extra", type=Path, help="the port's larmorx-freesurfer for the extra cases")
    ap.add_argument("--time", type=Path, help="the port's larmorx-freesurfer to time")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--counts", type=int, nargs="+", default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    h = Harness(spec, a.jobs)
    if a.time:
        return h.timing(a.time.resolve(), a.counts, a.rounds, a.json)
    if a.real:
        return h.real(a.real.resolve(), a.threads)
    if not (a.golden or a.compare or a.extra):
        raise SystemExit("use --golden, --compare, --real, --extra or --time")
    h.build()
    if a.extra:
        return h.extra(a.extra.resolve())
    return h.golden(a.compare.resolve() if a.compare else None)
