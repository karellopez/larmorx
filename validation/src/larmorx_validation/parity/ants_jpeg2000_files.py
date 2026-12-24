# SPDX-License-Identifier: Apache-2.0
"""JPEG 2000 pictures for the parity suites (``{gen:fmt/k_<name>.jp2}``), made with Pillow's OpenJPEG: sizes, resolutions,
code-blocks, precincts, orders, layers, tiles, colours, signs and both wavelets.

:func:`build` writes them into a folder; :func:`streams` gives the codestreams DICOM files hold.
"""

from __future__ import annotations

import io
from pathlib import Path

import numpy as np


def picture(shape: tuple[int, ...], kind: str = "u1", seed: int = 5) -> np.ndarray:
    """A smooth picture with some noise."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[: shape[0], : shape[1]]
    z = (x * 7 + y * 5) % 120 + 60 + rng.integers(0, 30, shape[:2])
    if len(shape) == 3:
        z = np.stack(
            [(z * (k + 2) // 3 + rng.integers(0, 9, shape[:2])) % 256 for k in range(shape[2])], -1
        )
    return (z * (257 if kind == "u2" else 1)).astype(kind)


def saved(x: np.ndarray, ending: str = "jp2", **options) -> bytes:
    from PIL import Image

    out = io.BytesIO()
    options.setdefault("num_resolutions", 3)
    Image.fromarray(x).save(out, "JPEG2000", no_jp2=ending == "j2k", **options)
    return out.getvalue()


#: The files whose samples ANTs reads as they are, by the samples of a pixel.
GREY = [
    "plain",
    "wide16",
    "whole",
    "levels1",
    "levels2",
    "levels5",
    "point",
    "row",
    "column",
    "two",
    "thin",
    "blocks4x4",
    "blocks64x16",
    "blocks4x256",
    "precincts",
    "order_lrcp",
    "order_rlcp",
    "order_rpcl",
    "order_pcrl",
    "order_cprl",
    "layers",
    "layers_whole",
    "tiles",
    "tiles_odd",
    "lossy",
    "lossy_fine",
    "lossy_tiles",
    "lossy16",
    "lossy_point",
    "signed",
    "lengths",
    "stream.j2k",
    "style_bypass.j2k",
    "style_reset.j2k",
    "style_terminate.j2k",
    "style_causal.j2k",
    "style_predictable.j2k",
    "style_segmentation.j2k",
    "style_bypass_terminate.j2k",
    "style_every.j2k",
    "style_bypass16.j2k",
    "style_every16.j2k",
    "markers.j2k",
    "region.j2k",
    "signed16.j2k",
]
COLOURS = [
    "rgb",
    "rgb_apart",
    "rgb_lossy",
    "rgb_lossy_apart",
    "rgb_tiles",
    "rgba",
    "la",
    "own_coding.j2k",
    "changes.j2k",
    "order_rare.j2k",
]
#: Those of which ITK leaves samples, or a byte of the first, to the memory; it refuses the last by its size.
MEMORY = ["shifted", "shifted_tiles", "stretched.j2k", "rgb16.j2k"]
#: Those ANTs refuses or crashes on: laid out otherwise than ITK's own, of 12 bits, cut short, of another name.
REFUSED = [
    "rgb_lrcp",
    "rgb_rlcp",
    "rgb_rpcl",
    "rgb_pcrl",
    "rgb_cprl",
    "heads_main.j2k",
    "heads_tile.j2k",
    "markers_start.j2k",
    "bits12.j2k",
    "stream.jpt",
    "stream.J2K",
    "stream_as.jp2",
    "file_as.j2k",
    "cut.j2k",
    "cut_end.j2k",
    "cut_head.j2k",
    "cut.jp2",
    "cut_tiles.j2k",
]


def file_name(name: str) -> str:
    return f"k_{name if '.' in name else name + '.jp2'}"


ORDERS = ("LRCP", "RLCP", "RPCL", "PCRL", "CPRL")


def gray() -> dict[str, bytes]:
    """Pictures of one sample a pixel."""
    out = {}
    g = picture((23, 17))
    big = picture((150, 201))
    out["plain"] = saved(g)
    out["wide16"] = saved(picture((23, 17), "u2"))
    out["whole"] = saved(big, num_resolutions=6)
    for k in (1, 2, 5):
        out[f"levels{k}"] = saved(g, num_resolutions=k)
    for name, shape in (
        ("point", (1, 1)),
        ("row", (1, 9)),
        ("column", (9, 1)),
        ("two", (2, 2)),
        ("thin", (3, 70)),
    ):
        out[name] = saved(picture(shape), num_resolutions=min(shape).bit_length())
    for w, h in ((4, 4), (64, 16), (4, 256)):
        out[f"blocks{w}x{h}"] = saved(big, codeblock_size=(w, h))
    out["precincts"] = saved(
        big, codeblock_size=(16, 16), precinct_size=(32, 64), num_resolutions=4
    )
    for order in ORDERS:
        kw = {"codeblock_size": (16, 16), "precinct_size": (32, 32), "quality_layers": [30, 10, 2]}
        out[f"order_{order.lower()}"] = saved(big, progression=order, tile_size=(90, 80), **kw)
    out["layers"] = saved(big, quality_mode="rates", quality_layers=[40, 15, 5])
    out["layers_whole"] = saved(big, quality_mode="rates", quality_layers=[40, 5, 1])
    out["tiles"] = saved(big, tile_size=(64, 50))
    out["tiles_odd"] = saved(big, tile_size=(37, 41), num_resolutions=4)
    out["lossy"] = saved(big, irreversible=True, quality_mode="dB", quality_layers=[35])
    out["lossy_fine"] = saved(big, irreversible=True)
    out["lossy_tiles"] = saved(big, irreversible=True, tile_size=(37, 41), num_resolutions=4)
    out["lossy16"] = saved(picture((60, 71), "u2"), irreversible=True)
    out["lossy_point"] = saved(picture((1, 5)), irreversible=True, num_resolutions=1)
    out["signed"] = saved(g, signed=True)
    out["lengths"] = saved(big, plt=True)
    out["shifted"] = saved(big, offset=(5, 3), tile_size=(64, 50))
    out["shifted_tiles"] = saved(big, offset=(21, 13), tile_offset=(10, 7), tile_size=(64, 50))
    return out


def colours() -> dict[str, bytes]:
    """Pictures of several samples a pixel."""
    out = {}
    c = picture((40, 33, 3))
    out["rgb"] = saved(c, mct=1)
    out["rgb_apart"] = saved(c, mct=0)
    out["rgb_lossy"] = saved(c, mct=1, irreversible=True, quality_mode="rates", quality_layers=[8])
    out["rgb_lossy_apart"] = saved(c, mct=0, irreversible=True)
    out["rgb_tiles"] = saved(c, mct=1, tile_size=(16, 16), num_resolutions=2)
    out["rgba"] = saved(picture((40, 33, 4)))
    out["la"] = saved(picture((40, 33, 2)))
    for order in ORDERS:
        kw = {"codeblock_size": (8, 8), "precinct_size": (16, 16), "quality_layers": [10, 2]}
        out[f"rgb_{order.lower()}"] = saved(c, progression=order, mct=1, **kw)
    return out


def rare() -> dict[str, bytes]:
    """Codestreams with what Pillow has no option for."""
    from larmorx_validation.parity import jpeg2000_encoder as e

    g = picture((23, 37))
    out = {}
    styles = {
        "bypass": e.BYPASS,
        "reset": e.RESET,
        "terminate": e.TERMINATE,
        "causal": e.CAUSAL,
        "predictable": e.PREDICTABLE,
        "segmentation": e.SEGMENTATION,
        "bypass_terminate": e.BYPASS | e.TERMINATE,
        "every": 63,
    }
    for name, style in styles.items():
        out[f"style_{name}"] = e.encode([g], e.Options(style=style))
    wide = picture((23, 37), "u2")
    out["style_bypass16"] = e.encode([wide], e.Options(style=e.BYPASS, bits=16))
    out["style_every16"] = e.encode([wide], e.Options(style=63, bits=16))
    out["markers"] = e.encode([g], e.Options(starts=True, ends=True))
    out["markers_start"] = e.encode([g], e.Options(starts=True, parts=2))
    out["heads_main"] = e.encode([g], e.Options(headers="PPM", parts=2))
    out["heads_tile"] = e.encode([g], e.Options(headers="PPT", parts=1, ends=True))
    out["region"] = e.encode([g], e.Options(components={0: e.Component(region=9)}))
    three = [picture((20, 22), seed=k) for k in range(3)]
    own = {
        1: e.Component(levels=1, style=e.CAUSAL, block=(3, 3)),
        2: e.Component(guard=3, region=8),
    }
    out["own_coding"] = e.encode(three, e.Options(components=own))
    changes = ((0, 0, 1, 1, 3, 0), (1, 1, 1, 3, 3, 4), (0, 0, 1, 3, 3, 1))
    out["changes"] = e.encode(three, e.Options(changes=changes))
    out["order_rare"] = e.encode(three, e.Options(order=4, levels=3))
    out["signed16"] = e.encode([wide.astype("i4") - 30000], e.Options(bits=16, signed=True))
    out["rgb16"] = e.encode([p.astype("i4") * 200 for p in three], e.Options(bits=16))
    out["bits12"] = e.encode([g.astype("i4") * 9], e.Options(bits=12))
    out["halves"] = e.encode([three[0], three[1][:10, :11], three[2][:10, :11]], e.Options(steps=((1, 1), (2, 2), (2, 2))))  # fmt: skip
    out["stretched"] = e.encode([g], e.Options(steps=((2, 3),)))
    return out


def build(folder: Path) -> None:
    for name, data in {**gray(), **colours()}.items():
        (folder / f"k_{name}.jp2").write_bytes(data)
    for name, data in rare().items():
        (folder / f"k_{name}.j2k").write_bytes(data)
    g = picture((23, 17))
    stream = saved(g, "j2k")
    for name, data in {
        "stream.j2k": stream,
        "stream.jpt": stream,
        "stream.J2K": stream,
        "stream_as.jp2": stream,
        "file_as.j2k": saved(g),
        "cut.j2k": stream[: len(stream) // 2],
        "cut_end.j2k": stream[:-2],
        "cut_head.j2k": stream[:60],
        "cut.jp2": saved(g)[:-30],
        "cut_tiles.j2k": saved(picture((150, 201)), "j2k", tile_size=(64, 50))[:-4000],
    }.items():
        (folder / f"k_{name}").write_bytes(data)
