# SPDX-License-Identifier: Apache-2.0
"""Small DICOM series in JPEG 2000 and JPEG-LS, made from a seed, whose voxels are known.

    python -P validation/investigations/dcm2niix/made_codecs.py FOLDER [--count N] [--seed N] [--damaged]
    python -P validation/investigations/dcm2niix/made_codecs.py FOLDER --check [--program | --command CMD]

Each folder is a series of one to four slices, or one file of several frames: 8, 10, 12 or 16 bits, with a sign
or not, grey or in colour; JPEG 2000 without loss or with (transfer syntaxes 1.2.840.10008.1.2.4.90 and .91), as
a codestream or a ``.jp2`` file within the DICOM one, with tiles, layers and any number of resolutions; JPEG-LS
without loss or nearly so (.80 and .81), its colours by themselves, by lines or by samples, with HP's colour
transforms and presets of its own; the compressed image in one piece or several. The encoders are the libraries
the program decodes with (``scripts/build_dcm2niix_codecs_oracle.sh``: ``bin/encode``).

``--check``: larmorx's images by default (``--program``: dcm2niix's) against the voxels in ``truth.npz``:
the same where the coding keeps them, within the error asked for in near-lossless JPEG-LS.
"""

from __future__ import annotations

import argparse
import os
import random
import shlex
import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
ORACLE = WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
SYNTAX = "1.2.840.10008.1.2.4."


def element(group: int, number: int, vr: str, value: object) -> bytes:
    if vr in ("US", "SS"):
        data = struct.pack("<H" if vr == "US" else "<h", value)
    elif vr == "OB":
        data = bytes(value)
    else:
        data = str(value).encode()
        data += (b"\0" if vr == "UI" else b" ") * (len(data) % 2)
    head = struct.pack("<HH2s", group, number, vr.encode())
    if vr == "OB":
        return head + struct.pack("<HI", 0, len(data)) + data
    return head + struct.pack("<H", len(data)) + data


def pieces(r: random.Random, frames: list[bytes], several: bool) -> bytes:
    """The compressed frames as DICOM's items."""

    def item(data: bytes) -> bytes:
        data += b"\0" * (len(data) % 2)
        return struct.pack("<HHI", 0xFFFE, 0xE000, len(data)) + data

    out, offsets = b"", []
    for frame in frames:
        offsets.append(len(out))
        # (The program takes a piece of 24 bytes or fewer for the table of the frames' places.)
        cuts = (
            sorted(r.sample(range(26, len(frame) - 26, 2), 2))
            if several and len(frame) > 120
            else []
        )
        for a, b in zip([0, *cuts], [*cuts, len(frame)], strict=True):
            out += item(frame[a:b])
    table = item(struct.pack(f"<{len(offsets)}I", *offsets) if r.random() < 0.5 else b"")
    return (
        struct.pack("<HH2sHI", 0x7FE0, 0x10, b"OB", 0, 0xFFFFFFFF)
        + table
        + out
        + struct.pack("<HHI", 0xFFFE, 0xE0DD, 0)
    )


