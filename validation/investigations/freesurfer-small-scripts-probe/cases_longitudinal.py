# SPDX-License-Identifier: Apache-2.0
"""The calls of the longitudinal stream's small programs and two of the classic one's (open probe, as ``cases.py``): made
volumes of a few voxels, transforms and control points; the behaviour is ``specs/freesurfer-longitudinal.md``'s and
``specs/freesurfer-classic-small.md``'s."""

from __future__ import annotations

import gzip
import struct
from pathlib import Path

import numpy as np
from cases import Call

#: Volume types of the MGH format.
KINDS = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2", 7: ">c8"}
AFFINE = np.array([[-1.0, 0, 0, 2], [0, 0, 1, -3], [0, -1, 0, 2.5], [0, 0, 0, 1]])


def colours(entries: dict[int, tuple[str, int, int, int, int]], count: int) -> bytes:
    """A colour table as a volume's tag: name, red, green, blue and what is left of the opacity by number."""
    name = b"made\0"
    out = struct.pack(">iiii", 1, -2, count, len(name)) + name + struct.pack(">i", len(entries))
    for k, (text, *rgbt) in entries.items():
        t = text.encode() + b"\0"
        out += struct.pack(">ii", k, len(t)) + t + struct.pack(">4i", *rgbt)
    return out


def mgz(
    at: Path, data, kind=0, size=(1, 1, 1), affine=AFFINE, scan=(2300.0, 0.1, 3.0, 900.0), tags=b""
) -> None:
    """A volume's file: ``scan`` the repetition time, the flip angle, the echo and the inversion time."""
    data = np.asarray(data)
    data = data[..., None] if data.ndim == 3 else data
    n = np.array(data.shape[:3])
    centre = affine[:3, :3] * np.array(size) @ (n / 2) + affine[:3, 3]
    head = struct.pack(">7ih", 1, *data.shape, kind, 0, 1)
    head += (
        struct.pack(">3f", *size)
        + struct.pack(">9f", *affine[:3, :3].T.ravel())
        + struct.pack(">3f", *centre)
    )
    raw = head.ljust(284, b"\0") + data.astype(KINDS[kind]).tobytes("F")
    at.parent.mkdir(parents=True, exist_ok=True)
    with gzip.GzipFile(at, "wb", mtime=0) as f:
        f.write(raw + struct.pack(">5f", *scan, 256.0) + tags)


BASE = (np.arange(4 * 5 * 6).reshape(4, 5, 6) * 11 % 97).astype(float)
TABLE_A = {
    0: ("Unknown", 0, 0, 0, 0),
    2: ("Left-White", 245, 245, 245, 0),
    5: ("Vent", 196, 58, 250, 0),
}
TABLE_B = {0: ("Unknown", 0, 0, 0, 0), 2: ("Left-Other", 245, 245, 245, 0), 4: ("New", 1, 2, 3, 0), 5: ("Vent", 196, 58, 250, 9)}  # fmt: skip


