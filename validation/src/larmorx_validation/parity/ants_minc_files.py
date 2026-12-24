# SPDX-License-Identifier: Apache-2.0
"""MINC 2 files for the parity suites (``{gen:fmt/x_<name>.mnc}``), made here with h5py: every stored type, the ways the voxels
are scaled, the orders and directions of the dimensions, time points and components, the attributes a file may leave out,
and the files ITK does not read.

:func:`build` writes them into a folder; the names below say what ANTs makes of them (``complex``: it reads half of each
pair from memory it never wrote).
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

COSINES = {"xspace": (0.96, 0.28, 0.0), "yspace": (-0.28, 0.96, 0.0), "zspace": (0.0, 0.0, 1.0)}
START = {"xspace": -7.5, "yspace": 12.25, "zspace": 3.0, "time": 1.5}
STEP = {"xspace": 1.25, "yspace": 2.0, "zspace": 3.5, "time": 2.5}
SIZE = {"xspace": 5, "yspace": 4, "zspace": 3, "time": 6, "vector_dimension": 3}
ZYX = ("zspace", "yspace", "xspace")

#: The files of one value a voxel that ANTs reads.
GREY = """
back back_x bare chunks f4 f4_big f4_scaled f8 f8_big f8_scaled i1 i1_scaled i2 i2_big i2_scaled i4
i4_big_scaled i4_scaled in_order integer irregular label line name.MNC no_class notes notes_v18 only_max plane
rows shorter slices slices_all slices_float u1 u1_scaled u2 u2_scaled u4 u4_scaled unsaid xyz_slices xzy
yxz_back
"""

#: The files with time points.
SERIES = """
time time_back time_last time_plain
"""

#: The files of several values a voxel.
COMPONENTS = """
colour vector vector_first
"""

#: The files ANTs refuses.
REFUSED = """
compound empty frequency long longer minc1 no_axes no_order notes_new strange text time_one time_vector
two_axes
"""


class _Minc:
    """One file: the image and what surrounds it, each part left out or changed by the caller."""

    def __init__(self, path: Path, **kw) -> None:
        import h5py

        self.f = h5py.File(path, "w", **kw)
        root = self.f.create_group("minc-2.0")
        self.info = root.create_group("info")
        self.dimensions = root.create_group("dimensions")
        self.image = root.create_group("image/0")

    def text(self, where, name: str, value: str) -> None:
        where.attrs.create(name, np.bytes_(value))

    def axis(self, name: str, *, without: tuple[str, ...] = (), **values) -> None:
        d = self.dimensions.create_dataset(name, (), "<f8")
        have = {"length": np.int32(SIZE.get(name, 3))}
        if name != "vector_dimension":
            have |= {"start": START.get(name, 0.0), "step": STEP.get(name, 1.0)}
            have |= {"spacing": np.bytes_("regular__")}
        if name in COSINES:
            have |= {"direction_cosines": np.array(COSINES[name]), "class": np.bytes_("spatial")}
        for k, v in (have | values).items():
            if k not in without:
                d.attrs.create(k, v)

    def voxels(self, data: np.ndarray, order: tuple[str, ...], *, dtype=None, **kw):
        d = self.image.create_dataset("image", data=data, dtype=dtype or data.dtype, **kw)
        self.text(d, "dimorder", ",".join(order))
        return d

    def range(self, low, high) -> None:
        self.image.create_dataset("image-min", data=low)
        self.image.create_dataset("image-max", data=high)


def _compound(m: _Minc, pair: np.dtype) -> None:
    """Numbers in pairs, real and imaginary, in the image's place."""
    del m.image["image"]
    d = m.image.create_dataset("image", data=np.ones([SIZE[a] for a in ZYX], pair))
    m.text(d, "dimorder", ",".join(ZYX))


