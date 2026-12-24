# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E401, E701, E702, I001, SIM115
"""The images the calls name, written into the working folder."""

import numpy as np, nibabel as nib

rng = np.random.default_rng(5)


def aff(z, ax=0.3, ay=0.1, o=(-9, -11, -7)):
    cz, sz, cx, sx = np.cos(ax), np.sin(ax), np.cos(ay), np.sin(ay)
    r = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]) @ np.array(
        [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]
    )
    a = np.eye(4)
    a[:3, :3] = r @ np.diag(z)
    a[:3, 3] = o
    return a


A = aff((1.5, 1.2, 2.0))
B = aff((1.1, 1.4, 1.7), -0.2, 0.25, (-8, -9, -6))


def save(n, d, a, intent=None, zoom=None):
    im = nib.Nifti1Image(d, a)
    h = im.header
    h.set_xyzt_units("mm", "sec")
    h.set_qform(a, 1)
    h.set_sform(a, 1)
    if intent:
        h["intent_code"] = intent
    if zoom:
        h["pixdim"][4 : 4 + len(zoom)] = zoom
    nib.save(im, n)


sh = (12, 14, 10)
save("s3.nii.gz", rng.uniform(0, 100, sh).astype("f4"), A)
save("r3.nii.gz", np.zeros((13, 11, 9), "f4"), B)
save("v3.nii.gz", rng.normal(0, 2, (*sh, 1, 3)).astype("f4"), A, 1007)
save("m5.nii.gz", rng.normal(0, 9, (*sh, 1, 5)).astype("f4"), A, 1007)
# tensors, lower triangular order in NIfTI
q = rng.normal(size=(*sh, 3, 3))
t = np.einsum("...ij,...kj->...ik", q, q) * 1e-3 + np.eye(3) * 2e-4
t[:2] = 0
L = np.stack(
    [t[..., 0, 0], t[..., 1, 0], t[..., 1, 1], t[..., 2, 0], t[..., 2, 1], t[..., 2, 2]], -1
)[..., None, :]
save("t3.nii.gz", L.astype("f4"), A, 1005)
save("ts.nii.gz", rng.uniform(0, 100, (*sh, 4)).astype("f4"), A, None, (2.5,))
save("d5.nii.gz", rng.uniform(0, 100, (*sh, 1, 4)).astype("f4"), A, None, (2.5, 3.5))
save("d5b.nii.gz", rng.uniform(0, 100, (*sh, 3, 4)).astype("f4"), A, None, (2.5, 3.5))
D2 = np.diag([1.5, 1.2, 1, 1.0])
D2[:2, 3] = [-9, -8]
save("s2.nii.gz", rng.uniform(0, 100, (24, 20)).astype("f4"), D2)
E2 = np.diag([1.1, 1.3, 1, 1.0])
E2[:2, 3] = [-8, -7]
save("r2.nii.gz", np.zeros((19, 23), "f4"), E2)
save("v2.nii.gz", rng.normal(0, 2, (24, 20, 1, 1, 2)).astype("f4"), D2, 1007)
save("t2.nii.gz", rng.uniform(0, 100, (24, 20, 5)).astype("f4"), D2)
save("m2.nii.gz", rng.normal(0, 2, (24, 20, 1, 1, 4)).astype("f4"), D2, 1007)
save("d52.nii.gz", rng.uniform(0, 100, (24, 20, 1, 1, 4)).astype("f4"), D2)
save("v4.nii.gz", rng.normal(0, 2, (*sh, 3, 4)).astype("f4"), A, 1007, (2.5,))
save("r4.nii.gz", np.zeros((13, 11, 9, 5), "f4"), B, None, (1.7,))
save("m4.nii.gz", rng.normal(0, 2, (*sh, 3, 3)).astype("f4"), A, 1007, (2.5,))
open("rot3.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: Euler3DTransform_double_3_3\nParameters: 0.3 -0.2 0.5 1 -2 0.5\nFixedParameters: 1 2 3 0\n"
)
open("rot3b.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: Euler3DTransform_double_3_3\nParameters: -0.4 0.6 0.1 0 1 0.25\nFixedParameters: 0 0 0 0\n"
)
open("aff3.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\nParameters: 1.1 0.1 -0.05 -0.2 0.9 0.15 0.05 0.1 1.05 1 -1 0.5\nFixedParameters: 1 2 3\n"
)
open("rot2.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: Euler2DTransform_double_2_2\nParameters: 0.3 1 -2\nFixedParameters: 1 2\n"
)
open("aff2.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_2_2\nParameters: 1.1 0.1 -0.2 0.9 1 -1\nFixedParameters: 1 2\n"
)
open("aff4.txt", "w").write(
    "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_4_4\nParameters: 1.1 0.1 -0.05 0 -0.2 0.9 0.15 0 0.05 0.1 1.05 0.1 0 0 0.1 1.02 1 -1 0.5 0.3\nFixedParameters: 1 2 3 0.5\n"
)
# fields
g = np.meshgrid(*(np.arange(n) for n in sh), indexing="ij")
f = np.stack(
    [1.5 * np.sin(g[1] / 3), 1.2 * np.cos(g[0] / 4), 0.8 * np.sin(g[2] / 2 + g[0] / 5)], -1
)[..., None, :]
save("w3.nii.gz", f.astype("f4"), A, 1007)
g = np.meshgrid(np.arange(24), np.arange(20), indexing="ij")
save(
    "w2.nii.gz",
    np.stack([1.5 * np.sin(g[1] / 3), 1.2 * np.cos(g[0] / 4)], -1)[:, :, None, None, :].astype(
        "f4"
    ),
    D2,
    1007,
)
g = np.meshgrid(*(np.arange(n) for n in (*sh, 4)), indexing="ij")
save(
    "w4.nii.gz",
    np.stack(
        [
            1.5 * np.sin(g[1] / 3),
            1.2 * np.cos(g[0] / 4),
            0.8 * np.sin(g[2] / 2 + g[0] / 5),
            0.3 * np.cos(g[3] + g[0] / 7),
        ],
        -1,
    ).astype("f4"),
    A,
    1007,
    (2.5,),
)
# Integer images, labels, and images of several components with a scale in their header.
save("q2.nii.gz", rng.integers(-200, 900, (24, 20)).astype("i2"), D2)
save("l2.nii.gz", rng.integers(0, 4, (24, 20)).astype("i2"), D2)
save("l4.nii.gz", rng.integers(0, 4, (*sh, 4)).astype("u1"), A, None, (2.5,))


def scaled(n, d, intent, slope, inter):
    import gzip

    save(n, d, A, intent)
    raw = bytearray(gzip.open(n).read())
    raw[112:120] = np.array([slope, inter], "<f4").tobytes()
    with gzip.open(n, "wb") as f:
        f.write(bytes(raw))


vi = rng.integers(-50, 50, (*sh, 1, 3)).astype("i2")
save("vi3.nii.gz", vi, A, 1007)
scaled("vis3.nii.gz", vi, 1007, 0.5, 1.0)
scaled("vs3.nii.gz", rng.normal(0, 2, (*sh, 1, 3)).astype("f4"), 1007, 2.0, 1.0)
scaled("ts3.nii.gz", L.astype("f4"), 1005, 2.0, 0.0)