def pairs(d: Path) -> None:
    """``a.mgz`` and volumes that differ from it in one thing each."""
    b = BASE.copy()
    b[1, 2, 3] += 5
    b[3, 0, 0] -= 7
    b[3, 4, 5] = 0
    moved, turned = AFFINE.copy(), AFFINE[:, [2, 1, 0, 3]].copy()
    moved[1, 3] += 0.25
    turned[:3, 3] = AFFINE[:3, 3]
    mgz(d / "a.mgz", BASE)
    mgz(d / "b.mgz", b)
    mgz(d / "copy.mgz", BASE)
    mgz(d / "short.mgz", BASE[:, :, :5])
    mgz(d / "frames.mgz", np.stack([BASE, b, BASE + 1], axis=-1))
    mgz(d / "frames2.mgz", np.stack([BASE, BASE, b], axis=-1))
    mgz(d / "size.mgz", BASE, size=(1, 1.5, 1))
    mgz(d / "scan.mgz", BASE, scan=(2300.0, 0.2, 3.0, 900.0))
    mgz(d / "moved.mgz", BASE, affine=moved)
    mgz(d / "turned.mgz", BASE, affine=turned)
    mgz(d / "short-type.mgz", BASE, 4)
    mgz(d / "float.mgz", BASE + 0.25, 3)
    mgz(d / "float2.mgz", BASE - np.where(BASE > 50, 0.5, 1.25), 3)
    mgz(d / "smaller.mgz", np.maximum(BASE - 9, 0), 3)
    mgz(d / "all.mgz", b, 4, size=(2, 1, 1), scan=(1.0, 0.0, 0.0, 0.0), affine=turned)
    mgz(d / "complex.mgz", BASE + 1j * b, 7)
    mgz(d / "complex2.mgz", BASE + 1j * BASE, 7)
    mgz(d / "seg.mgz", np.where(BASE > 60, 17, np.where(BASE > 30, 2, 0)))
    mgz(d / "seg2.mgz", np.where(b > 55, 17, np.where(b > 30, 2, 0)))
    mgz(d / "table.mgz", BASE, tags=colours(TABLE_A, 6))
    mgz(d / "table2.mgz", BASE, tags=colours(TABLE_B, 6))
    mgz(d / "table3.mgz", BASE, tags=colours({0: TABLE_A[0], 2: TABLE_A[2]}, 3))


def P(name: str, *words: str, files=None) -> Call:
    return Call(name, words, files or {}, more=pairs)


def geometry(
    size=(8, 10, 12), voxel=(1.0, 1.0, 1.0), centre=(0.0, 0.0, 0.0), name="norm.mgz"
) -> bytes:
    """A volume's geometry as a morph's file holds it."""
    axes = (-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0)
    return struct.pack(">4i15f", 1, *size, *voxel, *axes, *centre) + name.encode().ljust(512, b"\0")


def morph(at: Path, change=None, **k) -> None:
    """A morph of 4 x 5 x 6 nodes, 2 voxels apart (``specs/freesurfer-mri-ca-register.md`` §3.5); ``change`` alters
    the nodes' table: original place, place, own numbers, label."""
    n = k.get("grid", (4, 5, 6))
    own = np.stack(np.meshgrid(*map(np.arange, n), indexing="ij"), -1).reshape(-1, 3)
    first, now = own * 2.0, own * 2.0 + (own[:, [1, 2, 0]] % 3) * 0.25
    label = own.sum(1) % 4 * 10
    nodes = [first, now, own, label]
    if change:
        change(nodes)
    out = struct.pack(">f4if", 1.0, *n, k.get("spacing", 2), k.get("exp_k", 20.0))
    for f, p, i in zip(*nodes[:3], strict=True):
        out += struct.pack(">6f3i", *f, *p, *i)
    out += (
        struct.pack(">i", 10)
        + k.get("image", geometry())
        + k.get("atlas", geometry(name="atlas.gca"))
    )
    out += struct.pack(">3i", 11, k.get("kind", 2), 12) + np.asarray(nodes[3], ">i4").tobytes()
    if (m := k.get("affine")) is not None:
        text = "Matrix " + " ".join(f"{v:10f}" for v in np.asarray(m, float).ravel())
        out += struct.pack(">iiii", 31, 0, 0, 1600) + text.encode().ljust(1600, b"\0")
    at.write_bytes(gzip.compress(out, mtime=0) if at.suffix == ".m3z" else out)