def picture(r: random.Random, shape: tuple, bits: int, signed: bool) -> np.ndarray:
    """A smooth picture with an even part and some noise, so that every way of coding is met."""
    g = np.random.default_rng(r.randrange(2**32))
    y, x = np.meshgrid(np.arange(shape[0]), np.arange(shape[1]), indexing="ij")
    top = (1 << bits) - 1
    out = np.zeros(shape)
    for c in range(shape[2]):
        a, b = g.uniform(-1, 1, 2)
        out[..., c] = (
            0.5
            + 0.3 * np.sin(a * x / 3 + b * y / 4)
            + g.normal(0, r.choice([0, 0.002, 0.2]), shape[:2])
        )
    out[: shape[0] // 3, : shape[1] // 2] = g.integers(0, 2)
    values = np.clip(np.rint(out * top), 0, top).astype(np.int64)
    return values - (1 << (bits - 1)) if signed else values


def folder(at: Path, i: int, seed: int) -> str:
    r = random.Random(f"{seed} {i}")
    at.mkdir(parents=True)
    colour = r.random() < 0.25
    bits = 8 if colour else r.choice([8, 10, 12, 12, 16, 16])
    rows, columns = r.choice([(16, 16), (24, 31), (40, 33), (64, 48)])
    code = r.choice([80, 80, 81, 90, 90, 91])
    # (JPEG-LS knows no sign: an error of one makes the least number of the greatest.)
    signed = not colour and bits > 8 and code != 81 and r.random() < 0.3
    frames = r.choice([1, 1, 1, 2, 4]) if r.random() < 0.5 else 1
    files = 1 if frames > 1 else r.choice([1, 2, 4])
    n = 3 if colour else 1
    if code < 90:
        quality = r.choice([1, 2, 5]) if code == 81 else 0
        mode = 0
        if colour:
            mode = r.choice([0, 1, 2, 2]) + 10 * r.choice([0, 0, 1, 2, 3])
            mode = mode if mode % 10 and not quality else mode % 10
        # (CharLS itself fails for samples, and for planes, whose presets it writes thrice.)
        mode += 100 * (r.random() < 0.15 and (not colour or mode % 10 == 1))
        kind = "jls"
    else:
        quality = r.choice([5, 20]) if code == 91 else 0
        mode = (
            r.randrange(2) | r.randrange(7) << 1 | 16 * (r.random() < 0.2) | 32 * (r.random() < 0.2)
        )
        kind = "jp2" if r.random() < 0.2 else "j2k"
    several = r.random() < 0.12
    truth = []
    for k in range(files):
        its = [picture(r, (rows, columns, n), bits, signed) for _ in range(frames)]
        truth += its
        coded = []
        for one in its:
            # (JPEG-LS keeps the bits of a number below 0.)
            kept = one & ((1 << bits) - 1) if code < 90 else one
            data = kept.astype(
                "<u2" if bits > 8 and code < 90 else "<i2" if bits > 8 else "u1"
            ).tobytes()
            command = [
                ORACLE / "bin/encode",
                kind,
                columns,
                rows,
                n,
                bits,
                int(signed and code >= 90),
                quality,
                mode,
            ]
            coded.append(
                subprocess.run(
                    [str(c) for c in command], input=data, capture_output=True, check=True
                ).stdout
            )
        uid = f"1.2.3.{seed}.{i}"
        ordered = r.random() < 0.3
        elements = [
            element(8, 0x16, "UI", "1.2.840.10008.5.1.4.1.1.4"), element(8, 0x18, "UI", f"{uid}.{k + 1}"),
            element(8, 0x20, "DA", "20200102"), element(8, 0x30, "TM", "101112"), element(8, 0x60, "CS", "MR"),
            element(8, 0x70, "LO", "SIEMENS"), element(8, 0x103E, "LO", "codecs"),
            element(0x18, 0x50, "DS", "2"), element(0x18, 0x80, "DS", "2000"), element(0x18, 0x81, "DS", "30"),
            element(0x20, 0xD, "UI", f"{uid}.1"), element(0x20, 0xE, "UI", f"{uid}.2"),
            element(0x20, 0x11, "IS", "3"), element(0x20, 0x13, "IS", k + 1),
            element(0x20, 0x32, "DS", f"0\\0\\{2 * k}"), element(0x20, 0x37, "DS", "1\\0\\0\\0\\1\\0"),
            element(0x28, 2, "US", n),
            element(0x28, 4, "CS", ("RGB" if code < 90 else "YBR_RCT") if colour else "MONOCHROME2"),
            *([element(0x28, 6, "US", int(ordered))] if colour else []),
            *([element(0x28, 8, "IS", frames)] if frames > 1 else []),
            element(0x28, 0x10, "US", rows), element(0x28, 0x11, "US", columns), element(0x28, 0x30, "DS", "1\\1"),
            element(0x28, 0x100, "US", 8 if bits == 8 else 16), element(0x28, 0x101, "US", bits),
            element(0x28, 0x102, "US", bits - 1), element(0x28, 0x103, "US", int(signed)),
        ]  # fmt: skip
        meta = element(2, 2, "UI", "1.2.840.10008.5.1.4.1.1.4") + element(
            2, 3, "UI", f"{uid}.{k + 1}"
        )
        meta += element(2, 0x10, "UI", f"{SYNTAX}{code}")
        head = b"\0" * 128 + b"DICM" + struct.pack("<HH2sHI", 2, 0, b"UL", 4, len(meta)) + meta
        (at / f"{k + 1}.dcm").write_bytes(head + b"".join(elements) + pieces(r, coded, several))
    exact = quality == 0
    np.savez(
        at.parent / f"{at.name}.npz",
        voxels=np.stack(truth),
        error=0 if exact else quality if code < 90 else -1,
    )
    return (
        f"{kind} {code} {bits} bits signed {signed} colours {n} {columns}x{rows} files {files} frames {frames}"
        f" quality {quality} mode {mode} pieces {several}"
    )


def damage(at: Path, r: random.Random) -> None:
    for path in at.glob("*.dcm"):
        data = bytearray(path.read_bytes())
        for _ in range(r.choice([0, 1, 1, 4])):
            data[r.randrange(min(700, len(data) - 1), len(data))] = r.randrange(256)
        if r.random() < 0.2:
            data = data[: r.randrange(700, len(data) + 1)]
        path.write_bytes(bytes(data))


def judged(folder: Path, command: list[str], scratch: Path) -> tuple[dict[str, int], list[str]]:
    """How many of the series made below ``folder`` a command converts to their own voxels, and which not."""
    import nibabel as nib

    count, wrong = {"folders": 0, "right": 0, "without an image": 0, "wrong": 0}, []
    for truth in sorted(folder.glob("*.npz")):
        its = np.load(truth)
        with tempfile.TemporaryDirectory(dir=scratch) as out:
            options = ["-b", "n", "-z", "n", "-y", "n", "-f", "x", "-o"]
            env = dict(os.environ) | {"HOME": out, "LARMORX_UPSTREAM_DEFECTS": "fix"}
            its_folder = str(truth.with_suffix(""))
            subprocess.run([*command, *options, out, its_folder], capture_output=True, env=env)
            images = sorted(Path(out).glob("*.nii"))
            count["folders"] += 1
            if len(images) != 1:
                count["without an image"] += 1
                wrong.append(f"{truth.stem}: {len(images)} images")
                continue
            data = np.asarray(nib.load(images[0]).dataobj)
        colours = data.dtype.names
        data = np.stack([data[c] for c in "RGB"], -1) if colours else data[..., None]
        found = data.reshape(*data.shape[:2], -1, data.shape[-1]).transpose(2, 1, 0, 3)
        want, error = its["voxels"], int(its["error"])
        same = found.shape == want.shape
        off = np.abs(found.astype(np.int64) - want).max() if same else -1
        # (What JPEG 2000 with loss should give nobody tells: the two programs are compared.)
        right = same and (off <= error or error < 0)
        count["right" if right else "wrong"] += 1
        if not right:
            wrong.append(
                f"{truth.stem}: another shape" if not same else f"{truth.stem}: off by {off}"
            )
    return count, wrong


def check(args: argparse.Namespace) -> int:
    if args.program:
        command = [str(ORACLE / "bin/dcm2niix")]
    else:
        command = shlex.split(args.command) if args.command else [str(args.port)]
    count, wrong = judged(args.folder, command, args.scratch)
    print(*wrong, count, sep="\n")
    return int(bool(wrong))


def fixtures() -> None:
    """The codestreams of ``crates/larmorx-dcm2niix/tests/codecs.rs``: a picture of 12 x 10 pixels that the test
    computes itself, by the libraries' own encoders."""
    y, x, c = np.meshgrid(np.arange(10), np.arange(12), np.arange(3), indexing="ij")
    for name, kind, n, bits, quality, mode in [
        ("GREY_8", "jls", 1, 8, 0, 0), ("GREY_10", "jls", 1, 10, 0, 0), ("GREY_12", "jls", 1, 12, 0, 0),
        ("GREY_16", "jls", 1, 16, 0, 0), ("NEAR_12", "jls", 1, 12, 3, 0), ("PRESET_12", "jls", 1, 12, 0, 100),
        ("PLANES", "jls", 3, 8, 0, 0), ("LINES", "jls", 3, 8, 0, 1), ("SAMPLES", "jls", 3, 8, 0, 2),
        ("HP1", "jls", 3, 8, 0, 11), ("HP2", "jls", 3, 8, 0, 22), ("HP3", "jls", 3, 8, 0, 32),
        ("NEAR_SAMPLES", "jls", 3, 8, 2, 2), ("J2K_12", "j2k", 1, 12, 0, 4), ("J2K_COLOUR", "j2k", 3, 8, 0, 4),
        ("JP2_16", "jp2", 1, 16, 0, 4),
    ]:  # fmt: skip
        values = np.where(
            y < 4, 40 + 9 * c, (x * x * 37 + y * 211 * (c + 1) + x * y * 5) * (1 << bits >> 8)
        )
        data = (values % (1 << bits))[..., :n].astype("<u2" if bits > 8 else "u1").tobytes()
        command = [ORACLE / "bin/encode", kind, 12, 10, n, bits, 0, quality, mode]
        coded = subprocess.run(
            [str(v) for v in command], input=data, capture_output=True, check=True
        ).stdout
        lines = [coded.hex()[i : i + 96] for i in range(0, len(coded) * 2, 96)]
        print(f'const {name}: &str = "\\\n' + "\\\n".join(lines) + '";')


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=500)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--damaged", action="store_true", help="some bytes changed, or an end cut off")
    ap.add_argument("--check", action="store_true", help="the images against the voxels made")
    ap.add_argument("--program", action="store_true", help="dcm2niix's own")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--command", help="larmorx's command, in place of --port's example")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--fixtures", action="store_true", help="the constants of the crate's own test")
    args = ap.parse_args()
    if args.fixtures:
        fixtures()
        return 0
    if args.check:
        return check(args)
    args.folder.mkdir(parents=True, exist_ok=True)
    with open(args.folder / "about.txt", "w") as about:
        for i in range(args.count):
            at = args.folder / f"{i:05d}"
            print(f"{i:05d}", folder(at, i, args.seed), file=about)
            if args.damaged:
                damage(at, random.Random(f"{args.seed} {i} damage"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
