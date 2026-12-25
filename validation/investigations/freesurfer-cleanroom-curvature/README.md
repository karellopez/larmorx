# `mris_curvature`'s clean room beside FreeSurfer's program

Black-box checks of `crates/larmorx-fs-surfaces/src/mris_curvature/`, written by its implementer: no FreeSurfer code and no description of its source. The judging
rule's own tool is [`freesurfer-mris-curvature-compare/`](../freesurfer-mris-curvature-compare/) (recon-all's 24 recorded calls and 44 cases); the suite `freesurfer-curvature`
(`larmorx_validation.parity.freesurfer_curvature`) holds the chosen lines and the seeded surfaces.

- **`golden.py`**: the golden cases of `tests/curvature.rs` (a surface made of whole numbers inside the test) beside FreeSurfer's program.

Never `-v` nor any diagnostic level: FreeSurfer's licence check then prints the licence file.

## Results

- 2026-12-25: the 24 recorded calls equal at the first run of the tool, every value and line, in the default mode; 34 of its 44 cases (the others: `-p`, the `-curvs` family,
  which are not written yet, and three calls at which FreeSurfer crashes).
- 2026-12-25: 138 chosen lines, and 2,400 seeded surfaces with one line each (1,200 of them on the final code), equal in the end. One seeded surface, beside the chosen lines, said
  what no text did: the share of `-thresh` is held in single precision where the maps are cut and in double where the principal curvatures are, seen where a histogram's sum meets it
  exactly.
- 2026-12-25: the golden cases, 7 of 7 the same.
- Speed, first estimates on a busy machine (load 25 to 30), ds005454-sub-16's left hemisphere (95,160 vertices): the white call 0.24 s on one thread (FreeSurfer 1.3), the
  inflated one 2.3 to 2.7 s on one thread and 1.2 to 1.4 s on eight (FreeSurfer 32 to 51 s, and 38); 75 and 105 MiB on one thread (FreeSurfer 137 and 322).