def morphs(d: Path) -> None:
    """``a.m3z`` and morphs that differ from it in one thing each."""

    def places(nodes: list) -> None:
        nodes[1][[7, 30]] += [[0.5, 0, -0.125], [0, 0.0625, 0]]

    def begins(nodes: list) -> None:
        nodes[0][11, 2] += 1

    def numbers(nodes: list) -> None:
        nodes[2][5] = (3, 3, 3)

    def labels(nodes: list) -> None:
        nodes[3][[2, 3, 50]] = 77

    def all_of_them(nodes: list) -> None:
        for f in (places, begins, numbers, labels):
            f(nodes)

    turned = np.eye(4)
    turned[0, 1], turned[2, 3] = 0.25, -3
    morph(d / "a.m3z")
    morph(d / "copy.m3z")
    morph(d / "plain.m3d")
    morph(d / "places.m3z", places)
    morph(d / "begins.m3z", begins)
    morph(d / "numbers.m3z", numbers)
    morph(d / "labels.m3z", labels)
    morph(d / "all.m3z", all_of_them, kind=1, spacing=3, exp_k=5.0, image=geometry(centre=(1, 2, 3)), atlas=geometry((9, 9, 9), name="other.gca"))  # fmt: skip
    morph(d / "smaller.m3z", grid=(3, 5, 4))
    morph(d / "kind.m3z", kind=1)
    morph(d / "image.m3z", image=geometry(voxel=(1.0, 1.0, 1.5)))
    morph(d / "names.m3z", image=geometry(name="nu.mgz"))
    morph(d / "affine.m3z", affine=np.eye(4))
    morph(d / "affine2.m3z", affine=turned)
    (d / "cut.m3z").write_bytes(b"nothing")
    mgz(d / "a.mgz", BASE)


def M(name: str, *words: str) -> Call:
    return Call(name, words, {}, more=morphs)


