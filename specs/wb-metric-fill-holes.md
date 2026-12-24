# `wb_command -metric-fill-holes` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds, and
`specs/wb-metric-remove-islands.md` rests on it.

`-metric-fill-holes <surface> <metric-in> <metric-out> [-corrected-areas <area-metric>]`

A region of a surface with its holes filled in. sMRIPrep makes the cortex's region with it and
`-metric-remove-islands`.

- Refused, in this order: `metric file has different number of nodes than the surface`; `corrected vertex
  area metric file has different number of nodes than the surface`.
- Each column by itself: a vertex belongs to the region when its value is above 0 (NaN does not). The
  vertices outside fall into connected parts, neighbours being joined by an edge. The part with the
  largest area (the sum of its vertices' areas; `specs/wb-metric-resample.md` §2, or the first column of
  *area-metric*) stays outside, of equal ones the one with the lowest vertex; all others are filled.
- The output has 0 outside and 1 inside, whatever the input's values, *metric-in*'s structure and the
  columns' names; no palettes.
- **WB-20**: Workbench cuts the area of every part but the first (the one with the lowest vertex) down to
  whole square millimetres (2^31 and more count as -2^31) before it compares: a first part that is less than 1 mm² smaller than the
  largest wins, and always when no part has 1 mm² (areas given in cm², a surface in metres). Corrected:
  the areas as they are. The notice gives the number of columns whose answer changes.

Judging a clean room. Decided 2026-12-24 (`specs/wb-command.md` §10): the same values, without any threshold (parts of exactly equal areas are decided above).
Speed: the files are nearly all of its time.
