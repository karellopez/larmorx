# `wb_command -metric-resample` (Connectome Workbench 2.2.1): behaviour spec

Status: complete. Written by the replica's author (track W, relay 2) as the spec writer. The command
line, the files and the messages are `specs/wb-command.md`'s; this file has what the command adds.
`specs/wb-surface-resample.md` rests on its §2 and §3.

`-metric-resample <metric-in> <current-sphere> <new-sphere> <method> <metric-out>
[-area-surfs <current-area> <new-area>] [-area-metrics <current-area> <new-area>]
[-current-roi <roi-metric>] [-valid-roi-out <roi-out>] [-largest] [-bypass-sphere-check]`

Values on the mesh of *current-sphere* go to the mesh of *new-sphere*, a sphere in register with it.
fMRIPrep brings each run's values (one column a volume) and the maps of thickness, sulcal depth and
curvature from a subject's mesh to fsLR's 32 k or 91 k grids: `ADAP_BARY_AREA`, `-area-surfs` with the
two midthickness surfaces, `-current-roi` with the cortex.

## 1. What is refused, in this order

After every file is read:

1. `<method>`: `ADAP_BARY_AREA` or `BARYCENTRIC`; else `invalid method name`.
2. Both area options: `only one of -area-surfs and -area-metrics can be specified`. With `BARYCENTRIC`,
   which needs none, a message of the level INFO: `This method does not use area correction, -area-surfs is
   not needed` (or `-area-metrics`).
3. `input metric has different number of nodes than input sphere`; `roi metric has different number of
   nodes than input sphere`; for `ADAP_BARY_AREA`: `specified method does area correction, but no vertex
   area data given`, `current vertex area data has different number of nodes than current sphere`, `new
   vertex area data has different number of nodes than new sphere`.
4. Unless `-bypass-sphere-check`: both, *current-sphere* first, are spheres around the origin (to a thousandth,
   `specs/wb-surface-sphere-project-unproject.md` §1); else `input surfaces to SurfaceResamplingHelper must be
   spheres`, or `found NaN coordinate in an input sphere`. They are then brought to a radius of 100, each vertex by
   one factor, 100 divided by its length (`float`), not as `-surface-sphere-project-unproject` does: the last bits
   decide which vertices stand exactly on another one. With the option the two may be any surfaces that follow one
   another, and stay as they are.

## 2. The weights

*Nearest-triangle weights* of a point in a surface: those of the triangle's three vertices for the point of the
surface nearest to it (`specs/wb-surface-sphere-project-unproject.md` §2 and, bit for bit, §5; WB-11, WB-25 and, for a
surface with 50 or more triangles at one place, WB-19 included). Weights of 0 count as none.

- **`BARYCENTRIC`**: each new vertex's nearest-triangle weights in the current sphere. With
  `-current-roi`: only those of vertices whose ROI value is above 0, divided by their sum.
- **`ADAP_BARY_AREA`** ("adaptive, with area correction"):
  1. *forward*: each new vertex's nearest-triangle weights in the current sphere; *back*: each current
     vertex's in the new sphere.
  2. For each new vertex, the current vertices that have it in their *back* weights, with those weights,
     are its *share*. When every one of them is among its *forward* vertices it takes the forward
     weights (the new mesh is finer there), else its share (the new mesh is coarser: all data count).
  3. Each weight times the new vertex's area. Then each current vertex's weights are divided by their
     sum over all new vertices, and multiplied by its own area: each current vertex gives its whole area
     away.
  4. With `-current-roi`, weights of vertices whose value is not above 0 are left out: only here, so
     the region does not change how areas are shared.
  5. Each new vertex's weights are divided by their sum, unless that is 0.
  (Step 3 in `float`: the sums of weight times area, then weight * area_new * (area_current / sum); step 5 in `double`.)
  Vertex areas (`specs/wb-command.md` §7.2): a third of each of its triangles' areas, summed; from `-area-metrics`, the first column.
  **WB-18**: a current vertex all of whose new vertices have the area 0 divides by 0, and every new
  vertex it counts for is NaN. Corrected: it counts 0.

When a new vertex (or, in `ADAP_BARY_AREA`, a current one) that keeps a weight is farther from the other
surface than 3 times the larger of the two meshes' mean edge lengths, a WARNING, once for each of the
two directions: `current or new resampling spheres seem to have extremely large distortions, please check
them manually`; with `-bypass-sphere-check`, `current and new resampling surfaces do not follow the same
contour very closely everywhere (or have extreme distortion somewhere), resampling output may have
artifacts.  please check whether you used the appropriate current and new surfaces`.

## 3. The values

(Each product of a weight and a value in `float`, their sum in `double`.)

The sum of weight times value; with `-largest`, the value of the vertex with the largest weight, of equal ones the one
with the lowest number, a weight that is no number (WB-18) never. A new vertex without weights is 0. NaN and infinite
values spread as in any sum (a region keeps them out).

## 4. The outputs

*metric-out*: *metric-in*'s structure, and each column's name and palette. *roi-out*: one column without a
name: 1 where a new vertex has a weight (also when the areas made it 0; with `-largest` it then has the value of the
lowest of its vertices), 0 elsewhere; its structure is *metric-in*'s.

## 5. Judging a clean room

Decided 2026-12-24 (`specs/wb-command.md` §10): each value within 1e-5 of the column's range, *roi-out* the same, on
the suite's lines and three recorded heads. Ties: two triangles equally near (a folded sphere); in `ADAP_BARY_AREA`
also a vertex of either mesh as near to two triangles of the other one, which decides step 2 or a sum of step 3 one
way or the other for the new vertices around it (the answer is then still a mean of the new vertex's own data); with
`-largest`, two equal weights. The replica gives Workbench's files byte for byte, whatever the number of threads:
Workbench's own spread is 0.

Speed (first estimates, busy machine, 123,004 vertices to
163,842, two columns): Workbench 6.6 s on one thread and 3.9 s on four. Two searches for the nearest
triangle, one a direction, are most of it; with many columns, the sums and the files.