DIFF = [
    Call("none", []),
    Call("help", ["--help"]),
    Call("version-later", ["a", "--version"]),
    Call("version-capitals", ["a", "--Version"]),
    Call("one", ["a.mgz"]),
    Call("v2-only", ["--v2", "a.mgz"]),
    Call("three", ["a", "b", "c"]),
    Call("three-one-dash", ["a", "b", "-c"]),
    *(Call(f"{w}-last", [f"--{w}"]) for w in ("v1", "thresh", "diff", "log")),
    Call("segdiff-one", ["--segdiff", "2"]),
    Call("merge-three", ["--merge-edits", "a", "b", "c"]),
    Call("checkopts", ["a", "b", "--checkopts"]),
    P("missing", "a.mgz", "x.mgz"),
    P("missing-first", "x.mgz", "a.mgz"),
    P("morph-and-volume", "x.m3z", "a.mgz"),
    P("same", "a.mgz", "copy.mgz"),
    P("same-log", "a.mgz", "copy.mgz", "--log", "l.txt", files={"l.txt": "old\n"}),
    P("dimension", "a.mgz", "short.mgz", "--log", "l.txt", "--no-exit-on-diff"),
    P("frames", "a.mgz", "frames.mgz"),
    P("resolution", "a.mgz", "size.mgz", "--log", "l.txt"),
    P("resolution-thresh", "a.mgz", "size.mgz", "--res-thresh", "0.6", "--notallow-geo"),
    P("acquisition", "a.mgz", "scan.mgz", "--log", "l.txt"),
    P("geometry", "a.mgz", "moved.mgz", "--log", "l.txt"),
    P("geometry-thresh", "a.mgz", "moved.mgz", "--geo-thresh", "0.3"),
    P("geometry-all", "a.mgz", "turned.mgz", "--no-exit-on-diff", "--log", "l.txt"),
    P("precision", "a.mgz", "short-type.mgz", "--log", "l.txt"),
    P("orientation", "a.mgz", "turned.mgz", "--notallow-geo", "--log", "l.txt"),
    P("values", "a.mgz", "b.mgz", "--log", "l.txt"),
    P("values-verbose", "a.mgz", "b.mgz", "--verbose", "--ssd", "--rms", "--count"),
    P("values-thresh", "a.mgz", "b.mgz", "--thresh", "6"),
    P("values-thresh-above", "a.mgz", "b.mgz", "--thresh", "1000"),
    P("values-count-thresh", "a.mgz", "b.mgz", "--count-thresh", "3", "--log", "l.txt"),
    P("values-count-thresh-below", "a.mgz", "b.mgz", "--count-thresh", "2"),
    P("no-absdiff", "a.mgz", "b.mgz", "--no-absdiff", "--diff", "d.mgz", "--avg-diff", "m.txt"),
    P("signed-smaller", "smaller.mgz", "a.mgz", "--no-absdiff", "--notallow-prec"),
    P("diffabs", "float.mgz", "float2.mgz", "--diffabs", "--diff", "d.mgz", "--diff_label_suspicious", "s.mgz"),
    P("diffpct", "float.mgz", "float2.mgz", "--diffpct", "--diff", "d.mgz"),
    P("rss", "frames.mgz", "frames2.mgz", "--rss", "--diff", "d.mgz", "--avg-diff", "m.txt", "--diff_label_suspicious", "s.mgz"),
    P("frames-diff", "frames.mgz", "frames2.mgz", "--diff", "d.mgz", "--avg-diff", "m.txt", "--ssd", "--rms"),
    P("complex-real", "complex.mgz", "complex2.mgz"),
    P("complex-imaginary-units", "complex.mgz", "complex2.mgz", "--diff-imag", "--diff", "d.mgz"),
    P("pix-only", "a.mgz", "all.mgz", "--pix-only"),
    P("notallow-pix", "a.mgz", "b.mgz", "--notallow-pix"),
    P("qa", "a.mgz", "b.mgz", "--qa"),
    P("everything", "a.mgz", "all.mgz", "--no-exit-on-diff", "--log", "l.txt", "--diff-ctab"),
    P("everything-no-error", "a.mgz", "all.mgz", "--no-exit-on-error", "--thresh", "2.5", "--res-thresh", "0.1", "--geo-thresh", "0.001", "--log", "l.txt", "--ssd", "--rms", "--diffpct"),
    P("notallow-all", "a.mgz", "all.mgz", "--notallow-res", "--notallow-acq", "--notallow-geo", "--notallow-prec", "--notallow-pix", "--notallow-ori", "--notallow-type"),
    P("log-cannot", "a.mgz", "b.mgz", "--log", "none/l.txt"),
    P("diff-cannot", "a.mgz", "b.mgz", "--diff", "none/d.mgz"),
    P("segdiff", "seg.mgz", "seg2.mgz", "--segdiff", "17", "o.mgz"),
    P("segdiff-all", "seg.mgz", "seg2.mgz", "--segdiff", "-1", "o.mgz"),
    P("segdiff-off", "seg.mgz", "seg2.mgz", "--segdiff", "-2", "o.mgz"),
    P("table-none", "a.mgz", "table.mgz", "--diff-ctab"),
    P("table-same", "table.mgz", "table.mgz", "--diff-ctab"),
    P("table-differ", "table.mgz", "table2.mgz", "--diff-ctab", "--verbose"),
    P("table-shorter", "table.mgz", "table3.mgz", "--diff-ctab", "--verbose"),
    P("merge-edits", "--merge-edits", "a.mgz", "copy.mgz", "b.mgz", "m.mgz"),
    P("merge-edits-new", "--merge-edits", "b.mgz", "a.mgz", "seg.mgz", "m.mgz"),
    P("merge-edits-cannot", "--merge-edits", "a.mgz", "copy.mgz", "b.mgz", "none/m.mgz"),
    M("morphs-same", "a.m3z", "copy.m3z"),
    M("morphs-plain", "a.m3z", "plain.m3d", "--verbose"),
    M("morphs-places", "a.m3z", "places.m3z"),
    M("morphs-places-verbose", "a.m3z", "places.m3z", "--verbose"),
    M("morphs-places-thresh", "a.m3z", "places.m3z", "--thresh", "0.1", "--verbose"),
    M("morphs-places-log", "a.m3z", "places.m3z", "--log", "l.txt", "--no-exit-on-diff"),
    M("morphs-begins", "a.m3z", "begins.m3z", "--verbose"),
    M("morphs-numbers", "a.m3z", "numbers.m3z", "--verbose"),
    M("morphs-labels", "a.m3z", "labels.m3z", "--verbose"),
    M("morphs-all", "a.m3z", "all.m3z", "--verbose"),
    M("morphs-all-short", "a.m3z", "all.m3z"),
    M("morphs-smaller", "a.m3z", "smaller.m3z"),
    M("morphs-kind", "a.m3z", "kind.m3z"),
    M("morphs-image", "a.m3z", "image.m3z"),
    M("morphs-names", "a.m3z", "names.m3z"),
    M("morphs-affine-one", "a.m3z", "affine.m3z"),
    M("morphs-affine-one-first", "affine.m3z", "a.m3z"),
    M("morphs-affine-same", "affine.m3z", "affine.m3z"),
    M("morphs-affine", "affine.m3z", "affine2.m3z"),
    M("morphs-affine-thresh", "affine.m3z", "affine2.m3z", "--geo-thresh", "1"),
    M("morphs-volume-second", "a.m3z", "a.mgz"),
    M("morphs-volume-first", "a.mgz", "a.m3z"),
    M("morphs-missing", "a.m3z", "x.m3z"),
    M("morphs-cut", "a.m3z", "cut.m3z"),
]  # fmt: skip


