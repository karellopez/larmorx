# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.mris_inflate``: surfaces as files and in memory, its choices and its refusals."""

import itertools

import numpy as np
import pytest

import larmorx as lx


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
    return at * (1 + 0.2 * (at[:, :1] > 1)), np.array(faces)


def test_in_memory_and_as_files(tmp_path):
    at, faces = octahedron(5)
    done = lx.freesurfer.mris_inflate((at, faces), steps=2, hemisphere="lh")
    assert done.coordinates.shape == at.shape and done.coordinates.dtype == np.float32
    np.testing.assert_array_equal(done.faces, faces)
    assert abs(done.sulc.mean()) < 1e-6 and done.sulc.std() > 0
    # the box is centred on 0
    np.testing.assert_allclose(done.coordinates.min(0) + done.coordinates.max(0), 0, atol=1e-5)
    files = lx.freesurfer.mris_inflate((at, faces), tmp_path / "lh.out", steps=2, hemisphere="lh", sulc="depth", n_threads=3)  # fmt: skip
    np.testing.assert_array_equal(files.coordinates, done.coordinates)
    np.testing.assert_array_equal(files.sulc, done.sulc)
    assert sorted(p.name for p in tmp_path.iterdir()) == ["lh.depth", "lh.out"]
    again = lx.freesurfer.mris_inflate(tmp_path / "lh.out", steps=1, sulc=None)
    assert again.sulc is None


def test_the_sphere_and_the_mean():
    at, faces = octahedron(4)
    plain = lx.freesurfer.mris_inflate((at, faces), steps=1)
    kept = lx.freesurfer.mris_inflate((at, faces), steps=1, zero_mean=False)
    np.testing.assert_allclose(kept.sulc - kept.sulc.mean(), plain.sulc, atol=1e-6)
    ball = lx.freesurfer.mris_inflate((at * 8, faces), sphere=1.0, steps=20, rescale=False)
    r = np.linalg.norm(ball.coordinates, axis=1)
    assert r.std() / r.mean() < np.linalg.norm(at, axis=1).std() / np.linalg.norm(at, axis=1).mean()


def test_refusals(tmp_path):
    at, faces = octahedron(3)
    with pytest.raises(NotImplementedError, match="no replica"):
        lx.freesurfer.mris_inflate((at, faces), implementation="replica")
    with pytest.raises(ValueError, match="without a folder"):
        lx.freesurfer.mris_inflate((at, faces), sulc="a/b")
    with pytest.raises(ValueError, match="does not have"):
        lx.freesurfer.mris_inflate((at, faces + len(at)))
    with pytest.raises(RuntimeError, match="could not read surface file"):
        lx.freesurfer.mris_inflate(tmp_path / "lh.none")
    at[2, 1] = np.nan
    with pytest.raises(RuntimeError, match="vertex 2 y coordinate nan"):
        lx.freesurfer.mris_inflate((at, faces))