def build(folder: Path) -> None:
    import h5py

    rng = np.random.default_rng(23)

    def save(
        name: str,
        order: tuple[str, ...] = ZYX,
        dtype: str = "<i2",
        *,
        low=None,
        high=None,
        valid=None,
        axes: dict | None = None,
        label: bool = False,
        h5: dict | None = None,
        more=None,
        cls: str | None = "real___",
        **kw,
    ) -> None:
        m = _Minc(folder / f"x_{name}.mnc", **(h5 or {}))
        if cls:
            m.text(m.f["minc-2.0"], "class", cls)
        shape = [SIZE.get(a, 3) for a in order]
        kind = np.dtype(dtype)
        if kind.kind == "f":
            data = (rng.random(shape) * 200 - 50).astype(kind)
        else:
            top = 9 if label else min(np.iinfo(kind).max, 30000)
            data = rng.integers(0 if label else max(np.iinfo(kind).min, -30000), top, shape).astype(
                kind
            )
        if label:
            kw["dtype"] = h5py.enum_dtype({f"part{i}": i for i in range(9)}, basetype=kind)
        for a in dict.fromkeys(order):
            m.axis(a, **(axes or {}).get(a, {}))
        d = m.voxels(data, order, **kw)
        if valid is not None:
            d.attrs["valid_range"] = np.asarray(valid)
        if low is not None:
            m.range(low, high)
        if more:
            more(m)
        m.f.close()

    plain = {"low": -30000.0, "high": 30000.0, "valid": (-30000.0, 30000.0)}
    for kind in ("i1", "u1", "i2", "u2", "i4", "u4"):
        info = np.iinfo(kind)
        same = {"low": float(info.min), "high": float(info.max)}
        save(kind, dtype=f"<{kind}", **same)
        save(f"{kind}_scaled", dtype=f"<{kind}", low=-3.5, high=812.25)
    for kind in ("f4", "f8"):
        save(kind, dtype=f"<{kind}", low=-50.0, high=150.0, valid=(-50.0, 150.0))
        save(f"{kind}_scaled", dtype=f"<{kind}", low=0.0, high=1.0)
        save(f"{kind}_big", dtype=f">{kind}")
    save("i2_big", dtype=">i2", **plain)
    save("i4_big_scaled", dtype=">i4", low=1.0, high=2.0)
    # Scaled slice by slice, along one dimension and two; a range the wrong way round, one of integers.
    z = np.array([1.0, 2.5, -4.0])
    save("slices", low=z, high=z + np.array([100, 0.0, 33.3]), valid=(0, 4095))
    zy = rng.random((3, 4)) * 10
    save("rows", dtype="<u1", low=zy, high=zy + 7, valid=(255.0, 0.0))
    save("slices_float", dtype="<f4", low=z, high=z + 1)
    save("slices_all", low=np.zeros((3, 4, 5)), high=zy[:, :, None] * np.ones(5))
    save("unsaid")
    save("only_max", low=0.0, high=10.0, more=lambda m: m.image.__delitem__("image-min"))
    # The order and the directions of the dimensions.
    back = {a: {"step": -STEP[a]} for a in ZYX}
    save("back", axes=back, **plain)
    save("back_x", axes={"xspace": back["xspace"]}, low=0.0, high=1.0)
    save("xzy", ("xspace", "zspace", "yspace"), **plain)
    save("yxz_back", ("yspace", "xspace", "zspace"), axes={"yspace": back["yspace"]}, low=z[[0, 1, 2, 0]], high=z[[0, 1, 2, 0]] + 9)  # fmt: skip
    save("xyz_slices", ("xspace", "yspace", "zspace"), low=np.arange(5.0), high=np.arange(5.0) + 3)
    save("bare", axes={a: {"without": ("start", "step", "direction_cosines", "class", "spacing")} for a in ZYX}, **plain)  # fmt: skip
    save("irregular", axes={"zspace": {"spacing": np.bytes_("irregular")}}, **plain)
    save("frequency", ("zfrequency", "yfrequency", "xfrequency"), **plain)
    save(
        "shorter",
        axes={"xspace": {"length": np.int32(4)}, "zspace": {"length": np.int32(2)}},
        **plain,
    )
    save("plane", ("yspace", "xspace"), **plain)
    save("line", ("xspace",), **plain)
    # Time points and components.
    save("time", ("time", *ZYX), **plain)
    save("time_last", (*ZYX, "time"), low=0.0, high=1.0)
    save("time_back", ("time", *ZYX), axes={"time": {"step": -2.5}}, **plain)
    save("time_one", ("time", *ZYX), axes={"time": {"length": np.int32(1)}}, **plain)
    save("time_plain", ("time", *ZYX), axes={"time": {"without": ("start", "step")}}, **plain)
    save("vector", (*ZYX, "vector_dimension"), dtype="<f4", valid=(0.0, 1.0), low=0.0, high=1.0)
    save("vector_first", ("vector_dimension", *ZYX), **plain)
    save("colour", (*ZYX, "vector_dimension"), dtype="<u1", low=0.0, high=255.0)
    # Labels, the other classes.
    save("label", dtype="<u1", label=True, cls="label__", low=0.0, high=255.0)
    save("integer", cls="integer", **plain)
    save("no_class", cls=None, **plain)

    def notes(m: _Minc) -> None:
        m.text(m.f["minc-2.0"], "history", "made\nby hand\n")
        a = m.info.create_dataset("acquisition", (), "<i4")
        for k, v in {
            "repetition_time": 2.3,
            "echo": np.float32(0.031),
            "count": np.int32(-7),
            "wide": np.int64(2**40),
            "small": np.uint8(200),
            "scans": np.arange(4, dtype="<i4"),
            "angles": np.linspace(0, 1, 3),
            "gains": np.array([0.1, 0.2], "<f4"),
            "big": np.array([1.5, 2.5], ">f8"),
        }.items():
            a.attrs.create(k, v)
        m.text(a, "scanner", "none")
        a.attrs.create("padded", np.array(b"abc", "S9"))
        p = m.info.create_dataset("patient", (), "<i4")
        m.text(p, "full_name", "Nobody")
        g = m.info.create_group("own")
        m.text(g, "note", "in a group")
        m.text(g.create_group("inner"), "note", "deeper")
        # Text without a size of its own, which libminc does not read.
        p.attrs["loose"] = "variable"

    save("notes", more=notes, **plain)
    save("notes_new", more=notes, h5={"libver": "latest"}, **plain)
    many = lambda m: [m.text(m.info, f"a{i}", "x") for i in range(20)] and notes(m)  # noqa: E731
    save("notes_v18", more=many, h5={"libver": "v108"}, **plain)
    save("chunks", chunks=(2, 3, 2), compression="gzip", shuffle=True, fletcher32=True, **plain)
    save("in_order", chunks=(3, 4, 5), compression="gzip", **plain)

    # What ITK refuses.
    save("two_axes", ("zspace", "xspace"), **plain)
    save("no_axes", ("time",), **plain)
    save("time_vector", ("time", *ZYX, "vector_dimension"), **plain)
    save("strange", ("zspace", "yspace", "wspace"), **plain)
    save("no_order", more=lambda m: m.image["image"].attrs.__delitem__("dimorder"), **plain)
    save("long", dtype="<i8", low=0.0, high=1.0)
    save("complex", cls="complex", **plain)
    pair = np.dtype([("real", "<i2"), ("imag", "<i2")])
    save("compound", cls="complex", more=lambda m: _compound(m, pair), **plain)
    save("longer", axes={"xspace": {"length": np.int32(9)}}, **plain)
    with h5py.File(folder / "x_empty.mnc", "w") as f:
        f.create_group("minc-2.0")
    (folder / "x_text.mnc").write_bytes(b"no MINC file\n" * 40)
    (folder / "x_minc1.mnc").write_bytes(b"CDF\x01" + bytes(200))
    save("Case", **plain)
    (folder / "x_Case.mnc").rename(folder / "x_name.MNC")
