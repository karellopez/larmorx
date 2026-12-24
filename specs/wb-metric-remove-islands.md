# `wb_command -metric-remove-islands` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer.

`-metric-remove-islands <surface> <metric-in> <metric-out> [-corrected-areas <area-metric>]`

`specs/wb-metric-fill-holes.md` with the region in the place of what is outside: the vertices whose value is
above 0 fall into connected parts, the largest one is 1 in the output and everything else 0. The same
options, errors, ties, outputs, WB-20 and judging.
