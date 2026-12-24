# SPDX-License-Identifier: LicenseRef-FreeSurfer
# Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE).
"""A measuring build of mris_fix_topology: FS-627, FS-1563, FS-1564, FS-1567 and FS-1568 corrected on request.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it quotes the replica's code).

Rule D (docs/porting-guide.md): these behaviours of the genetic search are kept as FreeSurfer has them until it is
measured whether correcting them finds better patches. This script changes a COPY of the sources (never the
worktree) so that the environment's ``LARMORX_RULE_D`` (``627,1563,1564,1567,1568`` or some of them) turns the
corrections on, and prints at the end of each defect's search ``RULED defect <n> fitness <best> vertices <kept>`` and
``TERMS defect <n> rest <the fitness without the normals' term> face <> vertex <> volume <> curvature <> normals <>``:

- 627: the distribution of the edges' normal components, which a patch's own are compared with, is made of the
  components themselves;
- 1563: the smoothing sums every neighbour's offset and divides by their number;
- 1564: the parents left over are drawn with the weights relative to the best patch, as the shares are;
- 1567: the vertices no patch used are counted when fewer than ten are left;
- 1568: the elimination's early end compares the worst vertex's fitness, not its place.

    git archive HEAD Cargo.toml Cargo.lock crates crates-freesurfer .cargo | tar x -C <copy>
    python -P crates-freesurfer/larmorx-freesurfer-defect/tools/rule_d_patch.py <copy>
    (cd <copy>/crates-freesurfer && cargo build --release -p larmorx-freesurfer-cli)

``validation/probes/fs-fix-topology/rule_d.py`` runs it.
"""

from __future__ import annotations

import sys
from pathlib import Path

ON = """
/// The corrections `LARMORX_RULE_D` asks for (a measuring build).
pub fn rule_d(id: &str) -> bool {
    static ON: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ON.get_or_init(|| std::env::var("LARMORX_RULE_D").unwrap_or_default())
        .split(',')
        .any(|x| x == id)
}
"""
DEFECT, SURF = "larmorx-freesurfer-defect/src", "larmorx-freesurfer-surf/src"
CHANGES = {
    f"{SURF}/props11.rs": [
        ("    (dot, right)\n}\n",
         '    if rule_d("627") {\n        return (right, right);\n    }\n    (dot, right)\n}\n'),
    ],
    f"{DEFECT}/fitness.rs": [
        ("        n += 2;\n    }\n    ([sx, sy, sz, sd], n)\n",
         '        n += if rule_d("1563") { 1 } else { 2 };\n    }\n    ([sx, sy, sz, sd], n)\n'),
    ],
    f"{DEFECT}/search.rs": [
        ("                    let pfitness = exp_d(g, cur[i].fitness / two_sigma_sq) / fitness_norm;\n",
         "                    let from = if crate::fitness::rule_d(\"1564\") {\n"
         "                        cur[i].fitness - cur[r0].fitness\n"
         "                    } else {\n                        cur[i].fitness\n                    };\n"
         "                    let pfitness = exp_d(g, from / two_sigma_sq) / fitness_norm;\n"),
        ("    if niters < 10 {\n        return 0;\n    }\n",
         "    if niters < 10 {\n"
         "        return if crate::fitness::rule_d(\"1567\") { nvoxels } else { 0 };\n    }\n"),
        ("        if (max_i as f32) < st.threshold && 2 * niters < init {\n",
         "        let worst = if crate::fitness::rule_d(\"1568\") { max } else { max_i as f32 };\n"
         "        if worst < st.threshold && 2 * niters < init {\n"),
        # (the kept patch's terms, after the program evaluates it once more: FS-627 changes the last
        # term itself, so two runs are compared by the others)
        ("    defect.fitness = fitness as f32;\n    if fitness != best.fitness {\n",
         "    let _ = writeln!(\n        io.err,\n"
         "        \"TERMS defect {} rest {:e} face {:e} vertex {:e} volume {:e} curvature {:e} normals {:e}\",\n"
         "        defect.defect_number, fitness - f64::from(dp.tp.curv_ll), dp.tp.face_ll, dp.tp.vertex_ll,\n"
         "        dp.tp.unmri_ll, dp.tp.qcurv_ll, dp.tp.curv_ll\n    );\n"
         "    defect.fitness = fitness as f32;\n    if fitness != best.fitness {\n"),
        ("    // the patch kept (lines 13327-13497)\n",
         "    let _ = writeln!(\n        io.err,\n"
         "        \"RULED defect {} fitness {:e} vertices {}\",\n"
         "        defect.defect_number, best.fitness, best.nfinalvertices\n    );\n"
         "    // the patch kept (lines 13327-13497)\n"),
    ],
}  # fmt: skip


def main() -> int:
    src = Path(sys.argv[1]) / "crates-freesurfer"
    for name, changes in CHANGES.items():
        text = (src / name).read_text(encoding="utf-8")
        for old, new in changes:
            if text.count(old) != 1:
                raise SystemExit(f"{name}: {text.count(old)} places for {old!r}")
            text = text.replace(old, new)
        if name.endswith(("/fitness.rs", "/props11.rs")):
            text += ON
        (src / name).write_text(text, encoding="utf-8")
    print("patched")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
