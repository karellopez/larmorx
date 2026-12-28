# `mris_expand`'s clean room beside FreeSurfer's program

Black-box checks of `crates/larmorx-fs-surfaces/src/mris_expand/`, written by its implementer: no FreeSurfer code and no description of its source. The specification's own open
tool is [`freesurfer-mris-expand-probe/`](../freesurfer-mris-expand-probe/); the suite `freesurfer-expand` (`larmorx_validation.parity.freesurfer_expand`) holds the chosen lines,
the seeded heads and sMRIPrep's call on recorded heads.

- **`golden.py <folder>`**: the calls of `crates/larmorx-fs-surfaces/tests/expand.rs`, whose files and results the test leaves in the folder with `FS_EXPAND_DUMP=<folder>`, beside
  FreeSurfer's program (run, never opened): every position, byte for byte.
- **`moves.py`**: reads, from a surface expanded by a share of the thickness, where on the sphere each vertex's outer point was taken, so how far and which way FreeSurfer moved the
  vertex there. It showed that the slopes were right and only their two directions others, which became a question for the specification.

Never `-v` nor `-w`, nor any diagnostic level: FreeSurfer's licence check then may print the licence file. So `-w`'s files are written from the specification alone (no log), and
`-v` prints its own line and nothing about the vertex.

## Results

- 2026-12-27: the open probe, 153 cases with `reproduce`: 150 the same byte for byte. The others: the build's own time (`--all-info`), a message FreeSurfer ends with memory
  contents (FS-2065), and a head without a sphere (FS-2380), whose surface is not FreeSurfer's to the last bit (an error by default).
- sMRIPrep's call on three hemispheres of recorded heads (some 120,000 vertices each): every coordinate and every line.
- What black-box runs said beyond the specification (all in the code's comments): the search over the sphere keeps the kind the surface was read with; an evaluation measures
  nothing itself; the vertices without a thickness take part again after it; at its end a place with no face within 8 mm gets the middle of the nearest one; a vertex held by
  `-intensity` is pulled harder only while the value says so, the factor in double precision, after the pull was rounded; `-max_spring` counts neighbours left out; with a share
  `-angle` changes nothing; the k-th surface's share is rounded to single precision; a face taken out by `-label` is in nobody's way, yet tested as one of its vertices' own.
- FreeSurfer's program does not end (15 minutes and more) with a share of the thickness and a label of a few vertices: it looks for a face of the label millimetre by millimetre
  from every vertex of the head.
