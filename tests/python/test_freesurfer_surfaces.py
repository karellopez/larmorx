# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mris_inflate``: its clean room by the function that is written from
the program's description: surfaces as files and in memory, its choices and its refusals."""

import itertools

import numpy as np
import pytest

import larmorx as lx
from larmorx.freesurfer import Surface


def octahedron(n):
    """A closed surface: an octahedron of side ``n`` cut into triangles, a little dented."""
    number, faces = {}, []
    for side in itertools.product((1, -1), repeat=3):

        def of(i, j, s=side):
            return number.setdefault((s[0] * i, s[1] * j, s[2] * (n - i - j)), len(number))

        for i, j in itertools.product(range(n), repeat=2):
            if i + j < n:
                new = [(of(i, j), of(i + 1, j), of(i, j + 1))]
                if i + j < n - 1:
                    new.append((of(i + 1, j), of(i + 1, j + 1), of(i, j + 1)))
                turned = side[0] * side[1] * side[2] < 0
                faces += [(a, c, b) if turned else (a, b, c) for a, b, c in new]
    at = np.array(list(number), float)
    at = at * (1 + 0.2 * (at[:, :1] > 1))
    return Surface(at.astype(np.float32), np.array(faces, np.int32), "lh")


def inflate(*args, **options):
    return lx.freesurfer.mris_inflate(*args, implementation="clean-room", **options)


def test_in_memory_and_as_files(tmp_path):
    given = octahedron(5)
    done = inflate(given, steps=2)
    assert done.output.vertices.shape == given.vertices.shape and done.implementation.kind == "clean-room"  # fmt: skip
    np.testing.assert_array_equal(done.output.faces, given.faces)
    assert abs(done.sulcal_depth.mean()) < 1e-6 and done.sulcal_depth.std() > 0
    # the box is centred on 0
    np.testing.assert_allclose(done.output.vertices.min(0) + done.output.vertices.max(0), 0, atol=1e-5)  # fmt: skip
    files = inflate(given, tmp_path / "lh.out", steps=2, sulc="depth", n_threads=3)
    assert (files.output, files.sulcal_depth) == (tmp_path / "lh.out", tmp_path / "lh.depth")
    np.testing.assert_array_equal(lx.freesurfer.read_surface(files.output).vertices, done.output.vertices)  # fmt: skip
    np.testing.assert_array_equal(lx.freesurfer.read_values(files.sulcal_depth), done.sulcal_depth)
    assert sorted(p.name for p in tmp_path.iterdir()) == ["lh.depth", "lh.out"]
    assert inflate(tmp_path / "lh.out", steps=1, save_sulc=False).sulcal_depth is None


def test_a_name_in_the_current_folder(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    lx.freesurfer.write_surface(octahedron(4), "lh.in")
    done = inflate("lh.in", "lh.out", steps=1)
    assert done.output.samefile(tmp_path / "lh.out") and done.sulcal_depth.samefile(tmp_path / "lh.sulc")  # fmt: skip


def test_the_hemisphere_by_its_flag(tmp_path):
    """``rh=True`` counts more than the surface's own side and the file's name: the depth is there."""
    given = octahedron(4)
    assert inflate(given, steps=1, rh=True).sulcal_depth.shape == (len(given.vertices),)
    lx.freesurfer.write_surface(given, tmp_path / "lh.in")
    done = inflate(tmp_path / "lh.in", tmp_path / "out", steps=1, rh=True)
    assert done.sulcal_depth == tmp_path / "rh.sulc" and done.sulcal_depth.is_file()


def test_the_sphere_and_the_mean():
    given = octahedron(4)
    plain = inflate(given, steps=1).sulcal_depth
    kept = inflate(given, steps=1, mm=True).sulcal_depth
    np.testing.assert_allclose(kept - kept.mean(), plain, atol=1e-6)
    large = Surface(given.vertices * 8, given.faces, "lh")
    r, r0 = (np.linalg.norm(a, axis=1) for a in (inflate(large, sphere=1.0, steps=20, scale=0).output.vertices, given.vertices))  # fmt: skip
    assert r.std() / r.mean() < r0.std() / r0.mean()


def test_refusals(tmp_path):
    given = octahedron(3)
    with pytest.raises(ValueError, match="rounding"):
        inflate(given, rounding="exact")
    with pytest.raises(ValueError, match="names a vertex that is not one"):
        inflate(Surface(given.vertices, given.faces + len(given.vertices), "lh"))
    with pytest.raises(RuntimeError, match="could not read surface file"):
        inflate(tmp_path / "lh.none")
    given.vertices[2, 1] = np.nan
    with pytest.raises(RuntimeError, match="vertex 2 y coordinate nan"):
        inflate(given)
