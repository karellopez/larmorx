# `mris_place_surface`'s clean room beside FreeSurfer's program

Black-box checks of `crates/larmorx-fs-surfaces/src/mris_place_surface/`, written by its implementer: no FreeSurfer code and no description of its
source. The judging rule's own tool is [`freesurfer-mris-place-surface-compare/`](../freesurfer-mris-place-surface-compare/) (36 recorded
placements and 60 maps); this folder holds what the recorded heads do not meet.

- **`cases.py`**: 58 calls on small heads made from seeds: voxels of 0.8 and 1.5 mm, oblique volumes, volumes of floats and shorts, no white-matter volume, no
  segmentation, other weights and averages, surfaces that cross themselves, faces of nearly no area, surfaces of 6 and 18 vertices, the maps with other
  arguments, the refusals. FreeSurfer's official program runs on each through the oracle-output cache (one thread, no diagnostic level), and every line, file and
  exit status is compared.
- **`golden.py`**: the golden cases of `tests/place_golden.rs` (a head made of whole numbers inside the test) beside FreeSurfer's program.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-place"
$B/cases.py --candidate '<fs-surfaces-candidate> mris_place_surface' [--only pial] [--mode fix] [--show]
FS_PLACE_GOLDEN_DUMP=<folder> cargo test --release -p larmorx-fs-surfaces --test place_golden golden
$B/golden.py <folder> [--show]
```

The candidate program is `../freesurfer-cleanroom-surfaces/candidate`.

## Results

- 2026-12-24, `reproduce`: 56 of 58 equal; the two others are a surface of 8 faces that the removal of crossings has drawn together to 0.003 mm: FreeSurfer's
  quality lines give every corner 90 degrees and every hinge no number there. By default 5 more differ, as they should: the repulsion's weight
  given on the command line is used (FS-1866: 2), volumes that are none of bytes (FS-1233: 3).
- 2026-12-24, the golden head: 7 of 7 the same.
