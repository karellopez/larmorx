# `mris_smooth`'s clean room beside FreeSurfer's program

Black-box checks of `crates/larmorx-fs-surfaces/src/mris_smooth/`, written by its implementer: no FreeSurfer code and no description of its source. The specification's own open
tool is [`freesurfer-mris-smooth-probe/`](../freesurfer-mris-smooth-probe/); the suite `freesurfer-smooth` (`larmorx_validation.parity.freesurfer_smooth`) holds the chosen lines
and the seeded surfaces.

- **`golden.py`**: the golden cases of `tests/smooth.rs` (a surface made of whole numbers inside the test) beside FreeSurfer's program.

Never `-v` nor `-w`, nor any diagnostic level: FreeSurfer's licence check then may print the licence file. So `-w`'s snapshots are written from the specification alone, and `-v`
prints its own line and nothing about the vertex.

## Results

- 2026-12-25: the open tool with the recorded heads, `COMPARE-PASS`: all 44 cases, both modes.
- 2026-12-25: 102 chosen lines and 700 seeded surfaces with one line each, equal. What they said beyond the specification: `-r` scales around the middle of the surface's box; the
  line of `-normalize`, and the curvature file's name with its line when it is too long, come with `-nw` too.
- Speed, first estimates on a busy machine (load 25 to 30), ds005454-sub-16's left hemisphere (95,160 vertices), `-n 3 -nw`: 0.12 to 0.16 s on one thread, FreeSurfer 1.3 to 1.9 s
  (`specs/mris_smooth.md` §11, other heads); 50 MiB.
