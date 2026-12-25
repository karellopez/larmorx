# `mris_place_surface`'s clean room beside FreeSurfer's program

Black-box checks of `crates/larmorx-fs-surfaces/src/mris_place_surface/`, written by its implementer: no FreeSurfer code and no description of its
source. The judging rule's own tool is [`freesurfer-mris-place-surface-compare/`](../freesurfer-mris-place-surface-compare/) (36 recorded
placements and 60 maps); this folder holds what the recorded heads do not meet.

- **`cases.py`**: 58 calls on small heads made from seeds: voxels of 0.8 and 1.5 mm, oblique volumes, volumes of floats and shorts, no white-matter volume, no
  segmentation, other weights and averages, surfaces that cross themselves, faces of nearly no area, surfaces of 6 and 18 vertices, the maps with other
  arguments, the refusals. FreeSurfer's official program runs on each through the oracle-output cache (one thread, no diagnostic level), and every line, file and
  exit status is compared.
- **`golden.py`**: the golden cases of `tests/place_golden.rs` (a head made of whole numbers inside the test) beside FreeSurfer's program.

- **`logged.py`**: every call of a program that recon-all's log of a recorded run holds, beside the recording: for the runs the rule's tool does not know
  (a longitudinal time point, the template it is made from).
- **`real.py`**: the options recon-all does not give, on one recorded head (a copy), FreeSurfer's program beside a candidate: every line, every file.
  Several options a call, so that each that reads a whole volume or surface has met a real one.

Never `--debug-vertex`, nor any diagnostic level: FreeSurfer's licence check then prints the licence file. The heads' maker is shared with the suite
`freesurfer-place` (`larmorx_validation.parity.freesurfer_place_heads`), which holds many more lines.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-place"
$B/cases.py --candidate '<fs-surfaces-candidate> mris_place_surface' [--only pial] [--mode fix] [--show]
$B/real.py --candidate '<fs-surfaces-candidate> mris_place_surface' [--only volume,flair]
FS_PLACE_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test place_golden golden
$B/golden.py <folder> [--show]
```

The candidate program is `../freesurfer-cleanroom-surfaces/candidate`.

## Results

- 2026-12-24, `reproduce`: 56 of 58 equal; the two others are a surface of 8 faces that the removal of crossings has drawn together to 0.003 mm: FreeSurfer's
  quality lines give every corner 90 degrees and every hinge no number there. By default 5 more differ, as they should: the repulsion's weight
  given on the command line is used (FS-1866: 2), volumes that are none of bytes (FS-1233: 3).
- 2026-12-24, the golden head: 7 of 7 the same.
- 2026-12-24, `real.py` on ds005454-sub-16's left hemisphere (95,160 vertices), `reproduce`, FreeSurfer on one thread, the clean room on four: 11 of 11 equal,
  every line, coordinate and file: `volume`, `search`, `first-peak`, `regions`, `pial-peak`, `places`, `flair`, `t2`, `fit`, `forces`, `turned`. FreeSurfer's
  seconds, a first estimate on a busy machine: 63 to 555, the T2 volume's 1,363 and the FLAIR's 1,393; the clean room's 4 to 39, 70 and 44.
  On the final code of that day 14 of 14 equal: the eleven again, and `spring` (`--spring`), `midline` (`--rip-midline` of a pial surface), `both` (a T2 volume
  beside a weight of the intensities; FreeSurfer 928 s).
- 2026-12-25, the golden head: 13 of 13 the same (points, several volumes, a segmentation to lie around, the darkest places, large triangles, and the statistics
  of `mris_autodet_gwstats`).
- 2026-12-25, `real.py`, the options no pipeline gives: `subject`, `shrink`, `cover`, `points`, `darkest`, `weights` equal, every line, coordinate and file.
  FreeSurfer's seconds, a first estimate on a busy machine, one thread: 169 to 695; the clean room's on two: 7 to 34.
- 2026-12-25 (relay 4), `real.py --only refine` starting from recon-all's pial surface, where the vertices move: at first 186 of 56,998 targets were others (the lines of
  the vertices that stay leave their values too); equal since.
- 2026-12-25, `logged.py`: ds000114's two time points, their template and the longitudinal time point (`--blend-surf`, `--max-cbv-dist 3.5`): 64 of 64 calls of
  `mris_place_surface` and 8 of 8 of `mris_autodet_gwstats` equal, every line and file.
