# `wb_command -surface-resample` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s, the weights `specs/wb-metric-resample.md`'s;
this file has what the command adds.

`-surface-resample <surface-in> <current-sphere> <new-sphere> <method> <surface-out>
[-area-surfs <current-area> <new-area>] [-area-metrics <current-area> <new-area>] [-bypass-sphere-check]`

A surface on the mesh of *current-sphere* goes to the mesh of *new-sphere*. sMRIPrep brings the
midthickness surfaces to fsLR's grids with it, `BARYCENTRIC`.

- Refused: as `-metric-resample` (its §1), with `input surface has different number of nodes than input
  sphere` in the place of the metric's.
- Each new vertex is the weighted mean of *surface-in*'s vertices; one without weights is at the origin.
- The output is *new-sphere* with these coordinates: its triangles, its label table and its two arrays'
  metadata stay; its file metadata goes, but for an entry `UniqueID` (provenance comes beside it); from *surface-in* come the
  structure, `GeometricType` and `AnatomicalStructureSecondary` in the coordinates' metadata, always
  written: `Unknown` and `Invalid` where *surface-in* has none or a word that is none of `Reconstruction`,
  `Anatomical`, `Inflated`, `VeryInflated`, `Spherical`, `SemiSpherical`, `Ellipsoid`, `Flat`, `Hull`;
  `GrayWhite`, `MidThickness`, `Pial`, `Inner`, `Outer`.

Judging a clean room. Decided 2026-12-24 (`specs/wb-command.md` §10): every coordinate within 1e-3 mm, the metadata the same; ties as for `-metric-resample`.
