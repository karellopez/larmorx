# `wb_command -surface-modify-sphere` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.

`-surface-modify-sphere <sphere-in> <radius> <sphere-out> [-recenter]`

Every vertex goes to the distance *radius* from the origin, in its own direction. sMRIPrep makes the
spheres MSM starts from with it (radius 100).

- `-recenter`: first the middle of the box around the vertices that triangles use is taken off every
  vertex.
- One factor for a vertex, *radius* / its length (`float`). *radius* is taken as `float`; 0, a negative one and one that is no number are taken as they are.
- A vertex at the origin (after recentring), or with a coordinate that is NaN, goes to (*radius*, 0, 0),
  with a WARNING, once for each kind, when the first such vertex comes: `found at least one vertex at origin,
  moved to +x position`, `found at least one NaN vertex, moved to +x position`. When there is no other
  vertex: `all vertices were located at the origin, aborting`.
- Of the other vertices, when the farthest is more than 1.05 times as far as the nearest (`float`), a
  WARNING: `input sphere is either unusually irregular or not centered, inspect the input`; with
  `-recenter`, `input sphere is unusually irregular, inspect the input`.
- The output is *sphere-in* with other coordinates: all its metadata, label table and triangles stay.

Judging a clean room. Decided 2026-12-24 (`specs/wb-command.md` §10): the same messages, and every coordinate within
1e-4 mm. Reading and writing the file is all of its time.