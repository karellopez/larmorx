# Two triangles apart that FreeSurfer's test says meet

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's `tri_tri_intersect`).

FreeSurfer 8.2.0's time step moves a vertex only if none of its faces then meets another face
(`tri_tri_intersect`, `utils/tritri.cpp`). larmorx's step spends most of its time on that question, so relay 6 of track
G planned to leave out the vertices whose faces are surely too far from any other: a distance measured now and then, less
all the movement since. This shows why that is not allowed.

`tri_tri_intersect` takes a corner's distance from the other triangle's plane, multiplied by twice that triangle's area, for
0 when it is below 1e-6. Where the two planes cross at an angle of 1e-4 or less, the line they share then moves by as much as
an edge, and with it the two pieces of it that the routine compares. The answer can be yes for triangles that are far apart. A
distance between the two therefore does not tell the routine's answer; only the routine's own questions do.

    scripts/orchestration/boxed.sh 2 cargo run --release --locked -p larmorx-freesurfer-surf --example fs_tritri_apart

(from `crates-freesurfer/`, about 10 s) draws pairs of triangles of ordinary size (edges about 1 mm, twice the area at least 0.3
mm²), one on each side of a gap of 0.1 to 0.6 mm in a common plane, their corners rounded to `float`:

| corners out of the common plane by up to (mm per mm) | pairs | said to meet |
|---|---|---|
| 0 | 3,839,717 | 869 |
| 1e-6 | 3,839,736 | 1,049 |
| 1e-5 | 3,839,705 | 587 |
| 1e-4 | 3,839,736 | 7 |
| 1e-3 | 3,839,791 | 1 |
| 1e-2 | 3,839,978 | 0 |

One of them, 0.95 mm apart, is a permanent test (`crates-freesurfer/larmorx-freesurfer-surf/tests/tritri_apart.rs`). A
flat piece of a surface (the straight sides of a tessellated volume, a made surface) has such pairs near every vertex. How
often a cortex has one was not measured; a rule that leaves the question out would be wrong there without a sign of it.

A second way that asks every question, from lists of what is near each vertex that serve many steps, gave the same bits and
was slower (91 s against 66 to 74 for one head's mid-thickness surface on one thread): the lists must hold two and a half
times the faces the plain search looks at. It was not taken.
