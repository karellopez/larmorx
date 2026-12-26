# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-longitudinal.md`` as a model for three of its programs: ``mri_diff`` (but morphs),
``mri_compile_edits`` and ``mri_fuse_segmentations`` (time points in one space), as ``model.py`` holds the scripts'.

Closed to FreeSurfer clean-room implementers (the spec writer's)."""

from __future__ import annotations

import gzip
import math
import re
import struct
import tempfile
from pathlib import Path

import cases_longitudinal as given
import compare
import numpy as np


class Volume:
    """A made volume: its values, type and what the checks look at."""

    def __init__(self, at: Path):
        raw = gzip.decompress(at.read_bytes())
        shape = struct.unpack(">4i", raw[4:20])
        self.kind = int.from_bytes(raw[20:24], "big")
        self.size = np.frombuffer(raw[30:42], ">f4").astype(np.float32)
        turn = np.frombuffer(raw[42:78], ">f4").reshape(3, 3).T.astype(float) * self.size
        centre = np.frombuffer(raw[78:90], ">f4").astype(float)
        self.ras = np.eye(4)
        self.ras[:3, :3], self.ras[:3, 3] = turn, centre - turn @ (np.array(shape[:3]) / 2)
        kind = np.dtype(given.KINDS[self.kind])
        end = 284 + int(np.prod(shape)) * kind.itemsize
        self.data = np.frombuffer(raw[284:end], kind).reshape(shape, order="F")
        self.scan = np.frombuffer(raw[end : end + 16], ">f4")
        self.table = self.colours(raw[end + 20 :])

    @staticmethod
    def colours(raw: bytes) -> tuple[int, dict] | None:
        if not raw:
            return None

        def ints(at: int, n: int) -> tuple[int, ...]:
            return struct.unpack_from(f">{n}i", raw, at)

        _, _, count, length = ints(0, 4)
        at = 16 + length
        n, at, entries = ints(at, 1)[0], at + 4, {}
        for _ in range(n):
            k, length = ints(at, 2)
            name = raw[at + 8 : at + 8 + length - 1].decode()
            at += 8 + length
            r, g, b, t = ints(at, 4)
            entries[k] = (name, r, g, b, 255 - t)
            at += 16
        return count, entries


def read(r, d: Path, name: str, quiet: bool = False) -> Volume | None:
    if (d / name).is_file():
        return Volume(d / name)
    full = f"{r.D}/{name}" if not name.startswith(r.D) else name
    r.err.append(f"error: mghRead({full}, -1): could not open file")
    if not quiet:
        raise r.End(1)
    return None


def write(r, name: str, data: np.ndarray, kind: int) -> bool:
    if name.startswith("none/"):
        r.err.append(f"error: mghWrite({name}, -1): could not open file")
        return False
    data = data[..., 0] if data.ndim == 4 and data.shape[3] == 1 else data
    shown = {0: "uint8", 1: ">i4", 3: ">f4", 4: ">i2", 7: ">c8"}[kind]
    data = data.astype(np.dtype(given.KINDS[kind]))
    r.files[name.removeprefix(r.D + "/")] = [
        compare.volume_line(name, shown, data).split(": ", 1)[1]
    ]
    return True


def mri_diff(r, d: Path) -> None:
    w = r.version_first("mri_diff")
    if not w or w == ["--help"]:
        raise NotImplementedError
    o = dict(
        res=1,
        acq=1,
        pix=1,
        geo=1,
        ori=1,
        prec=1,
        absdiff=1,
        diffabs=0,
        diffpct=0,
        rss=0,
        ssd=0,
        rms=0,
    )
    go = dict(verbose=False, imaginary=False, table=False, end=True, only=False)
    thresh = {"thresh": 0.0, "res-thresh": 0.0, "geo-thresh": 0.0, "count-thresh": 0}
    files: dict[str, str] = {}
    names: list[str | None] = [None, None]
    seg = None
    k = 0

    def stop(*lines: str) -> None:
        r.err += lines
        raise r.End(255)

    while k < len(w):
        word = w[k]
        k += 1
        f = word.lower()
        need = {"--merge-edits": 4, "--segdiff": 2}.get(f, 1 if f in ("--v1", "--v2", "--log", "--diff-file", "--diff", "--avg-diff", "--diff_label_suspicious", "--rgb-thresh") or f[2:] in thresh else 0)  # fmt: skip
        if len(w) - k < need:
            n = 1 if f == "--segdiff" else need
            stop(f"ERROR: {word} flag needs {n} argument{'s' if n > 1 else ''}")
        v = w[k : k + need]
        k += need
        if f == "--merge-edits":
            new, old, edited = (read(r, d, x) for x in v[:3])
            changed = edited.data != old.data
            r.say(f"MRIapplyEdits(): copying {int(changed.sum())} from man to new")
            raise r.End(
                0 if write(r, v[3], np.where(changed, edited.data, new.data), new.kind) else 252
            )
        if f == "--segdiff":
            seg, files["seg"] = int(v[0]), v[1]
            o.update(pix=0, geo=0, res=1, acq=1, prec=1, ori=1)
        elif f == "--version":
            r.end(1, "8.2.0")
        elif f in ("--v1", "--v2"):
            names[int(f[-1]) - 1] = v[0]
        elif f in ("--log", "--diff-file"):
            files["log"] = v[0]
        elif f in ("--diff", "--avg-diff", "--diff_label_suspicious"):
            files[f[2:]] = v[0]
            o["pix"] = 1 if f == "--diff" else o["pix"]
        elif f[2:] in thresh and f.startswith("--"):
            thresh[f[2:]] = int(v[0]) if f == "--count-thresh" else float(v[0])
            o["res"] = 1 if f in ("--res-thresh", "--geo-thresh") else o["res"]
        elif f.startswith("--notallow-") and f[11:] in (*o, "type"):
            if f[11:] != "type":
                o[f[11:]] = 0
        elif f in ("--no-absdiff", "--absdiff"):
            o["absdiff"] = int(f == "--absdiff")
        elif f in ("--diffabs", "--diffpct", "--rss", "--ssd", "--rms"):
            o[f[2:]] = 1
            o["pix"] = 1 if f == "--rms" else o["pix"]
        elif f == "--count":
            o["pix"] = 1
        elif f == "--qa":
            o.update(pix=0, geo=0)
        elif f in ("--pix-only", "--pixonly", "--po"):
            o.update(pix=1, res=0, acq=0, geo=0, prec=0, ori=0)
        elif f in ("--no-exit-on-diff", "--no-exit-on-error"):
            go["end"] = False
        elif f in ("--checkopts", "--nocheckopts"):
            go["only"] = f == "--checkopts"
        elif f in ("--verbose", "--diff-imag", "--diff-ctab"):
            go[{"--verbose": "verbose", "--diff-imag": "imaginary", "--diff-ctab": "table"}[f]] = (
                True
            )
        elif None in names:
            names[names.index(None)] = word
        else:
            stop(
                f"ERROR: Option {word} unknown",
                *([f"       Did you really mean -{word} ?"] if re.match("-[^-]", word) else []),
            )
    for n in (0, 1):
        if names[n] is None:
            r.end(1, f"ERROR: need to spec volume {n + 1}")
    if go["only"]:
        raise r.End(0)
    r.say("mri_diff " + " ".join(w) + " ")
    log = files.get("log")
    if log:
        r.given.pop(log, None)
        r.gone = log
    if names[0].endswith((".m3z", ".m3d")):
        r.end(1, f"Input files {names[0]} and {names[1]} are different types")
    a, b = (read(r, d, n) for n in names)
    state = {"status": 0}

    def differ(status: int, own: list[str], stays: bool = False) -> None:
        if log:
            if log.startswith("none/"):
                r.end(1, f"ERROR: could not open {log}")
            head = [
                "",
                "8.2.0",
                "mri_diff",
                f"FREESURFER_HOME {r.FS}",
                f"cwd       {r.D}",
                "cmdline   mri_diff " + " ".join(w) + " ",
            ]
            head += [
                "timestamp <timestamp>",
                "sysname   <sysname>",
                "hostname  <hostname>",
                "machine   <machine>",
                "user      <user>",
            ]
            head += [f"v1        {names[0]}", f"v2        {names[1]}"]
            head += [
                f"{n:10}{thresh[t]:f}"
                for n, t in (
                    ("pixthresh", "thresh"),
                    ("resthresh", "res-thresh"),
                    ("geothresh", "geo-thresh"),
                )
            ]
            head += [f"{'check' + n:10}{o[n]}" for n in ("res", "acq", "pix", "geo", "ori", "prec")]
            head += [
                f"{n:10}{o[n]}" for n in ("absdiff", "diffabs", "diffpct", "rss", "ssd", "rms")
            ]
            r.put(log, *head, f"logfile   {log}", *own)
        if stays:
            return
        state["status"] = status
        if go["end"]:
            raise r.End(status)

    x, y = a.data, b.data
    if x.shape != y.shape:
        lines = ["v1dim " + " ".join(map(str, x.shape)), "v2dim " + " ".join(map(str, y.shape))]
        r.say("Volumes differ in dimension", *lines)
        go["end"] = True
        differ(101, [*lines, "Volumes differ in dimension"])
    if o["res"] and (np.abs(a.size - b.size) > thresh["res-thresh"]).any():
        t = lambda v: " ".join(f"{q:f}" for q in v)  # noqa: E731
        lines = [f"v1res {t(a.size)}", f"v2res {t(b.size)}"]
        r.say("Volumes differ in resolution", *lines, f"diff {t(a.size - b.size)}")
        differ(102, [*lines, "Volumes differ in resolution"])
    if o["acq"] and (a.scan != b.scan).any():
        lines = [
            f"v{n}acq fa={v.scan[1]:f} tr={v.scan[0]:f} te={v.scan[2]:f} ti={v.scan[3]:f}"
            for n, v in ((1, a), (2, b))
        ]
        r.say("Volumes differ in acquisition parameters", *lines)
        differ(103, [*lines, "Volumes differ in acquisition parameters"])
    if o["geo"]:
        rows = lambda m: ["  ".join(f"{q: .5f}" for q in line) + ";" for line in m]  # noqa: E731
        for i in range(4):
            for j in range(4):
                gap = abs(float(a.ras[i, j]) - float(b.ras[i, j]))
                if gap > thresh["geo-thresh"]:
                    r.say(
                        f"Volumes differ in geometry row={i + 1} col={j + 1} diff={gap:f} ({gap:g})"
                    )
                    differ(104, ["v1 vox2ras ----------", *rows(a.ras), "v2 vox2ras ---------", *rows(b.ras), f"Volumes differ in geometry vox2ras r={i + 1} c={j + 1} {gap:f}"])  # fmt: skip
    if o["prec"] and a.kind != b.kind:
        line = f"Volumes differ in precision {a.kind} {b.kind}"
        r.say(line)
        differ(105, [line])
    if o["pix"]:
        if a.kind == 7 and go["imaginary"]:
            r.say("Compare imaginary units ...")
        part = (lambda v: v.imag) if a.kind == 7 and go["imaginary"] else (lambda v: v.real)
        x, y = (part(v).astype(np.float64) for v in (x, y))
        gap = x - y
        over = np.abs(gap) > thresh["thresh"]
        if go["verbose"]:
            for n, at in enumerate(np.argwhere(over)):
                at = tuple(at)
                r.say(
                    f"diff {n + 1:6d} {gap[at]:12.8f} at {' '.join(map(str, at))}  {x[at]:g} {y[at]:g}"
                )
        m = gap
        if o["absdiff"]:
            m = np.abs(gap)
        if o["diffabs"]:
            m = np.abs(np.abs(x) - np.abs(y))
        if o["diffpct"]:
            with np.errstate(all="ignore"):
                m = 100 * gap / ((x + y) / 2)
        roots = np.sqrt((gap**2).sum(axis=3, keepdims=True))
        most, at = abs(gap[0, 0, 0, 0]), (0, 0, 0, 0)
        for i in np.ndindex(m.shape):  # (reproduce: FS-2098)
            if most < m[i]:
                most, at = m[i], i
        place = " ".join(map(str, at))
        if o["ssd"]:
            r.say(f"{(gap**2).sum():f} sum of squared differences")
        if o["rms"]:
            r.say(
                f"{math.sqrt((gap**2).sum() / ((x != 0) & (y != 0)).sum()):f} root mean squared differences"
            )
        r.say(f"diffcount {over.sum()}")
        if "diff" in files:
            write(r, files["diff"], roots if o["rss"] else m, 3)
        if "diff_label_suspicious" in files:
            write(r, files["diff_label_suspicious"], np.where(m == 0, x, 999), 3)
        if "avg-diff" in files:
            r.put(files["avg-diff"], f"{(roots if o['rss'] else m).mean():f}")
        if most > thresh["thresh"]:
            line = f"maxdiff {most:12.8f} at {place}"
            r.say("Volumes differ in pixel data", line)
            above = over.sum() > thresh["count-thresh"]
            differ(
                106,
                [line, "Volumes differ in pixel value", f"diffcount {over.sum()}"],
                stays=not above,
            )
            if not above:
                r.say(f"But diff count does not exceed diff count thresh {thresh['count-thresh']}")
    if seg is not None and seg >= -1:
        p, q = a.data.astype(int), b.data.astype(int)
        r.say("", f"Computing difference for {'all labels' if seg == -1 else f'label {seg}'} ...")
        if seg == -1:
            write(r, files["seg"], np.where(p != q, p, 0), 1)
            r.say("", "Diff:", f"{(p == q).sum()}  identical", f"{(p != q).sum()}  different")
        else:
            one, two = p == seg, q == seg
            write(r, files["seg"], np.where(one & two, 3, np.where(one, 1, np.where(two, 2, 0))), 1)
            n1, n2 = int(one.sum()), int(two.sum())
            r.say(
                "",
                f"Diff on label {seg}",
                f"{(one & two).sum()}  identical",
                f"{(one & ~two).sum()}  only in first",
            )
            r.say(
                f"{(two & ~one).sum()}  only in second",
                f"{n2} - {n1} = {n2 - n1} difference (second-first)",
            )
    if o["ori"]:
        letters = [orientation(v.ras) for v in (a, b)]
        if letters[0] != letters[1]:
            line = f"Volumes differ in orientation {letters[0]} {letters[1]}"
            r.say(line)
            differ(107, [line])
    if go["table"]:
        r.say("", "Diff embedded colortables ...")
        n = 0
        if a.table is None or b.table is None:
            r.say("[INFO] No colortables to diff")
        else:
            (na, ea), (nb, eb) = a.table, b.table
            if na != nb:
                r.say(
                    f"[WARN] colortab number of entries ({na} and {nb}) do not match. First {min(na, nb)} entries will be compared."
                )
            for i in range(min(na, nb)):
                p, q = ea.get(i), eb.get(i)
                if p == q:
                    continue
                n += 1
                if not go["verbose"]:
                    continue
                start = f"[INFO] differ at entry {i:5d}, "
                if p is None or q is None:
                    r.say(start + f"colortable #{1 if p is None else 2} has no entry")
                elif p[0] != q[0]:
                    r.say(start + f"label name ({p[0]}) vs ({q[0]})")
                else:
                    r.say(
                        start + f"RGBi ({', '.join(map(str, p[1:]))})",
                        " " * 35 + f"({', '.join(map(str, q[1:]))})",
                    )
        r.say(
            f"****** Found {n} differences between color tables"
            if n
            else "****** No difference found!"
        )
        state["status"] = 202 if n else state["status"]
    raise r.End(state["status"])


def orientation(ras: np.ndarray) -> str:
    """The three letters: for each axis of the volume the direction it runs in most."""
    axes = [int(np.abs(ras[:3, j]).argmax()) for j in range(3)]
    return "".join(("RL", "AP", "SI")[i][int(ras[i, j] < 0)] for j, i in enumerate(axes))


def compile_edits(r, d: Path) -> None:
    w = list(r.words)
    folder = r.call.env.get("SUBJECTS_DIR", r.D)
    while w and w[0].startswith("-"):
        f = w.pop(0)
        if f.lower() == "-sdir":
            folder = w.pop(0)
            r.say(f"using {folder} as SUBJECTS_DIR")
        elif f[1:2] in "uU?":
            raise NotImplementedError
        else:
            r.err.append(f"unknown option {f}")
            raise r.End(1)
    if not w:
        raise NotImplementedError
    if folder is None:
        r.err.append(
            "error: mri_compile_edits: SUBJECTS_DIR must be defined in the env or on cmdline with -sdir"
        )
        raise r.End(252)
    subject, out = w[0], w[1] if len(w) > 1 else "edits.mgz"
    r.say(f"Compiling volume edits for subject {subject}...")
    here, kinds, total, first = f"{subject}/mri", None, 0, None
    for name, off, on, auto in (("brain", 3, 4, None), ("wm", 1, 2, None), ("brainmask", 5, 5, "brainmask.auto"), ("brain.finalsurfs", 6, 7, None), ("aseg", 8, 8, "aseg.auto")):  # fmt: skip
        v = read(r, d, f"{r.D}/{here}/{name}.mgz".removeprefix(r.D + "/"), quiet=True)
        if v is None:
            continue
        if kinds is None:
            kinds, first = np.zeros(v.data.shape), v
        elif v.data.shape != kinds.shape and (auto is None):
            axis = next(k for k in (1, 0, 2) if v.data.shape[k] != kinds.shape[k])
            word = ("width", "height", "depth")[axis]
            r.err += [
                f"error: ERROR: mri_compile_edits-MRIcheckVolDims: volume1 {word}={v.data.shape[axis]} != volume2 {word}={kinds.shape[axis]}.",
                "",
            ]
            raise r.End(252)
        if auto:
            other = read(r, d, f"{here}/{auto}.mgz", quiet=True)
            if other is None:
                continue
            found = v.data != other.data
            kinds[found] = off
            n = int(found.sum())
            total += n
            if n:
                r.say(f"Found {n} edits in {name}.mgz")
            continue
        for value, kind, word in ((1, off, "OFF"), (255, on, "ON")):
            found = v.data == value
            kinds[found] = kind
            n = int(found.sum())
            total += n
            if n:
                r.say(f"Found {n} {word} edits in {name}.mgz")
    if kinds is not None:
        r.err.append("mri_compile_edi supposed to be reproducible but seed not set")
    if not total:
        r.end(0, "0 mri_compile_edits_found")
    r.say(f"{total} mri_compile_edits_found, saving results to {out}")
    write(r, out, kinds, first.kind)
    table = [("Unknown", 0, 0, 0), ("wm-OFF", 0, 0, 255), ("wm-ON", 255, 0, 0), ("brain-OFF", 0, 255, 255), ("brain-ON", 255, 255, 0), ("brainmask-CHANGED", 0, 64, 255), ("brain.finalsurf-OFF", 0, 128, 255), ("brain.finalsurfs-ON", 255, 128, 0), ("aseg-CHANGED", 255, 255, 128)]  # fmt: skip
    lines = [
        f"{k:3d}  {n:<30s}  {a:3d} {b:3d} {c:3d}  {0:3d}" for k, (n, a, b, c) in enumerate(table)
    ]
    at = f"{folder}/{here}/mri_compile_edits_LUT"
    r.say(f"Colortable saved to {at} :", *lines)
    r.put(at, *lines)
    r.end(
        0, "Edits can be viewed with command:", f"tkmedit {subject} T1.mgz -segmentation {out} {at}"
    )


def fuse(r, d: Path) -> None:
    w = list(r.words)
    if not w:
        raise NotImplementedError

    def bad(line: str) -> None:
        r.err.append(f"error: ERROR: {line}")
        raise r.End(252)

    if len(w) < 2 or w[-1].startswith("-") or w[-2].startswith("-"):
        bad("positional arguments not specified")
    into, out = w[-2:]
    r.say(f"Input volume: {into}", f"Output aseg: {out}")
    w = w[:-2]
    lists: dict[str, list[str]] = {"a": [], "c": [], "n": [], "t": []}
    names = {
        "--aseg": "a",
        "-a": "a",
        "--nocc": "c",
        "-c": "c",
        "--norm": "n",
        "-n": "n",
        "--trx": "t",
        "-t": "t",
    }
    sigma = 3.0
    while w:
        f = w.pop(0)
        if f in names:
            while w and not w[0].startswith("-"):
                lists[names[f]].append(w.pop(0))
        elif f in ("-s", "--sigma"):
            if not w or w[0].startswith("-"):
                bad("no cross-time sigma specified")
            sigma = float(w.pop(0))
        else:
            bad(f"unknown argument {f}")
    n = len(lists["a"])
    if not n:
        bad("no asegs specified")
    if len(lists["n"]) != n:
        bad("number of asegs and norm volumes do not match")
    if len(lists["c"]) != n:
        bad("number of asegs and no-CC-label asegs do not match")
    if lists["t"] and len(lists["t"]) != n:
        bad("number of asegs and transforms do not match")
    if not lists["t"]:
        r.say("No transforms: assuming images are in same space")
    v = read(r, d, into)
    points = []
    for k in range(n):
        r.say(f"Loading data for TP {k + 1}")
        points.append([read(r, d, lists[x][k]).data[..., 0] for x in "acn"])
        if lists["t"]:
            if lists["t"][k] != "identity.nofile":
                raise NotImplementedError
            r.say(f"Passing on identity.nofile for TP {k + 1}")
    r.say("Fusing...", f"Smoothing temporal bias field with sigma = {sigma:2.1f}")
    x = v.data[..., 0].astype(np.float64)
    count = 0
    votes = np.zeros((256, *x.shape))
    for labels, plain, seen in points:
        labels, plain = labels.astype(int), plain.astype(int)
        swap = (labels >= 251) & np.isin(plain, (2, 41))
        count += int(swap.sum())
        labels = np.where(swap, plain, labels)
        gap = seen - x
        p = (
            np.where(np.abs(gap) < 1e-7, 1.0, 0.0)
            if abs(sigma) < 1e-7
            else np.exp(-0.5 / (sigma * sigma) * gap * gap)
        )
        for i in np.ndindex(x.shape):
            votes[(labels[i], *i)] += p[i]
    best = np.where(votes.max(axis=0) > 0, votes.argmax(axis=0), 0)
    for i in np.ndindex(x.shape):
        if best[i] < 251:
            continue
        near = np.array([best[tuple(np.clip(np.add(i, s), 0, np.array(x.shape) - 1))] for s in np.ndindex(3, 3, 3) if s != (1, 1, 1) for s in [np.subtract(s, 1)]])  # fmt: skip
        left, right = (near == 2).sum(), (near == 41).sum()
        if left > right or right > 0:
            best[i] = 2 if left > right else 41
            count += 1
        else:
            r.say(
                "ERROR: could not determine a label for relabeling",
                f"CC label ({best[i]}) at xyz {i[0]} {i[1]} {i[2]}",
            )
    r.say(f"Relabeled {count} CC labels", f"Writing fused segmentation to {out}")
    write(r, out, best, v.kind)
    r.end(
        0,
        "Fusing took <time>",
        "#VMPC# mri_fuse_segmentations VmPeak  <n>",
        "mri_fuse_segmentations done",
    )


def with_files(program):
    """The model with its call's folder laid out (the volumes are read from there)."""

    def run(r) -> None:
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent) as t:
            r.call.lay(Path(t))
            program(r, Path(t))

    return run


MODELS = {
    "mri_diff": with_files(mri_diff),
    "mri_compile_edits": with_files(compile_edits),
    "mri_fuse_segmentations": with_files(fuse),
}