def subject(d: Path) -> None:
    """A subject with edits of every kind."""
    m = d / "bert/mri"
    brain, wm, mask, final, aseg = (BASE.copy() for _ in range(5))
    brain[0, 0, 0], brain[0, 0, 1], brain[1, 1, 1] = 1, 255, 1
    wm[0, 0, 0], wm[2, 2, 2] = 255, 1
    mask[3, 3, 3] += 1
    final[0, 1, 0], final[0, 1, 1] = 1, 255
    aseg[0, 0, 1], aseg[2, 2, 3] = 7, 8
    for v in (brain, wm, final):
        v[(v == 1) & (v == BASE)] = 2
    mgz(m / "brain.mgz", brain)
    mgz(m / "wm.mgz", wm)
    mgz(m / "brainmask.mgz", mask)
    mgz(m / "brainmask.auto.mgz", BASE)
    mgz(m / "brain.finalsurfs.mgz", final)
    mgz(m / "aseg.mgz", aseg)
    mgz(m / "aseg.auto.mgz", BASE)


def some(*without: str):
    def make(d: Path) -> None:
        subject(d)
        for name in without:
            (d / f"bert/mri/{name}.mgz").unlink()

    make.__name__ = "without " + " ".join(without)
    return make


def no_edits(d: Path) -> None:
    mgz(d / "bert/mri/brain.mgz", np.full((3, 3, 3), 7))


def sizes(d: Path) -> None:
    subject(d)
    mgz(d / "bert/mri/wm.mgz", BASE[:, :4])


EDITS = [
    Call("none", []),
    Call("usage", ["-u"]),
    Call("unknown", ["-x", "bert"]),
    Call("no-folder", ["bert"], env={"SUBJECTS_DIR": None}),
    Call("no-subject", ["bert"]),
    Call("good", ["bert", "@DIR@/e.mgz"], more=subject),
    Call("default-name", ["-SDIR", "@DIR@", "bert"], env={"SUBJECTS_DIR": "/none"}, more=subject),
    Call("no-pairs", ["bert", "e.mgz"], more=some("brainmask.auto", "aseg.auto", "wm")),
    Call("only-aseg", ["bert", "e.mgz"], more=some("brain", "wm", "brainmask", "brain.finalsurfs")),
    Call("no-edits", ["bert", "e.mgz"], more=no_edits),
    Call("other-size", ["bert", "e.mgz"], more=sizes),
    Call("cannot-write", ["bert", "none/e.mgz"], more=subject),
]


