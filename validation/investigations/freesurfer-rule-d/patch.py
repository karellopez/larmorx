# SPDX-License-Identifier: Apache-2.0
"""Puts three corrections that wait for a measurement (rule D) behind an environment variable
(``LARMORX_RULE_D=FS-558``, ``FS-1297`` or ``FS-368``), in a copy of the repository made for it (never the worktree):

    git archive HEAD crates crates-freesurfer | tar -x -C <copy>
    python patch.py <copy>
    CARGO_TARGET_DIR=<target> cargo build --release -p larmorx-freesurfer-cli --manifest-path <copy>/crates-freesurfer/Cargo.toml

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it edits the replica).
"""

import sys
from pathlib import Path

ROOT = Path(sys.argv[1]).resolve() / "crates-freesurfer"
ON = 'std::env::var("LARMORX_RULE_D").is_ok_and(|v| v.split(\',\').any(|x| x == "{}"))'


def edit(path: str, pairs: list[tuple[str, str]]) -> None:
    p = ROOT / path
    s = p.read_text(encoding="utf-8")
    for a, b in pairs:
        if s.count(a) != 1:
            raise SystemExit(f"{path}: {s.count(a)} places for {a[:60]!r}")
        s = s.replace(a, b)
    p.write_text(s, encoding="utf-8")


# FS-558: the gray likelihood with the gray class's own variance; where both likelihoods are 0, the
# class whose exponent is nearer to 0.
edit(
    "larmorx-freesurfer-filter/src/classify.rs",
    [
        ("let (mut wmean, mut gmean, mut wsq) = (0.0f32, 0.0f32, 0.0f32);",
         "let (mut wmean, mut gmean, mut wsq) = (0.0f32, 0.0f32, 0.0f32);\n    let mut gsq = 0.0f32;"),
        ("let _ = square(g, val);", "gsq += square(g, val);"),
        ("        gmean = div(gmean, ng as f32);\n    } else {\n        gmean = 1.0;\n    }\n",
         "        gmean = div(gmean, ng as f32);\n    } else {\n        gmean = 1.0;\n    }\n"
         f"    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();\n"
         f"    if *ON.get_or_init(|| {ON.format('FS-558')}) {{\n"
         "        let gvar = if ng != 0 { gsq / ng as f32 - gmean * gmean } else { 1.0 };\n"
         "        let v = vox_val(g, err, src, x, y, z)?;\n"
         "        // (a class of one value has no variance: 1, as for a class with none)\n"
         "        let e = |mean: f32, var: f32| -((v - mean) * (v - mean)) / (2.0 * if var > 0.0 { var } else { 1.0 });\n"
         "        let (ew, eg) = (e(wmean, wvar), e(gmean, gvar));\n"
         "        let (pw, pg) = (ew.exp(), eg.exp());\n"
         "        let t = pw + pg;\n"
         "        let (pw, pg) = if t > 0.0 { (pw / t, pg / t) } else if eg > ew { (0.0, 1.0) } else { (1.0, 0.0) };\n"
         "        return Ok((if pg > pw { MRI_NOT_WHITE } else { MRI_WHITE }, pw, pg));\n"
         "    }\n"),
    ],
)  # fmt: skip

# FS-1297: the diagonal test's third derivative along z, as its first two along x and y.
edit(
    "larmorx-freesurfer-volumes/src/mri_fill/hemi.rs",
    [
        ("        _ => i32::from(vox(g, m, x, y, z0 + 1)) - i32::from(vox(g, m, x, y, z0 + 1)),\n",
         "        _ => {\n"
         "            static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();\n"
         f"            let on = *ON.get_or_init(|| {ON.format('FS-1297')});\n"
         "            i32::from(vox(g, m, x, y, z0 + 1)) - i32::from(vox(g, m, x, y, z0 + i32::from(!on)))\n"
         "        }\n"),
    ],
)  # fmt: skip

# FS-368: the surface's current positions restored after the normals of another set.
edit(
    "larmorx-freesurfer-surf/src/aaa.rs",
    [
        ("            fs368_restore_current: false,\n",
         f"            fs368_restore_current: {ON.format('FS-368')},\n"),
    ],
)  # fmt: skip
