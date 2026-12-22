# SPDX-License-Identifier: Apache-2.0
"""mk.py <folder>: the timing batches of fs.io's clean room, one large call each (the probe's
commands, README.md of ../../freesurfer-io-probe): b1 a table of 100,000 rows of 3 numbers read
(TSV::read), b2 the 4-byte swaps of a 4 MiB buffer, b3 100,000 freadInt calls on a C stream,
b4 100,000 znzreadInt calls on a compressed file; part 2: b5 a binary colour table of 50,000
entries read on a C stream and b6 on a compressed file (CTABreadFromBinary), b7 20,000 tags written
(FStagsIO, `.mgz` form, compressed), b8 20,000 tags read back (read_tagid_len and read_dof), b9
the labels of a 64 x 64 x 64 morph read (read_gcamorph_labels); part 3: b10 a C-order `.npy` array
of 64 x 64 x 64 floats read (npy2mri, its reordering included) and b11 a Fortran-order one of
big-endian floats (the byte swaps), b12 20,000 gradient rows written (DTIwriteBVectors), b13 20,000
gradient rows moved to the voxels' space (DTIbvecChangeSpace); part 4: b14 the DICOM probe
(IsDICOM, IsSiemensDICOM, mri_identify) of a part-10 file of 30,000 elements; part 5: b15
MatFileWrite of a 512 x 512 float array, b16 MatlabRead2 of 16 MiB of doubles; part 6: b17 mghRead
of a compressed volume of 256 x 256 x 256 bytes and b18 of a plain one of 160 x 160 x 160 floats;
part 7: b19 brukerRead of a study of 256 x 256 x 128 short voxels; part 8: b20 ImageReduce of a
2,048 x 2,048 float image and b21 ImageScaleUp by 2 of a 1,024 x 1,024 one; part 9: b22 CTABreadASCII
of 1,500 entries (a table of the default one's size) and b23 of 10,000, b24 CTABalloc of 2,000
random colours. Seeded; written as the batch files b<i>.txt."""

import random
import struct
import sys
from pathlib import Path


def xs(b: bytes) -> str:
    return "x" + b.hex()


def be32(v: int) -> bytes:
    return struct.pack(">i", v)


def be64(v: int) -> bytes:
    return struct.pack(">q", v)


