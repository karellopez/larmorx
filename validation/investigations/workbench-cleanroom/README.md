# workbench-cleanroom: tools behind Workbench's clean room

What `crates/larmorx-workbench` was built with, beside the suites and tools of `validation/investigations/workbench/`:

- `composed.py`: writes the crate's tables of Unicode's composed characters and combining classes from Python's copy of
  the character data (`cli/composed.txt`, `cli/classes.txt`);
- `texts.py`: 94 questions about XML, metadata and colour settings, a small file each, to the official program and to the
  clean room side by side (2026-12-24: no answer differs);
- `triangle.py`: the arithmetic of a triangle's nearest place, worked out from the official program's answers, against it
  (2026-12-24, one round: 21,000 points around ordinary triangles, at their corners and on their edges, the same bits
  everywhere; 9,000 in triangles down to a thousandth of a millimetre high too; of 6,000 in lower ones 9 differ, because
  another triangle's half-plane is nearer there, WB-25; a sphere asked at its own 2,306 vertices: always the first of
  the nearest triangles). How it was found: `-surface-resample` of a surface whose vertices are the unit vectors gives
  the three shares themselves; each step's variants (which corner a direction starts from, what is divided first) were
  tried until every bit agreed; thin triangles tell variants apart that ordinary ones do not;
- `places.py`: how a place in millimetres goes to voxels, bit for bit (2026-12-24): an elimination in single precision,
  downwards with the largest pivot, each row divided by it, then upwards from the last column; the product's four terms
  added from left to right. Of 120,000 places every one agrees but for 0.2 % where the probe itself rounds;
- `matrices.py`: whether matrices from headers drawn at random (quaternions, sizes, units, FLIRT's coordinates) are
  Workbench's bit for bit, by `-surface-apply-affine -flirt` (2026-12-24: 200 of 200 pairs of volumes). A quaternion's
  rotation is worked out in double precision with 2 over the square of its length, which is summed in single precision;
- `across.py`: the length of a way along a surface across an edge, from one triangle's corner to the other's, against the
  clean room's rule in single precision (2026-12-24: every pair of seven kinds of pairs the same; 62,000 through an end of
  the edge, none judged otherwise);
- `rays.py`: on which side of a triangle's plane and edges a point a few units in the last place away is, for the signs of
  `-create-signed-distance-volume` (2026-12-24: 0 of 389,189 and 0 of 408,000 points on another side). The solids of
  `-ribbon-constrained` use another test of the plane, which the specification has since 2026-12-25;
- `reach.py`: from which voxels a half-line (WB-11) is asked, with exact distances alone (2026-12-25: 45 million voxels,
  31,183 of them a half-line's, 0 wrong). Found with it: where every voxel is asked, one without a vertex nearer than the
  root of the limit squared and a third of the longest side squared is passed over;
- `signs.py`: the sides that `-winding NORMALS` gives on small folded surfaces (2026-12-25: 0 of 1.2 million voxels wrong).
  Found with it: from a vertex the way to a triangle's centre meets others as seen along the axis it mostly goes along;
- `ways.py`: the approximate distances where the order of the queue shows (2026-12-25: 465,000 voxels, 0 wrong);
- `hidden.py`: which good vertices a bad one sees for `-metric-dilate -linear`, a whole table a run (2026-12-25: 10 of
  187,336 pairs differ, all where two ways cost the same number);
- `areas.py`: a triangle's area and a vertex's, bit for bit, by the official program's `-surface-vertex-areas` (2026-12-25:
  0 of 123,004 and 0 of 163,842 vertices of two head surfaces differ);
- `qforms.py`: when a grid whose axes lean gets a qform (2026-12-25: 400 of 400 matrices as the rule says);
- `points.py`: where the points stand that `-ribbon-constrained` divides a voxel into, bit for bit (2026-12-24: from the
  voxel's corner half of its three divided sides, then as many of each as the point's number: 0.9994 of 3,544 places, the
  rest within what the probe itself rounds; the nearest other rule 0.70);
- `real.py <commands>`: the recorded heads' lines of some commands (on a functional series where the command takes a
  volume's values), judged by value;
- `timing.py <folder> [calls]`: the clean room beside Workbench at the same thread counts, with the `larmorx` program alone.
  It prints the load: a figure from a busy machine is a first estimate.

Judging by hand (`LARMORX_WORKBENCH_BIN` names the program):

```bash
export LARMORX_WORKBENCH_BIN="$PWD/target/release/larmorx --implementation clean-room workbench wb_command"
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value
scripts/orchestration/boxed.sh 8 python validation/investigations/workbench/lines.py workbench-metric-mask --by-value --random 500 1
```
