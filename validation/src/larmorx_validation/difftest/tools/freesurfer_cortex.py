# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of ``crates/larmorx-fs-cortex`` under random testing: `mri_segreg`, `bbregister`, `tkregister2_cmdl`, `mri_vol2surf`,
`mri_surf2surf`, `mri_label2vol`, `mris_preproc`, `mri_surfcluster` and `mri_fwhm`, by their implementers (FreeSurfer's programs are run, never opened).

A case is a line of options as the program's suite draws them, in a folder made for the case from a seed: another moving volume (its
grid's size, voxels, axes, turn and centre, its contrast, noise, frames and the type of its values), other registrations to begin with,
for `tkregister2_cmdl` other targets, for `mri_vol2surf` volumes of any grid and type and another subject's sphere, for `mri_label2vol` any grid, labels, regions and segmentations, for `mris_preproc` other measures, maps, volumes and spheres of a group,
for `mri_surfcluster` other maps, masks, surfaces and simulations, for `mri_fwhm` a series of any grid, voxel size, length and roughness, its masks and regressors. The suite's own comparison decides
(:func:`larmorx_validation.parity.freesurfer_lines.compare`): with ``reproduce`` everything as FreeSurfer's, by default the same
or the defect named.
"""

from __future__ import annotations

import importlib
import itertools
import shlex
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group, recipe_id, required

TYPES = {"uint8": np.uint8, "int16": np.int16, "int32": np.int32, "float32": np.float32}


def _suite(name: str):
    return importlib.import_module(f"larmorx_validation.parity.{name}")


def _axes(r: np.random.Generator) -> np.ndarray:
    """An order and direction of the axes near which a scan lies, turned by up to some ten degrees."""
    order = list(itertools.permutations(range(3)))[r.integers(6)]
    axes = np.eye(3)[:, order] * r.choice([-1.0, 1.0], 3)
    return _suite("freesurfer_tkregister2").turned(*r.uniform(-0.2, 0.2, 3)) @ axes


def _grid(r: np.random.Generator) -> tuple[tuple[int, ...], np.ndarray, np.ndarray, np.ndarray]:
    size = np.round(r.uniform(2, 4.5, 3) if r.random() < 0.5 else np.full(3, r.uniform(2, 4)), 2)
    shape = tuple(int(n) for n in np.clip(r.uniform(70, 130, 3) / size, 6, 44))
    return shape, _axes(r), size, np.round(r.uniform(-8, 8, 3), 2)


def _registration(r: np.random.Generator, subject: str, small: float = 0.08) -> str:
    """A ``register.dat`` a few degrees and millimetres from the headers', of one of the three methods."""
    m = _suite("freesurfer_tkregister2").turned(*r.uniform(-small, small, 3))
    rows = np.c_[m, r.uniform(-4, 4, 3)]
    text = "".join(" ".join(f"{x:.6f}" for x in row) + "\n" for row in rows)
    end = r.choice(["round\n", "tkregister\n", "floor\n", ""])
    return f"{subject}\n3\n3\n0.15\n{text}0 0 0 1\n{end}"


def _functional(folder: Path, r: np.random.Generator) -> None:
    """Another ``bold.mgz``, ``t1.mgz``, ``four.mgz``, ``bold.nii.gz`` and ``short.mgz`` around the subject's surfaces, and ``tk.dat``, ``round.dat``."""
    import nibabel as nib

    shape, axes, size, shift = _grid(r)
    a = np.eye(4)
    a[:3, :3] = axes * size
    a[:3, 3] = np.array((3, -4, 5)) + shift - a[:3, :3] @ (np.array(shape) / 2)
    ijk = np.stack(np.meshgrid(*map(np.arange, shape), indexing="ij"), -1).reshape(-1, 3)
    at = ijk @ a[:3, :3].T + a[:3, 3] - (3, -4, 5)
    depth = np.full(len(at), -99.0)
    for h in ("lh", "rh"):
        v = nib.freesurfer.read_geometry(folder / f"s1/surf/{h}.white")[0]
        c = v.mean(0)
        for k in range(0, len(at), 4000):
            d2 = ((at[k : k + 4000, None] - v[None]) ** 2).sum(-1)
            i = d2.argmin(1)
            inside = np.linalg.norm(v[i] - c, axis=1) > np.linalg.norm(at[k : k + 4000] - c, axis=1)
            depth[k : k + 4000] = np.maximum(depth[k : k + 4000], np.where(inside, 1, -1) * np.sqrt(d2.min(1)))  # fmt: skip
    tissue = np.select([depth > 0, depth > -r.uniform(2, 5)], [0, 1], 2)
    noise = r.uniform(0, 15)
    for name, levels in (("bold", (70.0, 130.0, 20.0)), ("t1", (140.0, 90.0, 10.0))):
        kind = TYPES[str(r.choice(list(TYPES)))]
        v = np.array(levels)[tissue] + r.normal(0, noise, len(at))
        v = np.where(depth > -r.uniform(8, 20), v, 0).clip(0, 255).reshape(shape)
        nib.save(nib.MGHImage(v.astype(kind), a), folder / f"{name}.mgz")
        if name == "bold":
            four = np.stack([v * (1 + 0.1 * k) + r.normal(0, 1, shape) for k in range(4)], -1)
            nib.save(nib.MGHImage(four.astype(np.float32), a), folder / "four.mgz")
            nib.save(nib.MGHImage(np.round(v - 60).astype(np.int16), a), folder / "short.mgz")
            nib.save(nib.Nifti1Image(v.astype(kind), a), folder / "bold.nii.gz")
            shift_map = r.normal(0.4, 0.4, shape).astype(np.float32)
            nib.save(nib.MGHImage(shift_map, a), folder / "vsm.mgz")
    # (a registration that leads into the volume: the headers', moved a little)
    kt, km = _suite("freesurfer_segreg").geometry(), tkregister(shape, size)
    ko = tkregister((64, 64, 64), np.full(3, 2.0))
    base = km @ np.linalg.inv(a) @ kt @ np.linalg.inv(ko)
    for name in ("tk", "round"):
        text = _registration(r, "s1").splitlines(True)
        m = np.eye(4)
        m[:3] = [[float(x) for x in row.split()] for row in text[4:7]]
        rows = [" ".join(f"{x:.6f}" for x in row) + "\n" for row in (m @ base)[:3]]
        end = {"tk": "tkregister\n", "round": "round\n"}[name]
        (folder / f"{name}.dat").write_text("".join([*text[:4], *rows, "0 0 0 1\n", end]))


def tkregister(shape: tuple[int, ...], size: np.ndarray) -> np.ndarray:
    """tkregister's matrix of a grid."""
    (w, h, d), (x, y, z) = shape, size
    return np.array([[-x, 0, 0, w * x / 2], [0, 0, z, -d * z / 2], [0, -y, 0, h * y / 2], [0, 0, 0, 1]])  # fmt: skip


def _headers(folder: Path, r: np.random.Generator) -> None:
    """Other volumes, registrations and matrices for `tkregister2_cmdl`."""
    suite = _suite("freesurfer_tkregister2")
    for name in ("mov.mgz", "plus.nii.gz", "whole.nii", "s2/mri/orig.mgz", "s3/mri/orig.mgz"):
        suite.header(folder / name, *_grid(r))
    for name in ("tk", "round", "floor", "bare"):
        (folder / f"{name}.dat").write_text(_registration(r, "s2", 0.7))
    rows = "\n".join(_registration(r, "x", 0.5).splitlines()[4:8]) + "\n"
    (folder / "matrix").write_text(rows)
    scaled = np.array([[float(x) for x in row.split()] for row in rows.splitlines()])
    scaled[:3, :3] *= r.uniform(0.3, 2)
    (folder / "v2v").write_text("\n".join(" ".join(f"{x:.6f}" for x in row) for row in scaled) + "\n")  # fmt: skip
    for name, kind in (("vox.lta", 0), ("ras.lta", 1), ("tkr.lta", 14)):
        suite.write_lta(folder / name, folder / "mov.mgz", folder / "s2/mri/orig.mgz", kind)


def _sampled(folder: Path, r: np.random.Generator) -> None:
    """Other volumes for `mri_vol2surf`: another grid, now and then with numbers that are none, a map and registrations of its size; another
    turn of the second subject's sphere."""
    import nibabel as nib

    suite = _suite("freesurfer_vol2surf")
    shape, axes, size, shift = _grid(r)
    a = np.eye(4)
    a[:3, :3] = axes * size
    a[:3, 3] = np.array((3, -4, 5)) + shift - a[:3, :3] @ (np.array(shape) / 2)
    v = r.normal(r.uniform(-50, 300), r.uniform(1, 90), (*shape, 3)).astype(np.float32)
    nib.save(nib.MGHImage(v, a), folder / "g.mgz")
    nib.save(nib.MGHImage(v[..., 0], a), folder / "one.mgz")
    for name in ("i", "u"):
        kind = TYPES[str(r.choice(list(TYPES)))]
        low = 0 if kind is np.uint8 else -30000
        nib.save(nib.MGHImage(np.round(v).clip(low, 255 - low).astype(kind), a), folder / f"{name}.mgz")  # fmt: skip
    nib.save(nib.Nifti1Image(np.round(v).clip(-30000, 30000).astype(np.int16), a), folder / "f.nii.gz")  # fmt: skip
    odd = v.copy()
    if r.random() < 0.5:
        some = r.random(v.shape) < 0.01
        odd[some] = r.choice(np.array([np.nan, np.inf, -np.inf], np.float32), some.sum())
    nib.save(nib.MGHImage(odd, a), folder / "f.mgz")
    # (a map with holes)
    map_ = np.where(r.random(shape) < 0.02, 0, r.normal(0.4, 0.8, shape)).astype(np.float32)
    nib.save(nib.MGHImage(map_, a), folder / "vsm.mgz")
    suite.registrations(folder)
    unit, faces = suite.ball(2)
    for h in ("lh", "rh"):
        at = 100 * unit @ suite.turned(tuple(r.uniform(-20, 20, 3)))
        suite.surface(folder / f"s2/surf/{h}.sphere.reg", at, faces)


def _mapped(folder: Path, r: np.random.Generator) -> None:
    """Other spheres and values for `mri_surf2surf`: a subject of another number of vertices, every sphere turned and moved a little, values
    with holes and now and then with numbers that are none, a selective average, other areas of a group."""
    import nibabel as nib

    suite = _suite("freesurfer_surf2surf")
    counts = {"s1": 3, "s2": int(r.choice([1, 2, 2, 4])), "s3": 3}
    for s, level in counts.items():
        unit, faces = suite.ball(level)
        turn = suite.turned(tuple(r.uniform(-15, 15, 3)))
        noise = r.choice([0, 0, 1e-3, 0.03])
        if s == "s2" and level != 2:
            suite.person(folder / s, r, level, (0, 0, 0))
            suite.more(folder / s, level, r)
        for h in ("lh", "rh"):
            at = 100 * (unit + r.normal(0, noise, unit.shape)) @ turn
            suite.surface(folder / f"{s}/surf/{h}.sphere.reg", at, faces)
    n = 10 * 4 ** counts["s2"] + 2
    v = r.normal(r.uniform(-9, 9), r.uniform(0.1, 9), (642, 1, 1, 3)).astype(np.float32)
    v[r.random(v.shape[:3]) < r.uniform(0, 0.4)] = 0
    save = lambda name, x: nib.save(nib.MGHImage(x, np.eye(4)), folder / name)  # noqa: E731
    save("v1.mgh", v)
    save("one.mgh", v[..., 0])
    frames = int(r.integers(2, 21))
    save("v2.mgh", r.normal(0, 3, (n, 1, 1, frames)).astype(np.float32))
    save("v1.mgz", v.reshape(6, 107, 1, 3, order="F"))
    odd = v.copy()
    some = r.random(v.shape) < 0.01
    odd[some] = r.choice(np.array([np.nan, np.inf, -np.inf, -0.0], np.float32), some.sum())
    save("odd.mgh", odd)
    suite.selective(folder, r)


def _labelled(folder: Path, r: np.random.Generator) -> None:
    """Other templates, labels, regions, segmentations and registrations for `mri_label2vol`: a grid turned any way, its voxels as large as
    they come, points so close that a voxel holds several labels, regions and segmentations of other shapes."""
    import nibabel as nib

    suite = _suite("freesurfer_label2vol")
    shape, axes, size, shift = _grid(r)
    size = size * r.choice([0.8, 1, 1.7])
    a = np.eye(4)
    a[:3, :3] = axes * size
    a[:3, 3] = np.array((3, -4, 5)) + shift - a[:3, :3] @ (np.array(shape) / 2)
    v = r.integers(0, 200, shape)
    for name, kind in (("t", np.uint8), ("t-float", np.float32), ("t-short", np.int16), ("t-int", np.int32)):  # fmt: skip
        nib.save(nib.MGHImage(v.astype(kind), a), folder / f"{name}.mgz")
    nib.save(nib.MGHImage(np.stack((v, v), -1).astype(np.int32), a), folder / "t-frames.mgz")
    nib.save(nib.Nifti1Image(v.astype(np.int16), a), folder / "t.nii.gz")
    suite.labels(folder, r, int(r.integers(20, 4000)), float(r.uniform(3, 20)))
    suite.annotations(folder, r)
    suite.segmentations(folder, r, float(r.uniform(0.5, 1.6)))
    # (from a label's coordinates to the template's by the headers, then moved a little)
    own = tkregister((64, 64, 64), np.full(3, 2.0))
    base = tkregister(shape, size) @ np.linalg.inv(a) @ suite.geometry() @ np.linalg.inv(own)
    text = _registration(r, "s1").splitlines(True)
    m = np.array([[float(x) for x in row.split()] for row in [*text[4:7], "0 0 0 1"]]) @ base
    rows = [" ".join(f"{x:.6f}" for x in row) + "\n" for row in m[:3]]
    (folder / "tk.dat").write_text("".join([*text[:4], *rows, "0 0 0 1\nround\n"]))


def _group(folder: Path, r: np.random.Generator) -> None:
    """Other values of a group for `mris_preproc`: the subjects' measures and labels' codes, maps made before, files of values, volumes of any grid, the
    subjects' registered spheres turned otherwise."""
    import nibabel as nib

    from larmorx_validation.parity.freesurfer_segreg import ball
    from larmorx_validation.parity.freesurfer_vol2surf import surface, turned, volumes

    unit, faces = ball(3)
    for s in ("s1", "s3"):
        for at in (folder / s, folder / s / "xhemi"):
            for h in ("lh", "rh"):
                for name in ("thickness", "area", "volume", "depth"):
                    v = r.gamma(2, r.choice([0.1, 1, 400]), 642) * (
                        r.random(642) > r.choice([0, 0.2])
                    )
                    nib.freesurfer.write_morph_data(at / f"surf/{h}.{name}", v.astype(np.float32))
                for name in ("sphere.reg", "s2.sphere.reg"):
                    surface(
                        at / f"surf/{h}.{name}",
                        100 * unit @ turned(tuple(r.normal(0, 9, 3))),
                        faces,
                    )
                made = r.normal(0, 3, 642).astype(np.float32) * (r.random(642) > 0.1)
                nib.save(
                    nib.MGHImage(made[:, None, None].astype(np.float32), np.eye(4)),
                    at / f"surf/{h}.made.mgh",
                )
                codes = r.integers(0, r.integers(1, 40), 642).astype(np.float32)
                nib.save(nib.MGHImage(codes[:, None, None], np.eye(4)), at / f"label/{h}.codes.mgz")
                nib.freesurfer.write_morph_data(at / f"label/{h}.codes", codes)
    for name in ("v1", "one"):
        v = r.normal(0, 1, (642, 1, 1, int(r.integers(1, 4)))).astype(np.float32)
        v = v if name == "v1" and v.shape[-1] > 1 else v[..., 0]
        nib.save(nib.MGHImage(v, np.eye(4)), folder / f"{name}.mgh")
    volumes(folder, r, tuple(int(x) for x in r.integers(6, 24, 3)), "-all")
    volumes(folder, r, tuple(int(x) for x in r.integers(4, 16, 3)), "")


def _clustered(folder: Path, r: np.random.Generator) -> None:
    """Other maps for `mri_surfcluster` (hills and hollows over noise, some values that are no numbers), masks, maps of the smoothness, white
    surfaces dented and stretched, a group's areas, files of simulations."""
    import nibabel as nib

    from larmorx_validation.parity.freesurfer_segreg import ball
    from larmorx_validation.parity.freesurfer_vol2surf import surface

    suite = _suite("freesurfer_surfcluster")
    save = lambda name, v: nib.save(nib.MGHImage(v.reshape((-1, 1, 1, *v.shape[1:]), order="F").astype(np.float32), np.eye(4)), folder / name)  # noqa: E731  # fmt: skip
    for s, level in (("s1", 3), ("s2", 2), ("s3", 3)):
        unit, faces = ball(level)
        for h in ("lh", "rh"):
            dent = 1 + 0.2 * np.sin(unit @ r.normal(0, 3, (3, 4))).mean(1)
            at = unit * dent[:, None] * r.uniform(8, 60, 3) + r.normal(0, 9, 3)
            surface(folder / f"{s}/surf/{h}.white", at, faces)
    unit, _ = ball(3)
    frames = [suite.blobs(r, unit, int(r.integers(1, 30))) + r.normal(0, r.uniform(0, 1), 642) for _ in range(3)]  # fmt: skip
    sig = np.column_stack(frames)
    if r.random() < 0.3:
        sig[r.random(sig.shape) < 0.02] = r.choice([np.nan, np.inf, -np.inf, -0.0, 0.0])
    save("sig.mgh", sig)
    one = sig[:, 0].astype(np.float32)
    save("odd.mgh", np.where(r.random(642) < 0.05, np.nan, one))
    save("noise.mgh", np.round(r.normal(0, 2, 642) * 4) / 4)
    save("sig2.mgh", suite.blobs(r, ball(2)[0], int(r.integers(1, 9))))
    save("mask.mgh", r.normal(0, 1, 642))
    save("wide.mgh", r.gamma(3, 2, 642) * (r.random(642) > 0.05))
    save("s3/surf/lh.white.avg.area.mgh", r.gamma(9, 0.5, 642))
    nib.freesurfer.write_morph_data(folder / "s1/surf/lh.sig", np.nan_to_num(one, posinf=9, neginf=-9))  # fmt: skip
    least = {k: {} for k in ("a", "b", "tiny", "huge", "one", "long", "near")}
    least |= {k: {"threshsign": f"{v}.000000", "thresh": f"{r.uniform(0.4, 3):.6f}"} for k, v in (("pos", 1), ("neg", -1))}  # fmt: skip
    for k, (name, said) in enumerate(least.items()):
        count = 1 if name == "one" else int(r.integers(2, 500))
        suite.simulations(folder / f"{name}.csd", r, count, 10 ** r.uniform(0, 4.5), k + 1, **said)


def _series(folder: Path, r: np.random.Generator) -> None:
    """Another series for `mri_fwhm` in every type, with its masks and regressors: its grid, its voxels, its length and how rough it is."""
    grid = tuple(int(n) for n in r.integers(5, 26, 3))
    sizes = tuple(np.round(r.uniform(0.7, 4.5, 3) if r.random() < 0.6 else np.full(3, r.uniform(0.7, 4)), 3))  # fmt: skip
    _suite("freesurfer_fwhm").volumes(folder, r, grid, sizes, int(r.integers(10, 24)), float(r.uniform(0, 1.5)))  # fmt: skip


def _tool(name: str, title: str, module: str, world, weight: float, timeout: float) -> Tool:
    def draw(d: gen.Draw) -> dict:
        seed = int(d.rng.integers(2**31))
        r = np.random.default_rng(seed)
        line = _suite(module).draw(r, None)
        words = shlex.split(line)
        while "=" in words[0] and not words[0].startswith("-"):
            words.pop(0)
        groups: list[list[str]] = []
        for w in words:
            if w.startswith("--"):
                groups.append([])
            groups[-1].append(w)
        kept = ("--mov", "--out-reg", "--reg", "--s", "--regheader", "--init-reg", "--bold", "--t1", "--targ", "--hemi", "--o", "--srcsubject", "--trgsubject", "--srchemi", "--trghemi", "--sval", "--tval", "--tval-xyz", "--temp", "--seg", "--annot", "--identity", "--fill-ribbon", "--defects", "--f", "--fsgd", "--qdec", "--iv", "--is", "--meas", "--label", "--cache-in", "--in", "--subject", "--surfpath", "--thmin", "--fdr", "--csd", "--sum", "--i", "--so")  # fmt: skip
        return {
            "groups": [(required if g[0] in kept else group)(g[0].lstrip("-"), *g) for g in groups],
            "options": [g[0] for g in groups],
            "extra": {"world": seed},
        }

    def case(recipe: dict, impl: str, **kw):
        from larmorx_validation.parity.harness import Case

        del impl, kw
        return Case(recipe_id(recipe), "random", "a line drawn, in a folder made for it", ("recipe", recipe))  # fmt: skip

    def run_case(case, checks) -> None:
        from larmorx_validation.parity.freesurfer_lines import compare

        suite = _suite(module)
        recipe = case.payload[1]

        def fill(folder: Path) -> None:
            suite.fill(folder)
            world(folder, np.random.default_rng(recipe["extra"]["world"] + 1))

        line = suite.lines(shlex.join(arguments(recipe)))[0]
        if home := getattr(suite, "with_home", None):
            line = home([line])[0]
        maker = getattr(suite, "subject", None) or _suite("freesurfer_lines").folder
        with maker(fill) as at:
            problem, how = compare(suite.PROGRAM, line, at, **suite.LINES.more)
        checks("as FreeSurfer's, or a defect named", not problem, metric="problem", value=int(bool(problem)), threshold=0, detail=problem[:1500])  # fmt: skip
        checks("how it compares", True, metric="how", value=how or problem[:80], threshold="reported")  # fmt: skip

    def unavailable() -> str:
        return _suite("freesurfer_file_names").available()

    return Tool(
        name=name, title=title, suite=_suite_name(module), implementations=("clean-room",), draw=draw, case=case, run=lambda impl: run_case,
        exact=lambda impl: False, exact_checks=(), timeout=timeout, weight=weight, unavailable=unavailable, family="freesurfer",
    )  # fmt: skip


def _suite_name(module: str) -> str:
    return {"freesurfer_segreg": "freesurfer-segreg", "freesurfer_bbregister": "freesurfer-bbr", "freesurfer_tkregister2": "freesurfer-tkreg", "freesurfer_vol2surf": "freesurfer-vol2surf", "freesurfer_surf2surf": "freesurfer-surf2surf", "freesurfer_label2vol": "freesurfer-label2vol", "freesurfer_mris_preproc": "freesurfer-preproc", "freesurfer_surfcluster": "freesurfer-surfcluster", "freesurfer_fwhm": "freesurfer-fwhm"}[module]  # fmt: skip


SEGREG = _tool("freesurfer-mri-segreg-clean-room", "mri_segreg (the clean room)", "freesurfer_segreg", _functional, 1.0, 600)  # fmt: skip
BBREGISTER = _tool("freesurfer-bbregister-clean-room", "bbregister (the clean room)", "freesurfer_bbregister", _functional, 1.0, 900)  # fmt: skip
TKREGISTER2 = _tool("freesurfer-tkregister2-clean-room", "tkregister2_cmdl (the clean room)", "freesurfer_tkregister2", _headers, 0.5, 300)  # fmt: skip
VOL2SURF = _tool("freesurfer-mri-vol2surf-clean-room", "mri_vol2surf (the clean room)", "freesurfer_vol2surf", _sampled, 1.0, 300)  # fmt: skip
SURF2SURF = _tool("freesurfer-mri-surf2surf-clean-room", "mri_surf2surf (the clean room)", "freesurfer_surf2surf", _mapped, 1.0, 300)  # fmt: skip
LABEL2VOL = _tool("freesurfer-mri-label2vol-clean-room", "mri_label2vol (the clean room)", "freesurfer_label2vol", _labelled, 1.0, 300)  # fmt: skip
PREPROC = _tool("freesurfer-mris-preproc-clean-room", "mris_preproc (the clean room)", "freesurfer_mris_preproc", _group, 1.0, 600)  # fmt: skip
SURFCLUSTER = _tool("freesurfer-mri-surfcluster-clean-room", "mri_surfcluster (the clean room)", "freesurfer_surfcluster", _clustered, 1.0, 300)  # fmt: skip
FWHM = _tool("freesurfer-mri-fwhm-clean-room", "mri_fwhm (the clean room)", "freesurfer_fwhm", _series, 1.0, 300)  # fmt: skip