def fusion(d: Path) -> None:
    """An input and three time points whose segmentations disagree, one of them with a corpus callosum."""
    rng = np.random.default_rng(5)
    shape = (6, 7, 5)
    mgz(d / "in.mgz", rng.integers(60, 120, shape))
    mgz(d / "float.mgz", rng.integers(60, 120, shape) + 0.5, 3)
    mgz(d / "int.mgz", rng.integers(60, 120, shape), 1)
    for k in range(1, 4):
        labels = rng.choice(
            [0, 2, 41, 10, 251, 253, 255], shape, p=[0.1, 0.25, 0.25, 0.1, 0.1, 0.1, 0.1]
        )
        plain = np.where(labels > 250, rng.choice([2, 41, 7], shape, p=[0.4, 0.4, 0.2]), labels)
        mgz(d / f"a{k}.mgz", labels, 1)
        mgz(d / f"c{k}.mgz", plain, 1)
        mgz(d / f"n{k}.mgz", rng.integers(55, 125, shape))
    mgz(d / "cc.mgz", np.full(shape, 251), 1)
    mgz(d / "seven.mgz", np.full(shape, 7), 1)
    mgz(d / "far.mgz", np.full(shape, 255))


def F(name: str, *words: str) -> Call:
    return Call(name, words, more=fusion)


THREE = (
    "-a",
    "a1.mgz",
    "a2.mgz",
    "a3.mgz",
    "-c",
    "c1.mgz",
    "c2.mgz",
    "c3.mgz",
    "-n",
    "n1.mgz",
    "n2.mgz",
    "n3.mgz",
)
FUSE = [
    Call("none", []),
    Call("one", ["x"]),
    Call("option-last", ["in.mgz", "-s"]),
    Call("no-asegs", ["in.mgz", "out.mgz"]),
    Call("norms-differ", ["-a", "x", "y", "-n", "z", "in.mgz", "out.mgz"]),
    Call("plain-differ", ["-a", "x", "-n", "z", "in.mgz", "out.mgz"]),
    Call("transforms-differ", ["-a", "x", "-n", "z", "-c", "w", "-t", "p", "q", "-s", "2", "in.mgz", "out.mgz"]),
    Call("no-sigma", ["-s", "-a", "x", "in.mgz", "out.mgz"]),
    Call("unknown", ["-x", "in.mgz", "out.mgz"]),
    F("three", *THREE, "in.mgz", "out.mgz"),
    F("three-int", "--aseg", "a1.mgz", "--aseg", "a2.mgz", "a3.mgz", "--nocc", "c1.mgz", "c2.mgz", "c3.mgz", "--norm", "n1.mgz", "n2.mgz", "n3.mgz", "--sigma", "8", "int.mgz", "out.mgz"),
    F("three-float", *THREE, "-s", "20", "float.mgz", "out.mgz"),
    F("sigma-0", *THREE, "-s", "0", "in.mgz", "out.mgz"),
    F("identity", *THREE, "-t", "identity.nofile", "identity.nofile", "identity.nofile", "in.mgz", "out.mgz"),
    F("callosum-stays", "-a", "cc.mgz", "-c", "seven.mgz", "-n", "n1.mgz", "int.mgz", "out.mgz"),
    F("far", "-a", "a1.mgz", "-c", "c1.mgz", "-n", "far.mgz", "in.mgz", "out.mgz"),
    F("missing", *THREE[:3], "-c", "c1.mgz", "x.mgz", "-n", "n1.mgz", "n2.mgz", "in.mgz", "out.mgz"),
    F("no-transform", "-a", "a1.mgz", "-c", "c1.mgz", "-n", "n1.mgz", "-t", "x.lta", "in.mgz", "out.mgz"),
    F("cannot-write", "-a", "a1.mgz", "-c", "c1.mgz", "-n", "n1.mgz", "in.mgz", "none/out.mgz"),
]  # fmt: skip


def lta(
    kind: int, rows, source="s.mgz", target="t.mgz", known=(1, 1), name="", scale="0.150000"
) -> str:
    def volume(which: str, file: str, valid: int, shift: float) -> str:
        return (
            f"{which} volume info\nvalid = {valid}  # volume info {'valid' if valid else 'invalid'}\nfilename = {file}\n"
            "volume = 10 12 14\nvoxelsize = 1.5 1.0 2.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\n"
            f"cras   = {shift} 0.0 -2.0\n"
        )

    text = f"type      = {kind}\nnxforms   = 1\nmean      = 1.0 2.0 3.0\nsigma     = 2.0\n1 4 4\n"
    text += "".join(" ".join(map(str, r)) + "\n" for r in [*rows, (0.0, 0.0, 0.0, 1.0)])
    text += volume("src", source, known[0], 1.0) + volume("dst", target, known[1], 3.0)
    return text + (f"subject {name}\n" if name else "") + (f"fscale {scale}\n" if scale else "")