def colour_table(r: random.Random, n: int) -> bytes:
    """A second-version binary colour table of n entries (§13's layout)."""
    b = be32(-2) + be32(n) + be32(8) + b"lut.txt\x00" + be32(n)
    for i in range(n):
        name = f"structure-{i}".encode()
        b += be32(i) + be32(len(name) + 1) + name + b"\x00"
        b += b"".join(be32(r.randint(0, 255)) for _ in range(4))
    return b


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    r = random.Random(24)
    rows = "".join(
        f"{r.randint(-9999, 9999)}.{r.randint(0, 999):03d}\t{r.uniform(-1e3, 1e3)!r}\t{r.randint(0, 10**6)}\n"
        for _ in range(100_000)
    )
    table = "a\tb\tc\n" + rows
    (out / "b1.txt").write_text(f"@120 tsvread {xs(b't.tsv')} {xs(table.encode())} 0\n")
    buf = bytes(r.getrandbits(8) for _ in range(4 << 20))
    (out / "b2.txt").write_text(f"@120 bswap 4 {len(buf)} {xs(buf)}\n")
    data = bytes(r.getrandbits(8) for _ in range(400_000))
    ops = " ".join(["ri"] * 100_000)
    (out / "b3.txt").write_text(f"@120 cread {xs(data)} {ops}\n")
    zops = " ".join(["zi"] * 100_000)
    (out / "b4.txt").write_text(f"@120 zread 1 {xs(data)} {zops}\n")
    ct = colour_table(r, 50_000)
    (out / "b5.txt").write_text(f"@120 ctr 0 {xs(ct)}\n")
    (out / "b6.txt").write_text(f"@120 ctr 1 1 {xs(ct)}\n")
    dofs = [r.randint(-1000, 1000) for _ in range(20_000)]
    (out / "b7.txt").write_text("@120 fsw 1 0 " + " ".join(f"dof {d}" for d in dofs) + "\n")
    tags = b"".join(be32(7) + be64(4) + be32(d) for d in dofs)
    (out / "b8.txt").write_text(f"@120 fsr 0 {xs(tags)} 0 " + " ".join(["t 0 o"] * 20_000) + "\n")
    labels = b"".join(be32(r.randint(0, 255)) for _ in range(64**3))
    (out / "b9.txt").write_text(f"@120 fsr 0 {xs(be32(12) + labels)} 0 t 0 l 64 64 64\n")
    vox = bytes(r.getrandbits(8) for _ in range(4 * 64**3))
    (out / "b10.txt").write_text(f"@120 npy {xs(npy_file('<f4', 'False', vox))} 0\n")
    (out / "b11.txt").write_text(f"@120 npy {xs(npy_file('>f4', 'True', vox))} 0\n")
    grads = [
        struct.unpack("<I", struct.pack("<f", r.randint(-64, 64) / 64))[0] for _ in range(60_000)
    ]
    m = "m20000/3/" + "/".join(f"{g:08x}" for g in grads)
    (out / "b12.txt").write_text(f"@120 bvw g {m} {xs(b'o.txt')}\n")
    cos = " ".join(
        f"{struct.unpack('<I', struct.pack('<f', v))[0]:08x}"
        for v in (0.375, -1.25, 2, 0.5, 0.125, -0.75, 1, 1, -1.5)
    )
    (out / "b13.txt").write_text(f"@120 bcs 1 2 {cos} {m}\n")
    # part 4: the DICOM probe (IsDICOM, IsSiemensDICOM, mri_identify) of a part-10 file of 30,000
    # elements, which CTN reads whole at each open
    dcm = dicom_file(30_000)
    case = "F" + b"w/i".hex() + f":{len(dcm)}+0:" + dcm.hex()
    (out / "b14.txt").write_text(f"@120 dcm dsm {xs(b'w/i')} {case}\n")
    # part 5: MatFileWrite of a 512 x 512 float array (a version 4 file of 2 MiB of doubles)
    fl = " ".join(f"{struct.unpack('<I', struct.pack('<f', r.uniform(-1e3, 1e3)))[0]:08x}"
                  for _ in range(512 * 512))  # fmt: skip
    (out / "b15.txt").write_text(f"@120 mfw {xs(b'm')} 512 512 {fl} {xs(b'o.mat')}\n")
    # part 5: MatlabRead2 of a version 4 file of 2,048 x 1,024 doubles (16 MiB)
    head = struct.pack("<5i", 0, 2048, 1024, 0, 2) + b"m\0"
    dbl = b"".join(struct.pack("<1024d", *(r.uniform(-1e3, 1e3) for _ in range(1024)))
                   for _ in range(2048))  # fmt: skip
    (out / "b16.txt").write_text(f"@120 mlr 2 {xs(head + dbl)}\n")
    # part 6: mghRead of a 256 x 256 x 256 volume of bytes, compressed (b17), and of a plain
    # 160 x 160 x 160 one of floats (b18)
    quiet = bytes((b * b) >> 10 for b in range(256))
    for name, n, kind, voxels in (
        ("b17", 256, 0, r.randbytes(256**3).translate(quiet)),
        ("b18", 160, 3, r.randbytes(4 * 160**3)),
    ):
        vol = struct.pack(">7ih", 1, n, n, n, 1, kind, 0, 1)
        vol += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
        vol = vol.ljust(284, b"\0") + voxels + struct.pack(">5f", 2000, 0.1, 3, 900, 256)
        file, k = (b"w/a.mgz", f":0:{len(vol)}") if name == "b17" else (b"w/a.mgh", f":{len(vol)}")
        case = ("G" if name == "b17" else "F") + file.hex() + k + "+0:" + vol.hex()
        (out / f"{name}.txt").write_text(f"@120 mgr 1 -1 {xs(file)} {case}\n")
    # part 7: brukerRead of a study of 256 x 256 x 128 short voxels
    files = [
        (b"w/s/method", b""),
        (b"w/s/acqp", b"##$ACQ_dim=3\n##$ACQ_flip_angle=30\n"),
        (b"w/s/pdata/1/2dseq", r.randbytes(2 * 256 * 256 * 128)),
        (b"w/s/pdata/1/d3proc", b"##$IM_SIX=256\n##$IM_SIY=256\n##$IM_SIZ=128\n"),
        (b"w/s/pdata/1/reco", b"##$RECO_fov=( 3 )\n2 2 2\n##$RECO_wordtype=_16BIT_SGN_INT\n"),
    ]
    case = ",".join("D" + d.hex() for d in (b"w/s", b"w/s/pdata", b"w/s/pdata/1"))
    case += "".join(f",F{n.hex()}:{len(b)}+0:{b.hex()}" for n, b in files)
    (out / "b19.txt").write_text(f"@120 bkr 1 {xs(b'w/s')} {case}\n")
    # part 8: ImageReduce of a 2,048 x 2,048 float image, ImageScaleUp by 2 of a 1,024 x 1,024 one
    pixels = struct.pack(f"<{2048 * 2048}f", *(r.uniform(0, 255) for _ in range(2048 * 2048)))
    (out / "b20.txt").write_text(f"@120 ird 0 2048,2048,3,1,0,-7,-7,0,0,{xs(pixels)} N\n")
    small = f"1024,1024,3,1,0,-7,-7,0,0,{xs(pixels[: 4 << 20])}"
    (out / "b21.txt").write_text(f"@120 isu 0 {small} 2048,2048,3,1,0,-7,-7,0,0,x 40000000\n")
    # part 9: CTABreadASCII of tables of 1,500 (b22) and 10,000 entries (b23), CTABalloc (b24)
    for name, n in (("b22", 1500), ("b23", 10_000)):
        text = "".join(
            f"{i:<6d}ctx-structure-{i:<28d}{r.randint(0, 255):4d}{r.randint(0, 255):4d}{r.randint(0, 255):4d}   0\n"
            for i in range(n)
        )
        (out / f"{name}.txt").write_text(f"@120 cra 0 {xs(text.encode())} a\n")
    (out / "b24.txt").write_text("@120 cal 0 7 2000\n")
    # parts 13 and 14: a volume of 88 x 88 x 88 floats written ten times as MGH (b25), MGZ (b26), NIfTI plain (b27)
    # and compressed (b28), half of its voxels random bits
    noise = xs(r.randbytes(2 * 88**3))
    for name, call, file in (
        ("b25", "mgw -1 -1", b"w/a.mgh"),
        ("b26", "mgw -1 -1", b"w/a.mgz"),
        ("b27", "mwx 24 -1", b"w/a.nii"),
        ("b28", "mwx 24 -1", b"w/a.nii.gz"),
    ):
        line = f"@120 {call} {xs(file)} - V88/88/88/1/3/9/-/- vox:0:{noise}\n"
        (out / f"{name}.txt").write_text(line * 10)
    # part 15: niiRead of 256 x 256 x 128 shorts, unscaled (b29) and scaled (b30), and compressed (b31)
    voxels = struct.pack(
        f"<{256 * 256 * 128}h", *(r.randint(0, 900) for _ in range(256 * 256 * 128))
    )
    for name, slope in (("b29", 0.0), ("b30", 0.5), ("b31", 0.0)):
        h = bytearray(348)
        struct.pack_into("<i", h, 0, 348)
        struct.pack_into("<8h", h, 40, 3, 256, 256, 128, 1, 1, 1, 1)
        struct.pack_into("<2h", h, 70, 4, 16)
        struct.pack_into("<11f", h, 76, 1, 1, 1, 1, 2, 1, 1, 1, 352, slope, 3)
        h[123] = 10
        h[344:348] = b"n+1\0"
        data = bytes(h) + bytes(4) + voxels
        file, k = (
            (b"w/a.nii.gz", f":0:{len(data)}") if name == "b31" else (b"w/a.nii", f":{len(data)}")
        )
        case = ("G" if name == "b31" else "F") + file.hex() + k + "+0:" + data.hex()
        (out / f"{name}.txt").write_text(f"@120 mrd 24 1 {xs(file)} {case}\n")

    # part 10: LabelRead of 150,000 points (b32), LabelWrite of 100,000 (b33), LabelRemoveDuplicates of 30,000 points
    # with vertices (b34) and without (b35), and part 12's LabelToVoxel of 100,000 points (b36)
    text = b"#!ascii label  , from subject  vox2ras=TkReg\n150000\n" + b"".join(
        b"%d  %.3f  %.3f  %.3f %.10f\n"
        % (v, *(r.uniform(-90, 90) for _ in range(3)), r.random() * 5)
        for v in range(150_000)
    )
    case = f"F{b'w/a.label'.hex()}:{len(text)}+0:{text.hex()}"
    (out / "b32.txt").write_text(f"@120 lrd null {xs(b'w/a.label')} null {case}\n")

    def label(n: int, vertices: bool) -> str:
        def bits(v: float) -> str:
            return struct.pack(">f", v).hex()

        places = (
            f"{r.randrange(2 * n) if vertices else -1}/"
            + "/".join(bits(r.randrange(-90, 90) / 2) for _ in range(3))
            + f"/0/0/0/0/{bits(r.random())}"
            for _ in range(n)
        )
        return f"L{n},{n},1,x,x,{xs(b'TkReg')},{'0' * 16},-," + ",".join(places)

    big = label(100_000, True)
    (out / "b33.txt").write_text(f"@120 lwr {big} {xs(b'w/o')} null -\n")
    (out / "b34.txt").write_text(f"@120 ldu {label(30_000, True)}\n")
    (out / "b35.txt").write_text(f"@120 ldu {label(30_000, False)}\n")
    geometry = " ".join(
        struct.pack(">f", v).hex() for v in (1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    )
    (out / "b36.txt").write_text(f"@120 lcv v {big} same null 16 16 16 0 {geometry} null\n")


def dcm_el(g: int, e: int, vr: str, val: bytes) -> bytes:
    """One explicit little-endian DICOM element."""
    long = vr in ("OB", "OW", "SQ", "UT", "UN")
    head = struct.pack("<HH", g, e) + vr.encode()
    return (
        head
        + (b"\0\0" + struct.pack("<I", len(val)) if long else struct.pack("<H", len(val)))
        + val
    )


def dicom_file(n: int) -> bytes:
    """A part-10 DICOM file (explicit little endian) whose Manufacturer is SIEMENS, with n private
    elements of 4 bytes in group 0x0019."""
    ds = dcm_el(8, 0x16, "UI", b"1.2.840.10008.5.1.4.1.1.4\0") + dcm_el(8, 0x60, "CS", b"MR")
    ds += dcm_el(8, 0x70, "LO", b"SIEMENS ") + dcm_el(0x10, 0x10, "PN", b"A^B ")
    ds += b"".join(dcm_el(0x19, 0x1000 + k, "LO", b"%04d" % (k % 10000)) for k in range(n))
    meta = dcm_el(2, 1, "OB", b"\0\1") + dcm_el(2, 0x10, "UI", b"1.2.840.10008.1.2.1\0")
    return bytes(128) + b"DICM" + dcm_el(2, 0, "UL", struct.pack("<I", len(meta))) + meta + ds


def npy_file(descr: str, fortran: str, data: bytes) -> bytes:
    """A 64 x 64 x 64 `.npy` array as NumPy writes it (version 1.0, padded to 64 bytes)."""
    d = f"{{'descr': '{descr}', 'fortran_order': {fortran}, 'shape': (64, 64, 64), }}".encode()
    d += b" " * ((64 - (10 + len(d) + 1) % 64) % 64) + b"\n"
    return b"\x93NUMPY\x01\x00" + struct.pack("<H", len(d)) + d + data


if __name__ == "__main__":
    main()
