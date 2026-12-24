# `wb_command -metric-mask` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 1) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-metric-mask <metric> <mask> <metric-out> [-column <column>]`

| Name | Kind | Text |
|---|---|---|
| `metric` | metric file | the input |
| `mask` | metric file | the mask |
| `metric-out` | metric file, output | the result |
| `-column` | text `column` | a single column, by number or name |

1. Both files have the same number of vertices, else `mask metric must have the same number of
   vertices`.
2. `-column`: a text that is a whole number is the column's number from 1, whatever the columns'
   names are; another text is the first column of that name. None of that number or name: `invalid
   column specified`.
3. The mask is its **first** column; further ones are not looked at. A vertex is kept where the mask
   is greater than 0: not at 0, a negative number or NaN.
4. The result has every column of the metric, or the one of `-column`: the values as they are (NaN,
   infinities, -0 and subnormal numbers included) at the vertices kept, 0 elsewhere.
5. The output is a new file: the metric's structure (`AnatomicalStructurePrimary`, `Invalid` when it
   had none), each column's name and palette, intent `NIFTI_INTENT_NORMAL`; no other metadata of the
   input. The label table is the empty one. The palette of a column that came without one has the
   thresholds of the *input's* values (`specs/wb-command.md` §7.3).
6. **WB-08**: a mask without any column (a file without arrays; the metric then has none either, or
   point 1 stops the run) crashes Workbench. Corrected: `the mask metric has no column`, status 255.

fMRIPrep masks metrics on fsLR's mesh with the atlas's region of interest, a column for each volume.

**Judging a clean room.** Decided 2026-12-24 (`specs/wb-command.md` §10): the values bit for bit. There is no arithmetic: any difference is a mistake.
Speed: on 123,004 vertices and 60 columns Workbench takes 2.1 s on any number of threads.