ONE = [(1.1, 0.1, 0.0, 2.0), (-0.1, 0.9, 0.05, -1.0), (0.0, 0.02, 1.0, 0.5)]
TWO = [(0.95, 0.0, 0.1, -3.0), (0.0, 1.05, 0.0, 1.5), (-0.1, 0.0, 1.0, 4.0)]
XFM = "MNI Transform File\n{}\nTransform_Type = Linear;\nLinear_Transform =\n 1.1 0 0 2\n 0 1.2 0.1 -3\n 0 -0.1 0.9 4;\n"
FILES = {
    "one.lta": lta(0, ONE, name="bert"),
    "two.lta": lta(0, TWO, "t.mgz", "u.mgz", name="ernie"),
    "ras.lta": lta(1, TWO, "t.mgz", "u.mgz"),
    "unknown.lta": lta(0, TWO, known=(0, 0), scale=""),
    "tal.xfm": XFM.format("%made\n"),
}


def two_volumes(d: Path) -> None:
    mgz(d / "s.mgz", BASE)
    mgz(d / "u.mgz", BASE, size=(2, 2, 2))


def L(name: str, *words: str, env=None) -> Call:
    return Call(name, words, FILES, env=env or {}, more=two_volumes)


CONCATENATE = [
    Call("none", []),
    Call("help", ["-help"]),
    Call("unknown", ["-x", "a", "b", "c"]),
    L("two-names", "one.lta", "two.lta"),
    L("four-names", "one.lta", "two.lta", "o.lta", "x"),
    L("combine", "one.lta", "two.lta", "o.lta"),
    L("ras", "one.lta", "ras.lta", "o.lta"),
    L("ras-first", "ras.lta", "one.lta", "o.lta"),
    L("out-ras", "-out_type", "1", "one.lta", "two.lta", "o.lta"),
    L("out-register", "-OUT_TYPE", "14", "one.lta", "two.lta", "o.lta"),
    L("inverts", "-invert1", "-invert2", "-invertout", "one.lta", "two.lta", "o.lta"),
    L("invert-unknown", "-invert1", "unknown.lta", "two.lta", "o.lta"),
    L("subject", "-subject", "me", "one.lta", "two.lta", "o.lta"),
    L("identity", "one.lta", "identity.nofile", "o.lta"),
    L("identity-inverse", "-invert1", "one.lta", "identity.nofile", "o.lta"),
    L("identity-xfm", "one.lta", "identity.nofile", "o.xfm"),
    L("identity-first", "identity.nofile", "one.lta", "o.lta"),
    L("xfm-out", "one.lta", "two.lta", "o.XFM"),
    L("talairach", "-tal", "s.mgz", "u.mgz", "one.lta", "tal.xfm", "o.lta"),
    L("talairach-no-volumes", "one.lta", "tal.xfm", "o.lta"),
    L("talairach-inverse", "-invert2", "one.lta", "tal.xfm", "o.lta"),
    L("tal-missing", "-tal", "x.mgz", "u.mgz", "one.lta", "tal.xfm", "o.lta"),
    L("distance", "-rmsdiff", "70", "d.txt", "one.lta", "two.lta"),
    L("distance-no-file", "-rmsdiff", "50.5", "nofile", "one.lta", "two.lta"),
    L("distance-three", "-rmsdiff", "50.5", "nofile", "one.lta", "two.lta", "o.lta"),
    L("cannot-write", "one.lta", "two.lta", "none/o.lta"),
]

POINTS = "1.5 2 3\n-10 20.25 3e1\n0 0 0\ninfo\nnumpoints 3\nuseRealRAS {}\n"


