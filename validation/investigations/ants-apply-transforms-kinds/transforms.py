# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E741, RUF005, SIM115
"""A transform file of every class ITK reads, written into the working folder."""

import os

import numpy as np

rng = np.random.default_rng(11)
C = {}


def f(x):
    return " ".join(repr(float(v)) for v in x)


def rnd(n, s=0.3):
    return list(np.round(rng.normal(0, s, n), 4))


def mat(d):
    return list(np.round(np.eye(d).ravel() + rng.normal(0, 0.1, d * d), 4))


for d in (2, 3, 4):
    c = rnd(d, 3)
    C[f"AffineTransform_{d}"] = (mat(d) + rnd(d, 1), c)
    C[f"MatrixOffsetTransformBase_{d}"] = (mat(d) + rnd(d, 1), c)
    C[f"ScaleTransform_{d}"] = ([1.2, 0.8, 1.1, 0.9][:d], c)
    C[f"TranslationTransform_{d}"] = (rnd(d, 1), [])
    C[f"IdentityTransform_{d}"] = ([], [])
c2, c3 = rnd(2, 3), rnd(3, 3)
C["CenteredAffineTransform_2"] = (mat(2) + rnd(2, 3) + rnd(2, 1), c2)
C["CenteredRigid2DTransform_2"] = ([0.3] + rnd(2, 3) + rnd(2, 1), c2)
C["CenteredSimilarity2DTransform_2"] = ([1.1, 0.3] + rnd(2, 3) + rnd(2, 1), c2)
C["Euler2DTransform_2"] = ([0.3] + rnd(2, 1), c2)
C["Rigid2DTransform_2"] = ([-0.2] + rnd(2, 1), c2)
C["Similarity2DTransform_2"] = ([0.9, 0.25] + rnd(2, 1), c2)
C["CenteredAffineTransform_3"] = (mat(3) + rnd(3, 3) + rnd(3, 1), c3)
C["CenteredEuler3DTransform_3"] = ([0.2, -0.1, 0.3] + rnd(3, 3) + rnd(3, 1), c3)
C["Euler3DTransform_3"] = ([0.2, -0.1, 0.3] + rnd(3, 1), c3)
v = [0.1, -0.2, 0.15]
C["ComposeScaleSkewVersor3DTransform_3"] = (
    v + rnd(3, 1) + [1.1, 0.9, 1.05] + [0.05, -0.02, 0.03],
    c3,
)
C["FixedCenterOfRotationAffineTransform_3"] = (mat(3) + rnd(3, 1), c3)
C["QuaternionRigidTransform_3"] = (v + [0.96] + rnd(3, 1), c3)
q, _ = np.linalg.qr(rng.normal(size=(3, 3)))
q = np.array([[np.cos(0.3), -np.sin(0.3), 0], [np.sin(0.3), np.cos(0.3), 0], [0, 0, 1]])
C["Rigid3DTransform_3"] = (list(q.ravel()) + rnd(3, 1), c3)
C["ScalableAffineTransform_3"] = (mat(3) + rnd(3, 1), c3)
C["ScaleLogarithmicTransform_3"] = ([0.2, -0.1, 0.05], c3)
C["ScaleSkewVersor3DTransform_3"] = (
    v + rnd(3, 1) + [1.1, 0.9, 1.05] + [0.05, -0.02, 0.03, 0.01, 0.04, -0.03],
    c3,
)
C["ScaleVersor3DTransform_3"] = (v + rnd(3, 1) + [1.1, 0.9, 1.05], c3)
C["Similarity3DTransform_3"] = (v + rnd(3, 1) + [1.1], c3)
C["VersorRigid3DTransform_3"] = (v + rnd(3, 1), c3)
C["VersorTransform_3"] = (v, c3)
C["AzimuthElevationToCartesianTransform_3"] = ([64, 64, 0.5, 0.5, 1.0, 0.0], [])
C["Rigid3DPerspectiveTransform_3_2"] = (v + rnd(3, 1), [])

os.makedirs("x", exist_ok=True)
for k, (p, fx) in C.items():
    base, d = k.split("_", 1)
    d2 = d.split("_")[-1]
    d1 = d.split("_")[0]
    open(f"x/{k}.txt", "w").write(
        f"#Insight Transform File V1.0\n#Transform 0\nTransform: {base}_double_{d1}_{d2}\nParameters: {f(p)}\nFixedParameters: {f(fx)}\n"
    )
I = {
    "2": ("s2.nii.gz", "r2.nii.gz"),
    "3": ("s3.nii.gz", "r3.nii.gz"),
    "4": ("ts.nii.gz", "r4.nii.gz"),
}
with open("c2.txt", "w") as o:
    for k in C:
        d = k.split("_")[1]
        i, r = I[d]
        t = f"x/{k}.txt"
        for tt in (t, f"[{t},1]"):
            o.write(f"-d {d} -i {i} -r {r} -t {tt} -v 1 -o {{o}}\n")
            o.write(f"-d {d} -i {i} -r {r} -t {tt} --float 1 -v 1 -o {{o}}\n")
            o.write(f"-d {d} -t {tt} -v 1 -o Linear[{{o}}.txt]\n")
            o.write(f"-d {d} -t {tt} -v 1 -o Linear[{{o}}.txt,1]\n")
            o.write(f"-d {d} -t {tt} -v 1 -o CompositeTransform[{{o}}.txt]\n")
            o.write(f"-d {d} -t {tt} --float 1 -o CompositeTransform[{{o}}.txt]\n")
        if d == "3":
            for e, j in (("6", "v3.nii.gz"), ("2", "t3.nii.gz")):
                for tt in (t, f"[{t},1]"):
                    o.write(
                        f"-d {d} -e {e} -i {j} -r {r} -t {tt} -n NearestNeighbor -v 1 -o {{o}}\n"
                    )
        else:
            for tt in (t, f"[{t},1]"):
                o.write(
                    f"-d {d} -e 6 -i v{d}.nii.gz -r {r} -t {tt} -n NearestNeighbor -v 1 -o {{o}}\n"
                )