def head(d: Path) -> None:
    for s, shift in (("bert", 0.0), ("fsaverage", 4.0)):
        affine = AFFINE.copy()
        affine[0, 3] += shift
        mgz(d / s / "mri/orig.mgz", BASE, affine=affine)
        (d / s / "mri/transforms").mkdir(parents=True, exist_ok=True)
        (d / s / "mri/transforms/talairach.xfm").write_text(XFM.format("%made\n"), encoding="utf-8")


def M(name: str, *words: str, real: int = 0) -> Call:
    return Call(name, words, {**FILES, "in.dat": POINTS.format(real), "subjects.txt": "bert\nnobody\n", "bert/tmp/control.dat": POINTS.format(0)}, more=head)  # fmt: skip


MAP = [
    Call("none", []),
    Call("unknown", ["-x", "y"]),
    Call("no-in", ["-out", "o.dat"]),
    Call("no-lta", ["-out", "o.dat", "-in", "x"]),
    M("map", "-in", "in.dat", "-out", "o.dat", "-lta", "one.lta"),
    M("map-scanner", "--IN", "in.dat", "--out", "o.dat", "--lta", "one.lta", real=1),
    M("map-ras", "-in", "in.dat", "-out", "o.dat", "-lta", "ras.lta"),
    M("map-unknown", "-in", "in.dat", "-out", "o.dat", "-lta", "unknown.lta"),
    M("bad-flag", "-in", "in.dat", "-out", "o.dat", "-lta", "one.lta", real=2),
    M("missing-points", "-in", "x.dat", "-out", "o.dat", "-lta", "one.lta"),
    M("missing-lta", "-in", "in.dat", "-out", "o.dat", "-lta", "x.lta"),
    M("to-mni305", "-in", "in.dat", "-out", "o.dat", "-tomni305", "bert"),
    M("from-mni305", "-in", "in.dat", "-out", "o.dat", "-frommni305", "bert"),
    M("list", "-slf", "subjects.txt", "-out", "o.dat"),
    M("list-missing", "-slf", "x.txt", "-out", "o.dat"),
]


def avi(d: Path) -> None:
    mgz(d / "in.mgz", BASE)
    mgz(d / "targ.mgz", BASE, size=(2, 1, 1.5))


V2V = "#the matrix\n1.1 0 0 2\n0 0.9 0.1 -1\n0 -0.1 1 0.5\n0 0 0 1\n"
AVI = [
    Call("none", []),
    Call("three", ["a", "b", "c"]),
    Call(
        "good", ["in.mgz", "targ.mgz", "v.txt", "o.xfm"], {"v.txt": V2V, "o.xfm": "old\n"}, more=avi
    ),
    Call(
        "missing-matrix",
        ["in.mgz", "targ.mgz", "x.txt", "o.xfm"],
        env={"TMPDIR": "@DIR@"},
        more=avi,
    ),
    Call(
        "missing-volume",
        ["x.mgz", "targ.mgz", "v.txt", "o.xfm"],
        {"v.txt": V2V},
        env={"TMPDIR": "@DIR@"},
        more=avi,
    ),
]
TEMP = [
    Call("base", ["-b", "here"], {"here/": ""}),
    Call("base-long", ["--base", "here", "--scratch"], {"here/": ""}),
    Call("variable", [], {"here/": ""}, env={"FS_TMPDIR": "here"}),
    Call("base-missing", ["--base", "none"], {"here/": ""}, env={"TMPDIR": "here"}),
    Call("base-a-file", ["--base", "file"], {"here/": "", "file": "x"}, env={"TMP": "here"}),
    Call("word", ["x"]),
]

CALLS: dict[str, list[Call]] = {
    "mri_diff": DIFF,
    "mri_compile_edits": EDITS,
    "mri_fuse_segmentations": FUSE,
    "mri_concatenate_lta": CONCATENATE,
    "mri_map_cpdat": MAP,
    "avi2talxfm": AVI,
    "fs_temp_dir": TEMP,
}
