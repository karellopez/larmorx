# FreeSurfer 8.2.0's surface structure and its I/O: behaviour spec (`fs.surfio`)

Written by the replica author of queue items 3.1-45 to 3.1-52 as their spec writer
(`docs/porting-guide.md` §1): behaviour, conventions, messages and the validation plan, from
FreeSurfer 8.2.0's source and the official code's output, never code or routines. A clean-room
implementer writes the clean room from this file, black-box runs of the official programs and the
cited standards only.

Status: **part 1** (queue items 3.1-45 and the record of 3.1-46): what a surface holds, the
coordinate sets and their selector, the kinds of surface, the neighbour counts, the small geometric
helpers every surface computation shares; **part 2** (the rest of 3.1-46 that needs no volume,
§8-13): command lines, the neighbourhood checksum, the simple surface comparison, borrowed marks,
per-vertex scratch arrays and the integrator's file names; **part 3** (queue item 3.1-49's
first part, §14-16): the neighbour distances' storage and the coordinate operations; **part 4**
(queue item 3.1-49's parts b and c, §18-24): averaging and smoothing positions, centring a sphere,
computing and checking the neighbour distances, the areas, triangle corners and coordinate sets,
the curvature operations and saved coordinates; **part 5** (queue item 3.1-50's part a,
§25-29): the saved vertex positions and normals, the canonical angles, the face-normal cache, the
original area and storing and restoring the metric properties; **part 6** (queue item 3.1-47's
part a, §30-37): a surface's room, counts and life, the metadata copy, the dumps, rip flags and
arrays, the curvature names and registration scales, the extra gradients and NaN check, the column
printing and progress bar, the vector searches and sort comparisons, whether two edges cross;
**part 7** (queue items 3.1-51 and 3.1-52, §38-46): the metric properties every read computes;
**part 8** (queue item 3.1-47's part b, §47-55): the small file readers and writers (the read
frame, the triangle-property files, the distance, area-error, angle-error and curvature files, the
backup and imaginary value readers, the marks, the ASCII and VTK formats); **part 9** (queue item
3.1-48's part a, §56-65): one `scanf` call, the curvature, float, area and decimation files, file
names and `FS_GII`, the VTK reader, the movie.byu and icosahedron writers, the Talairach matrix,
the MATLAB plots; **part 10** (queue items 3.1-48's part b and 3.1-49's STL, §66-72): the raw ASCII,
movie.byu and triangle-file readers, the quadrangle of two triangles, STL read and written; **part
11** (queue item 3.1-48, §73-78): the binary triangle and quadrangle surface files, read and written,
with their tags; **made ready for the clean rooms, with the names and the reading of a surface (§60, §73 to §79, §82, §85, §86), by
the spec finisher's relay 44: the open plan is §170; what a read computes and the steps the surface programs repeat (§16, §18 to §21, §25 to §28,
§38 to §42, §87, §88, §90, §104.1, §152.2), and curvature files, values, annotations and GIFTI surfaces (§57, §58, §60, §80, §81, §107,
§109, §122, §124.4, §124.5, §124.8 to §124.11) by its relay 46: the open plans are §171 and §172**; **part 12** (queue item 3.1-48, §79-84): a surface file's type from its name, the
curvature and annotation file names, a surface written in the format its name says, the ASCII patch,
a surface file's vertex positions only. Later parts: reading surfaces through their format's identification (with the
GIFTI surfaces of 3.1-26), curvatures, patches,
overlays and value files (3.1-47's part c, 3.1-48's rest); the midline marking, the label normal and
the coordinate copy (they need the volume structure).

## 1. Conventions

As `specs/freesurfer-maths.md` §1 (the official build's arithmetic: x86-64, SSE2, no fused
operations, each operation rounded to its type; conversions to integers; the C library's functions)
and `specs/freesurfer-core.md` §2-3 (messages, fatal errors with their exit statuses, failed
assertions: `ASSERTION FAILED: <file>:<line> <test>` on both streams, then ` break
<BUILD_ROOT>/utils/diag.cpp:85` on standard output and a segmentation fault, FS-03: default exit
status 1, `reproduce` 139). `<BUILD_ROOT>` is
`/home/rd521/space_freesurfer/build/docker_ubuntu22/trunk/rd521-8.2.0`.

- **NaN bits.** Where two NaNs meet in one operation, which one the result carries is decided by
  the official build's instruction order, which for the helpers of §6 differs from one place of use
  to another: it is specified with the computations that use them. §6 gives the formulas' order,
  which holds wherever one operand only is a NaN; a NaN made from numbers is the default NaN with
  the sign bit set (`0xffc00000`, `0xfff8000000000000`).

## 2. The surface record

A surface has `nvertices` vertices and `nfaces` triangles, both `int`, numbered from 0. A new
surface starts with every number 0, every list absent and every name empty.

**A vertex** holds (all `float` but where said):

| Group | Quantities |
|---|---|
| coordinate sets (§3) | current `x y z`; original `origx origy origz`; canonical (spherical) `cx cy cz`; temporary `tx ty tz`; second temporary `t2x t2y t2z`; target `targx targy targz`; pial `pialx pialy pialz`; white `whitex whitey whitez`; layer IV `l4x l4y l4z`; inflated `infx infy infz`; flattened `fx fy fz` |
| normals | current `nx ny nz`; pial `pnx pny pnz`; white `wnx wny wnz`; original `onx ony onz` |
| motion | the current step `dx dy dz`, the previous one `odx ody odz` (momentum), a temporary gradient `tdx tdy tdz` |
| exact coordinates | `px qx py qy pz qz` (`int`: rational coordinates) |
| tangent frames | `e1x..z`, `e2x..z`, `pe1x..z`, `pe2x..z` |
| values | `curv`, `curvbak`, `val`, `imag_val`, `val2`, `valbak`, `val2bak`, `stat`, `nc`, `fieldsign`, `fsmask`, `d`, `mean`, `mean_imag`, `std_error`, `theta`, `phi`, `area`, `origarea`, `group_avg_area`, `K` (Gaussian curvature), `H` (mean curvature), `k1`, `k2` (principal curvatures) |
| integers | `undefval`, `old_undefval`, `fixedval`, `annotation`, `fno` (a face it is in), `cropped` (`int`); `flags` (`unsigned int`, bit 1 = sulcal); `marked`, `marked2`, `marked3` (`short`) |
| flags | `oripflag`, `origripflag`, `neg` (1: the normal is inverted), `border`, `ripflag` (1: the vertex no longer exists) (signed 8-bit) |
| distances | the distances to its neighbours in the current coordinates and in the original ones (as many as its neighbourhood holds), with the number of places allocated for each |

**Its neighbourhood**: the faces around it (`num`, an 8-bit count) with, for each, the vertex's
position (0, 1 or 2) in that face; the neighbouring vertices, sorted by hops, with the counts of
those at 1 hop (`vnum`), at 1 or 2 hops (`v2num`), at 1 to 3 hops (`v3num`) and in use (`vtotal`),
all signed 16-bit; an edge state per neighbour; the neighbourhood size the counts were filled for.
A neighbour list can be absent (a damaged surface).

**A face**: its three vertex numbers, counter-clockwise seen from outside; its area; its three
angles and their original values; `ripflag`, `oripflag` (8-bit); `marked` (`int`); its normal as a
3 x 1 double matrix and that normal's gradients with respect to its three vertices.

**The surface**: the bounding box (`xlo ylo zlo xhi yhi zhi`) and centre (`xctr yctr zctr`), the
centre of a spherical expansion (`x0 y0 z0`), totals (`total_area`, `orig_area`, `neg_area`,
`neg_orig_area`; `avg_vertex_area`, `avg_vertex_dist`, `std_vertex_dist` in double), curvature
ranges (`max_curv`, `min_curv`, `Hmin`, `Hmax`, `Kmin`, `Kmax`, `Ktotal` in double), the kind of
surface and the kind its original coordinates came from (§4), `patch` (1: a patch), `radius`
(double, for a sphere), ellipsoid parameters `a b c`, rotations `alpha beta gamma` and their last
steps, the file it was read from and the subject's name (each at most 1,024 bytes), up to 1,000
command lines, named area labels (a name, a centroid, a number), the coordinate space it was read
in, whether its coordinates are scanner coordinates, the geometry of the volume it was made from,
a colour table, a transform and the matrices to and from Talairach space, and its edges and corners
when computed (an edge: its two ends and two opposite vertices, two faces, the corners, length,
the dot product and angle of the two face normals, a cost, the unit vector, the two faces' areas;
a corner: its three vertices, face, two edges and their directions, dot product, angle, cost).

## 3. The coordinate sets and their selector

A selector picks one triple of a vertex:

| Selector | Triple |
|---|---|
| 0 original | `origx origy origz` |
| 2 temporary | `tx ty tz` |
| 3 canonical | `cx cy cz` |
| 4 current | `x y z` |
| 5 inflated | `infx infy infz` |
| 6 flattened | `fx fy fz` |
| 7 pial | `pialx pialy pialz` |
| 8 second temporary | `t2x t2y t2z` |
| 9 white | `whitex whitey whitez` |
| 12 current normals | `nx ny nz` |
| 13 pial normals | `pnx pny pnz` |
| 14 white normals | `wnx wny wnz` |

Any other selector (1, 10 target, 11 layer IV, negative, above 14) is a fatal error,
`MRISvertexCoord2XYZ_float: unsupported which <n>` with code -3 (exit status 253; **FS-01**'s NUL
byte before the newline with `reproduce`). The same triple is given as `float`s or widened to
`double`s.

## 4. The kinds of surface

| Value | Name | Distance formula |
|---|---|---|
| 0 | `MRIS_SURFACE` | 0 |
| 1 | `MRIS_PATCH` (also `MRIS_CUT`) | 0 |
| 2 | `MRIS_PLANE` | 0 |
| 3 | `MRIS_ELLIPSOID` | 0 |
| 4 | `MRIS_SPHERE` | 1 |
| 5 | `MRIS_PARAMETERIZED_SPHERE` | 1 |
| 6 | `MRIS_RIGID_BODY` | 0 |
| 7 | `MRIS_SPHERICAL_PATCH` | 0 |
| 8 | `MRIS_UNORIENTED_SPHERE` | 0 |
| 9 | `MRIS_PIAL_SURFACE` | 0 |

The kind is an `int`; asking the name or the distance formula of any other value is a failed
assertion, `<BUILD_ROOT>/utils/mrisurf_base.cpp:50 false` (name) or `...:63 false` (formula).
Two kinds are **compatible** when their formulas are equal (the first kind's checked first). The
compatibility check of the original coordinates' kind against the surface's writes nothing when
compatible, else the debug message `using incompatible <name 1> and <name 2>` (shown only with the
verbose diagnostic bit), and goes on.

**Other small rules:**

- Comparing two angle triples compares their 12 bytes as `memcmp` does (each float's bits, little
  end first; so `-0` and `+0` differ and identical NaNs are equal): 0 when equal, else the first
  differing byte of the first triple minus that of the second, as unsigned values (for example 128
  for `-0` against `+0` in the first angle) (observed: glibc 2.35 on x86-64).
- Comparing two floats for sorting gives 1 when the first is greater, -1 when it is smaller, else 0
  (NaN compares 0 with everything).
- The repeatable face-split choice of two vertex numbers `a`, `b`: FreeSurfer's rounding `nint`
  (`specs/freesurfer-core.md` §11) of `sqrt(1.9 a) + sqrt(3.5 b)` in double; a negative number makes
  the sum NaN and the rounding is **FS-12**'s (default 0, `reproduce` -2147483648).
- The "fix vertex area" switch: 1 at start; setting it returns the new value.

## 5. The neighbour counts

- **Setting the 1-hop count** of a vertex to `n`, **clearing** it (to 0), **adding** `a` and
  getting the count before (default `a` = +1), **adding** `a` and getting the count after (default
  `a` = -1). The count is signed 16-bit: a sum outside its range wraps (32767 + 1 gives -32768).
  The program keeps the largest count seen (30 at its start); a count above it becomes the largest
  and writes the debug message `modVnum: vertex <vertex number> has <count> immediate neighbours`
  (verbose only).
- **The count at `i` hops** (1, 2 or 3): `vnum`, `v2num`, `v3num`; any other `i` is a failed
  assertion, `<BUILD_ROOT>/include/mrisurf.h:2512 false`.
- **The position of vertex `b` among the 1-hop neighbours of `a`**: the first index below `vnum`
  where the list holds `b`, else -1; -1 when the vertex has no neighbour list. `a` outside
  `[0, nvertices)` is a failed assertion, `<BUILD_ROOT>/include/mrisurf.h:2517 0 <= vno1 && vno1 <
  mris->nvertices`. **"Are neighbours"** is that position not being negative.
- **The plain neighbour test** (1 or 0, `b` among the first `vnum` of `a`'s list) checks neither
  `a` nor a missing list (FreeSurfer reads memory it does not own there; no caller is known to
  pass such a vertex).
- The two topology self-checks FreeSurfer's library calls are switched off in 8.2.0: they always
  answer true.

## 6. Geometric helpers

- **Sign** of a float or a double: 1.0 when above 0, else -1.0 (0 and NaN included), as a double.
- **Normalising** a float triple: `d = sqrt((v0² + v1²) + v2²)` in float; when `d > 0` each
  component is divided by `d` (in float); `d` is returned.
- **Close enough** (floats `a`, `b`): with `m` the larger of `|a|`, `|b|` (`|b|` when they are
  equal or a NaN is involved), 1 when `m < 1e-6`, or when `|a - b|` (in float) `< m · 0.01` (in
  double); else 0.
- **Projecting a point onto a sphere** of radius `r` centred at 0, in float: `dist =
  sqrt((x² + y²) + z²)`; `d = 0` when `|dist| < 2^-23`, else `1 - r / dist`; the point is
  `(x - d x, y - d y, z - d z)`; the function returns 0 with it.
- **Triples of doubles**: sum and difference component by component; the inner product `(u0 v0 +
  u1 v1) + u2 v2` (double), also given rounded to float; a triple times a number, component by
  component (the number second); the cross product `(u1 v2 - u2 v1, u2 v0 - u0 v2, u0 v1 - u1 v0)`.

## 7. Validation plan, part 1

- **Against the official code, function by function** (`validation/probes/fs-surfio/`): `fssurfio`
  runs FreeSurfer's own functions from the unit oracle's build (queue item 3.1-02) on seeded cases of
  15 commands: every selector of §3 on vertices of special values (both float and double results,
  and the surface views' selector at three access levels), the counts at hops of §5 with
  invalid hops, the neighbour position and tests with absent lists, invalid vertices and short
  lists, sequences of the count operations of §5 (with the verbose bit on and off, starting near
  the 16-bit limits), the helpers of §6 with NaNs, infinities, zeros and subnormals, the kinds of §4
  (valid and invalid, verbose on and off), the angle and float comparisons, the face-split choice
  (negative numbers included), the "fix vertex area" switch, and every read and write of the
  per-vertex, per-face and per-surface quantities the metric computations use, on a surface and on
  FreeSurfer's array-per-quantity copy of it. Measured 2026-11-13: 30,000 cases (seed 7), all
  identical with `reproduce`; the default differs only with the notices of FS-01 (the NUL byte),
  FS-03 (failed assertions end with status 1) and FS-12 (the face split of negative numbers). The
  SHA-256 of the official outputs of seed 1 (450 cases) is checked by the port's test on every
  platform, also with AArch64's default NaN emulated.
- **The replays** of the first programs that use these functions (every program that reads a
  surface, from `mris_info` and `mris_convert` on), with `reproduce`, on the recorded heads (the
  programs' items).

## 8. Command lines

A surface keeps up to 1,000 command lines (the programs that made it), in order. **Adding one**
stores its bytes before the first NUL as the next line and returns 0. When the surface already
holds 1,000 (or more), the line is not stored: standard error gets `error: can't add cmd to surface
since max cmds (<count>) has been reached`, and the count stays (**FS-112**: FreeSurfer stores the
line past the end of its list, over the count of lines, which then holds a memory address; larmorx
keeps 1,000 lines in both modes, with FS-112's notice).

## 9. The neighbourhood checksum

A vertex's checksum is a 64-bit unsigned number: start from `2166136261` (`0x811c9dc5`); for each
byte `b` of the sequence below, `h = (h XOR b) · 16777619`, modulo 2^64 (FNV-1a's step with the
32-bit prime, kept in 64 bits). The sequence, little-endian:

1. the 1-hop, 1-2-hop and 1-3-hop neighbour counts and the count in use (`vnum`, `v2num`, `v3num`,
   `vtotal`: 2 bytes each, signed), then the neighbourhood size filled, the current size and the
   number of faces (1 byte each); the clock copy (`nsizeMaxClock`) does not enter;
2. when the vertex has a neighbour list: its first `s` entries (4 bytes each), where `s`, the size
   in use, is the count at the filled size's hops (`vnum`, `v2num`, `v3num` for size 1, 2, 3; 0 for
   any other size) or `vtotal` when that is larger;
3. when the vertex has a face list: its `num` face numbers (4 bytes each), then the `num`
   positions of the vertex in those faces (1 byte each);
4. when the vertex has distances: the first `s` (4-byte floats, their bits); then likewise its
   original distances.

No coordinate, value, flag or mark of the vertex enters the checksum. FreeSurfer's topology fixer
saves it with a vertex's state and checks it when the state is restored (a mismatch is a failed
assertion). Lists shorter than what the sequence reads are outside the behaviour (FreeSurfer reads
memory it does not own).

## 10. Comparing two surfaces

The simple comparison of surfaces 1 and 2 with a tolerance count `ndiffmin`, a distance threshold
and a verbosity writes to standard output (numbers of `%g` form are C's `%g`) and returns:

1. `Entering MRISdiffSimple(): ndiffmin=<n>, rmsthresh=<%g>, verbosity=<n>`;
2. different vertex counts: `Surfaces differ in the number of vertices <n1> <n2>`, returns 1;
   different face counts: `Surfaces differ in the number of faces <n1> <n2>`, returns 2;
3. the vertices whose 1-hop counts differ, counted (with verbosity > 0 each writes `<k> Surfaces
   differ in number of neighbors at vertex <vno>   <n1> <n2>`, `k` the count before it, three
   blanks before the counts); more than `ndiffmin`: `Surfaces differ in number of neighbors at a
   vertex ndiff=<k>`, returns 3;
4. the vertices whose rip flags differ, counted; more than `ndiffmin`: `Surfaces differ in ripflags
   ndiff=<k>`, returns 4;
5. for each vertex unripped in both: the distance `sqrt((dx·dx + dy·dy) + dz·dz)` in double, each
   difference taken in float (surface 1's coordinate minus surface 2's) and widened; it is stored
   as surface 1's `val` (rounded to float); the vertex numbered `Gdiag_no` writes `vtxno <vno>
   [<x1>,<y1>,<z1>] [<x2>,<y2>,<z2>] <distance>` (two blanks after the number); the largest
   distance (a strictly larger one replaces it, so NaN never does; starting at 0) and its vertex
   (0 at start) are kept, and the distances summed in vertex order; a distance above the threshold
   counts (with verbosity > 0: `<k> Surfaces differ in xyz at vertex <vno>  rms=<d> (<x1>,<y1>,<z1>)
   (<x2>,<y2>,<z2>)`);
6. more than `ndiffmin` counted: `Surfaces differ in vertex xyz ndiff=<k>, rmsmax = <max> at <vno>,
   rmsmean = <sum / number of vertices compared>` (0 compared gives C's NaN, printed `-nan`),
   returns 4;
7. else, when the largest distance is above 0, `rmsmax = <max>`; then `surfaces do not differ`;
   returns 0.

## 11. Borrowed marks, per-vertex scratch arrays, a frozen vertex count

- A surface records which of two vertex marks (`marked` = 0, `marked2` = 1; 2 is the list's end)
  a function has **borrowed**, as bits of an integer (bit `1 << n`). Borrowing returns 123 and
  sets the bit; borrowing one already set is a failed assertion,
  `<BUILD_ROOT>/utils/mrisurf_base.cpp:83 !(bits & *tc)`. **Checking** a borrow (the 123 is not
  looked at) asserts the bit is set (`...:92 (bits & *tc)`); **returning** it asserts the same
  (`...:99 (bits & *tc)`) and clears the bit.
- **A per-vertex scratch array** of `nvertices` floats raises the surface's frozen-vertex counter
  by one (while it is above 0 the vertex count may not change); FreeSurfer leaves the values
  undefined (larmorx gives 0); a negative vertex count gives no array (the allocation fails).
  **Freeing** it empties the caller's reference and lowers the counter by one. The counter is a
  plain `int` (no check: it may go negative).

## 12. The integrator's file names

Three surface names (initially `inflated`, `smoothwm`, `smoothwm`) and three curvature file names
(`inflated.H`, `sulc`, none) tell the surface integrator what to read (its own part).

- **Setting the inflated name** to `n` makes the first surface name `n` and the first curvature
  name `n.H`; returns 0. A name of 1,022 bytes or more (before a NUL) ends the official program
  with `*** buffer overflow detected ***: terminated` on standard error and signal 6 (exit status
  134) (**FS-111**; observed: 1,021 bytes work, 1,022 abort). larmorx takes any length, with
  FS-111's notice; `reproduce` gives the original's end.
- **Setting the sulcal name** makes the second curvature name; **setting the original name** makes
  the second and third surface names; both return 0. Names are bytes before a NUL.
- The negative-area weight of the surface integrator starts at 10.0 (a double).

## 13. Validation plan, part 2

The probe of §7 gains six commands (21 in all): command lines (counts from 0 to 1,003, lines with
NULs and high bytes), the checksum with its size in use (every filled size 0 to 3, 4 and 255,
negative counts, absent lists, lists longer than read, random values outside the neighbourhood),
the comparison (equal and different vertex and face counts, differing 1-hop counts and rip flags,
NaN and infinite coordinates, `Gdiag_no` on and off, negative `ndiffmin`, verbosity 0 and 1), the
borrowed marks (every order of borrow, check and return over the three values, from any starting
bits), the scratch arrays (negative, zero and positive vertex counts, frozen counters from -2) and
the file names (sequences of the three settings, NULs, high bytes, inflated names of 1,019 to 2,100
bytes). Measured 2026-11-13: seed 1, 630 cases, all identical with `reproduce` (the port's test
checks their SHA-256 on every platform); the default differs only with the notices of FS-01, FS-03,
FS-12 and FS-111 (FS-112's cases give the same output in both modes).

## 14. Notation for the coordinate operations

`a ⊕ b`, `a ⊖ b`, `a ⊗ b` are one IEEE operation in the type named (float or double), with the
official build's NaN rule: a NaN made from numbers is the default NaN with the sign set; where both
operands are NaNs the result is the **left** one's, quieted (§1). The formulas below are written in
the order that rule needs; for numbers any order gives the same result. "(f)" is a float
operation, "(d)" a double one; a float widened to double or a double rounded to float keeps a NaN's
sign and the top of its payload.

## 15. The neighbour distances' storage

Each vertex has distances to its neighbours in the current coordinates (`dist`, with a capacity)
and in the original ones (`dist_orig`, with its own capacity). The surface remembers, as bit 1 and
bit 2 of `dist_alloced_flags`, whether some vertex's distances (original distances) are in use.
When distances are **freed** they become absent with capacity 0, but their buffer is kept for the
next use.

- **Freeing the distances** sets `dist_nsize` to 0; when bit 1 is set, every vertex's distances
  become absent and the bit is cleared (bit 2 and the original distances likewise for **freeing
  the original distances**, which leaves `dist_orig_nsize`).
- **Making** a vertex's distances (original distances): room for the vertex's size in use (§9's
  `s`), all zero.
- **Growing** them to a minimum capacity `c`: room for the larger of `s` and `c`; the values below
  the vertex's `vtotal` (for original distances: below their old capacity) are kept, the rest zero.
- In both, when the capacity is already enough nothing is reallocated (the values from the old
  size on are still zeroed). When it is not, the kept buffer is resized to exactly the new
  capacity, keeping the values it holds up to the shorter length; making a buffer for a vertex
  whose distances were absent sets the bit. A buffer that never existed holds no values: growing
  it keeps undefined values in FreeSurfer (larmorx gives 0; findings).
- **Taking the buffer** for a new set of distances of capacity `c`: the kept buffer (when the
  distances are absent; it then leaves the vertex) or a new one, resized to `c`.
- **Setting** a vertex's distances to a buffer with a new capacity sets bit 1, frees the kept
  buffer and makes the given one the distances; a new capacity below the present one is a failed
  assertion, `<BUILD_ROOT>/utils/mrisurf_base.cpp:334 newCapacity >= v->dist_capacity`.
- The metric-properties copy's freeing was never written: a failed assertion,
  `<BUILD_ROOT>/utils/mrisurf_base.cpp:414 !"MRISfreeDistsButNotOrig(MRIS_MP* mris) NYI"`, so its
  rotation and its step along the motion vectors always end that way.

## 16. The coordinate operations

"Every vertex" includes ripped ones unless said. The **bounding box** of a set of points: from
`lo = 10000`, `hi = -10000` (floats), each coordinate above `hi` replaces it and below `lo`
replaces it (so NaNs never enter); the centre is `0.5 ⊗ (lo ⊕ hi)` (f) (a double sum of the two
widened, rounded to float, gives the same number). **Computing the surface's dimensions** stores
the current coordinates' box (`xlo ylo zlo`, `xhi yhi zhi`) and centre (`xctr yctr zctr`).

The **logic problem** of setting coordinates: when bit 1 (for current coordinates; bit 2 for the
original ones) of `dist_alloced_flags` is set, FreeSurfer's logic-problem report of
`specs/freesurfer-core.md` (shown with `FREESURFER_reportLogicErrors`, thinned per place) with the
message `dist not freed when setXYZ called.  Add call to MRISfreeDistsButNotOrig(MRIS*)`
(`dist_orig not freed when setOriginalXYZ called.  Add call to MRISfreeDistOrigs(MRIS*)`), the
function name `<unknown>` and the caller's file and line; the coordinates are set anyway.

| Operation | Behaviour |
|---|---|
| set a vertex's current (original) coordinates | the logic problem; a vertex outside `[0, nvertices)` is a failed assertion `<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:65 (0 <= vno) && (vno < mris->nvertices)` (`:180` for original coordinates) |
| export | three arrays of the current x, y, z; a negative vertex count is a failed assertion `...:80 0 == posix_memalign((void**)ppx, 64, n*sizeof(float))` |
| import from three arrays | the logic problem (line 131), the coordinates, the box and centre |
| copy from another surface | the logic problem (line 151); another vertex count is a failed assertion `...:154 nvertices == mris_from->nvertices`; the coordinates, the box and centre |
| original from current | frees the original distances, `origxyz_status = status`, every vertex's original coordinates become its current ones |
| mean radius | `d = sqrt((z⊗z) ⊕ ((x⊗x) ⊕ (y⊗y)))` (f; a negative argument cannot occur, NaN passes), `sum ⊕= d`, `sum2 ⊕= d⊗d` (d) over every vertex; mean `sum ⊘ N`; with a deviation asked, `sqrt((((sum2 ⊘ N) ⊖ (mean⊗mean)) ⊗ N) ⊘ (N - 1))` (d; `N` the vertex count: 0 gives NaN, 1 a division by 0) |
| import from three arrays of a kind | kind 4 (current) frees the distances and sets the current coordinates; any other kind is the fatal error `MRISimportVertexCoords: which <n> not supported` (code -3) at the first vertex, nothing with no vertices; returns 0 |
| reverse a set | for every unripped vertex of the current (4), canonical (3) or original (0) set, the sign of x (direction 0 and any other value), y (1) or z (2) flips (original coordinates through their setter, line 328); any other set is the fatal error `MRISreverseCoords: unsupported which_vertices <n>` (code -3) at the first unripped vertex; direction 0 with the face flag reverses the faces; returns 0. The plain **reverse** does the same on the current set |
| reverse the faces | every face's first and third vertices swap; for each of its three vertices, the vertex's position in the face (the first match) is written into its position list wherever its face list (first `num`) names this face; a vertex not in the face is a failed assertion `<BUILD_ROOT>/utils/mrisurf_topology.cpp:1929 n < VERTICES_PER_FACE` |
| scale by `s` (double; `MRISscale`, `MRISscaleVertexCoordinates`; not `MRISscaleBrain`) | frees the distances; each current coordinate `x ⊗ s` (d, stored as float); the box's ends and centre likewise but `zhi`, which is `s ⊗ zhi` (d). With `s < 0` the box stays upside down in FreeSurfer (**FS-113**; larmorx swaps each axis's ends, `reproduce` does not); returns 0 |
| flip a patch | every `x` negated; `xlo = -xhi`, `xhi = -xlo` (the old values), `xctr = -xctr`; returns 0 |
| translate by `d` (floats) | every current coordinate `x ⊕ dx` (f); the box and centre `dx ⊕ xlo`, ... for all but `zhi`, which is `zhi ⊕ dz`; the distances are not freed; returns 0 |
| scale then translate (`s`, `d` doubles) | frees the distances; each coordinate `(x ⊗ s) ⊕ d` (d, stored as float); the box and centre likewise (each end and the centre `(e ⊗ s) ⊕ d`, but `ylo`, `zlo`: `d ⊕ (s ⊗ e)`); a negative factor leaves that axis's box upside down (FS-113, as for the scale) |
| anisotropic scale (`sx sy sz` floats; `MRISscaleBrain(s)` is this with `s` three times) | computes the dimensions and frees the distances; when all three are 1 nothing else; else, around the centre `c`, each coordinate `((x ⊖ c) ⊗ s) ⊕ c` (f); the low ends the same, the high ends `c ⊕ (s ⊗ (hi ⊖ c))`; each axis's two results stored in order (the first as `lo` when it is below the second, else swapped: NaN swaps); the new centre `(hi' ⊕ lo') ⊗ 0.5` (f) of the two results before ordering; returns 0 |
| rotate by `α, β, γ` (radians, floats) | frees the distances; `sa, ca` the float sine and cosine of α (likewise `sb cb`, `sg cg`; glibc's with `reproduce`); with `cacb = ca⊗cb`, `cacg = ca⊗cg`, `cacgsb = cacg⊗sb`, `sasg = sg⊗sa`, `cgsa = cg⊗sa`, `casbsg = (sb⊗ca)⊗sg`, `cbsa = cb⊗sa`, `cgsasb = sb⊗cgsa`, `casg = ca⊗sg`, `sasbsg = (sa⊗sb)⊗sg`, `cbcg = cg⊗cb`, `cbsg = sg⊗cb`, `k1 = (-cacgsb) ⊖ sasg`, `k2 = cgsa ⊖ casbsg`, `k3 = cgsasb ⊖ casg`, `k4 = cacg ⊕ sasbsg` (all f), each vertex becomes `x' = ((k1⊗z) ⊕ (cacb⊗x)) ⊕ (k2⊗y)`, `y' = ((k3⊗z) ⊖ (x⊗cbsa)) ⊕ (k4⊗y)`, `z' = ((z⊗cbcg) ⊕ (x⊗sb)) ⊕ (y⊗cbsg)` (the rotation Z(α)·Y(β)·X(γ)) |
| multiply by a matrix `M` | frees the distances; each vertex's `(x, y, z, 1)` times `M` with FreeSurfer's float matrix product (`specs/freesurfer-maths.md`); the first three rows are the new coordinates; when `M` is not 4 x 4 the product prints its error for every vertex and the vertex becomes `(0, 0, 0)`; an absent `M` is the product's fatal error; returns 0 |
| spherical coordinates | frees the distances; with `x, y, z` widened, `d2 = (x⊗x) ⊕ (y⊗y)`, `(x, y, z)` become `(atan2(y, x), atan2(z, sqrt(d2)), sqrt((z⊗z) ⊕ d2))` (d, stored as float); `atan2` with a NaN argument gives `x ⊕ y` (observed); returns 0 |
| move the origin to `p` | computes the dimensions, translates by `px ⊖ xctr`, ... (f), then the centre is exactly `p` |
| centre | moves the origin to `(0, 0, 0)` |
| centre of gravity | the sums `s ⊕= x` (d) over every vertex, each divided by the vertex count (d); **centring on it** translates by minus the centre rounded to float and returns the centre |
| blend with the temporary set (`a`, `b` floats) | frees the distances; `x = (x ⊗ a) ⊕ (tx ⊗ b)` (f) |
| blend with the normals (`a`) | frees the distances; `x = (nx ⊗ a) ⊕ x` (f) |
| step along the motion (`dt` double) | frees the distances; every unripped vertex `x = (dx ⊗ dt) ⊕ x` (d, from the float step and coordinate; stored as float) |

## 17. Validation plan, part 3

The probe's `surf` command: a surface of 0 to 5 vertices and up to 3 faces from the case (every
coordinate set the operations use, rip flags, neighbour counts and face lists, distances in every
state: absent, valid, freed with a kept buffer, with capacities below their buffers), its box,
`dist_alloced_flags`, `dist_nsize` and kinds, then 1 to 5 of the operations of §15-16 (special
floats: NaNs of both signs with payloads, signalling ones, infinities, zeros, subnormals; negative,
unit and NaN factors; matrices of 4 x 4, 3 x 4, 4 x 3 and none; the logic problem's report on and
off), then the whole state. Measured 2026-11-13: seed 11, 4,000 such cases identical with
`reproduce`; 1,331 cases of NaN and special coordinates for the spherical coordinates; 300,000
random spherical coordinates identical (glibc 2.35's `atan2` differs from the correctly rounded
one in the last bit of about 0.09 % of random arguments, measured; none of those reaches a float
result here, so a correctly rounded `atan2` suffices).

## 18. Averaging and smoothing positions

Notation as §14. `s` a vertex's 1-hop neighbours: the first `vnum` entries of its neighbour list;
"unripped" neighbours are those whose rip flag is 0.

- **Averaging the positions `n` times** (`n` an int; no round for `n <= 0`, but the distances are freed and the box computed all the same): the distances (not the
  original ones) are freed (§15), then each round computes, for every vertex from the previous
  round's positions, `x' = (x ⊕ Σ xn) ⊘ c` (f), the sum in neighbour order (`x ⊕ xn1 ⊕ xn2 ...`,
  left to right), over its unripped neighbours, `c` their count plus 1 as a float. A ripped
  vertex, or one with `vnum <= 0`, keeps its position **without** the division (a signalling NaN
  stays signalling; with neighbours that are all ripped the division by 1 is made and quiets it).
  The rounds' results then replace the current coordinates as the import of §16 does (the box and
  centre; no logic problem, since the distances were freed). Returns 0.
- **Smoothing `n` times with step `t`** (`t` a float, cut to 1 when `t > 1`): first the logic
  problem `MRISsmoothSurface was calling MRIScomputeMetricProperties too soon` (FreeSurfer's
  report of `specs/freesurfer-core.md`, function `MRISsmoothSurface`, at
  `<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:1172`; the variable
  `FREESURFER_fix_MRISsmoothSurface1` names the fix and changes nothing else); the distances freed;
  each round, for every vertex, `m = (0 ⊕ Σ xn) ⊘ c` (f) over its unripped neighbours (none for a
  ripped vertex; `c` their count, so `0 ⊘ 0`, the default NaN, without any) and then, when `t` is
  exactly 1, `x' = m`, else `x' = ((m ⊖ x) ⊗ t) ⊕ x` (f; a NaN `t` takes this branch); the rounds'
  results imported as above; then the metric properties are computed (queue items 3.1-51 and
  3.1-52).

## 19. Centring a sphere

The current coordinates are moved and scaled so the surface's centre is the origin and its radius
100, in double unless marked (f):

1. `Finding true center and radius of Spherical Surface...` on standard error (no newline).
2. A surface with **no vertex** never returns in FreeSurfer (its energy is 0 and its gradient
   `0 ⊘ 0`, so the step search of 5 never ends): **FS-114**; larmorx refuses it, in both modes, with
   the fatal error `MRIScenterSphere: the surface has no vertex, so it has no centre` (code -4,
   FreeSurfer's fatal-error form) after the message of 1.
3. The bounding box over every vertex (from -10000 and 10000, each widened coordinate above or
   below replacing the end; NaNs never enter); the start `c = (lo ⊕ hi) ⊗ 0.5` per axis.
4. With `dx = x - cx` widened (d), the **squared radius** `R²(c) = (Σ ((dx⊗dx ⊕ dy⊗dy) ⊕ dz⊗dz)) ⊘ N`
   (each term added to the running sum, the sum on the left), and the **energy**
   `E(c, R²) = Σ ((((dy⊗dy) ⊕ (dx⊗dx)) ⊕ (dz⊗dz)) ⊖ R²)²` (note: `dy²` first), over every vertex,
   `N` the vertex count as a double.
5. `R² = R²(c)`, `E = E(c, R²)`. If `E(0, 10000) < E`: `c = 0`, `R² = 10000`, `E = E(0, 10000)`.
   If `E(0, R²(0)) < E`: `c = 0`, `R² = R²(0)`, `E = E(0, R²)`.
6. `last = E ⊕ 1`; while `E < last` (at most 100 rounds; the 101st stops before doing anything):
   `last = E`; the **gradient** `g = (Σ (dx ⊗ e), Σ (dy ⊗ e), Σ (e ⊗ dz)) ⊘ N` with
   `e = ((dx⊗dx ⊕ dy⊗dy) ⊕ dz⊗dz) ⊖ R²` (sums as in 4); `d = sqrt((gx⊗gx ⊕ gy⊗gy) ⊕ gz⊗gz)`; when
   `d > 1`, `g = g ⊘ d`. Then with `ε = 2`, while `E >= last` (a NaN energy ends it): `ε = ε ⊗ 0.5`, the trial
   centre `c' = (g ⊗ ε) ⊕ c` per axis, `E = E(c', R²(c'))`, `d` recomputed from `g` as above, and
   the repeat ends at once when `ε ⊗ d < 1e-11`. After the repeat: when `E < last`, `c = c'` and `R² = R²(c)`; else `E = E(c, R²)`.
7. `k = sqrt(10000 ⊘ R²)`; every vertex `x = ((x ⊖ cx) ⊗ k) ⊕ 0` (stored as float).
8. Twice for every vertex: `r² = ((y⊗y) ⊕ (x⊗x)) ⊕ (z⊗z)` (f, widened), `k = 100 ⊘ sqrt(r²)`,
   `x = x ⊗ k` (d, stored as float), likewise `y`, `z`.
9. `done\nSurface centered at (0,0,0) with radius 100.0 in <n> iterations\n` on standard error, `n`
   the rounds started in 6 (101 when the limit stopped them).

## 20. The neighbour distances

A vertex's **count in use** for distances is `vtotal`; when checking, it is its count at the
stored number of hops (`vnum`, `v2num`, `v3num` for 1, 2, 3). The **formula** comes from the kind of
surface (§4): the plane formula, or the sphere's for the kinds that use it; the current
coordinates use `status`, the original ones `origxyz_status`; a kind outside the list is §4's
failed assertion (`<BUILD_ROOT>/utils/mrisurf_base.cpp:63 false`).

**Computing** the distances (current: into `dist`; original: into `dist_orig`) at `h` hops:
`h <= 0` is a failed assertion `<BUILD_ROOT>/utils/mrisComputeVertexDistancesWkr_extracted.h:15 0 <
new_dist_nsize`, `h > 3` one at `:16 new_dist_nsize <= 3`. For every unripped vertex the distances
are **made** (§15: room for the size in use, all zero), then for each of its first count-in-use
neighbours (ripped ones too):

- **plane formula:** with `xd = x ⊖ xn` (f), `d = sqrt((zd⊗zd) ⊕ ((yd⊗yd) ⊕ (xd⊗xd)))` (f,
  correctly rounded; `sqrt` of a negative cannot occur, of a NaN passes it);
- **sphere's formula:** 0 when the neighbour is ripped or its length (below) is below
  `FLT_EPSILON`; else `|angle| ⊗ r` (f), `r` the vertex's own length, `angle` the approximate
  angle between the vertex's unit vector and the neighbour's position (`specs/freesurfer-maths.md`'s
  approximate angle with a known length; its dot product's third term is `z2 ⊗ n.z`, the
  neighbour's coordinate first). A vertex's **length** and **unit vector** are the normalised load
  of its position (`specs/freesurfer-maths.md`: `sqrt((x⊗x ⊕ y⊗y) ⊕ z⊗z)` in double rounded to
  float; the unit vector `(x, y, z) ⊗ (1 ⊘ len)` (f), or `(1, 0, 0)` for length 0); the vertex's own
  length may be 0 or not finite (its distances are then whatever the product gives).

Then, when no unripped vertex has a non-zero x coordinate (counted over every unripped vertex;
when checking with the plane formula, only over those whose distances exist), the logic problem
`all xyz inputs zero - cant fix` with no fixing variable (file
`<BUILD_ROOT>/utils/mrisComputeVertexDistancesWkr_extracted.h`, line 232, function
`mrisComputeVertexDistancesWkr`, or `mrisComputeOriginalVertexDistancesWkr` for the original
ones). Computing returns 0 and sets `dist_nsize` (`dist_orig_nsize`) to the surface's `nsize`,
the number of hops used.

**Checking** the stored distances: true at once when `dist_nsize` (`dist_orig_nsize`) is 0; else
the same computation at that many hops (its assertions too), only for vertices whose distances
exist, nothing made or stored: true when every computed distance equals the stored one (a NaN never
equals), false otherwise. In the plane formula the checking sum is
`(zd⊗zd) ⊕ ((xd⊗xd) ⊕ (yd⊗yd))` (the computing one adds `yd²` first): only NaN bits can differ.

**Computing the original distances if necessary:** nothing when bit 2 of `dist_alloced_flags` is
set; else the logic problem `dist_orig not already computed` (line 1628, function
`mrisComputeOriginalVertexDistancesIfNecessaryWkr`, fixed by `FREESURFER_fix_missing_dist_orig`),
the original distances computed, and, unless that variable is set, every vertex's original
distances set to 0 for its whole capacity (FreeSurfer's earlier behaviour, kept on purpose).

**Clearing the original distances:** every unripped vertex's first `vtotal` original distances 0
(a vertex without them, or with fewer, is outside the behaviour). **Scaling the distances** by `k`
(float): every unripped vertex's distances in use (the size of §9) `d ⊗ k` (f). Both return 0.

**The percent distance error:** for a surface marked a patch (§2's `patch`, whatever its kind; kind 1 without the mark is no patch here) the scale is 1; otherwise a total area or original
area not above 0 is a failed assertion (`...mrisurf_metricProperties.cpp:1682 mris->total_area >
0.0`, `:1683 mris->orig_area > 0.0`) and the scale is `sqrt(orig_area ⊘ total_area)` (f, then
widened). For every unripped vertex and each of its first `vtotal` neighbours, `dist = d ⊗ scale`
(d; 0 without distances), `odist` the original distance widened (0 without them); the sums
`Σdist ⊕= dist`, `Σodist ⊕= odist`, `Σerr = |dist ⊖ odist| ⊕ Σerr` (the new term on the left) and
the count of pairs. With `DIAG_VERBOSE` set, the debug messages `MRISpercentDistanceError called
when all dist zero` when `Σdist == 0` and `MRISpercentDistanceError called when all dist_orig zero`
when `Σodist == 0`. With a count of 0 nothing is divided (the count becomes 1); else `Σodist` and
`Σerr` are divided by the count; the result is 100000 when `|Σodist| < FLT_EPSILON`, else
`100 ⊗ (Σerr ⊘ Σodist)`.

## 21. Areas, triangle corners and coordinate sets

- **Clearing the original area** sets every unripped vertex's `origarea` to 0 (returns 0); the
  variant with `val2` clears both.
- **A face's area at corner `n`** (0, 1, 2; `n0` the previous corner, `n1` the next, cyclically):
  with `p` the corner's current position, `v0 = p ⊖ p0`, `v1 = p1 ⊖ p` (f), the cross product
  `d1 = (v0y⊗v1z) ⊖ (v1y⊗v0z)`, `d2 = (v0z⊗v1x) ⊖ (v1z⊗v0x)`, `d3 = (v0x⊗v1y) ⊖ (v1x⊗v0y)`, the
  length `L = sqrt((d1⊗d1 ⊕ d2⊗d2) ⊕ d3⊗d3)` (f) and `dot = ((px⊗d1) ⊕ (d2⊗py)) ⊕ (d3⊗pz)` (f);
  the area is `-L` (the sign bit flipped, also of a NaN) when `dot < 0`, else `L`.
- **Zeroing negative areas:** every unripped vertex's and face's area below 0 becomes 0 (NaN
  stays); returns 0.
- **A face's three corners** as doubles: the original coordinates; or the white set (9), the pial
  set (7), or the current set for any other kind. Returns 0.
- **Extracting a coordinate set** into three float arrays: current (4), target (10), white (9),
  layer IV (11), pial (7), inflated (5), flattened (6), canonical (3), original (0), the second
  temporary set (8) or the temporary set (2), every vertex; any other kind is the fatal error
  `MRISextractVertexCoords: which <n> not supported` (code -3) at the first vertex (nothing without
  vertices). Returns 0.

## 22. The curvature operations

The surface's curvature **range** (`max_curv`, `min_curv`): from the first unripped vertex's `curv`
both, then each `curv` above the maximum or below the minimum replacing it (NaN never enters
after the first); unchanged with no unripped vertex. Below, `mean` is the unripped vertices' mean
curvature, `Σ ⊕= curv` (d) divided by their count (`0 ⊘ 0` without any); every result is stored as
float; each operation returns 0.

| Operation | Behaviour |
|---|---|
| clear | every unripped vertex's `curv` 0 (the variant with `val2` clears both) |
| rectify | every vertex's `curv` (ripped too) its absolute value (sign bit cleared), then the range |
| scale to `[a, b]` (floats) | over the unripped vertices, the old range from -100000 and 100000 (doubles: each `curv` above or below replacing it), `k = (b ⊖ a) (f, widened) ⊘ (old max ⊖ old min)`, each `curv = ((curv ⊖ mean) ⊗ k) ⊕ mean`; the range is not updated |
| smooth the mean curvature `n` times | each round, for every unripped vertex, `d = H' ⊘ w` (d) with `H' = (H ⊗ 0.4 (f), widened) ⊕ Σ(0.25 ⊗ Hn)` over the first `vnum` neighbours then `⊕ Σ(0.05 ⊗ Hn)` from there up to `v2num` (0.05 being `0.25 - 0.4/2` in float; products in double), `w = (0.4 + vnum·0.25) + (v2num - vnum)·0.05` (f, the counts as floats); then every unripped vertex's `H` becomes its `d` |
| zero mean | every unripped `curv = curv ⊖ mean`; with `DIAG_SHOW` and `DIAG_VERBOSE`, `curvature mean = %2.3f` on standard output first; then the range |
| normalise, median (1) | every vertex's `curv` (ripped too) sorted by the C library's `qsort` with the float comparison (`specs/glibc-qsort.md`; a NaN compares equal), the median the element at `nvertices / 2` (widened); `std = sqrt(Σ(curv ⊖ median)² ⊘ count)` over the unripped; `curvature median = %2.3f, std = %2.3f` on standard output; every unripped `curv = (curv ⊖ median) ⊘ std`; then the range. A surface with no vertex is outside the behaviour (FreeSurfer reads one past its empty copy) |
| normalise, none (-1) | nothing |
| normalise, any other value (the mean, 0) | `std = sqrt(Σ(curv ⊖ mean)² ⊘ count)`; `curvature mean = %2.3f, std = %2.3f` on standard output; every unripped `curv = (curv ⊖ mean) ⊘ std`; then the range |
| normalise the variance | as the mean's, but `curv = ((curv ⊖ mean) ⊘ std) ⊕ mean`, and the message only with `DIAG_SHOW` and `DIAG_VERBOSE` |
| count compressed edges closer than `m` (double) | for every unripped vertex and each unripped 1-hop neighbour, `dx = xn ⊖ x` (f, widened), `sqrt((dx⊗dx ⊕ dy⊗dy) ⊕ dz⊗dz) < m`; returns the count (each pair counted from both ends) |
| store the mean curvature | every unripped vertex's `H` becomes its `curv` |

The messages' numbers are `printf`'s `%2.3f` of the doubles (`nan`, `-nan`, `inf`, `-inf` as glibc
writes them).

## 23. Saved coordinates

**Saving** the current coordinates keeps the vertex count and every vertex's `x, y, z`.
**Loading** them back sets each vertex's coordinates through the setter of §16 (its logic problem,
at the setter's place `<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:3148`, once per vertex as
the report's thinning allows); a saved count other than the surface's is a failed assertion
`...:3145 nvertices == mris->nvertices`. **Popping** loads and then frees them.

## 24. Validation plan, part 4

The probe's `metric` command (run on the probe built with a stub metric-properties step that
writes `MP`, so the smoothing's averaging is compared alone): a surface of 0 to 6 vertices and up
to 4 faces from the case (every coordinate set, `curv`, `H`, `val2`, `d`, areas, rip flags, the
neighbour counts with a neighbour list of their largest length, distances in every state as §17,
the face areas and rip flags), the kinds (valid and outside the list), `dist_alloced_flags`, the
three hop counts (0 to 3, -1, 4), patch, total and original areas, the curvature range, the logic
problem's report on or off, the two fixing variables, `DIAG_SHOW|DIAG_VERBOSE` on or off; one case
in three NaN-heavy (a NaN of either sign with payloads, signalling ones, or an infinity in one value
of four); then 1 to 6 of the operations of §18-23; then the whole state. An operation whose reads
or writes would leave what the case allocated (clearing or scaling distances shorter than the
count in use, checking or the percent error over distances shorter than the count read) prints
`G` and is skipped, on both sides. Measured 2026-11-13: seeds 13 and 17, 2,000 and 10,000 such
cases identical with `reproduce` but FS-114's (FreeSurfer's never return: the probe's 5-second
alarm, `CRASH 14`, against larmorx's refusal; counted, not compared); the probe's whole-run numbers
are in `validation/probes/fs-surfio/README.md`.

## 25. Saved vertex positions and normals

**Saving the current positions** into a set (the kinds of §3, with 10 target and 11 layer IV):
- original (0): the original distances are freed (§15's "freeing the original distances"), the
  original coordinates' kind becomes the surface's kind, and every vertex's `origx, origy, origz`
  its `x, y, z`;
- temporary (2), canonical (3), inflated (5), flattened (6), pial (7), second temporary (8),
  white (9), target (`targx targy targz`, 10), layer IV (`l4x l4y l4z`, 11): every vertex's triple
  becomes its `x, y, z` (bits copied, ripped vertices too);
- any other kind (1, 4 current, 12 and above, negative): a failed assertion
  `<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:3230 false` when the surface has a vertex (§1;
  nothing happens without one).

After saving into the canonical set the canonical angles are computed (§26). Returns 0.

**Restoring positions** from a set: with the original set (0) first the check that the surface's
kind and the original coordinates' kind use the same distance formula (§4: when not, the debug
message `using incompatible <kind> and <kind>`, shown with `DIAG_VERBOSE`; a kind outside the list
is §4's fatal error); then `dist_nsize` becomes 0 and every vertex's `x, y, z` (ripped too)
becomes the set's triple: target, white, layer IV, pial, inflated, flattened, canonical, original,
second temporary, and the **temporary set for any other kind** (current 4, 1, 12, negative...).
On a **spherical patch** (kind 7) every unripped vertex's canonical triple then becomes the same
triple (white, pial, inflated, flattened, original, second temporary, temporary or any other: the
temporary set; the canonical set: unchanged), except for the target and layer-IV sets:

- **FS-115** (corrected by default, rule A): for the target and layer-IV sets the original
  surface sets the canonical triple to the **temporary** set (they are missing from the second
  list), so `cx, cy, cz` differ from the restored `x, y, z`. larmorx sets them to the restored
  set, as for every other named set, and notes FS-115 when a vertex's canonical triple differs by
  it; `reproduce` gives the temporary set.

Then the bounding box and centre are recomputed from the current coordinates (§16's
`mrisComputeSurfaceDimensions`). Returns 0. Restoring the old positions is restoring the temporary
set; storing the current positions is saving into it.

**Saving the normals** (`nx, ny, nz`) into the temporary set (2), the second temporary set (8),
the pial normals (`pnx pny pnz`, 7) or the white normals (`wnx wny wnz`, 9); **restoring** them
from the temporary, second temporary or pial normals. Any other kind, and restoring from the white
normals (9), is the fatal error `MRISsaveNormals: unsupported which <n>` (`ERROR_BADPARM`, code -2,
exit status 254; FS-01's NUL with `reproduce`; restoring names the saving function too) at the
first vertex, nothing without vertices. Return 0.

## 26. Canonical angles, the mean canonical radius, folding

**The mean canonical radius**: the canonical coordinates' bounding box in double (from 10000 and
-10000; each coordinate above the high end or below the low end replacing it, so a NaN never
enters), its centre `c = (lo ⊕ hi) ⊗ 0.5` (d), and the mean over every vertex (ripped too) of
`sqrt((dx⊗dx ⊕ dy⊗dy) ⊕ dz⊗dz)` with `dx = cx ⊖ c_x` (d), summed `r ⊕= …` (d) and divided by the
vertex count (d): `0 ⊘ 0`, the default NaN, without a vertex.

**The canonical angles**: the surface's radius becomes the mean canonical radius, then
`nint(radius)` (§1 of `specs/freesurfer-core.md`: FS-12 for NaN and values beyond `int`) as a
float `r`, and `radius` that float widened. For every vertex (ripped too): `theta = atan2f(cy,
cx)` and, when `theta < 0`, `theta = 2π ⊕ theta` in double (π as a double) rounded to float;
`d = (r⊗r) ⊖ (cz⊗cz)` (f), 0 when below 0 (a NaN stays), `phi = atan2f(sqrt(d), cz)`. The
official build's `atan2f(y, x)` is glibc 2.35's (`larmorx_core::math::atan2f_glibc` gives its
bits); larmorx's default takes the correctly rounded value instead (the double `atan2` rounded to
float: class (d) of the porting guide, no notice; on the probe's arguments of §29 about one call in
six differs), `reproduce` glibc's. Of NaN arguments both give the NaN of `x ⊕ y` (f), `x` being
the second argument (`cx`, or `cz`). Returns 0.

**Folding**: `Σ ⊕= (area ⊗ (k1 ⊖ k2)) ⊗ (k1 ⊖ k2)` (d, each float widened) over the unripped
vertices, from 0.

## 27. The face-normal cache

Each face has a cache entry (`nx, ny, nz`, `orig_area`, floats) and a deferral byte: bit 1 "the
normal is to be computed", bit 2 "the original area is to be computed" (any other bits count as
"deferred" for reading the normal only).

**A face's normal and original area from its corners' original coordinates** (`v1, v2, v3` the
face's three vertices in order; every operation (f)): `a = v2 ⊖ v1`, `b = v3 ⊖ v1` (each
coordinate), `n = a × b` with `nx = (ay⊗bz) ⊖ (by⊗az)`, `ny = (az⊗bx) ⊖ (bz⊗ax)`, `nz = (ax⊗by) ⊖
(bx⊗ay)`, `len = sqrt((nx⊗nx ⊕ ny⊗ny) ⊕ nz⊗nz)`. When `|len| < FLT_EPSILON` (a NaN is not):
`a = (v3 ⊖ v2) ⊗ 100`, `b = (v1 ⊖ v2) ⊗ 100` (the product of the float difference and 100, one
rounding), `n = a × b` as before, `len` as before, and when that is also below `FLT_EPSILON` the
length is taken as 1 (`n` kept as it is). The result is `n ⊘ len` (each coordinate) and `len ⊘ 2`
for the original area. A vertex number outside the surface is outside the behaviour (FreeSurfer
reads out of its array).

The operations:

| Operation | Behaviour |
|---|---|
| set the normal | the entry's `nx, ny, nz`; bit 1 cleared |
| set the original area | the entry's `orig_area`; bit 2 cleared |
| compute the face's normal | both computed from the original coordinates and set (both bits cleared) |
| read the normal (the entry) | when the byte is nonzero: the normal computed and stored, the original area too when bit 2 is set (otherwise the stored area kept), the byte 0; then the entry |
| read the original area | the stored area, when bit 2 is clear; see FS-116 |
| defer every face | every face's byte becomes 3 (with or without the variable `FREESURFER_deferSetFaceNorms_parallel`, read once per process: the same bytes) |
| recompute every face | every face's normal and area computed and stored, every byte 0 |
| undefer | every face with a nonzero byte gets both computed and stored (whatever its bits), byte 0 |

- **FS-116** (corrected by default, rule A): reading the original area of a face whose bit 2 is
  set prints `<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:7747 NYI` and a newline on standard
  error and ends the program with a deliberate segmentation fault (signal 11). larmorx computes the
  area as the cache would (half the length above), stores it, clears bit 2 (bit 1 stays) and
  returns it, noting FS-116; `reproduce` prints the message and ends with exit status 139.

## 28. The original area, storing and restoring the metric properties

- **The original area** of the surface: the sum (f, from 0, in face order) of the unripped faces'
  cached original areas, each read through "read the normal" of §27 (so a deferred face is computed
  first, and its normal too). **Setting the original area** stores it in the surface's
  `orig_area`.
- **Storing the metric properties**: for every unripped vertex, `origarea` becomes `area`; when it
  has distances (§15: in use), its original distances are made when it has none (§15's "making the
  original distances": zeroed, the size in use) and the first `vsize` of them (§5's size in use)
  become the distances' (bits copied); then for every unripped face, the cached original area
  becomes the face's `area` (bit 2 cleared) and its original angles its angles; the surface's
  `orig_area` becomes `total_area`. Returns 0. Reading or writing past a distance buffer's
  capacity is outside the behaviour.
- **Restoring the metric properties**: for every unripped vertex, `area` becomes `origarea` and the
  first `vsize` distances the original distances' (a vertex in use without both buffers is outside
  the behaviour: FreeSurfer writes through a null pointer); then for every unripped face, `area`
  becomes the cached original area ("read the original area": FS-116 when deferred) and its angles
  its original angles; the surface's `total_area` becomes `orig_area`. Returns 0.

## 29. Validation plan, part 5

The probe's `posn` command: a surface of 0 to 6 vertices and up to 4 faces from the case (every
coordinate set and the normals, `k1`, `k2`, `area`, `origarea`, `theta`, `phi`, rip flags, the
neighbour counts, distances in every state as §17, each face's corners (one face in six with two
equal corners), area, angles, original angles, rip flag, cache entry and deferral byte (0 to 3, 4,
6, -1)), the kinds (the spherical patch in one case of three, the rest as §24), `dist_alloced_flags`,
the hop counts, the radius (any double), total and original areas; one case in three NaN-heavy as
§24, one in four with original coordinates in steps of 2^-14 (so that a face's first cross product
is shorter than `FLT_EPSILON` and its second is not); then 1 to 6 of §25-28's operations (the kinds
valid mostly, 1, 4, 12 and -1 now and then); then the whole state (every coordinate set, the
angles, areas, distances, each face's area, angles, cache entry and byte, the radius, the areas,
the kinds, the hop counts, the bounding box). Storing or restoring the metric properties where it
would read or write past a buffer prints `G` and is skipped on both sides. Measured 2026-11-13:
seed 13, 10,000 `posn` cases identical with `reproduce` (602 of them FS-116's crash, 206 the
assertion of §25, 766 fatal errors); the default differs only where a notice says why (FS-01,
FS-03, FS-12, FS-115, FS-116) or in the angles of §26 (347 cases, correctly rounded `atan2f`);
seed 7, the probe's whole run of 48,024 cases (2,001 `posn`), the same; the seed-1 hash of every
command's 30 cases is in the probe's README.

## 30. A surface's room, counts and life

A surface has **room** for `max_vertices` vertices and `max_faces` faces and uses the first
`nvertices` and `nfaces` of them (all `int`). The vertex room holds, per place, a vertex (§2), its
neighbourhood, and the two kept distance buffers of §15; the face room holds, per place, a face
and its face-normal cache entry and deferral byte (§27). Every place a surface gains is zero in
every field (no list, no buffer, numbers 0); a place that leaves the room is gone.

**Making a surface** with room `max_vertices`, `max_faces` and counts `nvertices`, `nfaces`: every
field of the surface zero (every list absent, every name empty, the volume geometry's every
number 0 — its voxel sizes and direction cosines too, not the 1 and -1 a fresh geometry has —
no colour table, no transform, no matrices), then "changing the room of both" below with those four
numbers, then the neighbourhood size and its maximum (`nsize`, `max_nsize`) 1. The plain form gives
room for exactly the counts.

**Changing the vertex room** to `m` with `n` in use: `m` is raised to the present room when below
it (the vertex room never shrinks). Then, in this order, failed assertions (§1) at
`<BUILD_ROOT>/utils/mrisurf_base.cpp` with these lines and tests: 521 `nvertices >= 0` (`n`
negative), 522 `max_vertices >= nvertices` (`m < n`), 523 `!mris->nverticesFrozen` (the frozen
count below is not 0). The room becomes `m`: the places from the **old count in use** (not the old
room) up to `m` are zeroed — vertices that had been dropped from use by lowering the count lose
their fields here — except that a zeroed vertex's distance buffers stay kept (§15: absent, with
the buffer reused by the next making or growing); the kept-buffer places past the old room are
empty. Then `nvertices` = `n`, `max_vertices` = `m`, and the result is "done" (1).
The **zero-room rule** (FS-117): the official program's arrays behave as the system's memory
reallocation does, for which an array that exists, given zero places, ceases to exist, while an
array that does not exist, given zero places, comes to exist empty. So, at room 0 (only possible
when the room already was 0): if the vertex array exists, it ceases to exist and the result is
"failed" (0) with the counts and room unchanged (nothing else changes); if it does not exist, it
comes to exist and the other three per-place arrays (neighbourhoods, both kept-buffer lists),
which exist, cease to exist; the result is "done". Every surface made has every array (a surface
made with no vertex has empty ones), so the first change to room 0 fails, the next succeeds, and
so on alternately.
- FS-117 (corrected by default, rule A): larmorx keeps empty arrays (the result "done", every
  array existing), with FS-117's notice whenever an existing array would have ceased to exist;
  `reproduce` gives the alternation.

**Changing the face room** to `m` with `n` in use: failed assertions at lines 579 `nfaces >= 0`
and 580 `max_faces >= nfaces`. The face room becomes **exactly** `m` (it can shrink: the faces past
`m` are dropped); the places from the old count in use up to `m` are zeroed (the face, its cache
entry and byte); `nfaces` = `n`, `max_faces` = `m`; the result is "done". The zero-room rule: the
three per-place face arrays always exist on a surface made (with no face too), so a change to room
0 makes the face array cease to exist and fails the assertion at line 584 `mris->faces` (FS-117:
any change of a surface's face room to 0 ends the program). (Lines 588 `mris->faceNormCacheEntries`
and 592 `mris->faceNormDeferredEntries` would follow for the other two arrays.) larmorx's default
keeps empty arrays and goes on, with FS-117's notice; `reproduce` gives the assertion.
"Allocating the faces" with `n` is the change to room `n` with `n` in use.

**Changing the room of both** (`max_vertices`, `max_faces`, `nvertices`, `nfaces`): failed
assertions at lines 634 `nvertices >= 0` and 635 `nfaces >= 0` first; each room raised to its
count when not above it; then the vertex room's change (its result ignored) and the face room's.
The plain form ("reallocating to counts") gives the counts as the rooms.

**The counts alone**: growing the vertex count to `n` (assertion 559 `nvertices <=
mris->max_vertices`); truncating it, and recording vertices as removed (both: assertion `mris->nvertices
>= nvertices`, at 565 and 571); growing the face count (613 `nfaces <= mris->max_faces`); truncating
it and recording faces as removed (619 and 625 `mris->nfaces >= nfaces`). Each sets the count;
negative counts pass these assertions, and a later change of room on a surface with a negative
count is outside the behaviour (the official program zeroes memory before its arrays). **The frozen
count**: acquiring adds 1, releasing subtracts 1 (no check).

**Copying the metadata** from a source into a target (a new surface made with the source's counts
when no target is given): the kind of surface made (`type`), its kind (`status`), the hemisphere;
the volume geometry (assigned as fs.mri's geometry assignment does, `specs/freesurfer-mri.md`);
when the source has a transform array, a copy of it (as many transforms, its type, scale, subject
and transforms) replaces the target's; each of the two Talairach matrices the source has replaces
the target's with a copy; whatever the source lacks, the target keeps. `free_transform` is not
copied. The result is the target.

**Destroying** a surface prints nothing: its lists, buffers, colour table, command lines and
matrices go; its transform array and Talairach matrices only when `free_transform` is set
(otherwise they are someone else's). Freeing a surface destroys it and leaves "no surface".

**The dumps** (to a given stream; each `%f` is C's six-decimal form of the float widened to double):
- a vertex `v`: `vno:<v> ripflag:<r> marked:<m> nsizeCur:<c> nsizeMax:<x> vnum:<a> v2num:<b>
  v3num:<c3> vtotal:<t> nsizeCur:<c> nsizeMax:<x> x:%f y:%f z:%f`, then for each `i` below the
  vertex's size in use (§5's `s`) ` [<i>] v:<neighbour> dist:%f dist_orig:%f` (`-1.000000` for
  absent distances), a newline, then for each face around it ` [<i>] f:<face> n:<position>`, a
  newline (`ripflag` as a signed number; a neighbour list shorter than `s` is outside the
  behaviour);
- a face `f`: `fno:<f> ripflag:<r> marked:<m>` and a newline, ` [0] v:<a> [1] v:<b> [2] v:<c>` and
  a newline;
- the shape: `mrisDumpShape {`, `nvertices:<n> nfaces:<n> max_nsize:<n> nsize:<n>`, the first ten
  vertices' and the first ten faces' dumps, `} // mrisDumpShape`, each on its line.

## 31. Rip flags and the arrays

- **Exporting** the faces' (vertices') rip flags: a new list of the in-use faces' (vertices')
  `ripflag`; a negative count gives no list, a count of 0 an empty one. **Importing** sets each
  in-use face's (vertex's) `ripflag` from a list of at least that many.
- **Counting** the ripped vertices: the in-use vertices whose `ripflag` is not 0. **Storing** the
  rip flags copies each in-use vertex's and face's `ripflag` into `oripflag`; **restoring** copies
  back; **unripping** sets every in-use `ripflag` to 0. Each returns 0 (but the count).
- **The arrays** (new lists of `3 × count` numbers): the in-use vertices' `x, y, z`; their normals
  `nx, ny, nz`; the in-use faces' three vertex numbers; the faces' cached normals, each read as
  "read the normal" of §27 (a deferred face's normal computed first). A negative count is outside
  the behaviour (the official program throws `std::bad_array_new_length`).

## 32. The curvature names and the registration's scales

Process-wide: three surface names (`inflated`, `smoothwm`, `smoothwm`) and three curvature names
(`inflated.H`, `sulc`, none; §12 changes them too).
- **Setting the curvature name** `k` (0 to 2) to a copy of a name (up to its first NUL) returns 0;
  `k` above 2 prints `ERROR: MRISsetCurvatureName() nth=<k> > 2` and a newline on standard output
  and returns 1; a negative `k` is outside the behaviour (FreeSurfer's callers give 0, 1 and 2).
- **Printing the curvature names** on standard output (whatever stream is given): for `k` 0 to 2,
  `<k> <curvature name>` when it exists, else `<k> <surface name> (computed)` when that exists,
  else nothing; each with a newline. Returns 0.
- **The registration's blurring scales**: four floats (4, 2, 1, 0.5) and their count, a `double`
  (4). Setting them to a caller's list and count makes the list the scales (the official program
  keeps the caller's list itself, so later changes the caller makes to it show; FreeSurfer's
  callers make none) and the count, widened, the count; setting "none" restores the four defaults.
  Returns 0.

## 33. Extra gradients and the NaN check

- **Allocating the extra gradients**: when the surface has none, three lists of one float per
  in-use vertex, all 0 (empty with no vertex); with a negative vertex count the allocation fails:
  `error: Cannot allocate memory`, `error: MRISallocExtraGradients: could allocate gradient
  vectors` (with FS-01's NUL before the newline under `reproduce`) and the end of the program
  (`ERROR_NO_MEMORY`, exit status 254). Returns 0.
- **The NaN check**: for each in-use vertex, `odx`, `ody`, `odz`, `dx`, `dy`, `dz` in that order;
  the first NaN (exponent all ones, fraction not 0) is a failed assertion
  `<BUILD_ROOT>/utils/mrisurf_base.cpp:1587 !devIsnan(f)`.

## 34. Column printing and the progress bar

All on standard error, flushed; widths count bytes; texts end at their first NUL.
- **A status line** (`left`, `right` texts): `left` right-aligned in 50 bytes (printed only when
  not empty), then ` [ <right> ]` and a newline right-aligned in 30 bytes (only when `right` is not
  empty).
  - FS-119 (corrected by default, rule A): the official program first writes ` [ <right> ]` and the
    newline into a 16,384-byte buffer the official build checks: a `right` of 16,378 bytes or more
    prints only `*** buffer overflow detected ***: terminated` and a newline, and ends with signal 6.
    larmorx prints the line whole, noting FS-119; `reproduce` gives the abort (exit status 134).
- **A number line** (an integer, or a float as `%f`): `left` right-aligned in 50 bytes (a single
  blank right-aligned when `left` is empty), then ` [ <number> ]` and a newline right-aligned in 30.
- **The progress bar** at vertex `v` of a loop over the surface's `N` vertices: `p` = the integer
  part of `0.05 × N` (in double); at `v` = 0 the message right-aligned in 50 bytes (when there is
  one) and ` [`; then a `#` when `v mod p` (C's remainder) is `p - 1`; then, at `v = N - 1`, `] `
  and, with a message, `[ ok ]` and a newline. Returns 1.
  - FS-118 (corrected by default, rule A): with `p` 0 (fewer than 20 vertices) the official program
    divides by zero and ends with signal 8 at its first call, after what `v` = 0 prints. larmorx
    prints no `#` then, noting FS-118; `reproduce` ends with exit status 136.

## 35. Vector searches, the sign, the sort comparisons

- **Searching a column vector** (a float matrix of `r` rows) for a value `t`: "first not equal"
  returns, as a signed 16-bit number, the 0-based index `i` of the first row whose element `(i + 1,
  1)` is not equal to `t` (a NaN is never equal), 0 when every element equals it (so a first-row
  difference and none both give 0, although FreeSurfer's comment promises the 1-based index); "first
  equal" returns the 1-based row of the first element equal to `t`, 0 when none.
- **The sign** of a float: -1 when it is below 0, else 1 (NaN: 1).
- **Comparing two vertices for sorting** (a vertex number and `x y z`): by `y`, then `x`, then
  `z`: -1 when the first's is below, 1 when above, and 1 when every pair is neither (never 0).
  **Comparing two faces** (a face number and three vertex numbers): by the first, second, third
  vertex number likewise, 1 for equal faces.

## 36. Whether two edges cross on the sphere

Two edges (vertex number pairs `(p1, p2)`, `(q1, q2)`) of a surface, on the canonical coordinates
`cx, cy, cz` (each float widened to double; every operation (d) unless marked (f)). The result is 0
or 1.

- When the edges share a vertex number (either end with either end): 0.
- `u0 = p1`, `u1 = p2`, `u2 = q1`, `u3 = q2`; `n0 = u0 × u1`, `n1 = u2 × u3` with `(a × b)_0 =
  a1⊗b2 ⊖ b1⊗a2`, `(a × b)_1 = a2⊗b0 ⊖ b2⊗a0`, `(a × b)_2 = a0⊗b1 ⊖ b0⊗a1`; the dot product `a·b =
  (a0⊗b0 ⊕ a1⊗b1) ⊕ a2⊗b2`; `a0 = u0·n1`, `a1 = u1·n1`, `a2 = u2·n0`, `a3 = u3·n0`.
- When any of `|a0|`, `|a1|`, `|a2|`, `|a3|` is below `1e-7` (a double), the **stable form**
  decides instead: `og0 = (p1 ⊕ p2) ⊘ 2` with the sum (f) of the two floats, then widened, divided
  (d); `n0 = og0 × (p2 ⊖ p1)` with the difference (f), widened; likewise `og1`, `n1` from `q1, q2`;
  `u0 = p1 ⊖ og1`, `u1 = p2 ⊖ og1`, `u2 = q1 ⊖ og0`, `u3 = q2 ⊖ og0` (d); `a0..a3` as before; then
  the decision below with these values.
- **The decision**: `a = a0⊗a1`, `b = a2⊗a3`. When `a > 0`: 0. When `a < 0`: 0 when `b > 0`, else
  1. Otherwise (0 or NaN): 0 when `b > 0`, 1 when `b < 0`; otherwise `u = ((u0 ⊕ u1) ⊕ u2) ⊕ u3`
  (each coordinate), `n2 = u × n0`, `c_k = u_k·n2` for `k` 0 to 3, and the result is whether
  `max(c2, c3) >= min(c0, c1)` and `min(c2, c3) <= max(c0, c1)`, with `min(x, y)` = `x < y ? x :
  y` and `max(x, y)` = `x > y ? x : y` (so a NaN picks the second argument). Only comparisons leave
  the computation: a NaN's bits never matter.

## 37. Validation plan, part 6

The probe's commands `life`, `meta`, `misc` and `edges` (each a black-box run case by case):
- `life`: a surface made by the plain or the room form (counts 0 to 6 and 0 to 4, rooms to 8 and
  6, a negative count one case in 40), then 1 to 8 of: changing the vertex room, the face room
  (room 0 one time in 15), both, both by counts, the six count operations, acquiring and releasing
  the frozen count, setting a vertex's coordinates, motion and normals (any floats, specials
  included), rip flag and mark, its neighbourhood lists, making its distances (filled with `i + 1 +
  10 v`), setting a face, its cache entry and byte, exporting, importing (flags `(7i + s) mod 3 - 1`
  for faces, `(5i + s) mod 3 - 1` for vertices), counting, storing, restoring, unripping, the three
  plain arrays, the face-normal array, the extra gradients, the NaN check, the three dumps; the
  generator follows the counts so that about one operation in 15 breaks an assertion; then the
  state (the counts, rooms, frozen count, the ring sizes, `dist_alloced_flags`, which arrays exist,
  every vertex place's coordinates, flags, neighbourhood counts and distances, every face place's
  corners, flags, cache entry and byte) and the free. An operation that would read or write past what
  the surface holds prints `G` and is skipped.
- `meta`: a source (counts, kinds, hemisphere, `free_transform`, every geometry number, a name of
  up to 20 printable bytes, 0 to 3 transforms of a type, the two matrices or not) copied into a new
  surface or into a given one (made the same way); the result's state.
- `misc`: 1 to 6 of: setting a curvature name (`k` 0 to 4), printing them, setting the scales (or
  the defaults) and printing the count and the scales, a status line (texts of 0 to 60 bytes with
  NULs, backslashes and high bytes now and then, a `right` of 16,376 to 17,000 bytes one time in
  40), the two number lines, the progress bar over a range of vertices of a surface of 0 to 120 (one
  in three below 20), the two searches (0 to 6 rows, half of them the value), the sign, both sort
  comparisons both ways (with equal coordinates and numbers often).
- `edges`: 4 to 6 vertices whose canonical coordinates are on a grid of quarters (zeros and
  collinear points: the decision's last branch), in steps of 1e-5 (the stable form) or any float;
  1 to 6 pairs of edges (shared vertices often).

Measured 2026-11-13 (relay 9): seed 17, 1,000 cases of each command: identical with `reproduce`;
seed 19, 1,000 `life` cases: 170 failed assertions (FS-03), 40 with FS-117, 387 with a skipped
operation; 1,000 `misc` cases: 165 FS-118 ends, 7 FS-119 ends; the default differs only with those
notices. The probe's whole run and the seed-1 hash: the probe's README.

## 38. Computing the metric properties: the three routes

**Computing the metric properties** of a surface (its normals, areas, angles, bounding box,
neighbour distances and their mean) is chosen by the environment at every call (no FreeSurfer
script sets these variables):

- `FS_FASTER_MP` set: the **faster computation** (§44); nothing is counted.
- Otherwise the call is **counted** (a process-wide count from 1, printed by §43's lines), then:
  - neither `FREESURFER_OLD_MRIScomputeMetricProperties` nor
    `FREESURFER_NEW_MRIScomputeMetricProperties` set, or only the second: the **default
    computation**: the distances (not the original ones) are freed (§15), a **copy** of the
    surface's values is taken (§39), the computation runs on the copy (§40-42) and the copy is
    **written back** (§43);
  - only the first set: the **old computation** on the surface itself (§40-42 with the surface's
    own fields, §42's old form);
  - both set: the copy is taken first, the copy's computation and then the old one run, and the copy
    is **compared** with the surface instead of written back (§43): the surface keeps the old
    computation's results.

Returns 0. Each computation in order: the vertex normals and areas (§40, which may move degenerate
vertices), the bounding box (§16's, from 10000/-10000), the distances at `nsize` hops (§20's
computing; `dist_nsize` becomes `nsize`; the copy's distances are made in the copy, §39), the faces'
areas, normals and angles and the vertices' areas from them (§41), `avg_vertex_area = total_area ⊘
nvertices` (f, the count converted to float; `nvertices` 0 gives an infinity or a NaN), the mean
neighbour distance and its deviation (§41), the orientation (§42); last, for a parameterized sphere
(5), a rigid body (6) or a sphere (4), `total_area = ((π ⊗ radius) ⊗ radius) ⊗ 4` (d, rounded to
float; π the double nearest).

## 39. The copy

The copy holds: the kind, the original coordinates' kind, the counts, `nsize`, `radius`,
`dist_nsize`; each face's three vertex numbers, rip flag, cached original area (read through §27's
"read the normal": a deferred face is computed then) and original angles, and a "normal set" flag
(cleared); each vertex's rip flag, size in use (§5), white and pial coordinates, white normal,
current coordinates, border flag, canonical coordinates, curvature, original area and face number,
and empty distances (capacity 0). Its normals and face areas start as the surface's (FS-121 below),
its vertex areas, a plane's vertex signs and the faces' normals and angles as 0.

The copy's distances: **making** a vertex's distances in the copy gives it room for the larger of
its capacity and its size in use: the buffer it has when large enough; else that buffer grown (its
values kept); else the surface's stored buffer for that vertex when the surface's distances of that
vertex are free (§15: the values it holds kept up to the shorter length, the surface's storage then
empty), else a new buffer; the new capacity is the larger value. Values past those written are
outside the behaviour.

## 40. The vertex normals and areas

**Faces first:** each ripped face makes its three vertices border vertices (`border` 1); each other
face with at least one unripped vertex gets as its normal (the copy's; the surface's cached normal
in the old computation, §27's "set the normal") the cross product of `a = p2 ⊖ p0` and `b = p1 ⊖ p2`
(f, `p0 p1 p2` its corners in order): `((a.y ⊗ b.z) ⊖ (b.y ⊗ a.z), (b.x ⊗ a.z) ⊖ (a.x ⊗ b.z),
(a.x ⊗ b.y) ⊖ (b.x ⊗ a.y))`.

**Then the vertices,** in up to five rounds (round `t` = 0 to 4) over a list that starts as every
unripped vertex in order. For a vertex, over its faces in its list order (`f[n]`, the vertex at
corner `c = n[n]` of face `f[n]`), skipping ripped faces, with `q0`, `q1`, `q` the corners `c - 1`,
`c + 1`, `c` (cyclically): its **corner normal**, the cross product above of `a = q ⊖ q0` and `b = q1
⊖ q` each first made unit length (§6's normalisation: `len = sqrt((x⊗x ⊕ y⊗y) ⊕ z⊗z)` (f), divided
when `len > 0`), and that product made unit length too while `UnitizeNormalFace` is set (1, the
default); and its **corner area**, half the length of the same cross product of the unnormalised
`a` and `b`: `sqrt((d1⊗d1 ⊕ d2⊗d2) ⊕ d3⊗d3) ⊘ 2` (f). The vertex's normal is the sum of its corner
normals (`s ⊕= n` per component, from 0) and its area the sum of its corner areas (f, from 0). When
the vertex has no unripped face, or the normal's length (§6, with the normalisation applied) is
`> 0`: the area becomes `area ⊘ 3` (with `fix_vertex_area`, the default; else `⊘ 2`; in double,
rounded to float), the original area becomes it too when it is negative, and the normal is stored
(unit length; zero for no face). Otherwise the vertex is kept for the next round.

**Any length above 0 counts**, a remainder of the rounding too: where the corner normals cancel in pairs (a flap of faces lying on each other) the `float` sum in the order of the list may leave 6e-8, and that becomes a normal of length 1, whose direction is the rounding's (an example: `specs/mris_fix_topology.md` §3 step 10). Only a sum of exactly 0 goes to the next round.

**The vertex normals alone** (`MRIScomputeNormals`; §86's step 5) are this section on the surface's own fields: the faces' cached normals are
then the cross products above, **not of unit length**, until something sets them again (**(observed)**).

After a round with vertices kept, in ascending vertex order: with `DIAG_VERBOSE` set and the kind a
spherical patch, a parameterized sphere or a sphere, `vertex <vno>: degenerate normal` on standard
error; the vertex's `x`, then `y`, plus `h(t, vno, k)` with `k` a counter from 0 for that vertex
(f); then, unless the kind is a plane (2) or a patch (1), its `z`, and for each of its 1-hop
neighbours (with `DIAG_SHOW` and `DIAG_VERBOSE` set, `   k=<vno %5d> <n> nbr = <nbr %5d> / <vnum>`
on standard output) the neighbour's `x`, `y`, `z` plus the next three `h`, and its unripped faces'
normals recomputed as above (on a plane or a patch neither the neighbours nor these normals change: only `x` and `y` of the vertex itself). The next round retries only these vertices (not their neighbours). A
vertex still kept after the fifth round keeps the normal it had (the default computation: FS-121).
**Where that normal belongs to other positions it is worth nothing** (relay 57): on a flat patch whose faces are not all the same way up, a vertex with as many faces up as down has corner normals `(0, 0, 1)` and `(0, 0, -1)` that cancel to the last bit, whatever its `x` and `y` are moved by, so it is kept after every round; the normal it "had" is the one of the **surface the patch was cut from** (`-p` reads `?h.orig` first), and a curvature fitted along it is noise
(H from -406 to 3.2 at 5 of 3,976 vertices of a made patch). In FreeSurfer the number is memory never written: 0 there in both runs tried (memory that comes fresh from the system), and with the normal `(0, 0, 0)` every height, both principal curvatures and `H` and `K` are 0. So when the positions have been read anew since the normal was made (a patch, another file's positions), such a vertex has **no** normal, `(0, 0, 0)`, in both modes, noted (FS-121).

`h(i, k, c)`: the FNV-1a hash of the 12 bytes of the three unsigned 32-bit integers `i`, `k`, `c`
(little-endian; 64-bit arithmetic: from `0x811c9dc5`, per byte `hash = (hash xor byte) × 16777619
mod 2^64`), `f = (hash mod 2^32) / 4294967295` (d), the move `(0.002 × f) − 0.001` rounded to float
(d; only numbers are involved).

## 41. Faces' areas, normals and angles; the mean distance

For each unripped face (`p0 p1 p2` its corners), with `a = p1 ⊖ p0`, `b = p2 ⊖ p0` (f):
- `n = ((b.z ⊗ a.y) ⊖ (a.z ⊗ b.y), (a.z ⊗ b.x) ⊖ (a.x ⊗ b.z), (a.x ⊗ b.y) ⊖ (a.y ⊗ b.x))`;
- the **area** `sqrt((n.z⊗n.z) ⊕ ((n.x⊗n.x) ⊕ (n.y⊗n.y))) ⊗ 0.5` (f);
- the **normal** `n ⊗ s` per component with `L = sqrt(((n.y⊗n.y) ⊕ (n.x⊗n.x)) ⊕ (n.z⊗n.z))`, `s = 1`
  when `|L| < FLT_EPSILON` else `1 ⊘ L`; its third component `n.z ⊗ s` in the old computation and `s
  ⊗ n.z` in the copy's (the first two `n.x ⊗ s`, `n.y ⊗ s`); stored as the face's normal (the copy's;
  the cached one in the old computation);
- the **angle at corner `k`** (0, 1, 2), with `o` the corner, `u` and `w` the corners `(p2, p1)`,
  `(p0, p2)`, `(p1, p0)` for `k` = 0, 1, 2, `A = u ⊖ o`, `B = w ⊖ o` (f): `fast_atan2(T, D)` with
  `T` the triple product `(B x A) . normal` as `specs/freesurfer-maths.md` defines it for three
  3-vectors (its `v1 = B`, `v2 = A`, `v3 = normal`) and `D = (A.z ⊗ B.z) ⊕ ((A.x ⊗ B.x) ⊕ (A.y ⊗ B.y))`
  (f); `fast_atan2` is the table arctangent of `specs/freesurfer-core.md` (the C library's `atan2f`
  with `FREESURFER_fastApproxAtan2f_use_atanf2` set; its table read with a NaN or two infinities is
  FS-06).

The **total area** is the reproducible sum (below) of the unripped faces' areas in double (each
term added as `area ⊕ partial`), rounded to float. Each unripped vertex's **area** is the float sum
(from 0, `acc ⊕ area`) of its unripped faces' areas, then `⊘ 3` (or `⊘ 2`) as §40.

**The mean neighbour distance**: over each unripped vertex and each of its first `vnum` neighbours
that is unripped, its distance `d` widened, the reproducible sums `S ⊕= d`, `S2 = (d ⊗ d) ⊕ S2`,
`N ⊕= 1` (d); `avg = S ⊘ N`, `std = sqrt(((S2 ⊘ N) ⊖ (avg ⊗ avg)) ⊗ N ⊘ (N ⊖ 1))` (d); the surface's
`avg_vertex_dist` and `std_vertex_dist` (no pair: 0/0, a NaN).

**`MRIScomputeTriangleProperties`** is this section on the surface itself (the faces' areas, cached normals and angles, the total area, the vertices' areas): no orientation, no
distances, no box; it returns 0.

**Reproducible sums**: the index range `0..count` is cut into `m = min(count, 128)` consecutive
ranges, the `i`-th (from 0) holding `(remaining) / (m - i)` indices (integer division, `remaining`
the indices not yet given); each range is summed from 0 in index order, then the ranges' sums are
added in order to the variable's start value (0), the accumulator on the left. The result does not
depend on the number of threads.

## 42. The orientation

For a rigid body (6), parameterized sphere (5), sphere (4), ellipsoid (3) or spherical patch (7)
(never an unoriented sphere, 8, nor any other kind): each unripped face whose normal points inwards,
`(((x0 ⊕ x1) ⊕ x2) ⊗ n.x ⊕ ((y0 ⊕ y1) ⊕ y2) ⊗ n.y) ⊕ ((z0 ⊕ z1) ⊕ z2) ⊗ n.z < 0` (f), gets its area,
normal and three angles negated (the sign bit flipped, also of a NaN, which stays signalling); then
the reproducible sums (d, each term on the left: `term ⊕ partial`) over the unripped faces: of the
non-negative areas into `total_area`, of the negated negative ones (the area negated as a float,
then widened) into `neg_area`, of their cached original areas into `neg_orig_area` (each rounded
to float).

Any other kind keeps the areas as §41 gives them, with `neg_area` and `neg_orig_area` 0, whatever they were before (**(observed)**: a
sphere with folds made a surface).

For a plane (2): each unripped face whose normal's z is negative gets its area, normal and angles
negated (sign flips); the float sums from 0 over the unripped faces: `total_area = area ⊕ total`
for a non-negative area, else `neg_area = neg_area ⊖ area` and `neg_orig_area = neg_orig_area ⊕
orig_area` (the cached original area). Then each unripped vertex: a negative normal z is negated
(sign flip) and `neg` becomes 1, else `neg` 0; its area becomes the float sum (`acc ⊕ area`) of the
areas of **all** its faces, ripped ones included, then `⊘ 3` (or `⊘ 2`). A ripped face's area is the
surface's (the copy's is the one it started with, FS-121).

The **old computation's** forms of the face, normal and orientation steps are the same on the
surface's fields and cached normals (each read through §27's "read the normal").

## 43. Writing the copy back, and the comparison lines

**Writing back** (not checking): `avg_vertex_dist`; a comparison (below) of `1` with whether each
of the kind, the original coordinates' kind, the two counts, `nsize`, `radius` and the topology are
equal (`no:-1  1  1.000000 != 0.000000 ...` when not: a NaN radius, FS-122); `dist_nsize`, `xlo`,
`xhi`, `ylo`, `yhi`, `zlo`, `zhi`, `xctr`, `yctr`, `zctr`, `total_area`, `avg_vertex_area`,
`std_vertex_dist`, `neg_orig_area`, `neg_area`. **A ripped vertex gets nothing back**: neither its border mark nor the move the copy gave it as a
neighbour of a vertex without a normal (§40; the other vertices' values were computed with it moved). Then each vertex not ripped (in the copy and the
surface): a plane's sign; its distances moved into the surface with the copy's capacity (§15's
"setting the distances": a capacity below the surface's is the failed assertion
`<BUILD_ROOT>/utils/mrisurf_base.cpp:334 newCapacity >= v->dist_capacity`); comparisons of `v->ripflag`,
`v->whitex` ... `v->whitez`, `v->pialx` ... `v->pialz`, `v->wnx` ... `v->wnz` with the copy's (equal
unless a NaN: FS-122); `x y z border cx cy cz curv origarea fno area nx ny nz` copied. Each face not
ripped: its cached original area set (bit 2 cleared) and original angles set from the copy; its
cached normal set when the copy set one; its `area` copied. **The faces' angles are not copied**
(FS-120): they keep what the surface held.

**Comparing** (both routes ran): the faces' vertex numbers (`0` against the difference of the first
differing bytes of the two triples, as `memcmp`), `mris->avg_vertex_dist`, the inputs as above;
`mris->dist_nsize`, `mris->xlo` ... `mris->neg_area` against the copy's; per vertex `v->neg`, the
first `vtotal` distances (`mris_dist[n]`; `vtotal` above the surface's capacity is the failed
assertion `<BUILD_ROOT>/utils/mrisurf_metricProperties_fast.h:390 vtotal <= v->dist_capacity`), the
inputs, then `v->x` ... `v->nz`; per face `fNorm->orig_area`,
`cmpAnglesPerTriangle(f->orig_angle,mp->f_orig_angle[fno])` (the byte difference of §4 against 0),
`fNorm->nx`, `fNorm->ny`, `fNorm->nz` (when the copy set a normal), `f->ripflag`, `f->area`; nothing
is written.

**A comparison** of `lhs` and `rhs` (doubles) prints, when `lhs != rhs`, on standard output `no:<no>
<expr>  <lhs> != <rhs>  during count_MRIScomputeMetricProperties_calls:<calls>` (two spaces around
the expression and before `during`; `%f` numbers; `<no>` the vertex or face number or -1), at most
11 per part (a count of the differences, the vertices' and the faces' parts each from 0); the first
line of the process is followed by `b <BUILD_ROOT>/utils/mrisurf_metricProperties_fast.h:335
needed`.

- **FS-120** (kept by default, rule D; the orchestrator's decision of 2026-11-13): the default
  computation leaves the faces' angles stale, and larmorx's default does the same until the effect
  on `mris_sphere`'s and `mris_register`'s results is measured with those programs' ports. The
  correction is on request: with it and `fix`, the copy's angles are written back (as the other two
  computations set them), with a notice when an angle changes; `reproduce` always leaves them.
  Validation: the default and `reproduce` give FreeSurfer's angles; with the request, a later
  read of the angles (a dump right after the computation) shows the copy's.
- **FS-121** (both modes): what the copy never computes is memory contents in FreeSurfer: the normal
  of a vertex kept after the fifth round (copied into the surface) and a ripped face's area in a
  plane's vertex areas. larmorx gives such a vertex the normal it had and such a face the surface's
  area, in both modes, with a notice; these values are outside what can be compared.
- **FS-122** (corrected by default, rule A): a comparison of two NaNs with the same bits prints
  nothing in larmorx; `reproduce` prints FreeSurfer's line.

## 44. The faster computation (`FS_FASTER_MP`)

The vertices' positions and rip flags and the faces are taken from the surface; every vertex's
distances (ripped too) are made (§15: zeros of the size in use); each ripped face makes its vertices
border vertices. `FS_WEIGHTS_NORMS_BY_ANGLE` set: the vertex normals are weighted by the corner
angles. The fix value is 3 with `fix_vertex_area` set, else 2.

**Normals, areas, angles,** in up to five rounds (`t` = 0 to 4): the total (d) from 0; every vertex
area and normal 0; each unripped face (`p0 p1 p2`): `a = p1 ⊖ p0`, `b = p2 ⊖ p0`, `n = ((a.y ⊗ b.z)
⊖ (a.z ⊗ b.y), (a.z ⊗ b.x) ⊖ (b.z ⊗ a.x), (a.x ⊗ b.y) ⊖ (a.y ⊗ b.x))`, `L = sqrt(((n.x⊗n.x) ⊕
(n.y⊗n.y)) ⊕ (n.z⊗n.z))`, the normal `n ⊘ L` per component when `L > 0` (else `n`), the area `L ⊗
0.5`, the total `area ⊕ total` (d); the angle at corner `k` with `(A, B)` = `(p2 ⊖ p0, p1 ⊖ p0)`,
`(p0 ⊖ p1, p2 ⊖ p1)`, `(p1 ⊖ p2, p0 ⊖ p2)`: `c = B x A` in the form of `n` (with `B` first),
`fast_atan2((c.z ⊗ m.z) ⊕ ((c.y ⊗ m.y) ⊕ (c.x ⊗ m.x)), ((B.y ⊗ A.y) ⊕ (A.x ⊗ B.x)) ⊕ (B.z ⊗ A.z))`
(`m` the face's unit normal). `total_area` becomes the total (rounded). Each unripped vertex: over
all its faces (ripped too), area `acc ⊕ face area`; normal `acc ⊕ face normal` per component, or
with the weights `(fn.x ⊗ w) ⊕ acc`, `(fn.y ⊗ w) ⊕ acc`, `(w ⊗ fn.z) ⊕ acc` (`w` the face's angle at
the vertex's corner); area `⊘` the fix value (f); `len = sqrt((z⊗z) ⊕ ((x⊗x) ⊕ (y⊗y)))`: when `len >
0` the normal `⊘ len`, else the vertex is **bad**: its area becomes -1. With no bad vertex the
round loop ends. Otherwise, in vertex order, each bad vertex moves (below) with a counter from 0, then
each of its 1-hop neighbours with the same counter going on; the vertices are marked as moved and
the next round runs (after the fifth round the loop ends without recomputing: FS-124 below).
**Moving** vertex `v`: `x ⊕= h(t, v, k)`, `y ⊕=` the next, and `z ⊕=` the next for a surface other
than a plane or a patch, else `z ⊕= 0` (`+0`, which turns `-0` into `+0`).

**The bounding box** from the first vertex's position (low and high ends), then every other vertex
as §16's; the centre `0.5f ⊗ (float)((double)lo ⊕ (double)hi)`.

**The distances** of each unripped vertex to its first `vtotal` neighbours (no assertion on the
kind): a sphere (4) or parameterized sphere (5): §20's sphere formula (the zero count of §20 and its
logic problem are not part of this computation); any other kind: `sqrt((zd⊗zd) ⊕ ((xd⊗xd) ⊕
(yd⊗yd)))` (f). **The mean distance** and its deviation as §41.

`avg_vertex_area` as §38; **the orientation** for the kinds of §42's first paragraph: a face points
inwards when `((((x0 ⊕ x1) ⊕ x2) ⊗ n.x) ⊕ (((y0 ⊕ y1) ⊕ y2) ⊗ n.y)) ⊕ (((z0 ⊕ z1) ⊕ z2) ⊗ n.z) < 0`;
for a plane (2), when the normal's z is negative; such a face's area, normal and angles are negated
(sign flips); the reproducible sums over the unripped faces: `total_area = area ⊕ partial` for a
non-negative area, else `neg_area = neg_area ⊖ area` (the accumulator first) and `neg_orig_area =
orig_area ⊕ partial` (the cached original area); a plane's unripped vertices then as §42 (the
normal's z sign-flipped with `neg`; the area the float sum over all its faces `⊘` the fix value).
The sphere's area of §38.

**Written back:** each unripped vertex's position (when moved), normal and area, and its original
area `|area|` when negative; each unripped face's cached normal, angles and area; `dist_nsize`
becomes `nsize`.

- **FS-123** (both modes): FreeSurfer adds memory contents for a ripped face to its vertices' areas
  and normals, and takes the bounding box of a surface with no vertex from memory it does not own;
  larmorx counts a ripped face with area and normal 0 (the sums as without it) and gives an empty
  surface §16's box (10000 low, -10000 high), with a notice.
- **FS-124** (kept, rule C): a vertex still bad after the fifth round has area -1 (its original area
  1 when it was negative) and a normal of no length.
- **FS-125**: with several threads FreeSurfer's total area of the face loop depends on the order the
  threads finish; larmorx sums the faces in order (one thread's value).

## 45. Callers that compute the metric properties

- **Smoothing a surface** `niter` times by `step`: §18's smoothing, then the metric properties.
- **Disturbing the vertices** by `amount`: the distances freed; each vertex's `x`, then `y`, plus
  `randomNumber(-amount, amount)` (`specs/freesurfer-core.md`'s generator; `FREESURFER_SEED`), in
  double rounded to float; then the metric properties.
- **Recentring** with the sets `move` and `target`: the metric properties; `radius = sqrt(total_area
  ⊘ 4π)` (d); the current positions saved into `move` and restored from `target` (§25); §19's centring;
  `rescaling canonical coordinates to use r=<radius %2.1f>` on standard output; each unripped
  vertex's current coordinates `radius ⊗ (x ⊘ r)` (d, rounded), `r` the length (d) of its `target`
  coordinates; `t = Σ (target ⊖ move)` (d) over the unripped vertices divided by their count; each
  unripped vertex's canonical coordinates `c ⊕ t` (d, rounded), or, for a target other than the
  canonical set, the fatal error `MRISrecenter: movable vertices <move> not supported` (code -3) at
  the first unripped vertex; the current positions restored from `move`; the metric properties.
- **Scaling to the original area** (`MRISscaleBrainArea`): the surface scaled about its box's centre (§16's anisotropic
  scaling, the same factor on each axis) by `sqrt(orig_area ⊘ (total_area ⊕ neg_area))` (f); the
  metric properties. Returns 0. **Scaling the coordinates** by `s`: §16's scaling. **Scaling the
  brain** by `s`: §16's anisotropic scaling by `s` on each axis.

## 46. Validation plan, part 7

The probe's `mprop` command: a surface of 0 to 10 vertices (none one case in 20) with a mesh of up
to `2 nv` random faces (three distinct corners, a repeated one in one face in ten), each vertex's
faces and corners from the faces (one vertex in 15 lists one more face at a random corner, never
with the weights), its 1- to 3-hop rings in order as neighbours (`vnum`, `v2num`, `v3num`
cumulative, `vtotal` one of them, `nsizeMax` not above it), the positions on a rough sphere (1/16
steps; one vertex in eight at another vertex's place; specials now and then), the original
coordinates mostly the current ones, the other sets, normals, curvature and areas any (the original
area -1 one case in three), border, sign, face number and rip flags; the distances in every state of
§17 (a buffer at least the size in use when there is one); each face's rip flag, area, angles,
original angles, cache entry and byte; the kinds (all ten, an invalid one in 25), `nsize` 1 to 3
(0 or 4 one in 30), `dist_alloced_flags`, `dist_nsize`, `radius`, `total_area`, `avg_vertex_dist`;
the switches (old alone one case in 12, old and new one in 12, the faster one in 6 with the weights
half the time, new alone rarely; the table arctangent's `atan2f` one in 15, one in 3 for the
NaN-heavy third of the cases; `FREESURFER_reportLogicErrors` one in 4), `DIAG_SHOW`+`DIAG_VERBOSE`
one in 6, `UnitizeNormalFace` 0 one in 4, `fix_vertex_area` 0 one in 3; then 1 to 4 of: computing
the metric properties (most often), the triangle properties, the normals, the mean distance (with
and without its deviation; skipped with `G` where a vertex would read distances it does not have),
the ellipsoid's and the surface's and the plane's orientation, the bounding box, and §45's callers;
then the state (each vertex's position, normal, area, original area, canonical x, curvature,
border, sign, face number and distances; each face's area, angles, original angles, cache entry and
byte; the box, the areas, the mean distance and deviation, `dist_nsize`, `dist_alloced_flags`).
Cases where larmorx notes FS-121, FS-123 or FS-06 (FreeSurfer reads memory it never wrote or does
not own) are counted, not compared.

# Part 8: the small file readers and writers (queue item 3.1-47 part b)

Every function here takes a file name relative to the program's working directory (or absolute).
A file that cannot be opened sets the C library's `errno` (Linux's numbers), which the error message
that follows prints first (`specs/freesurfer-core.md`'s errors: `error: <strerror text>` then
`error: <message>`, the message ending in a NUL byte and a newline, FS-01); `errno` stays set
afterwards, so a later error of the same process prints it again. Numbers in binary files are
big-endian: a **2-byte number** is an `int` clamped to [-32767, 32767] then written as a `short`;
a **3-byte number** the low 24 bits of an `int` (-1 is `ff ff ff`), read back as an unsigned
24-bit number; a **4-byte integer** an `int`; a **float** its four bytes. A number a file ends
before is read as specified in `specs/freesurfer-io.md` (FS-167: the missing bytes are memory
contents in FreeSurfer). `<n>` in a message is `%d`; `%f` six decimals; the text formats use the C
library's `printf` (glibc 2.35: correctly rounded decimals, `nan`, `-nan`, `inf`, `-inf`).

**Names of 1,024 bytes or more (FS-126, FS-134).** FreeSurfer builds or copies some names into
1,024-byte buffers. Where it **copies** a whole given name (the area-error file's name; the
distance file's name when it holds a `/`), a name of 1,024 bytes or more ends the program with
`*** buffer overflow detected ***: terminated` on standard error and signal 6. Where it **builds**
a name from parts (the triangle-property files, the distance file without a `/`), a result of
1,024 bytes or more is cut to its first 1,023 bytes, after the message `<function>: Truncation on
line <line>` and a newline on standard error (the functions and lines below), and the cut name is
opened. Where it takes the **folder** of a surface name of 1,024 bytes or more (the
triangle-property files), it writes past a 1,024-byte buffer: what follows depends on the build
(observed: the cut name of the whole result, and for names of about 2,000 bytes `*** stack smashing
detected ***: terminated` and signal 6 when the function returns). larmorx takes every name whole
(FS-126, FS-134 noted); with `reproduce` it aborts and cuts as FreeSurfer does (the folder's
overrun: the cut of the whole result, no abort).

## 47. The frame `MRISreadValues` reads

A process-wide frame number, -1 at the start. **Setting** it stores the number. **Getting** it:
the stored number when it is 0 or more; else the environment variable `MRIS_READVAL_FRAME` read as
`sscanf("%d")` (glibc's: leading white space skipped, an optional sign, digits; a number beyond the
`int` range is the C library's `long` result cut to 32 bits (`99999999999` gives `1215752191`,
`errno` `ERANGE`); no digits leave 0); 0 when the variable is unset.

## 48. The triangle-property files

The **hemisphere** of a surface name is the two bytes before its last `.` (a name without a dot:
`ERROR_BADPARM` (-4) after the error `<function>(<name>): could not scan hemisphere from fname`,
the writer's text `could not scanhemisphere from fname`, without the space). **FS-129** (rule B):
when the last dot is the name's first or second byte FreeSurfer reads the hemisphere from the
memory before the name; larmorx refuses such a name with the same error; `reproduce` takes the
bytes before the name as 0 (an empty hemisphere: `<folder>/.triangle_area`). The **folder** is the
name up to its last `/` (`/name` gives the empty folder, a name without `/` gives `.`). The two
files are `<folder>/<hemi>.triangle_area` and `<folder>/<hemi>.triangle_angle` (cut at 1,023 bytes
with `MRISreadTriangleProperties: Truncation on line 126` and `... line 174`, or
`MRISwriteTriangleProperties: Truncation on line 236` and `... line 254`, FS-126).

**Writing** (`MRISwriteTriangleProperties`): first the triangle properties are computed (§41:
every face's area, normal and angles, the vertices' areas, the total area), then the name is
checked, then the area file is created (`wb`; failing: `ERROR_NO_FILE` (-1) after
`MRISwriteTriangleProperties: could not open <file>`): the vertex count and the face count (4-byte integers), each face's area (floats); then
the angle file likewise: the two counts, then three floats per face. **FS-128** (rule A):
FreeSurfer writes, for every face, the angles of the place after the last face: a spare face place
of the surface when it has more places than faces (whatever angles that place holds), memory past
the faces otherwise; larmorx writes each face's own three angles; `reproduce` writes the spare
place's (0 when there is none, noted). A surface without faces writes the counts only. Returns 0.

**Reading** (`MRISreadTriangleProperties`): with `DIAG_SHOW` and `DIAG_VERBOSE` both set,
`reading triangle files...` (no newline) on standard output first. The name is checked; the area
file opened for reading; when it cannot be, `\nno precomputed triangle areas and angles -
computing...\n` on standard output and the result 1 (nothing changed). The two counts: **FS-127**
(rule A): FreeSurfer reads each as a float and converts it to an integer (towards 0; NaN and values
beyond the `int` range give -2147483648), so the counts its writer writes (integers) read as 0 (a
denormal float) and every file of a surface with vertices is refused; larmorx reads them as the
integers the writer writes; `reproduce` as floats. A vertex count other than the surface's:
`ERROR_NOFILE` (-1) after `MRISreadTriangleProperties: incompatible vertex number in file <file>`
(the file closed). **FS-133** (rule B): FreeSurfer then reads as many faces as the file's count,
into the surface's spare face places and past its arrays (memory corruption) when the count exceeds
its faces; larmorx refuses a face count other than the surface's with `ERROR_NOFILE` after
`MRISreadTriangleProperties: incompatible face number in file <file>`; `reproduce` reads up to the
surface's face places (0 or a negative count reads none) and refuses only a count beyond them.
Then the surface's original area is 0 and, per face, a float read (`freadFloat`: an error at the
end of the file, FS-167) is set as the face's cached original area (§27, bit 2 cleared) and added:
`orig_area ⊕ a` (f). Then each of the file's vertices (the vertex count) gets the original area
`0`, then for each of its faces in order `a_face ⊕ origarea` (f; the face's area on the **left**),
the face's cached original area read as §27 says (FS-116 for a deferred one). With `DIAG_SHOW` and
`DIAG_VERBOSE`: `total area = <orig_area %2.0f>.` and a newline. Then the angle file: missing gives
1 (the areas kept); the counts and checks as for the area file; three floats per face into its
original angles. Returns 0. FreeSurfer never closes the two files when it succeeds (no output
depends on it).

## 49. The distance file (`MRISwriteDists`)

The file: the name itself when it holds a `/` (a whole copy, FS-126's abort at 1,024 bytes);
otherwise beside the surface's own file (`<folder>/<name>`, the folder of the surface's name as
§48's), with the hemisphere's prefix `lh.` (the surface's hemisphere 0) or `rh.` (any other) when
the name has no `.`; with the environment variable `FS_POSIX` set (to anything) `./` replaces the
folder. Built names are cut at 1,023 bytes with `MRISwriteDists: Truncation on line <line>`: line
361 (`FS_POSIX`, no dot), 369 (no dot), 377 (`FS_POSIX`, a dot), 384 (a dot). The file (`wb`;
failing: `ERROR_NOFILE` after `MRISwriteDists: could not open <file>`): the vertex count and the
face count (3-byte numbers), then each vertex's `d` as a 2-byte number of `nint(d ⊗ 100.0)` (d)
(`specs/freesurfer-core.md`'s `nint`: FS-12 beyond the `int` range). Returns 0.

## 50. The area-error and angle-error files

**Area error** (`MRISwriteAreaError`): the name copied whole (FS-126's abort at 1,024 bytes); with
`DIAG_SHOW` and `DIAG_VERBOSE`, `writing area error file <file>...` before and `done.` and a
newline after, on standard output; the file (`wb`; failing: `ERROR_NOFILE` after
`MRISwriteAreaError: could not open <file>`): the two counts (3-byte numbers), then per vertex a
2-byte number of `nint(((area ⊖ orig) ⊗ 100) ⊘ num)` (f, then `nint` of the float as a double),
`area` the float sum (from 0, `area ⊕ face_area`) of its faces' areas and `orig` the float sum
(`orig ⊕ cached`) of their cached original areas read as §27's "read the normal" (a deferred face
computed and stored), in the vertex's face order, `num` its face count (as a float; 0 makes `0 ⊘
0`, a NaN, and `nint`'s FS-12). Returns 0.

**Angle error** (`MRISwriteAngleError`): with `DIAG_SHOW` and `DIAG_VERBOSE`, `writing angular
error file <file>...` and `done.`; the file as above (`MRISwriteAngleError: could not open
<file>`), the two counts, then per vertex a 2-byte number: for each of its faces in order, for each
of the three angles, `e ⊕ |δ|` (f), `δ` the difference of the face's angle and original angle
folded once by 2π (`specs/freesurfer-core.md`'s `deltaAngle`), `|·|` clearing the sign bit;
**FS-130** (rule A): FreeSurfer divides the running sum by `3 num` (as a float) after **every**
face (`e ⊘ (3 num)` (f)), so a vertex of more than one face gets less than the mean; larmorx divides
once, after the last face (a vertex without faces: 0); `reproduce` after every face. The error in
hundredths of a degree: `((e ⊗ 360) ⊘ 2π) ⊗ 100` (d, `e` widened, 2π the double nearest), converted
towards 0. **FS-131** (rule A, D13's conversions): a NaN or a value beyond the `int` range converts
to -2147483648 in FreeSurfer (then clamped to -32767); larmorx clamps (NaN 0, beyond the range the
nearest end, then the 2-byte clamp); `reproduce` gives -2147483648. Returns 0.

## 51. The curvature as a w file (`MRISwriteCurvatureToWFile`)

With `DIAG_SHOW`: `writing out surface values to <file>.` and a newline on standard output. The
file (`wb`); when it cannot be created the program ends: the error `Can't create file <file>`
followed by a newline (then FS-01's NUL and newline), exit status 255. Its contents: a 2-byte 0,
the vertex count (3 bytes), then per vertex its number (3 bytes) and its curvature (a float). A
curvature that is not finite: the error `MRISwriteCurvatureToWFile(<file>): val at vertex <k> is
notfinite` (no space before `finite`), and the value written anyway. Over the vertices in order,
`sum ⊕ c` (d, `c` widened), `(c ⊗ c) ⊕ sum2` (the square in float, widened, on the **left**), and
the extremes from max -1000 and min 1000 (`c > max`, `c < min`, compared in double: a NaN changes
neither). Then `mean = sum ⊘ n` (d), `sd = sqrt((sum2 ⊘ n) ⊖ (mean ⊗ mean))` (d), `n` the vertex
count (0 gives NaNs); the square root is the C library's: a negative argument (rounding) gives the
default NaN and sets `errno` to `EDOM` (33) whether or not anything is printed (so a later error
of the process prints `error: Numerical argument out of domain` first). With `DIAG_SHOW`: `avg =
<mean>, stdev = <sd>, min = <min>, max = <max>` (each `%2.3f`) and a newline. Returns 0.

## 52. The backup and imaginary value readers

`MRISreadValuesBak` and `MRISreadImagValues` read a w file into each vertex's backup value or
imaginary value. The file opened for reading (failing: `ERROR_NOFILE` after `<function>: File
<file> not found` and a newline, then FS-01's NUL and newline); a 2-byte number (read, unused);
every vertex's value 0; a 3-byte count; then per entry a 3-byte vertex number and a float
(`freadFloat`: FS-167 at the end of the file); a number at or beyond the vertex count prints
`<function>: vertex index out of range: <k> f=<value %f>` and a newline on standard output (the
value dropped), any other sets that vertex's value (a later entry wins). Returns 0.

## 53. The marks

**Marks to annotations**: each unripped vertex's annotation becomes its mark (the number); returns
0. **The largest mark**: the largest mark of the unripped vertices. **FS-132** (rule A): FreeSurfer
starts from vertex 0's mark whatever its rip flag (so a ripped vertex 0's mark counts), and for a
surface without vertices reads vertex 0's place (a spare place's mark, 0 for a new one; memory past
an empty array when it has no place); larmorx takes the unripped vertices only, 0 when there is
none; `reproduce` starts from vertex 0's place (0 when the surface has no vertex place, noted).

## 54. The ASCII and VTK formats

**ASCII** (`MRISwriteAscii`, opened `w`; failing: `ERROR_NOFILE` after `MRISwriteAscii: could not
open file <file>`): `#!ascii version of <surface's name>` and a newline; `<vertices> <faces>`; per
vertex `<x>  <y>  <z>  <rip>` (`%f`, two spaces, the rip flag as a number); per face `<v0> <v1> <v2>
<rip>` (each followed by a space but the last, then a newline). **Normals as ASCII**
(`MRISwriteNormalsAscii`, `MRISwriteNormalsAscii: could not open file <file>`): the same with the
first line `#!ascii version of <name> (vertices are surface normals)` and each vertex's normal in
place of its coordinates. **VTK** (`MRISwriteVTK`, opened `w`, `MRISwriteVTK: could not open file
<file>`): `# vtk DataFile Version 1.0`, `vtk output`, `ASCII`, `DATASET POLYDATA`, `POINTS <n>
float`, per vertex `<x>  <y>  <z>` (`%.9f`, two spaces), `POLYGONS <faces> <4 faces>`, per face `3
<v0> <v1> <v2> ` (a space after each number) and a newline. **The curvature into a VTK file**
(`MRISwriteCurvVTK`, opened for appending `a`; failing: `ERROR_NOFILE` after `MRISwriteScalarVTK:
could not open file <file>`): `POINT_DATA <n>`, `FIELD FieldData 1`, `curv 1 <n> double`, then one
`%.9f` curvature per line. Each returns 0.

## 55. Validation plan, part 8

The probe's `sfile` command (`validation/probes/fs-surfio/`): each case in an empty work folder
with a subfolder `d`, its input files written first, then a surface of `nv` 0 to 7 vertices with
`max` 0 to 3 more vertex places, `nf` 0 to 6 faces when `nv ≥ 3` with 0 to 2 more face places (every
place's three distinct corners, rip flag one in eight, area, angles, original angles, cache entry
and deferral byte, nonzero one in five), each vertex's coordinates, normal, `d`, curvature, value,
backup and imaginary values, areas (specials and NaN payloads, more in a third of the cases), mark,
annotation, rip flag (one in six) and its faces and corners from the faces; the hemisphere 0 to 2;
the surface's name (in the folder, in `d`, in a folder that does not exist, empty); `FS_POSIX` one
case in four, `MRIS_READVAL_FRAME` one in four (`3`, `-2`, `x`, ` 12`, `99999999999`, empty, `7x`,
`0`), `DIAG_SHOW` and `DIAG_VERBOSE` each one in two, `fix_vertex_area` 0 one in four; then 1 to 3
of the operations of §47-54 on names in the folder, in `d`, in a missing folder, with and without a
dot, with the dot first or second (FS-129), and, for seeds other than 1, now and then of 1,015 to
1,032 bytes (FS-126, FS-134). The readers' input files: triangle-property files with the writer's
integer counts, float counts (the surface's face count, one less, one more within its places, -1,
NaN, other bits whose float count stays within the places), mixed counts, the face values after
them, now and then cut; w files with 0 to 8 entries (vertex numbers within, at and beyond the
surface, `ff ff ff`), the count now and then beyond the entries, now and then cut; an existing VTK
file to append to. Then the state: each vertex's backup and imaginary values, area, original area,
normal's x and z and annotation; each face's area, angles, original angles, cached original area and
byte; the surface's original and total areas; then every file in the folder (its name relative to
it, sorted, and its bytes). An operation is skipped with `G` where FreeSurfer would read or write
memory it does not own: the writer of triangle properties when the surface has no spare face place
(FS-128), either triangle-property function with a name of 1,024 bytes or more (FS-134), the largest
mark of a surface with no vertex place (FS-132). Cases where larmorx notes FS-167 or FS-06 (memory
contents in FreeSurfer) are counted, not compared. Observed (relay 11): seed 7, 1,000 `sfile` cases
of 30,000: every comparable case identical with `reproduce` (49 counted, not compared); the default
differs only in cases with notices; with the whole probe (seed 7, 60,000 cases, 2,000 `sfile`): every
comparable case identical.

# Part 9 (relay 12, queue item 3.1-48 part a): per-vertex value files and other formats

The functions below open files by the name they are given (relative to the working directory);
a failed open leaves the C library's `errno` (`ENOENT` 2 for a missing file or folder), which the
error message that follows prints first (§46's `ErrorPrintf` form: `error: <strerror>` then
`error: <message>`). `ERROR_NOFILE` is -1, `ERROR_NO_MEMORY` -2, `ERROR_BADPARM` -4,
`ERROR_BADFILE` -5, `NO_ERROR` 0. "Verbose" below means `Gdiag` has both `DIAG_SHOW` and
`DIAG_VERBOSE`. Numbers in binary files are big-endian; a 3-byte number is unsigned; a 2-byte one is
signed. A number a binary file ends before is fs.io's (FS-167 for `fread2` and `freadFloat`, which
also prints `freadFloat: fread failed`; FS-49 for `freadInt`): its missing bytes are memory contents
in FreeSurfer.

## 56. One `scanf` call (the text readers' conversions)

The text readers convert with C's `sscanf` and `fscanf` as glibc 2.35 does (observed:
`validation/investigations/glibc-scanf-probe/`, open): the format's white space skips any amount of white
space (none included); another character must match the next input character; `%d` reads a `long`
and keeps its low 32 bits (`ERANGE` only beyond the 64-bit range); `%f` and `%e` read a `float`
as fs.core's conversion (correctly rounded; `ERANGE` on overflow and on a tiny inexact result;
`inf`, `infinity`, `nan` with a sign; `nan(...)` leaves the parenthesis unread); `%s` reads the
characters before white space (at most the width); `%*...` converts the same characters and
assigns nothing, `ERANGE` included. A call returns the number of items it assigned, or -1 when its
input ends before it assigned any; a matching failure returns the count so far. **`errno` at the
end of the input** (observed): the first time a call meets the end it remembers `errno` as it is
then, and every later attempt of the same call to read a character (a conversion's item, a format
character that must match, the white space a format ends with) sets `errno` back to that value; an
end met while a conversion skips the white space before its item is remembered as 0. A conversion
meets the end only by looking past its last character: a number does, `inf` does (it may go on as
`infinity`), a complete `nan` or `infinity` does not. So, with `errno` 5 before the call:
`sscanf("", "%d")` leaves 0, `sscanf("", "x%d")` 5, `sscanf("1e99", "%f %d")` 5 (the overflow
forgotten), `sscanf("1e99 ", "%f %d")` 0, `sscanf("1e99 x", "%f %d")` 34, `sscanf("nan", "%f %d")`
0, `sscanf("inf", "%f %d")` 5; `fscanf(fp, "\n")` at the end of a file returns 0 and leaves 5.
Each `fscanf` call starts afresh (a second `%f` at the end of a file returns -1 with `errno` 0).

**Lines** (`fgetl(line, n, fp)`): the next line of at most `n - 1` bytes (`fgets`; a longer line
gives its next `n - 1` bytes at the next call) that, after its leading white space, is neither
empty nor starts with `#`; every `#` in it ends it; its newline is removed. The readers scan the
line from its first character that is not white space; an error message that quotes the line
quotes it with its leading white space.

## 57. The curvature as text

**Reading** (`mrisReadAsciiCurvatureFile(mris, fname, curvmri)`): a file that cannot be opened
gives `ERROR_BADFILE` after the message `<name> could not open file <fname>.` and a newline, where
**FS-136** (rule A): FreeSurfer prints 25 bytes of binary data in place of the name (observed:
`f3 0f 1e fa 41 57 41 56 41 55 41 54 55 53 48 89 fb 48 89 f7 48 81 ec 38 04`); larmorx prints
`mrisReadAsciiCurvatureFile`, `reproduce` the 25 bytes. Then, for each vertex in order that is not
ripped, a line (`fgetl`, 100) scanned as `%*d %*f %*f %*f %f\n`: the fifth number becomes the
vertex's curvature and, when a volume of the values is given, its voxel `(vno, 0, 0, 0)` (fs.mri's
`MRIsetVoxVal`, the volume's type's conversion). A line without a fifth number gives
`ERROR_BADFILE` after `mrisReadAsciiCurvatureFile(<fname>): could not scan curvature from line
'<line>'` (the vertices before keep what they got). **FS-137** (rule B): when the file has no more
lines FreeSurfer stops and returns `NO_ERROR`, the remaining vertices keeping their curvatures (as
`reproduce`); larmorx returns `ERROR_BADFILE` after `mrisReadAsciiCurvatureFile(<fname>): the file
ends before vertex <vno>`. Returns `NO_ERROR`.

**Writing** (`mrisWriteAsciiCurvatureFile(mris, fname)`): per vertex that is not ripped, `%3.3d
%2.5f %2.5f %2.5f %2.5f` and a newline of its number, `x`, `y`, `z` and curvature. A file that
cannot be created ends the program (`mrisWriteAsciiCurvatureFile() could not open output file
<fname>.` and a newline; exit status 251, `ERROR_BADFILE`'s). Returns `NO_ERROR`.

## 58. The old binary curvature and the curvature arrays

**Old format** (`__mrisreadcurvoldformat(mris, fname, curvmri)`): verbose: `reading curvature file
(old format) ...` (no newline) first. A file that cannot be opened: `ERROR_NOFILE` after
`__mrisreadoldcurvaturefile(): could not open <fname>`. The vertex count (3 bytes), the face count
(3 bytes); a vertex count other than the surface's: `ERROR_NOFILE` after
`__mrisreadoldcurvaturefile(): incompatible vertex number in file <fname>`. Then per vertex a
2-byte number `i`, the curvature `(float)(i / 100.0)` (in `double`), into the vertex and the given
volume; the surface's largest and smallest curvature from them (the first value both, then each
larger or smaller one; 10,000 and -10,000 for a surface without vertices). Verbose: `done.
min=%2.3f max=%2.3f` and a newline. Returns `NO_ERROR`.

**Arrays** (`MRISreadCurvatureIntoArray(name, size, &out)`): verbose: `reading curvature file...`.
A file that cannot be opened: `ERROR_BADFILE` after `MRISreadCurvatureVectorIntoArray(<name>):
fopen failed`. The first 3 bytes 16,777,215 (the new format's mark): the file is read by the new
reader below. Else they are the vertex count: another than `size` returns `ERROR_BADFILE` without a
message; then the face count (3 bytes) and per vertex a 2-byte number in hundredths as above; the
array has `size` values. Returns `NO_ERROR` and the array. **New format**
(`MRISreadNewCurvatureIntoArray`): verbose: `reading curvature file...`; a file that cannot be
opened: `ERROR_BADFILE` after `MRISreadNewCurvatureIntoArray(<name>): fopen failed`, where
**FS-138** (rule A): FreeSurfer reads a name it is never given and ends with a segmentation fault
(signal 11) after the `errno` line (as `reproduce` ends). The first 3 bytes other than the mark:
the old reader above. Then the vertex count, the face count and the values per vertex as 4-byte
integers: another vertex count than `size` gives `ERROR_BADFILE` after
`MRISreadNewCurvatureIntoArray(<name>): number of vertices (<n>) doesn't match what was expected
(<size>)`; a count of values per vertex other than 1 gives `ERROR_BADFILE` after
`MRISreadNewCurvatureIntoArray(<name>): vals_per_vertex was not 1`; a negative `size` the file
matches cannot be allocated: the program ends (`Cannot allocate memory`, then
`MRISreadNewCurvatureVector(<name>): calloc failed`, exit status 254). Then a float per vertex.
Returns `NO_ERROR` and the array.

**Vectors** (`MRISreadCurvatureVector(mris, sname)`, `MRISreadNewCurvatureVector`): the file is
`sname` itself when it holds a `/` (a name of 1,024 bytes or more: FS-126's abort); else in the
folder of the surface's name (its part before the last `/`, or `.`), `<folder>/<sname>` when
`sname` has a dot, `<folder>/<lh|rh>.<sname>` without one (`lh` for the left hemisphere, else `rh`;
cut at 1,023 bytes with `<function>: Truncation on line <n>`: lines 5030 and 5038, and 5882 and
5889); then the array reader above with the surface's vertex count (old reader first for
`MRISreadCurvatureVector`, new reader first for the other); `NULL` on any error.

## 59. The float and area files

**Float file** (`MRISreadFloatFile(mris, sname)`): the file as the vectors' (Truncation lines 5129
and 5136); verbose: `reading float file...`. A file that cannot be opened: `ERROR_NOFILE` after
`MRISreadFloatFile: could not open <file>`. The vertex and face counts (4-byte integers); another
vertex count: `ERROR_NOFILE` after `MRISreadFloatFile: incompatible # of vertices in file <file>`;
another face count: `... incompatible # of faces file <file>`. Then a float per vertex into its
value (`val`). Returns `NO_ERROR`.

**Area file** (`MRISreadBinaryAreas(mris, mris_fname)`): verbose: `reading area file...`; the file
`<folder of mris_fname>/<lh|rh>.area` (FS-134 for a name of 1,024 bytes or more; Truncation line
5199). Missing: `ERROR_BADPARM` after `MRISreadBinaryAreas: no area file <file>` and a newline. The
vertex and face counts (3 bytes); another vertex count: `ERROR_NOFILE` after `MRISreadBinaryAreas:
incompatible vertex number in file <file>`. Then a float per vertex into its original area.
Returns `NO_ERROR`.

## 60. The names of files to read, and FS_GII

**`MRISbuildFileName_read(mris, sname, fname)`**: a name with a `/` is the file. Else, with the
surface's folder as above: when the two characters before the name's **first** dot are `lh` or `rh`
(`?h`, the `h` right before the dot and an `l` or `r` before it), `./<sname>` with `FS_POSIX` set
(cut at 1,023 bytes, Truncation line 5675), else `<folder>/<sname>` (line 5682); otherwise the
hemisphere's prefix (`lh.` left, `rh.` right, `both.` both, nothing else) goes before the name:
`./<prefix><sname>` with `FS_POSIX` (line 5696), else `<folder>/<prefix><sname>`. **FS-148**: a
first dot at the name's start, or second after an `h`, makes FreeSurfer read the byte(s) before the
name; larmorx takes them as not those letters in both modes (noted). **FS-149**: the legacy names
without a hemisphere and the names with a `/` are not bounded (FreeSurfer writes a name of 1,024
bytes or more past its caller's buffer); larmorx returns them whole in both modes (noted). Returns
`NO_ERROR`.

**`__MRISapplyFSGIIread(file_to_read, fname, filetype)`**: `<fname>.gii` of 1,024 bytes or more
aborts the official build (FS-126: `*** buffer overflow detected ***: terminated`, signal 6; larmorx
takes it whole, `reproduce` aborts). When both `fname` and `<fname>.gii` can be opened for reading:
`[ERROR] both <fname> and <fname>.gii exist. Check FS_GII setting, remove unused files` and the
program ends with status 1. With `FS_GII` exactly `.gii`: when `<fname>.gii` can be opened,
`file_to_read` becomes it, `filetype` 27 (`GIFTI_FILE`) and `[INFO] read, FS_GII set, read as
<fname>.gii (<fname>)`; else `[INFO] read, FS_GII set, cannot find <fname>.gii, trying <fname>
...`. Without it, when `fname` cannot be opened: `file_to_read` `<fname>.gii`, `filetype` 27,
`[INFO] read, cannot find <fname>, trying <fname>.gii ...`. Each test of a file sets `errno` when
it fails. The messages on standard output with their newlines.

**`__MRISapplyFSGIIwrite(file_to_write, fname, filetype)`**: with `FS_GII` `.gii`: `file_to_write`
`<fname>.gii` (FS-149), `filetype` 27, `[WARN] write, FS_GII set, write as <fname>.gii (<fname>)`;
then when `fname` can be opened: `[ERROR] attemp to write GIFTI <fname>.gii, its regular form
<fname> exists` and exit status 1. Without it: (FS-126's abort for `<fname>.gii` of 1,024 bytes or
more) when `<fname>.gii` can be opened, `[ERROR] attemp to write <fname>, its GIFTI form
<fname>.gii exists` and exit status 1.

## 61. The decimation files

**Writing** (`MRISwriteDecimation(mris, fname)`): a 0 byte, the vertex count (4 bytes), then per
vertex a byte, 1 when its `d` is 0 (either zero), else 0. Cannot be created: `ERROR_BADFILE` after
`MRISwriteDecimation: could not create <fname>`. Returns `NO_ERROR`.

**Reading** (`MRISreadDecimation(mris, fname)`): every vertex's `undefval` becomes 1 and `fixedval`
0; a file that cannot be opened: `ERROR_BADFILE` (-5) after `MRISreadDecimation: could not create
<fname>`. The first byte `#`: a text file: a word (`fscanf("%*s")`), the count (`%d`), then a
number per vertex (each its own `fscanf("%d")`); else binary: the count (4 bytes), then a byte per
vertex. A count other than the vertex count returns 0 after `<program>: decimation file <fname> has
wrong # of vertices` and a newline. Each vertex whose number or byte is not 0 gets `d` 0,
`fixedval` 1 and `undefval` 0, and is counted; the count is returned. **FS-139** (rule B):
FreeSurfer takes a byte the file ends before as not 0 (decimated) and a number it cannot read as the
last one read (the count for the first) and reports the count (as `reproduce`); larmorx returns 0
after `MRISreadDecimation: decimation file <fname> ends before vertex <k>`. **FS-140**: a text
file whose count cannot be read: FreeSurfer compares memory contents with the vertex count; larmorx
reports the wrong count (`reproduce` takes the count as 0).

## 62. The VTK reader

**`MRISreadVTK(mris, fname, curvmri)`**, into a new surface (`mris` `NULL`) or into `mris`. Every
error returns `NULL` after a message with `ERROR_NOFILE`: the file cannot be opened (`MRISreadVTK:
could not open file <fname>` and a newline). Lines (`fgetl`, 1,024) are read until three of them
start with one of `VTK OUTPUT`, `vtk output`, `surface file`, `SURFACE FILE`, `ASCII`, `ascii`,
`DATASET POLYDATA`, `dataset polydata` (each line counts once); fewer: `MRISreadVTK: error reading
file <fname>` and a newline. The next line: none gives `MRISreadVTK: error parsing POINTS from file
<fname>`; scanned as `POINTS %d float\n`, and when that returns 0 as `points %d float\n`; both 0:
`... error reading file <fname>, no POINTS field`; a count (0 when none was read: a scan that
returned -1 counts as a match) not above 0: `... error reading file <fname>, invalid
nvertices=<n>`. A new surface is `MRISalloc(n, 0)` of type 3 (`MRIS_TRIANGULAR_SURFACE`); a given
one must have `n` vertices (`... error reading file <fname>, mismatched nvertices=<m>/<n>`). Its
distances are freed (§15). Then per vertex `fscanf("%f %f %f")`: a new surface's vertex gets them
(`MRISsetXYZ`); a given one's coordinates are kept. **FS-143** (rule B): a call that does not
assign three numbers leaves FreeSurfer with the numbers read before for the missing ones (those of
the vertex before; **FS-144**: memory contents for the first vertex) and it goes on; larmorx
returns `NULL` after `MRISreadVTK: error reading the coordinates of vertex <vno> in file <fname>`;
`reproduce` goes on with the earlier numbers (0 for FS-144's). The next line: none, or neither
`POLYGONS %d %d\n` nor `polygons %d %d\n` matching: `... error parsing POLYGONS in file <fname>`
(no newline); a face count not above 0: `... invalid nfaces=<n>`; the second number not four
times the first (in 32 bits): `... invalid POLYGON data`. A new surface allocates the faces (a
failure ends the program: `MRISreadVTK(<n>, 80): could not allocate faces`); a given one must have
as many (`... mismatched nfaces=<m>/<n>`). Per face `fscanf("%d ")` (a count it cannot read keeps
the one before, 0 at first) must give 3 (`... facepoints != 3`); then three `fscanf("%d")` (-1 when
not read) within `0 .. n-1` (`MRISreadVTK: invalid vertex num in <fname>, vno = <v>`): a new
surface's face gets them and each vertex's face count grows by one, where **FS-147** (rule B): the
count is one byte and wraps after 255 in FreeSurfer (as `reproduce`); larmorx refuses a vertex of
more than 255 faces (`... error reading file <fname>, vertex <v> is in more than 255 faces`); a
given surface's face must hold the same number (`... mismatched faces=<a>/<v>`). The next line,
when there is one, scanned as `POINT_DATA %d\n` or `point_data %d\n` (no match ends the reading):
a count other than `n` gives `... invalid nvertices=<k> in POINT_DATA field, expected <n>
vertices`; then a line scanned as `FIELD %*s %d\n` or `field %*s %d\n` (no match ends the reading),
the number of fields; per field a line `%s %d %d %*s\n` (the name, a number, the count: a count
not read keeps the one before) whose count must be `n` (`... invalid nvertices=<k> in <name>
field, expected <n> vertices`), then per vertex `fscanf("%f")`: 0 numbers assigned: `MRISreadVTK:
error parsing <name> FIELD in file <fname>`; the value (0 when the call returned -1: **FS-146**,
rule B: larmorx gives that error instead, `reproduce` takes 0) becomes the vertex's `curv` and
`val` and the given volume's voxel; a field whose name starts with `curv` or `CURV` sets the
surface's largest and smallest curvature from its values. **FS-145** (rule B): a file that ends
where the `FIELD` line or a field's line should be makes FreeSurfer end with a segmentation fault
(signal 11; `reproduce` ends so); larmorx returns `NULL` after `... error reading file <fname>, it
ends after its POINT_DATA line` (or `inside its FIELD lines`). Returns the surface.

## 63. The movie.byu and icosahedron writers

**`MRISwriteGeo(mris, fname)`**: cannot be created: `ERROR_NOFILE` after `MRISwriteGeo: could not
open file <fname>`. Lines: `    1 <V> <F> <3F>` and `    1 <F>` (V and F the vertices and faces that
are not ripped); the unripped vertices' `x y z` as `%12.5e %12.5e %12.5e`, two vertices to a line
(a space between them, a newline after the second; a last odd one ends its line, its space before the newline); per unripped
face, with each vertex's number among the unripped ones from 1: `<first> <third> -<second>` and a
newline. **FS-141** (rule B): an unripped face with a ripped vertex makes FreeSurfer write a number
from memory contents; larmorx returns `ERROR_BADPARM` without writing, after `MRISwriteGeo(<fname>):
face <fno> has the ripped vertex <vno>`; `reproduce` writes 1 for it. (FreeSurfer's numbers are
held in 300,000 places: a larger surface writes past them; larmorx holds every vertex in both
modes.) Returns `NO_ERROR`.

**`MRISwriteICO(mris, fname)`**: cannot be created: `ERROR_NOFILE` after `MRISwriteICO: could not
open file <fname>`. `%8d` and a newline of V; per unripped vertex `%8d %8.4f %8.4f %8.4f` of its
number from 1 among them and `x y z`; `%8d` of F; per unripped face `%8d %8d %8d %8d` of its number
from 1 among them and its first, third and second vertices. **FS-142** (rule A): FreeSurfer writes
each face's vertices as their numbers on the surface plus one, which name other vertices once a
vertex before them is ripped; larmorx writes the numbers it gave them (`reproduce`: FreeSurfer's).
FS-141 likewise: larmorx refuses an unripped face with a ripped vertex (`MRISwriteICO(<fname>):
face <fno> has the ripped vertex <vno>`, `ERROR_BADPARM`). Returns `NO_ERROR`.

## 64. The surface-to-Talairach matrix and the MATLAB plots

**`getSRASToTalSRAS(lt)`**: two 4 x 4 identities, the first with the source geometry's centre
`(c_r, c_a, c_s)` as its translation column, the second with the destination's centre negated
(`-c`: a NaN's sign flips); the result `second · (m_L · first)` with fs.core's matrix product
(`float`).

**`MatlabPlotVertex(fp, surf, vno, color, len)`**: `% Vertex <vno>` and a newline on standard
output; into `fp`: `plot3([x],[y],[z],'<color>*')`, `h=text(x,y,z,'V<vno>');`,
`set(h,'fontsize',7,'color','<color>');` (each with a newline, the numbers `%6.4f` of the `double`
of the coordinate); when `|len| > 0` (not for a NaN): `hold on;`, `plot3([x,X],[y,Y],[z,Z],'k')`,
`hold off;`, where `X = (nx · len) + x` in `double` (the normal's component first, then the
product first: a NaN's sign and payload follow that order). Returns 0. **`MatlabPlotFace(fp, surf,
fno, color, len)`**: `% Face <fno>` on standard output; into `fp`: `plot3(` then for each corner
`n` and the next `m` (cyclically) `[xn,xm],[yn,ym],[zn,zm],'<color>' ` followed by `,` except after
the third, then `);` and a newline; the centre `c = ((((0 + x0) ...` summed in `double` with each
corner's coordinate as the **left** operand (`x_k + sum`), divided by 3; `h=text(cx,cy,cz,'F<fno>');`
and the `set(...)` line; when `|len| > 0`: `hold on;`, `plot3([cx],[cy],[cz],'<color>*',` and
`[cx,X],[cy,Y],[cz,Z],'k'` and `);`, `hold off;` (each with its newline), where the normal is
§41's corner normal at the face's first corner (the edges `p2 - p0` and `p1 - p2` with `p0` the
third corner, `p1` the second, `p2` the first, each made unit length; the cross product's second
component computed as `v0[2] v1[0] - v1[2] v0[0]`; made unit length when `UnitizeNormalFace` is
set) and `X = (n · len) + c` as for a vertex. Returns 0.

## 65. Validation plan, part 9

The probe's `cfile` command (`validation/probes/fs-surfio/`): as `sfile` (§55), each case in an empty
work folder with `d`; `FS_POSIX` one case in four, `FS_GII` one in three (`.gii` twice as often as
`gii` or empty), `DIAG_SHOW`/`DIAG_VERBOSE` each one in two; a surface of 0 to 7 vertices and, with
3 or more, 0 to 6 faces (three distinct corners, rip flag one in eight), each vertex's coordinates,
normal, `d`, curvature, value and original area (specials and NaN payloads, more in a third of the
cases), rip flag (one in six), `undefval`, `fixedval`; the hemisphere 0 to 3; the surface's name;
its largest and smallest curvature. Then 1 to 3 of the operations of §57-64 (and `UnitizeNormalFace`
set to 0 or 1) on names in the folder, in `d`, in a missing folder, with and without dots, with the
dot first, and (seeds other than 1) of about 1,024 bytes. The input files: text curvature files
(numbers in decimal, fixed and exponent forms, `nan`, `inf`, `1e40`, `0x1p3`, `1e`, `x`;
comments, blank lines, leading tabs, lines of more than 99 bytes, too few lines, lines of fewer
than five numbers), old and new binary curvature files (a count near the surface's, a second value
per vertex, cut), float and area files (likewise), decimation files (binary and text, other counts,
too few values, a lone `#`, a word that is no number), VTK files (the header lines in either case,
one missing; `POINTS` variants: no count, a negative or zero count, `points`, `double`, one more;
the coordinates now and then one short or not a number; `POLYGONS` variants; faces of 4 points or
a vertex out of range; `POINT_DATA` (or `CELL_DATA`), `FIELD` with 0 to 2 fields named `curv`,
`CURVATURE`, `thickness`, `val`, counts one off, values cut; files of 255 to 257 faces on one vertex);
the files `name` and `name.gii` for `FS_GII`. Then the state: each vertex's coordinates, normal,
`d`, curvature, value, original area, `undefval`, `fixedval`; the largest and smallest curvature;
every file in the folder with its bytes. `G` (skipped on both sides): `MRISbuildFileName_read` with
a name and surface name of about 1,016 bytes or more together (FS-149), `__MRISapplyFSGIIwrite`
with `FS_GII` set and a name of 1,020 bytes or more (FS-149), `MRISwriteGeo` with an unripped face
of a ripped vertex (FS-141). Cases noted with FS-49, FS-140, FS-144 or FS-167 (memory contents in
FreeSurfer) are counted, not compared. Observed (relay 12): seeds 7, 13 and 17, 2,000 `cfile` cases
each: every comparable case identical with `reproduce` (253 counted, not compared).

# Part 10 (relay 13, queue items 3.1-48 part b and 3.1-49's STL): the raw surface readers, STL

Part 9's conventions hold (the error codes, `errno` before a message, one `scanf` call §56, `fgetl`
lines). The readers below build a raw surface (`MRISalloc(nvertices, nfaces)`, §31): its counts,
coordinates, rip flags, faces and (STL) neighbour lists; completing it (the topology, the metric
properties) is the caller's work (`MRISreadOverAlloc`, later). A "free-format number" is one
`fscanf` conversion of the file's next item, any white space (newlines included) before it.
**Unreadable values (FS-151, FS-152)**: where a reader's call cannot convert a number (the file ends,
or holds something else there), FreeSurfer keeps the value its variable had: the one the same
variable got from the call before (FS-152), or, where no call assigned it yet, memory contents
(FS-151). larmorx refuses such a file by default with the message given below (an error, the
reader's failure result); `reproduce` keeps the values read before (FS-152) and uses 0 where
FreeSurfer has memory contents (FS-151), with the notices.

## 66. The ASCII surface (`mrisReadAsciiFile(fname)`)

The file: a first line (`fgetl` of up to 1,023 bytes, §56) `<nvertices> <nfaces>` (two `%d`), then
per vertex four free-format numbers `x y z rip` (`%f %f %f %d`), per face four `a b c rip`. A file
that cannot be opened: `MRISreadAsciiFile: could not open file <file>` (`ERROR_NOFILE`, `NULL`). A
file with no line (empty, or only blank and comment lines): **FS-150**, FreeSurfer ends with a
segmentation fault (signal 11); larmorx: `mrisReadAsciiFile(<file>): the file holds no line`
(`ERROR_BADFILE`, `NULL`); `reproduce` exits with status 139. Counts that cannot be read: FS-151
(`mrisReadAsciiFile(<file>): could not read the counts`). The surface: type
`MRIS_TRIANGULAR_SURFACE` (3); a negative count fails `MRISalloc`'s check (FS-03, §31). Each vertex:
its coordinates set as `MRISsetXYZ` does (§14); its rip flag the `int` read, kept in one signed byte
(`256` gives 0, `255` gives -1); any nonzero rip flag makes the surface a patch (`patch` 1, status
`MRIS_PLANE`, 2). The variables of the three coordinates and the rip flag keep their values from
vertex to vertex, and the rip flag's from the last vertex into the faces: a vertex whose numbers
cannot be read takes the previous vertex's (FS-152; the first vertex's: FS-151; message `... could
not read vertex <v>`). Each face: three `%d ` calls into its vertices (a vertex number that cannot
be read stays 0, as `MRISalloc` gave it: FS-152, `... could not read face <f>`); a vertex number
below 0 or not below the vertex count ends the program: `<program>: face <f> vertex <n>: <v> --
out of range!!! Should be in [0 <nvertices - 1>]` (`ERROR_BADPARM`, exit status 252); each corner
adds 1 to its vertex's face count in one byte (**FS-147**: past 255 it wraps; larmorx refuses,
`... vertex <v> is in more than 255 faces`; `reproduce` wraps); then its rip flag (`%d\n`, kept from
the call before when it cannot be read: FS-152; never read before: FS-151), in one signed byte.
Returns the surface.

## 67. The movie.byu surface and its positions

**The header** (both readers): a first line (`fgetl` of up to 99 bytes) read as `%*d %d %d %d`
(the parts, unused; the vertex, face and edge counts). No line: FS-150 (signal 11; larmorx
`mrisReadGeoFile(<file>): the file holds no line`). Fewer than three counts: `mrisReadGeoFile(<file>):
could not scan dimensions from '<line>'` (the line from its first character that is not white
space; `ERROR_BADFILE`). A face count of 0, or -1 with an edge count of -2^31: **FS-153**, FreeSurfer
ends with an arithmetic exception (signal 8, the integer division); larmorx
`mrisReadGeoFile(<file>): unsupported vertices/face: <e> edges for <f> faces.`, `reproduce` exits
with status 136. Edges divided by faces (C's integer division) other than 3:
`mrisReadGeoFile(<file>): unsupported vertices/face <n>.` (`ERROR_BADFILE`). Then a second line
(`fgetl` of up to 199 bytes: the face count again, unused). Opening failures: `mrisReadGeoFile:
could not open file <file>` (`ERROR_NOFILE`).

**The coordinates**: per vertex three free-format numbers (`%e %e %e`; a vertex of an odd number
also skips the white space after it: `fscanf(fp, "\n")`); the variables keep their values from
vertex to vertex (FS-152, FS-151; larmorx `... could not read vertex <v>`, the message's reader name
`mrisReadGeoFile` or `mrisReadGeoFilePositions`).

**`mrisReadGeoFile(fname)`**: a new surface of the header's counts, type `MRIS_GEO_TRIANGLE_FILE`
(2), the coordinates as above, then per face `%d ` twice and `-%d\n` (the last vertex written
negative, its `-` a format character that must match), each number minus 1 (the file counts from
1); a number that cannot be read stays 0 before the subtraction (FS-152). A face vertex that is not
one of the surface's (below 0 or not below the vertex count after the subtraction, including an
unreadable one and a last vertex not written negative): **FS-154**, FreeSurfer counts the face in
memory outside the surface's arrays (a crash, or corrupted memory later); larmorx
`mrisReadGeoFile(<file>): face <f> vertex <n>: <v> is not a vertex of the surface`, `NULL`;
`reproduce` keeps the number and counts nothing. Each valid corner adds 1 to its vertex's face
count (FS-147 as §66). Then the face's second and third vertices are swapped. The rip flags stay 0.
Returns the surface.

**`mrisReadGeoFilePositions(mris, fname)`**: the header, then the coordinates of `mris`'s own
vertex count (not the file's), set as `MRISsetXYZ` does (the surface's distances not freed: §14's
logic message when they are marked allocated). **FS-155**: FreeSurfer does not compare the file's
counts with the surface's; larmorx refuses a file of other counts:
`mrisReadGeoFilePositions(<file>): the file holds <n> vertices and <m> faces, the surface <n'> and
<m'>` (`ERROR_BADFILE`); `reproduce` reads as FreeSurfer. Returns `NO_ERROR`, `ERROR_NOFILE` or
`ERROR_BADFILE`.

## 68. The binary triangle file's positions

Both readers open the file (`mrisReadTriangleFile(<file>): could not open file`, `ERROR_NOFILE`),
read 3 bytes (the magic number, not checked), one line (`fgets` of up to 199 bytes), skip white
space (`fscanf(fp, "\n")`: also bytes of the counts that happen to be white space), then the vertex
and face counts (`freadInt`, big-endian; FS-49 at the file's end). Verbose: `surface <file>: <n>
vertices and <m> faces.` on standard output. Coordinates are big-endian floats (`freadFloat`,
FS-167 at the end).

**`mrisReadTriangleFileVertexPositionsOnly(fname)`**: a vertex count of 0: `MRISreadVerticesOnly:
could not allocate surface` (`ERROR_NO_MEMORY`, `NULL`). A negative count: **FS-156**, its
allocation fails (`errno` `ENOMEM`, 12) and FreeSurfer returns a surface of that count with no
vertices; larmorx gives the message above (`Cannot allocate memory` first), `reproduce` returns that
surface. Otherwise per vertex three floats; after each vertex's three, a coordinate whose size is
beyond 10000, or that is not finite, ends the program: `<program>: vertex <v> x coordinate
<value>!` (`y`, `z`; `%f`; `ERROR_BADFILE`, exit status 251), the first such coordinate in x, y, z
order. Returns the positions (the small surface of §11's `SMALL_SURFACE`).

**`mrisReadTriangleFilePositions(mris, fname)`**: counts other than the surface's: `mrisReadTriangleFile
opened <file> okay but surface doesn't match <surface's file name>.  nvertices:<n> !=
mris->nvertices:<n'> || nfaces:<m> != mris->nfaces:<m'>` and its newline (`ERROR_BADPARM`; the file
stays open). Verbose message; the surface's distances freed (`MRISfreeDistsButNotOrig`, §8); then per
vertex three floats set as `MRISsetXYZ` does. Returns `NO_ERROR`.

## 69. Two triangles' quadrangle (`quadCombine(quad, vA, vB)`)

Goes through `vA`'s three vertices in order; each is appended to `quad` (when four are already
there: returns false); after it, the vertices of `vB` are searched in order for one equal to it:
the first equal one whose predecessor in `vB` (cyclically: the one before position 0 is position 2)
is `vA`'s next vertex (cyclically) appends `vB`'s vertex after it (cyclically; when four are
already there: returns false); an equal one whose predecessor is not `vA`'s next vertex ends the
search. Returns whether exactly four were appended. `quad`'s places are written as they are
appended, also when it returns false (the others keep what they held). So two triangles sharing
one edge in opposite directions give `vA`'s vertices with `vB`'s third inserted after the shared
edge (observed: `0 1 2` and `2 1 4` give true and `0 1 4 2`; `0 1 2` and `2 1 0`, two shared
edges, false and `0 2 1 0`; `0 1 2` and `3 4 5` false and `0 1 2`, the fourth place untouched).

## 70. STL surfaces, read (`mrisReadSTL(filename)`)

A file that cannot be opened: `NULL`, no message. **Binary or text**: the file is binary when its
size equals `84 + 50 n`, computed in 32 unsigned bits, for the `n` its bytes 80 to 83 give
(little-endian); a file of fewer than 84 bytes is never binary (observed: its size reads as
2^32 - 1). **FS-160**: a count whose product with 50 wraps around 2^32 to the file's size makes
FreeSurfer read the triangles past the file's end (memory contents); larmorx refuses it: `error:
STL file <file>: <n> triangles do not fit in its <size> bytes`, `NULL`; `reproduce` reads them as 0.

**Binary**: after the 80-byte header (unused) and the count, per triangle the normal and three
corners (12 little-endian floats) and 2 bytes (unused).

**Text**: lines (`fgetl` of up to 1,023 bytes) told apart by their first character that is not
white space: `v`: `vertex %f %f %f` (`sscanf`), a corner; `f`: `facet normal %f %f %f`, a new facet
with this normal; `s`: a solid, the second one an error: `error: STL file <file> contains multiple
solids!`, `NULL`; `e`, `o`: passed over (any line starting so); any other: `error: ASCII STL file
<file> contains unrecognized line: <line>` (the line with its leading white space, cut at a `#`),
`NULL`. The three numbers of the vertex and facet lines go into the same three variables: a number
a line cannot read keeps the one the line before (vertex or facet) gave (FS-152; never given: FS-151;
larmorx `error: ASCII STL file <file>: could not read the numbers of line <line>`, `NULL`).

**The vertices**: two corners are one vertex when their three coordinates compare equal as floats
(`-0` equals `+0`; a NaN equals nothing, so every corner with a NaN is a vertex of its own); vertices
are numbered in the order of their first corner and keep that corner's coordinates. A corner
before the first facet, or a fourth corner of a facet, ends the program: `error: STL file does not
appear to represent a triangular mesh` (exit status 1). **FS-158**: FreeSurfer finds earlier corners
through a table indexed by a hash of the coordinates that is negative for most corners with one or
three NaN or infinite coordinates (observed: the index is `h % 2^20` with
`h = H(x)·2017 ^ H(y)·1029 ^ H(z)·1159` in 32-bit wrapping arithmetic, `H(c) = (int)(1000 ·
logf(|c| + 1))` in float, glibc's `logf`, a NaN or out-of-range float converting to -2^31; the
index only decides where a corner is looked up, never which vertex it is), and then reads memory
before the table (a crash or a wrong vertex); larmorx looks such corners up as any other, noted.
**FS-159**: a facet of fewer than three corners: FreeSurfer ends with a segmentation fault (signal
11) once the file is read; larmorx `error: STL file <file>: facet <k> has fewer than three
vertices` (the first such facet, from 0), `NULL`; `reproduce` exits with status 139.

**The surface**: `MRISalloc(vertices, facets)`, type `MRIS_TRIANGULAR_SURFACE` (3); each face's
cached normal is its facet's (`setFaceNorm`: not deferred), its vertices the corners' vertices,
each vertex's coordinates its first corner's (set as `MRISsetXYZ` does). Then for each face in
order and each corner: the vertex's face count `num` plus 1 (one byte; **FS-157**: a vertex of more
than 255 faces makes FreeSurfer write its face lists past their allocation; larmorx `error: STL
file <file>: vertex <v> is in more than 255 faces`, `NULL`; `reproduce` gives the whole lists and
the wrapped count) and its neighbour count `vnum` plus 2 (`modVnum`, §11: the debug message when it
passes the largest seen). Each vertex's neighbour list gets `vnum` places and `vnum` becomes 0;
then for each face in order and each corner, the face's other two vertices in order are appended
to the corner's vertex's list unless already in it (a vertex can be its own neighbour, when a facet
names it twice). Each vertex's face list `f` and positions `n` get `num` places; `num` becomes 0,
`vtotal` becomes `vnum`; then for each face in order and each corner `k`, the corner's vertex
appends the face number to `f` and `k` to `n`. The rip flags stay 0; nothing else is computed.

## 71. STL surfaces, written (`mrisWriteSTL(mris, filename)`)

A binary STL file: 80 bytes (`freesurfer mesh` and zeros), the face count (32-bit little-endian),
per face its cached normal (`getFaceNorm`, §28: a deferred one computed first) and its three
vertices' coordinates (little-endian floats), then the two bytes `0` (0x30) and 0. Returns true;
false, with no message, when the file cannot be created.

## 72. Validation plan, part 10

The probe's `sread` and `stl` commands (`validation/probes/fs-surfio/`): as `cfile` (§65), each case
in an empty work folder with `d`. `sread`: `FREESURFER_reportLogicErrors` set one case in two;
`DIAG_SHOW`/`DIAG_VERBOSE` each one in two; a case surface of 0 to 6 vertices (coordinates, rip
flags one in six) and, with 3 or more, 0 to 4 faces, its distances' flags and size 0 to 3; 1 to 3
operations: the ASCII reader on files of 0 to 6 vertices (a comment line or blank lines first one
in three; the header `x y`, one count, or a negative count now and then; coordinates in decimal,
fixed, exponent and special forms, `nan`, `inf`, `1e40`, `x`; rip flags 0, 1, 2, -1, 255, 256, 512,
1000; a face vertex out of range one face in fifteen; 255 to 257 faces on one vertex one file in
25; a file with no line one in 30; cut by 1 to 6 bytes one in nine); the movie.byu reader and the
positions reader on files of the case's counts or others (edges of 4 per face or one too many, a
face count of 0, a header of two numbers, vertex numbers 0, the count plus one or -2, a last vertex
not negative, cut files, files with no line); the two triangle-file readers on files with a creator
line of 210 bytes now and then, or without the blank line, or with extra white space; counts of the
case's or others, -1 or -7 or 0; coordinates beyond 10000 or not finite now and then; cut files;
`quadCombine` on triangles of vertices 0 to 5, half of them sharing an edge reversed. `stl`: Gdiag
as above; 1 to 3 operations, the reader (four in five) on text or binary files of 0 to 5 facets of
points from a pool of 3 to 6 (their zeros made `-0` one point in ten; a NaN or infinity one in 40),
fans of 16 to 20 facets on one point one file in twelve (a sixth of them 256), text files with
comments, numbers that cannot be read, facets of 2 or 4 corners, a corner before the first facet, a
second solid, an unrecognized line, `SOLID`; binary files whose header starts with `solid` one in
three and one byte too long one in 15; and the writer on a case surface of 0 to 6 vertices and 0 to 4
faces with cached normals (deferred one in five). Then the case surface's state and every file in
the folder. Cases noted with FS-151, FS-154, FS-157, FS-158 or FS-160 (and fs.io's FS-49, FS-167)
are counted, not compared. Observed (relay 13): `sread` seed 7, 1,000 cases and seed 13, 2,000;
`stl` seed 7, 1,000: every comparable case identical with `reproduce` (92, 156 and 105 counted, not
compared), the default different only with notices.

# Part 11 (relay 14, queue item 3.1-48): the binary triangle and quadrangle surface files

Part 9's and 10's conventions hold. Numbers in these files are big-endian: 3-byte unsigned numbers
(`fread3`/`fwrite3`: a negative number written as its low 24 bits), 2-byte signed `short`s, 4-byte
`int`s and floats, 8-byte lengths; fs.io's reading rules at the end of a file hold (FS-49, FS-167:
the missing bytes of a number the file ends in are memory contents in FreeSurfer). The tags are
fs.io's (`specs/freesurfer-io.md` §11-12); the volume geometry's text block is fs.volume's
(`readVolGeom`, `writeVolGeom`: eight lines `valid = <v>  # volume info valid` (or `invalid` for
0), `filename = <name>`, `volume = <w> <h> <d>`, `voxelsize = <x> <y> <z>`, `xras   = ...`,
`yras   = ...`, `zras   = ...`, `cras   = ...`, the numbers as `%.15e` of the floats). A surface
read is raw: its counts, coordinates, faces, flags and tags; completing it (topology, metric
properties) is the caller's work (`MRISreadOverAlloc`, later).

## 73. The surface readers' tags

After the faces, unless `FS_SKIP_TAGS` is set, both readers read tags until `TAGreadStart` returns
0 (the end of the file, also inside a tag number: then the number is not used; **a tag number of 0 in the file
ends the reading too**, whatever follows it) (**(observed)**). A file without tags leaves what a new surface has:
the real-RAS flag 0, no command line, a group-average area of 0, a geometry whose every number is 0 (not valid) and
whose name is empty.
- 32 `GROUP_AVG_SURFACE_AREA`: one float (whatever the tag's length says) into the surface's
  group-average area; the quadrangle reader then prints `reading group avg surface area <a / 100,
  %2.0f> cm^2 from file`.
- 20 `OLD_SURF_GEOM` (no length): the volume-geometry block into the surface's geometry (`specs/freesurfer-volume.md`
  §3). It starts from the geometry the surface has, all zeros: a line the block lacks leaves zeros there
  (a block without its `volume` line: extents 0 0 0), except a block without a `valid` line, which gives fs.volume's
  starting geometry (256 voxels of 1 mm, ..., not valid) and its message (**(observed)**).
- 2 `OLD_USEREALRAS` (no length): an `int` (`freadIntEx`) into the real-RAS flag; 0 when the file
  ends in it.
- 3 `CMDLINE`: the next command line. When the surface holds more than 1,000 already: `<who>(<file>):
  too many commands (<n>) in file`, exit status 254 (`ERROR_NOMEMORY`; `<who>` `MRISread` for the
  triangle reader, `__MRISreadQuadrangleFile` for the quadrangle reader). Otherwise a zeroed block of
  `len + 1` bytes, `len` bytes read into it (the file's bytes as far as it holds them), the line its
  bytes before the first NUL; the count grows by one. The triangle reader, when the block cannot be
  allocated (a length below -1, or 2^63 - 1): `MRISread(<file>): could not allocate <len> byte
  cmdline`, exit status 254, `Cannot allocate memory` first (FS-177: FreeSurfer prints the length's
  low 32 bits as a signed number; larmorx the length, `reproduce` the low bits).
  - **FS-346** (a length of -1, both readers): FreeSurfer reads the rest of the file into a block of
    no bytes (memory corruption when more than a few bytes follow: observed aborts later). larmorx
    ends the program by default (`<who>(<file>): a command line of length -1`, exit status 251);
    `reproduce` takes the rest of the file as the line (its bytes before a NUL; counted, not
    compared).
  - **FS-347** (both readers): the 1,001st command line goes past FreeSurfer's list of 1,000, over the
    surface's command-line count and group-average area. larmorx ends the program in both modes
    with the message above for 1,000 (`... too many commands (1000) in file`): FreeSurfer's values
    there are a memory address.
  - **FS-348** (the quadrangle reader): it does not check the allocation: a length that cannot be
    allocated ends FreeSurfer with a segmentation fault (observed: signal 11). larmorx gives the
    triangle reader's message by default; `reproduce` ends with status 139.
- 22 `SURF_DATASPACE`, 23 `SURF_MATRIXDATA`, 24 `SURF_TRANSFORMEDSPACE` and every other tag: skipped
  (`TAGskip`: its messages and FS-177/FS-178 hold).

## 74. The triangle file, read (`mrisReadTriangleFile(fname, nVFMultiplier)`)

Opens the file (`mrisReadTriangleFile(<file>): could not open file`, `ERROR_NOFILE`, `NULL`); reads
3 bytes (the magic number, not checked); unless `TRIANGULARSURFACE_NOEXTRA_READ` is set, one line
(`fgets` of up to 199 bytes) and the white space after it (`fscanf(fp, "\n")`: also bytes of the
counts that happen to be white space); the vertex and face counts (`int`s). Either count negative:
on standard error `<BUILD_ROOT>/utils/mrisurf_io.cpp:5520 <file> freadInt returned nvertices:<n> `
and `<BUILD_ROOT>/utils/mrisurf_io.cpp:5521 <file> freadInt returned nfaces:<m> ` (each with a space
before its newline), then exit status 1. Verbose (`DIAG_SHOW` with verbose diagnostics): `surface
<file>: <n> vertices and <m> faces.` A new surface with room for `(int)(nVFMultiplier * n)` vertices
and `(int)(nVFMultiplier * m)` faces (never fewer than the counts; FS-02 for a product outside the
`int` range), `n` and `m` in use, type `MRIS_TRIANGULAR_SURFACE` (3). Per vertex three floats, set
as `MRISsetXYZ` does, its face count 0; then a coordinate whose size is beyond 10000, or that is not
finite, ends the program: `<program>: vertex <v> x coordinate <value>!` (`y`, `z`; `%f`;
`ERROR_BADFILE`, exit status 251), the first in x, y, z order (a program with a valid licence leaves `errno` at 0 there, so
the message stands alone; behind the side door, as the probes run, `errno`'s text of the search for `<name>.gii`, §86, comes first **(observed)**: `mris_inflate` and the probe on the
same file). Per face three `int`s; a vertex
number below 0 or not below the vertex count ends the program: `f[<f>]->v[<k>] = <v> - out of
range!` and its newline (exit status 251); then each of the face's three vertices counts the face
(one byte: FS-147, `mrisReadTriangleFile(<file>): vertex <v> is in more than 255 faces`, `NULL`, by
default). The real-RAS flag 0; then the tags (§73). Returns the surface.

**FS-354**: a first line of more than 199 bytes (a long user name or creation date): FreeSurfer
reads its remaining bytes as the counts (text: counts of many millions, whose allocations the
machine's memory decides). larmorx reads the line to its newline by default (with the note);
`reproduce` reads as FreeSurfer (counted, not compared). The same holds for §68's two readers.

## 75. The quadrangle file, read (`__MRISreadQuadrangleFile(fname, nVFMultiplier)`)

Opens the file (`__MRISreadQuadrangleFile(<file>): could not open file`, `ERROR_NOFILE`, `NULL`);
the magic number (3 bytes): `0xffffff` (quadrangles, coordinates in hundredths), `0xfffffd`
(quadrangles, float coordinates), anything else the old format (the file is read again from its
start). The vertex count and the quadrangle count (3 bytes each). A vertex count of 0: `ERROR:
MRISread: file '<file>' has 0 vertices!` + newline + `Probably trying to use a scalar data file as a
surface!` + newline (`ERROR_BADFILE`, exit status 251). More than four quadrangles per vertex:
`nquads=<q>,  nvertices=<n>` on standard error, then `ERROR: MRISread: file '<file>' has many more
faces than vertices!` + newline + the same second line (exit status 251). Verbose: `reading <n>
vertices and <2q> faces.` A new surface with room for `(int)(nVFMultiplier * n)` vertices and
`(int)(nVFMultiplier * 2 * q)` faces, `n` vertices and no faces in use, type
`MRIS_BINARY_QUADRANGLE_FILE` (0). Per vertex: `0xffffff`: three `short`s, each divided by 100.0 (a
`double`) and set as a float; otherwise three floats; the old format then a face count (1 byte) and
that many face numbers (3 bytes each) as the vertex's face list (its face count set to the file's;
other formats 0).

Per quadrangle four vertex numbers (3 bytes each, so never negative) `q0 q1 q2 q3`; `which =
nint(sqrt(1.9 * q0) + sqrt(3.5 * q1))` (doubles, §3's face split); even: the triangles `q0 q1 q3`
then `q2 q3 q1`; odd: `q0 q1 q2` then `q0 q2 q3`. Each triangle with no two equal vertices becomes
the next face (its vertices stored first, then each counts the face: FS-147 as above); a triangle
with two equal vertices is not made. **FS-353**: FreeSurfer's loop, after a first triangle with two
equal vertices, tries the same first triangle again: the second triangle is never made. The
quadrangle writer (§77) stores a lone triangle `v0 v1 v2` as `v0 v1 v1 v2`: read back with an odd
split, the triangle is lost. larmorx makes the second triangle by default (noted); `reproduce` drops
it (noted).
- **FS-351**: a vertex number at or above the vertex count but within the surface's room is
  accepted by FreeSurfer (counted in the room's vertex). larmorx refuses the file by default
  (`__MRISreadQuadrangleFile(<file>): face <f> vertex <v> out of range`, `ERROR_BADFILE`, `NULL`);
  `reproduce` accepts it.
- **FS-352**: a vertex number beyond the room: FreeSurfer counts the face in memory outside its
  arrays (observed: crashes). larmorx refuses it by default as above; `reproduce` stores the face
  and does not count it (counted, not compared).
- **FS-349**: more faces than the room (a multiplier below 1): FreeSurfer stores them past its face
  array, then fails `cheapAssert(fno <= mris->max_faces)` (`<BUILD_ROOT>/utils/mrisurf_io.cpp:6443`,
  FS-03). larmorx stores none past the room and fails the same check (both modes; noted).

Then the face count set (`MRISgrowNFaces`), the real-RAS flag 0, the tags (§73). Returns the surface.
The split choice means a quadrangle file read back may divide a quadrangle along its other diagonal
than the two triangles the writer combined (FreeSurfer's design, kept).

## 76. The triangle file, written (`MRISwriteTriangularSurface(mris, fname)`)

The user: `USER`, else `LOGNAME`, else `UNKNOWN`. With `TRIANGULARSURFACE_NOEXTRA_WRITE` set,
`[INFO]: NO TRIANGULARSURFACE EXTRA - created by line & cmds` on standard output. The date:
`currentDateTime()` (`FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` when set, also when empty;
else the local time as `%c`). Verbose: `writing surface file <file>, created by <user> on <date>.`
The file is created (`fopen` `w`; failing: `MRISwriteTriangularSurface(<file>): can't create file`
and its newline, `ERROR_BADFILE`, returned). Written: `0xfffffe` (3 bytes); unless
`TRIANGULARSURFACE_NOEXTRA_WRITE`, `created by <user> on <date>` and two newlines; the vertex and
face counts (`int`s); each vertex's x, y, z (floats); each face's three vertex numbers (`int`s); the
tag 2 and the real-RAS flag (`int`s); the tag 20 and the volume-geometry block; when the
group-average area's size is not below `FLT_EPSILON` (2^-23, that value included; NaN counts: `nan cm^2`), `writing group
avg surface area <a / 100, %2.0f> cm^2 into surface file` on standard output and the tag 32 with length 4 and the area (float);
unless `TRIANGULARSURFACE_NOEXTRA_WRITE`, each command line as the tag 3 with its length including
its NUL and its bytes with the NUL (**FS-350**: a command line the surface does not hold, below its
count: FreeSurfer crashes (signal 11) with what its stream wrote so far; larmorx skips it by
default, `reproduce` ends with status 139); then the space tags:

The space tags (`__MRISwriteTriangularSurfaceTags`): S = the geometry's scanner voxel-to-RAS
matrix (`vg_i_to_r`), T = its tkregister voxel-to-RAS matrix (`TkrVox2RASfromVolGeom`: `specs/freesurfer-mri.md`
§9, which prints the shape message `MRI::Shape::Shape(): volume size must be greater than 0 in every dimension` once per
extent that is not positive: three times for a block without its `volume` line), inverses by
`MatrixInverse`, products by `MatrixMultiply` (`specs/freesurfer-maths.md` §2.5 and §8.8; their messages and failures as
fs.core's). The text's six decimals follow the `float` results' last bits: the products and their order as written.
- Real-RAS flag not 0, geometry valid: data space `NIFTI_XFORM_SCANNER_ANAT`, matrix `T * S^-1`,
  transformed space `NIFTI_XFORM_UNKNOWN`. Geometry not valid: the identity, both
  `NIFTI_XFORM_SCANNER_ANAT`.
- Real-RAS flag 0, geometry valid: `NIFTI_XFORM_UNKNOWN`, `S * T^-1`, `NIFTI_XFORM_SCANNER_ANAT`.
  Not valid: with a Talairach matrix of 4 x 4 (`SRASToTalSRAS_`) a copy of it, `NIFTI_XFORM_UNKNOWN`
  and `NIFTI_XFORM_TALAIRACH`; else the identity, both `NIFTI_XFORM_UNKNOWN`.
- A geometry whose matrix has no inverse (a voxel size of 0) where the two spaces differ: the product ends the program, `MatrixMultiply(): m2 is null` and its ` break` line on standard output
  and the fatal error `MatrixMultiply: m2 is null`, status 252 (the file as the stream wrote it) (**(observed)**). (The writer's own message, `[ERROR] __MRISwriteTriangularSurfaceTags(): couldn't obtain MatrixData` with
  status 1, is never reached.)
Written: tag 22 with the data space's text (its length, no NUL), the matrix tag 23 (`TAGwriteMatrix`'s
text), tag 24 with the transformed space's text. The file is closed; returns `NO_ERROR`.

## 77. The quadrangle file, written (`__MRISwriteQuadrangleFile(mris, fname)`)

The file is created (`__MRISwriteQuadrangleFile(<file>): can't create file` and its newline,
`ERROR_BADFILE`). Written: `0xfffffd` and the vertex count (3 bytes each); the faces go in order:
face k and face k + 1 that `quadCombine` (§69) combines become one quadrangle (k advances by two),
else face k alone is the quadrangle `v0 v1 v1 v2`; their number (3 bytes); each vertex's x, y, z
(floats); each quadrangle's four vertex numbers (3 bytes each); the tag 2 and the real-RAS flag; the
tag 20 and the geometry block; the group-average area as in §76; every command line as in §76
(FS-350; `TRIANGULARSURFACE_NOEXTRA_WRITE` does not apply here). Returns `NO_ERROR`.

## 78. Validation plan, part 11

The probe's `tri` command (`validation/probes/fs-surfio/`): as `stl` (§72), each case in an empty
work folder with `d`; Gdiag's two bits each one in two; `TRIANGULARSURFACE_NOEXTRA_READ` and
`TRIANGULARSURFACE_NOEXTRA_WRITE` together one case in six (a file read without the creator line it
was written with gives counts from text), `FS_SKIP_TAGS` one in eight, `USER` one in two, `LOGNAME`
one in three (a name of 1 to 12 printable bytes), the creation time's replacement always (a date,
empty, or `x y`); 1 to 3 operations: the triangle reader on generated files (the creator line, one
in 40 of more than 199 bytes (not with seed 1), one in 13 without its blank line; counts of 0 to 6
vertices and 0 to 6 faces, now and then negative; coordinates mostly sixteenths, now and then
special or beyond 10000; faces in strips of two that share an edge reversed, a vertex out of range
one face in 25), the quadrangle reader (each magic number or none; 0 vertices or too many
quadrangles one file in 25; shorts or floats; the old format's per-vertex face lists; quadrangles
with a repeated middle vertex three in ten, a vertex at or past the count one in ten), both on the
files a writer of the case wrote half the time, with multipliers 1, 1.1, 1.5, 2 (0.5 one in 40); the
tags in any order (real-RAS flag, geometry blocks with a line now and then missing, group-average
area, command lines with lengths exact, 0, -1, below -1, 2^63 - 1, and as the last tag shorter or
longer, the space tags, unknown tags, a partial tag number last); cut files one in nine; the two
writers on a surface of 0 to 6 vertices and 0 to 6 faces with a real-RAS flag of 0, 1 or 2, a volume
geometry (invalid one in four; voxel sizes of 0 one in 30; axis-aligned or random direction
cosines), a Talairach matrix of 4 x 4, 3 x 4, 4 x 3 or 1 x 1 or none, a group-average area of 0 (half
the time), a whole number of quarters, a value below `FLT_EPSILON`, NaN or infinity, 0 to 3 command
lines and a count one too large one in 30. Then every file in the folder. Cases noted with FS-346,
FS-352 or FS-354 (and fs.io's FS-49, FS-167) are counted, not compared. Observed (relay 14): seeds 7
(1,000 cases), 13 (1,000) and 17 (2,000): every comparable case identical with `reproduce` (36, 54 and
80 counted, not compared), the default different only with notices.

## 79. A surface file's type from its name (`MRISfileNameType(fname)`)

A name the volume probe takes as a volume by its ending (`nii`, `mgz`, `mgh`, `img`, `bhdr`,
`nii.gz`, `_000.bfloat`, `_000.bshort`: `specs/freesurfer-io.md`'s `IDextensionFromName`, with its
FS-226) is type 9 (`MRIS_VOLUME_FILE`). Otherwise the type comes from the name's last part (after
its last `/`, cut at its last `#`, then at its last `@`): the text after an `@` still in it (only a
part that held two can have one), else after its last `.`, else nothing; in upper case: `ASC` 1
(ASCII triangles), `GEO` 2 (movie.byu), `TRI` or `ICO` 4 (icosahedron), `VTK` 5, `STL` 6, `GII` 7
(GIFTI), `MGH` or `MGZ` 3 (a volume in a surface's place: only names the volume test did not take,
such as `x.MGH`), `ANNOT` 8, `LABEL` 10, anything else 0 (the binary quadrangle or triangle file).
So the `@<type>` suffix the source's comments describe never forces a type: the part after the last
`@` is gone before the test (kept and documented, rule C: the readers open the name with its `@`
anyway). **FS-356:** a last part of 1,024 bytes or more overruns FreeSurfer's buffer (undefined:
observed crashes); larmorx takes it whole in both modes.

## 80. The curvature file names

`MRISwriteCurvature_getfilename(mris, sname, out)` returns a type and writes the chosen name into
`out`:
- A name without a `/`: in the folder of the surface's own name (everything before its last `/`, or
  `.` without one), or in `.` when `FS_POSIX` is set (any value): `<folder>/<sname>` when the name's
  first dot is its third byte and the two before it are `lh` or `rh`, else `<folder>/<hemi>.<sname>`,
  `<hemi>` `lh`, `rh`, `both` or `unknown` for the surface's hemisphere 0, 1, 3 or any other value.
- A name with a `/`: its folder (before its last `/`) and its last part (cut at its last `#` and
  `@`), joined with or without `<hemi>.` by the same test on the last part.
- Each built name longer than 1,023 bytes is cut to 1,023 with `MRISwriteCurvature_getfilename:
  Truncation on line <n>` on standard error, `<n>` 6720, 6726 (`FS_POSIX`, `/` added hemisphere
  and no hemisphere: 6720 and 6735; the surface's folder: 6726 and 6741; a name with a `/`: 6753
  with the hemisphere added, 6759 without) (**FS-126**: larmorx keeps the name whole; `reproduce`
  cuts it with the message). **FS-356** for a surface name, a folder or a last part of 1,024 bytes
  or more.
- The type: the volume probe's answer for the name (`mri_identify`), replaced by 35 (`ASCII_FILE`)
  when §79 gives type 1; then any type but 3 (MGH), 24 (NIfTI), 27 (GIFTI), 35 and 28 (VTK) becomes
  -1; for -1 the GIFTI rule for writers applies (§60's `__MRISapplyFSGIIwrite`: with `FS_GII=.gii`
  the name gains `.gii` and the type is 27, and so on, with its messages and exits).

`MRISreadCurvatureFile_getfilename(mris, sname, out)`:
- A name without a `/`: `./<sname>` when `FS_POSIX` is set (cut as above, line 6795); else in the
  surface's folder, `<folder>/<sname>` when the two bytes before the name's first dot are `lh` or
  `rh` (line 6804), else `<folder>/lh.<sname>` for a left surface (hemisphere 0) and
  `<folder>/rh.<sname>` for any other (line 6812). **FS-148:** a first dot at the name's first or
  second byte makes FreeSurfer compare one or two bytes before the name; larmorx takes them as no
  hemisphere letters in both modes (the hemisphere is added).
- A name with a `/`: as it is; 1,024 bytes or more end FreeSurfer with `*** buffer overflow
  detected ***: terminated` (signal 6) (**FS-126**: larmorx takes it whole; `reproduce` ends so,
  exit status 134).
- The type as the writer's, but 25 (a new-format curvature: the file starts with `0xffffff`) is
  kept too; for 25 and -1 the GIFTI rule for readers applies (§60's `__MRISapplyFSGIIread`).

## 81. The annotation file names

`MRISwriteAnnotation_getfilename(mris, sname, out)`:
- A name without a `/`: its last part (cut at its last `#` and `@`) in `<folder>/../label/`
  (`<folder>` the surface's, as in §80), or in `./` when `FS_POSIX` is set; after `lh.` (a left
  surface) or `rh.` (any other) unless the name starts with those two letters (case matters). Cut
  at 1,023 bytes with the truncation message (lines 6865 and 6872 without the hemisphere added,
  `FS_POSIX` first; 6882 and 6890 with it) (**FS-126**).
- A name with a `/`: as it is (FS-126's abort at 1,024 bytes, as in §80).
- Then the volume probe's answer for that name; unless 3, 24, 27 or 33 (an annotation), `.annot` is
  added (1,024 bytes or more after it: FS-126's abort) and the type is 33; for 33 the GIFTI rule for
  writers applies.

`MRISreadAnnotation_getfilename(mris, sname, out)` (the surface may be absent):
- A name without a `/` with a surface: its last part in `<folder>/../label/`, after `lh.`/`rh.` as
  for the writer (lines 6940 without, 6948 with; `FS_POSIX` plays no part here). **FS-355:**
  FreeSurfer adds the hemisphere unless the last part is exactly `lh` (left surface) or `rh` (any
  other), in any case: `lh.aparc.annot` becomes `label/lh.lh.aparc.annot`, a file the writer never
  wrote for that name (rule A: larmorx uses the writer's test, the name starting with the two
  letters, case matters; `reproduce` FreeSurfer's).
- A name with a `/`, or no surface: as it is (FS-126's abort at 1,024 bytes).
- When that file is not readable: `<name>.mgz` when it is readable (FS-126's abort if that name has
  1,024 bytes or more), else `sname` itself (relative to the program's folder) when it is readable
  (cut at 1,023 bytes with the message of line 6969).
- Then as the writer: the volume probe's answer, `.annot` and type 33 unless 3, 24, 27 or 33; for 33
  the GIFTI rule for readers applies.

## 82. A surface written in the format its name says (`MRISwrite(mris, name)`)

The name (1,024 bytes or more: FS-126's abort) gives a type (§79). Types 1, 4, 2, 6, 5 and 7 are
taken as they are; for any other the GIFTI rule for writers applies first (it may make the name a
`.gii` name, or end the program when the other form of the name exists: §60). Then the (possibly
changed) name's type decides: 1 the ASCII writer (§54's `MRISwriteAscii`), 5 the VTK writer
(§54's `MRISwriteVTK`), 2 the movie.byu writer (§63), 4 the icosahedron writer (§63), 6 the STL writer
(§71; the answer 1 when written, 0 when not), 7 the GIFTI writer (§109: the surface's coordinates
and faces, `NIFTI_INTENT_POINTSET`); any other: the triangle file (§76) when the surface's type is 3 (a triangular surface, as the
triangle reader marks it), else the quadrangle file (§77). The answer is the writer's. (FreeSurfer
8.2.0 keeps an older behaviour behind a switch that is never on: not reachable.)

`MRISwriteVertexLocations(mris, fname, which)`: the surface's current coordinates are kept, the set
`which` is restored as the current one (§25's restore, with its rules), the surface is written
(`MRISwrite`), then the kept coordinates are put back as the current ones (the distances freed, as
§16's import does). Returns `MRISwrite`'s answer.

## 83. The ASCII patch and a surface file's vertex positions

`MRISwritePatchAscii(mris, fname)`: creates the file (`MRISwritePatchAscii: could not open file
<file>`, -1); writes `#!ascii version of patch <surface name>. The 1st index is not a vertex number`,
the numbers of unripped vertices and unripped faces (`<n> <m>`); on standard output
`nvertices=<n> (valid=<the number of valid vertices: not ripped, `MRISvalidVertices`>) nfaces=<m>`; per unripped vertex `<i>
vno=<vno>` (`<i>` = `vno + 1`, negated for a border vertex) and `<x>  <y>  <z>` (`%f`); per unripped
face its number and its three vertex numbers each followed by a space. Returns 0.

`MRISreadVerticesOnly(fname)`: names of type 1, 4 or 2 are refused (`MRISreadVerticesOnly: file type
<t> not supported`, -3, nothing returned); a file that cannot be opened: `MRISread(<file>): could
not open file` (-1). The first 3 bytes decide: `0xffffff` (shorts), `0xfffffd` (floats), `0xfffffe`
(the triangle file: §68's positions reader; when it fails, `mrisReadTriangleFile failed.` with its
code), anything else the old format (read again from the start: floats). Then the 3-byte vertex and
quadrangle counts (with Gdiag's show and verbose bits, `reading <n> vertices and <2q> faces.`;
`new surface file format` and `surfer: old surface file format` likewise for those formats); 0
vertices: `MRISreadVerticesOnly: could not allocate surface` (-2), nothing returned; else per vertex
three big-endian shorts divided by 100 (the division in double, the result as float) or three
big-endian floats; fs.io's rules at the end of the file hold (FS-167). FreeSurfer leaves the file
open (larmorx closes it; nothing a caller sees differs).

## 84. Validation plan, part 12

The probe's `fnam` command: each case in an empty work folder with `d`, `d/s` and `label`;
`FS_POSIX` one case in four, `FS_GII=.gii` one in four, `FS_GII=x` one in eight; up to 5 of 16
files (new-format curvatures, curvature, GIFTI and annotation files in `d`, `label` and the work
folder); the surface's hemisphere 0, 1, 2, 3, -1 or 7 and name (`d/lh.white`, `lh.white`, empty,
`d/`, `/x`, ...); 1 to 4 operations among the type test and the five name builders (the annotation
reader with and without a surface) on names made of a folder (none, `d/`, `label/`, a missing
folder, `./`, `d/s/../`), a prefix (`lh.`, `LH.`, `Lh`, `xlh.`, `.`, `h.`, `lh`, ...), a base and an
extension (each one of §79's, the volume endings, `@ASC`, `#3`, `mgz` without a dot, `@x@vtk`, ...),
one in 30 a name of 990 to 1,060 bytes; each answer and chosen name. Observed (relay 15): seeds 7
(1,000 cases), 13 and 17 (2,000 each): every comparable case identical with `reproduce` (14, 37 and
40 counted, not compared: FS-356), the default different only with notices.

The probe's `swr` command: an empty work folder with `d`; Gdiag's two bits;
`TRIANGULARSURFACE_NOEXTRA_WRITE` one in four, `USER` one in three, the creation time's replacement
and FreeSurfer's licence check's side door always; a surface of 1 to 6 vertices (none one in ten) and
0 to 6 faces, per vertex current, white and pial coordinates (as `tri`'s), ripped one in five, a
border one in four, faces ripped one in six, of type 0 or 3, a real-RAS flag, a volume geometry and
a name; 1 to 3 operations: the writer (three in six) on names of every §79 type but GIFTI and the
volume names (`x.mgz` is written as a surface file), the vertex-locations writer with sets 4, 9, 7,
2, 0, the patch writer, the vertex-positions reader on the files the case wrote or on generated
files (each quadrangle form, the old format, a triangle file; cut now and then); the other form of
a name (`<name>.gii`) there before a write one in ten. Then the surface's current coordinates and
every file in the folder.

## 85. Reading a surface (`MRISread(fname, dotkrRasConvert)`, `MRISfastRead(fname)`)

`MRISfastRead(fname)` is `MRISread(fname, true)`; `dotkrRasConvert` defaults to true.

1. A name of type 9 (a volume name, §79) is the fatal error `MRISread(): input <name> does not
   appear to be a surface (ext=<the text after the name's last dot>, MRIS_VOLUME_FILE)` (code -5; the text ends with a new line of its own, as the
   table's fatal error in §86 does).
2. The name is copied into a 1,024-byte buffer (FS-126's abort at 1,024 bytes or more).
3. For a type other than 1, 4, 2, 6, 5 and 7 the GIFTI rule for readers (§60) may change the name
   to `<name>.gii` and the type to GIFTI (in particular a binary surface name that cannot be read
   becomes `<name>.gii`).
4. The surface is read by its type (§86, no extra room). Nothing read: nothing returned.
5. The surface's `orig_xyzspace` becomes its `useRealRAS`. When `useRealRAS` is set and the
   conversion is asked for: a volume geometry that is not valid prints `ERROR: Surface <name>
   doesn't have valid volume geometry!` on standard output, frees the surface and returns nothing;
   a valid one moves the surface to tkregister space (§90).
6. The neighbourhoods to 3 hops with their distances (§88), then the neighbourhood in use reset to
   1 hop (§88). The surface is returned.

## 86. The reader by type (`MRISreadOverAlloc(fname, nVFMultiplier)`)

FreeSurfer 8.2.0 always takes its new reader (an older one sits behind a switch that is never on).
The licence check passes (the side door). The name's type (§79) chooses:

| type | reader | on failure |
|---|---|---|
| 1 (ASCII) | §66 | nothing returned |
| 4 (icosahedron) | §89, with room for `nVFMultiplier` times the counts, scale 1; **its surface is returned as it is**, none of the steps below | nothing returned |
| 2 (movie.byu) | §67 | nothing returned |
| 6 (STL) | §70 | nothing returned |
| 5 (VTK) | §62, no surface given | nothing returned |
| 7 (GIFTI) | GIFTI surfaces (queue item 3.1-26's surface part); a file that cannot be opened prints `** failed to open GIFTI XML file '<name>'` and `mrisReadGIFTIdanum: ERROR reading gifti <name>` (standard error) | nothing returned |
| 3 (`MGH`/`MGZ` without a volume ending) | the fatal error `ERROR: MRISread: cannot read surface data from file <name>!` (code -5) | |
| any other | by the file's first 3 bytes (below) | |

Any other type: the file is opened (`MRISread(<name>): could not open file`, -1, nothing returned).
Fewer than 3 bytes: `ERROR: reading <name>` and `Read 0 bytes, expected 1` on standard output,
nothing returned. `0xfffffe`: the triangle file (§74; its failure prints `mrisReadTriangleFile
failed.` with the reader's error code, nothing returned). `0xffffff` (with Gdiag's show and verbose
bits, `new surface file format` on standard output) and `0xfffffd`: the quadrangle file (§75).
Anything else: the old format (`surfer: old surface file format` likewise), read by §75 from the
start.

Then, for every reader but the icosahedron:

1. The surface's name is the name read; its **hemisphere** comes from the first byte of the name's
   last part (after its last `/`), in upper case: `R` right (1), `L` left (0), `B` both (3),
   anything else (an empty last part too) none (2).
2. **Face lists.** Every vertex's face list is made again, of the size the reader counted, and
   filled by going through the faces in order: each face appended to the lists of its three
   vertices in its vertex order. Not for the old format (FS-359: FreeSurfer keeps the file's lists,
   whose count is too large; by default larmorx rebuilds them as for every other format). FS-360:
   a count that wrapped around (FS-147 reproduced) gives lists too small for the faces. A face
   vertex at or above the vertex count (FS-351 reproduced) ends the program with a segmentation
   fault.
3. Every vertex's curvature 0, original area -1, border 0; for each face in its list, the vertex's
   place in that face (0, 1 or 2; the last place when the vertex is in a face twice; 0 when it is
   not in it).
4. The **neighbour lists** (§87).
5. The bounding box and centre (§16's `mrisComputeSurfaceDimensions`), the neighbour distances at
   the surface's number of hops (1: §20), the vertex normals (§40's computation on the surface).
6. The **Talairach transform**: with the name's folder `P` (the text before its last `/`, `.`
   without one; a name of 300 bytes or more: FS-356), when `P/../mri/transforms/talairach.xfm`
   can be opened (a folder of that name can), it is read by fs.volume's transform reader (`specs/
   freesurfer-volume.md`, reading transforms: an `.xfm` by its name; its messages as that reader
   gives them) and completed as §92 says; otherwise nothing.
7. `radius` the mean radius (§90); the metric properties (§38); the current coordinates stored as
   the temporary set (§25's `TMP_VERTICES`: `tx`, `ty`, `tz`).
   **A vertex may move here**: one whose faces' corner normals sum to 0 (two faces back to back, a face lost by FS-353)
   is shifted by up to 0.001 mm per axis, and its neighbours with it, up to five times (§40, a fixed rule: the same
   move every time) **in step 5's normals and once more, from round 0 again, in this step's metric properties: ten moves in all** for a vertex
   whose normal stays 0 (**(observed)**, the clean room's relay 8), before `tx`, `ty`, `tz` are stored. A reader that only needs the file's contents (counts, faces,
   an Euler number) may leave it out; a program that writes the surface it read, or computes with it, may not
   (**(observed)**: §170's groups `squa` and `srwt`).
8. When `<name>.avg.area.mgh` is readable (`Gdiag_no` >= 0 with verbose diagnostics first prints
   `Trying to read average area <file>`), it is read as a volume and copied as the vertices'
   `group_avg_area`, `group_avg_vtxarea_loaded` 1 (a volume that cannot be read prints `ERROR:
   reading in average area <file>` and returns nothing); otherwise `group_avg_vtxarea_loaded` 0
   (then `Average area loaded <flag>` with the same diagnostics).

## 87. The neighbour lists from the faces

By default (the environment variable `mrisCompleteTopology_new` unset; read at the first call):
for each vertex in order, its 1-hop count is cleared (§5's message rules hold for each change),
then for each face in its face list in order, with `p` the vertex's place in that face, the face's
vertex at place `p - 1` (2 for `p` 0) and then the one at place `p + 1` (0 for `p` 2) are appended
to the vertex's list when not in it yet. The list is exactly that long; the count in use is all of
it; the vertex's largest and current sizes are 1. With Gdiag's show and verbose bits, `finding
surface neighbors...` (no newline) on standard output first (in a read this is §86's step 4: before the Talairach transform is looked for). Then for each face in order and each
of its places, the face must be in that vertex's face list, else the fatal error
`mrisFindNeighbors: <surface name>: face[<f>].v[<k>] = <v>, but face <f> not in vertex <v> face
list` (code -4). `avg_nbrs` is the float division of the sum of the counts in use over the unripped
vertices by their number (the default NaN without one).

With `mrisCompleteTopology_new` set: each face in order is attached to its three vertices: the
face and vertex numbers must lie in the surface (failed assertions
`<BUILD_ROOT>/utils/mrisurf_topology.cpp:2106 (0 <= fno) && (fno < mris->nfaces)`, `:2107` to
`:2109` `(0 <= vno0) && (vno0 < mris->nvertices)` with `vno1`, `vno2`); the three vertices must
differ (`:1873 vno0 != vno1 && vno0 != vno2 && vno1 != vno2`) and none of its three edges may
already belong to two faces of the first vertex's or second vertex's face list (`:2111
mrisCanAttachFaceToVertices(mris, vno0, vno1, vno2)`: every closed surface fails here); each
missing edge (the pairs 0-1, 1-2, 2-0) is added: each vertex gets the other at the end of its list
(sizes 1, count in use all of it; `adding edge <a> <--> <b>` on standard output with Gdiag's show
and verbose bits; a count above the largest so far, 20 at first, becomes the largest with the
debug message `vertex <v> has <n> immediate neighbours`). `avg_nbrs` as above, at least one vertex
counted.

## 88. Neighbourhood sizes and the 2- and 3-hop neighbours

A vertex keeps its neighbours **sorted by hops**: the first `vnum` 1 hop away, up to `v2num` 2 hops,
up to `v3num` 3 hops; its **largest size** (`nsizeMax`) says which of those counts are known, its
**current size** (`nsizeCur`) which are in use (`vtotal` the count of that size, 0 for size 0).

**Setting the current size** of a vertex to `n`: `n` above its largest is a failed assertion
(`<BUILD_ROOT>/utils/mrisurf_topology.cpp:821 nsize <= vt->nsizeMax`); `n` outside 0-3 fails `:828
false`.

**Resetting the surface's size** to `n`: for every unripped vertex, the current size `n` (1, 2 or
3); for any other `n`, the vertex's largest (which must be above 0, `:971 vt->nsizeMax > 0`, and the
same for every vertex, `:974 new_mris_nsize == vt->nsizeMax`; the surface's size becomes that
largest when `n` is negative). The surface's size becomes `n`; `avg_nbrs` as in §87. `MRISresetNeighborhoodSize` returns 0.

**Finding a vertex's neighbours within `h` hops** (into a list of a given capacity, 1,024 here),
by default (the environment variables `MRISfindNeighborsAtVertex_new` and `_old`, read at the first
call, choose; neither set: the new search):

- The vertex must not be ripped (`:1246 !v->ripflag`), `h` at most 50 (`:1250 nlinks <=
  MRIS_MAX_NEIGHBORHOOD_LINKS`), and its largest size above 0 (`:1271 vt->nsizeMax > 0`).
- The rings it knows (1 hop, and 2 and 3 up to its largest size) are taken from its list in order,
  up to `h`: each unripped vertex listed and marked found (the centre is marked found first). A
  ripped vertex there makes that ring the last known one (it is searched again below); FS-357:
  FreeSurfer then searches the next ring from list entries it did not fill (memory contents; now and then a crash); in both modes the ring ends
  where it was filled. The vertex's own count of that ring stays the old one in FreeSurfer; larmorx keeps the ring's true count (noted FS-357). **A capacity below the count of the known rings** with `h` beyond them reads the list past its end likewise: no caller
  does it (outside the behaviour).
- `h` must be at least 1 (`:1310 ringLinks >= 2`). Each further ring, up to `h`: for each vertex of
  the previous ring in list order, its 1-hop neighbours in their list order that are unripped and
  not yet found are found, in that order.
- Entries past the capacity are counted, not written. Found more than the capacity:
  `MRISfindNeighborsAtVertex: vno:<v> has <n> neighbours, but listCapacity is <capacity>` on
  standard output, the search done again showing each vertex found (`  vnoCandidate:<v> known to
  be in ring:<ring - 1>` for the known rings, `  vnoCandidate:<v> is neighbour of vno:<w> in
  ring:<index of w in the list>` for the others), the vertex-vertex check (below, always), then
  `:1409 false`. The vertices found past the capacity stay marked found for later searches in the
  same program (the set of found vertices is kept from call to call and cleared only for the
  listed vertices and the centre; it is cleared whole when it grows to a larger surface).
- The rings found are kept in the vertex when it knew fewer than `min(3, h)`: its list grows to the
  vertices within `min(3, h)` hops (its entries past the known rings replaced; its distances grown
  to that length when it has distances), `vnum` (when 1-hop was searched again), `v2num`, `v3num`,
  its largest size `min(3, h)`, its count in use that of its current size.
- With `h` below 4, each of the vertex's first neighbours (as many as were found) must be a vertex
  of the surface (else `<BUILD_ROOT>/utils/mrisurf_topology.cpp:1133 Bad
  mris->vertices_topology[<v>].v[<i>]` and `:1134 false`).

The old search (`MRISfindNeighborsAtVertex_old` set): 0 for a ripped vertex; at its first call
`<BUILD_ROOT>/utils/mrisurf_topology.cpp:1426 checking marks initially clear` on standard output;
every vertex's mark must be 0 at each call (`:1429 mris->vertices[n].marked == 0`); the vertex's
neighbours in use are listed and marked with their hops (by their place in its list), the vertex
marked -1. Within the surface's size: the count at `h` hops (`h` must not exceed the vertex's
current size, `:1440 nlinks <= vt->nsizeCur`; `h` 3 sets the vertex's count in use to `v3num` and
answers 0, leaving the marks; below 1: the fatal error `MRISfindNeighborsAtVertex: nlinks=<h>
invalid`, code -4). Beyond it: rings added from the listed vertices (all of them again for each
ring, in order, ripped ones skipped) by their 1-hop neighbours not yet marked. The answer's hops
are the marks, then cleared. It keeps nothing in the vertex. FS-358 past 1,024 entries. Both set:
both searches run (the new one into its own lists of 1,024), `<BUILD_ROOT>/utils/mrisurf_topology.cpp:1143Testing
MRISfindNeighborsAtVertex` once, then on any difference ` result_old:<a> != result_new:<b>` or
` vlist[<i>] old:<a> != new:<b>  or  hops[<i>] old:<c> != new:<d>` lines, `<BUILD_ROOT>/utils/mrisurf_topology.cpp:1105
laterTime:<calls> interestingLaterTime:0` and `:1162 false`; the old search's answer.

**The surface's size and distances to `n` hops** (`MRISsetNeighborhoodSizeAndDist(mris, n)`;
`MRISsetNeighborhoodSize` without forcing the distances): `n` must be 1, 2 or 3
(`<BUILD_ROOT>/utils/mrisurf_metricProperties.cpp:4276 1 <= nsize && nsize < 4`). Up to the
surface's largest size: the size reset to `n`. Beyond it: each vertex's neighbours within `n` hops
found and kept (above, capacity 1,024; vertices in order), the size reset to `n`, the surface's
largest size `n`. When the distances are known to fewer than `n` hops, the distances are computed
at the surface's size (§20; the original ones too when they are kept). Then: without distances
(`dist_alloced_flags` bit 1 clear) the distances' size must be 0 (`:4260 mris->dist_nsize ==
0`): **a surface without any edge fails here** (no vertex had distances to compute, yet the size
became `n`); with them at least `n` (`:4261`); `:4308 mris->nsize == nsize`, `:4345`, `:4346`
check the same.

**The vertex-vertex check** (`mrisCheckVertexVertexTopologyWkr`; run always only by the overflow
above): `FREESURFER_always_check_vv` (read at the first call; `<BUILD_ROOT>/utils/mrisurf_topology.cpp:52
FREESURFER_always_check_vv set`) makes it run always; otherwise only when its place's check is due
(§1's logic-problem thinning). Each problem is the logic problem `Bad vertex or face found` (at
the check's line; fixed, which fails `:38 false`, when `FREESURFER_crash_on_bad_topology` is set),
and its line is printed on standard output only when the problem was reported: `mris->nsize:<a> >
mris->max_nsize:<b>` (line 62); per vertex `dist or dist_orig non-null when !mris->dist_alloced`
(91); for unripped vertices `[vno1:<v>].nsizeCur:<c> != mris->nsize:<n> vSize:<s> vnum:<k>
vtotal:<t>` (103), `[vno1:<v>].nsizeCur:<c> exceeds nsizeMax:<m>` (111), `[vno1:<v>].vtotal:<t>
differs from expected:<e> for nsize:<c>, ripflag:0` (123), and per neighbour `[vno1:<v>].v[<i>] is
bad vno2:<w>` (133), `[vno1:<v>].v[<i>] not found in [vno2:<w>].v[*]` (142), `[vno1:<v>].v[<i>]:<w>
same as [vno1:<v>].v[<j>]:<w>` (151). With `FREESURFER_checkDist` (`... :163 checking dist[]
contents`) the distances are checked (§20).

## 89. The icosahedron file (`ICOread(fname)`, `ICOreadOverAlloc(fname, nVFMultiplier, scale)`)

**The file** (text; lines read 149 bytes at a time with comments and blank lines passed over, §59's
line reader): a line whose first integer is the vertex count; vertex lines of 4 numbers
(`number x y z`: the vertex number, from 1, a float truncated toward zero) or 6 (`x y z nx ny nz`:
the vertices in order), until a line of another number count or as many lines as vertices; a line
whose first integer is the face count (at the end of the file the last line read gives it: the line
reader's buffer); face lines of 4 integers (`number a b c`) or 3 (`a b c`: the faces in order), until
a line of another count or as many lines as faces. Unread vertices and faces stay 0. A file that
cannot be opened: `read_icosahedron: could not open <name>` (-1), then `ICOreadOverAlloc(<name>):
could not open file` (-1), nothing returned. A negative count is the fatal error `read_ico: could
not allocate vertex list` (code -2, `errno` ENOMEM: `Cannot allocate memory` printed first; the
face count gives the same text). FS-362 (a count that cannot be read, a vertex or face number outside
the count, a face vertex outside the vertices): refused by default (`read_icosahedron(<name>):
<what>`, -5), then `ICOreadOverAlloc`'s message.

**The surface**: each face's second and third vertices are swapped; a surface with room for
`nVFMultiplier` times the counts (§30), the vertices' coordinates `scale ⊗ x` (f) each; each face's
vertices from 0. Each vertex's 1-hop list: for each face in order, at each of its places in order,
the face's other two vertices in place order, each appended when not yet listed (FS-361: the list
FreeSurfer allocates holds as many entries as the vertex has faces, so an open surface writes past
it; larmorx's list holds them all). Each vertex's face list in face order with its places; sizes 1,
count in use the 1-hop count. Then the metric properties (§38), `radius` (§90), the surface's kind
3 (`MRIS_ICO_SURFACE`). A vertex of more than 255 faces: FS-361 (refused by default, `ICOread:
vertex <v> is in more than 255 faces`). (§5's messages hold for the counts.)

## 90. The mean radius, scanner and tkregister coordinates

**The mean radius** (`MRISaverageRadius`): the bounding box of every vertex's current coordinates
(ripped ones too), in double, from 10000 (low) and -10000 (high), a coordinate replacing the high
end when it is greater and the low end when it is smaller (NaNs never replace); the centre
`(lo ⊕ hi) ⊗ 0.5` (d) per axis; then the sum, in vertex order, of `sqrt((dx⊗dx ⊕ dy⊗dy) ⊕ dz⊗dz)` (d,
`dx = x ⊖ cx` with the coordinate converted to double first), divided by the vertex count (0 / 0,
the default NaN, without vertices). Where two NaNs meet, the left operand's is kept as written.

**Scanner to tkregister coordinates** (`MRISscanner2Tkr`): nothing when `useRealRAS` is 0;
otherwise every vertex's current coordinates multiplied (§16's matrix multiplication) by
`T × S⁻¹`, `S` the volume geometry's voxel-to-scanner matrix and `T` its tkregister matrix
(`specs/freesurfer-mri.md` §3 and §9, with its shape message once per extent that is not positive; FreeSurfer's float 4 × 4
product and inverse, `specs/freesurfer-maths.md` §2.5 and §8.8; an inverse that
cannot be made leaves no matrix and the product ends the program with `MatrixMultiply`'s messages for an absent second
factor, exit status 252: a block without its `voxelsize` line, or without a direction **(observed)**); `useRealRAS` becomes 0.
**Tkregister to scanner** (`MRIStkr2Scanner`): nothing when `useRealRAS` is set; otherwise
`S × T⁻¹`, then `useRealRAS` 1.

## 91. Validation plan, part 13

The probe's `srd` command: each case in an empty work folder with `d`; Gdiag's two bits; each of
`mrisCompleteTopology_new`, `MRISfindNeighborsAtVertex_new`, `MRISfindNeighborsAtVertex_old`,
`FS_SKIP_TAGS`, `FS_GII=.gii`, `FREESURFER_always_check_vv` and `FS_FASTER_MP` set one case in 14
(the licence check's side door always); one or two input files named `<folder><hemisphere
letters>s<k><extension>` (the work folder or `d/`; `lh.`, `rh.`, `Lh.`, `R`, `b`, `B`, `x` or
nothing): mostly a mesh (a tetrahedron, an octahedron, an icosahedron now and then without a face, a
cube, a fan closed or open, a strip, two tetrahedra sharing a vertex, random faces of 1 to 8
vertices; scaled and moved, a coordinate replaced now and then by a special one, renumbered and
turned now and then) written in one format: the binary triangle file (with random tags, or a
real-RAS tag and a valid geometry, now and then), a quadrangle file of `a b c c` quadrangles (each
magic number and the old format), ASCII (`.asc`, a vertex ripped one in 40), movie.byu, STL (text or
binary), VTK, the icosahedron format (`.tri`, `.ico`, `.TRI`; 4- or 6-number vertex lines in order
or reversed, 3- or 4-number face lines, a face line short, a count off, a bad number now and then);
one in five another reader's random file (§65, §72, §78's generators); one in 300 a tree of 1,321
vertices whose centre has 1,320 within 3 hops; one in 40 the same file read by a name of 300 or more
(seed 1: 300; others now and then 1,040) bytes (`./` repeated); one or two reads (`MRISread` with or
without the conversion, `MRISfastRead`) of those names or, one in 30, of a name without a file (`.asc`,
`.tri`, `.stl`, `.geo`, `.vtk`, a volume name, `.MGH`). Each surface read is printed in full
(counts, kind, room, hemisphere, name, `useRealRAS`, `orig_xyzspace`, patch, status, sizes, the
distances' sizes and flags, `avg_nbrs`, `radius`, the group-average flag, the transform's presence
(with a transform, from relay 17, §93: its type, count, first transform's type, source and
destination geometries and matrix, and the two Talairach matrices), the volume geometry, box, centre, area totals; per vertex its coordinates, normal, area, original
area, curvature, temporary set, border, rip flag, mark, face list with places, the four counts and
two sizes, the neighbour list and both distance lists to its size in use; per face its vertices, rip
flag, area, angles and cached normal). Observed (relay 16): see the probe README.

## 92. The Talairach transform of a surface read

When the transform reader gives nothing, `mrisReadTransform: could not read xform file '<the
transform's name>'` is an error (`ERROR_NOFILE`; with `errno` set, its text first, as every error)
and the read goes on without a transform. A transform whose type is not RAS to RAS (an `.xfm` is
always RAS to RAS) ends the program: `the transform is not RAS-TO-RAS.  not supported.` (code -4).
Otherwise the surface keeps it and, with `D` = Gdiag's show and verbose bits both set, its first
transform's source and destination are completed:

- **Source not valid:** with the surface's own volume geometry valid, the source's centre
  (`c_r`, `c_a`, `c_s`) becomes the surface's (`D`: `INFO: found the orig volume info on <the
  geometry's file name> in the surface data.` on standard error); without it, when
  `P/../mri/orig` is a regular file (not a folder: the usual COR folder is not read) whose header
  can be read, the source and the surface's geometry both become that volume's (width, height,
  depth, voxel sizes, axes, centre, file name, valid; `D`: `INFO: found the orig volume (mri/orig)
  to get c_(ras) information for src` and `INFO: added info to the surface.`); else the source's
  centre is 0, 0, 0 (`D`: four lines `INFO: cannot find mri/orig volume to get c_(ras)
  information.`, `INFO: transform src volume information cannot be found. assume c_(ras) = 0`,
  `INFO: destination surface points may be shifted in the volume.`, `INFO: you should put the src
  info in the transform.`). Nothing else of the source changes (it stays not valid).
- **Source valid** and the surface's geometry valid: when one of the three centre coordinates
  differs by 1e-5 or more (the `float` difference, compared as a double: `fabs(d) < FLT_EPSILON`
  false, `FLT_EPSILON` the C library's 2^-23 here; a NaN difference counts as differing), two lines
  on standard error: `WARNING: the source volume info is not consistent between the info
  contained` and `WARNING: in the surface data (<s_r>,<s_a>,<s_s>) and that of the transform
  (<t_r>,<t_a>,<t_s>).` (each `%f`, the surface's first). Nothing changes.
- **Destination not valid** (`D`: `INFO: transform dst volume information cannot be found.`,
  `INFO: if the target is MNI average_305, then you can do 'setenv USE_AVERAGE305 true'`, `INFO:
  otherwise c_(ras) is set to 0. destination surface points may be shifted.`): with the
  environment variable `USE_AVERAGE305` set (to anything), its centre becomes (-0.0950, -16.5100,
  9.7500), each the `float` nearest the decimal's `double` (it stays not valid). (With that variable
  the transform reader itself has already given a destination average_305's whole geometry: see
  its spec.)

Then the surface's Talairach matrix is §64's `getSRASToTalSRAS` of the first transform (nothing
when it cannot be made), its inverse that matrix's inverse by fs.core's `MatrixInverse` (nothing
for a singular matrix or one with a non-finite element, with that function's messages), and the
surface records that it owns the transform (`free_transform` 1). The read's other steps (§86) do
not use the transform.

## 93. Validation plan, part 14

The probe's `srd` command (§91) from relay 17: each work folder also holds `mri/transforms`; one
case in three gives the subject a `talairach.xfm` (and then two of three surfaces are put in `d/`,
whose transform it is): one in 25 random bytes, otherwise MINC's text with its first line right (4
in 6) or not, 0 to 3 comment lines (FreeSurfer's `%Generated by ... src <a> dst <b>`, minctracc's
command line, MINC's GUI lines, `% avi2talxfm`, a blank line, `%`) naming volumes that do not
exist (a name containing `average_305` gives that brain's geometry), the `Transform_Type` lines or
not, and three rows of four numbers (one in 12 two rows; one in 20 a singular matrix; one number in
60 a word). The probe never sets `USE_AVERAGE305` (the transform reader of fs.volume reads it from
the process's environment) and never writes `mri/orig` as a file. Hand cases (the probe README): the
surfaces with a valid geometry of seed 7, each with eight transforms (a source of average_305, a
destination of it, both, neither, singular, NaN and infinite numbers, a wrong first line, two rows)
and Gdiag's bits off and on. Observed (relay 17): see the probe README.

## 94. Metric properties, part b, first group (queue item 3.1-50; relay 17)

Arithmetic in `float` unless said; "compiled as" gives the operand order where a NaN's payload
depends on it (the first operand's NaN wins in SSE; the reference outputs decide).

- **Distances.** Every Euclidean distance of this group between two positions `a` and `b` is
  `sqrt(dz² + (dx² + dy²))` with `d = a - b` component-wise (`a` the neighbour, the vertex, or the
  face's second common vertex as named below).
- **Common vertices of two faces** (`VERTICES_commonInFaces_find(fi, fj, v)`): the vertices of `fi`
  in its order that `fj` also has, as `float`s in a 3-vector initialised to -1; returns their number
  (0 to 3). **Common edge length** (`FACES_commonEdgeLength_find(mris, fi, fj)`): with exactly two
  common vertices `O` and `I` (the vertex numbers read back through the `float`s), the distance
  from `I` to `O`; any other count ends the program: `FACES_commonEdgeLength_find: No common edge
  found! <commonVertices> = <n>` and a newline, exit code -4 (status 252).
- **Tangent planes** (`mrisComputeTangentPlanes`): for every vertex (ripped ones too), with `n` its
  normal: `e1 = n x (ny, nz, nx)`, the cross product's x as `(b.z a.y) - (a.z b.y)` (`a = n`), y and
  z as written (`a.z b.x - a.x b.z`, `a.x b.y - a.y b.x`); when `sqrt(((0 + x²) + y²) + z²)` of `e1`
  is below 0.001, `e1 = n x (ny, -nz, nx)` instead. With verbose diagnostics and `|(x² + y²) + z²|`
  of `e1` below 1e-15 (as a `double`), `vertex <vno>: degenerate tangent plane` on standard error.
  `e2 = n x e1` with x as `(e1.z n.y) - (e1.y n.z)`, y and z as written. Each normalised: `len =
  sqrt((y² + x²) + z²)`; `s = 1` when `|len| < 2^-23`, else `1 / len`; then `(x s, y s, s z)`.
  Stored in `e1x..e1z`, `e2x..e2z`. Returns 0. **`MRISstoreTangentPlanes(mris, which)`**: each
  unripped vertex's `e1`, `e2` copied into `pe1`, `pe2` (`which` unused); returns 0.
- **Plane fit** (`mrisComputeOptimalPlane(mris, vertices, n, &nx, &ny, &nz, &cx, &cy, &cz)`): the
  unripped listed vertices' positions summed in `double`; fewer than 4 of them: the error
  `mrisComputeOptimalPlane: must specify at least 4 non-ripped verices` (`ERROR_BADPARM`, the
  outputs untouched) and -4. Otherwise a 3 x 3 `float` scatter matrix, each element accumulated as
  `(float)((double)element + product)`, the products `(x - xc)²`, `(y - yc)²`, `(z - zc)²` on the
  diagonal and `(x - xc)(y - yc)` into (2,1) and (1,2), `(x - xc)(z - zc)` into (3,1) and (1,3),
  `(y - yc)(z - zc)` into (3,2) and (2,3), in that order per vertex (`double` products of the `float`
  position minus the `double` centre); fs.core's `MatrixEigenSystem` of it; the third eigenvector
  column made unit length in `double` (`a / sqrt(a² + b² + c²)` ...) is the normal, the centre
  returned. **FS-363**: the original fits the plane about (0, 0, 0) with every listed vertex
  (ripped too) and returns the centre (0, 0, 0); by default the centre is the unripped vertices'
  mean (each sum divided by their number), the scatter taken over them only. Returns 0.
- **Face centroids** (`mrisCalculateFaceCentroid`, `mrisCalculateCanonicalFaceCentroid`; a third,
  original positions, unused): with the face's vertices `v0`, `v1`, `v2` in the positions named,
  `m = (p1 + p2) / 2`, then `(m + p0) / 2` per coordinate.
- **Face-area statistics** (`MRIScomputeFaceAreaStats(mris, &sigma, &min, &max)`): the metric
  properties first (§38); `s = orig_area / total_area` in `float` widened (1 for a patch); over the
  unripped faces `area = (double)face.area * s`: the mean (the `double` sum over the `double` count:
  0/0 a NaN for none), `sigma = sqrt(sum of squares / count - mean²)` (glibc's `sqrt`: a negative
  argument sets `errno` to `EDOM`), the smallest from 1000, the largest from -1 (a NaN area changes
  neither). `MRISread` leaves `orig_area` 0, so a surface just read has every scaled area 0.
- **Vertex-spacing statistics** (`MRIScomputeVertexSpacingStats(mris, &sigma, &min, &max, &vno,
  &vno2, which)`): the metric properties first; when not a patch, `orig_area / total_area` below 0
  sets `errno` to `EDOM` (its square root is computed and discarded); over each unripped vertex's
  1-hop neighbours (`vnum`, ripped neighbours included) the distance from the neighbour to the
  vertex in the positions `which` names: original (0), current (4), white (9), pial (7), target
  (10); any other value ends the program at the first neighbour: `MRIScomputeVertexSpacingStats:
  unsupported vertex set <which>` (`ERROR_BADPARM`, status 252). The `float` distance widened;
  mean, sigma, smallest (from 1000) as above; the largest from -1, each new largest recording the
  vertex and its neighbour (`vno`, `vno2`; written only when one exceeds -1). Returns the mean.
  **`MRIScomputeTotalVertexSpacingStats(...)`**: the same over every neighbour in use (`vtotal`),
  current positions.
- **Negative faces** (`MRIScountNegativeFaces`, `MRIScountNegativeTriangles`): the unripped faces
  whose area is below 0.
- **Tessellation statistics** (`MRISprintTessellationStats(mris, fp)`): the vertex-spacing
  statistics (current) then `vertex spacing <mean> +- <sigma> (<min>--><max>) (max @ vno <vno> -->
  <vno2>)`, the face-area statistics then `face area <mean> +- <sigma> (<min>--><max>)`, each
  number `%2.2f`, into `fp`; when the largest face area exceeds 20, for each 1-hop neighbour of
  vertex `vno` farther than 20 (the `float` distance from the neighbour), on standard output a tab
  and `<vno> --> <neighbour> = <d> mm` (`%2.1f`).
- **Closest vertices**: over the unripped vertices in order, the `float` distance from the vertex
  to the point; the first strictly below the best so far (from 10000). `MRISfindClosestVertex(mris,
  x, y, z, &dmin, which)`: current (4) or canonical (3) positions, any other value ends the
  program at the first unripped vertex (`MRISfindClosestVertex: unsupported vertex set <which>`,
  `ERROR_UNSUPPORTED`); returns the vertex (-1 for none) and gives the distance (10000 for none).
  `MRISfindClosestOriginalVertex`, `...CanonicalVertex`, `...WhiteVertex(mris, x, y, z)`: the
  vertex only.
- **Curvature edits**, each over the unripped vertices: `MRISsetCurvature(val)`; `MRIStrinarize
  Curvature(t)`: below `-t` -1, above `t` 1, else (NaN too) 0; `MRISscaleCurvature(scale)`: the
  mean `m` (`double` sum / count) then `(curv - m) * scale + m` in `double` stored as `float`;
  `MRISbinarizeCurvature(t, low, high, use_abs)`: the value (absolute with `use_abs`) below `t`
  gives `low`, else `-high` for a negative curvature and `high` otherwise; `MRISthresholdCurvature
  (t, use_abs)`: below `t` becomes 0; `MRISnormalizeField(distance_field, which_norm)`: nothing for
  -1; for a distance field or `which_norm` 2 the largest unripped curvature above 0 (from 0), and
  unless its magnitude is below 2^-23, `normalizing max <max> to be in [0 1]` (`%2.1f`) on standard
  output and each curvature divided by it; otherwise `MRISnormalizeCurvature(which_norm)` (the
  curvature normalisation of an earlier part of this spec).
- **`MRIShistoThresholdCurvature(mris, pct)`**: the unripped curvatures' range as `double`s (from
  1000 down and -1000 up); 1,000 bins; `scale = 999 / (max - min)`; bin size `1 / scale` (`float`);
  each unripped curvature counted at `nint(scale * (curv - min))` (fs.core's `nint`, FS-12 for a
  NaN); bin `b`'s value `b / scale + min` (`float`); `nint(scale * (0 - min))` also computed (its
  FS-12 notice only); the counts normalised to sum 1 (fs.core's `HISTOmakePDF`, only when their sum
  is above 0); with `DIAG_WRITE` and verbose diagnostics `curv.plt` (fs.core's `HISTOplot`) in the
  working folder; `z` the highest peak (fs.core's `HISTOfindHighestPeakInRegion` over every bin).
  `T` = the counts from `z` to the last bin summed in `double`; `pct` is a `float` (widened for the product: 0.712 is
  0.71200001...; it decides where a running sum meets the share exactly); then from `z` up to the last but one
  bin, the first bin at which the running sum exceeds `pct * T` gives the upper limit (its bin value); **where none does,
  the last bin** (999: nothing is cut above). Likewise downwards: `T` = the counts from `z` down to bin 1, then the first
  bin from `z` down to bin 1 at which the running sum exceeds `pct * T`, or bin 0 when none does
  (bin 0's count never added), gives the lower limit. Each unripped curvature above the upper limit or below the lower one
  becomes it (`float`), counted once per side; `min_curv`, `max_curv` the resulting range (from
  10000 and -10000); with any changed, `<n> vertices thresholded to be in [<low> <high>]` (`%2.2f`)
  on standard error. **FS-364**: all unripped curvatures equal, or one not finite, gives a bin
  outside 0..999: the original crashes (segmentation fault); by default the sample is not counted
  (noted). **FS-365**: no count above 0 (no unripped vertex, or by default every sample refused):
  no peak; nothing is clipped (the range as measured).

## 95. Validation plan, part 15

The probe's `mpb` command (`validation/probes/fs-surfio/`): an empty work folder with `d`; Gdiag's
show, verbose and write bits each one in two; `FS_FASTER_MP` one in six; a binary triangle file
of `srd`'s meshes (one in five scaled by 12) read by `MRISread` as `d/lh.s0`; half the cases set
the surface's original area (a multiple of 4 up to 16,000 or any special value); per vertex an
override mask (ripped one in 8; original, white, pial, target and canonical positions each one in
3; curvature one in 2; normal one in 6; the values small multiples of 1/4 or, in heavy cases, any
float or NaN with payloads); per face ripped one in 8 and its area one in 4; then 1 to 6
operations: the common vertices or edge of a face and (mostly) a face sharing an edge with it, the
tangent planes, storing them, the plane fit of 0 to 8 listed vertices, a centroid, the face-area,
vertex-spacing (each position set and an unsupported one) and total statistics, the negative-face
counts, the tessellation statistics, the closest vertices (current, canonical, unsupported; and the
three others), and every curvature edit; each prints its result and, for the edits and the planes,
every vertex's curvature, `e1`, `e2`, `pe1`, `pe2` and the surface's curvature range. Observed
(relay 17): the probe README.

## 96. Metric properties, part b, second group (queue item 3.1-50; relay 18)

Arithmetic in `float` unless said; "compiled as" gives the operand order where a NaN's payload
depends on it (the first operand's NaN wins in SSE). `FZERO(x)` is `|x| < 2^-23` (for a `double`
too), `DZERO(x)` is `|x| < 1e-15`; a NaN is never zero by either.

- **Projection onto a triangle's plane** (`project_point_to_plane(point, V0, V1, V2, proj, pe1,
  pe2)`, all `double`): `e1 = V1 - V0`, `len = sqrt((x² + y²) + z²)`, `e1 = e1 / len` (a division
  per component); `DZERO(len)`: `point = V0 + V1`, `proj = (point + V2) / 3`, returns -1 (the
  basis outputs untouched). `e2 = V2 - V0`, made unit the same way; `DZERO`: the same with -2.
  `d = e1 . e2` (`(x x + y y) + z z`), `tmp = (e1.x d, e1.y d, d e1.z)`, `e2 = e2 - tmp`, its
  length; `DZERO`: -1 as above; else `e2 = e2 / len`. The basis is copied into `pe1`, `pe2` when
  given. `point = point - V0` (in place); `d1 = e1 . point` (as written), `d2` compiled as `(p.y
  e2.y + p.x e2.x) + p.z e2.z`; `proj = (e2 d2 + e1 d1) + V0` per component (`e1 d1` as `e1.k d1`,
  `e2 d2` as `e2.k d2`). Returns 0.
- **Barycentric coordinates** (`face_barycentric_coords(V0, V1, V2, cx, cy, cz, &l1, &l2, &l3)`,
  `double`): the projection of `(cx, cy, cz)`; a negative answer: a third each (`1.0 / 3`) and -3.
  With `proj` and the basis: `x = proj . e1`, `y = proj . e2` (as written); the corners' coordinates
  compiled as `x1 = e1.z V0.z + (e1.y V0.y + e1.x V0.x)`, `x2 = (e1.x V1.x + e1.y V1.y) + e1.z V1.z`,
  `x3 = (e1.y V2.y + e1.x V2.x) + e1.z V2.z`, `y1 = (e2.y V0.y + e2.x V0.x) + e2.z V0.z`, `y2 = V1.z
  e2.z + (e2.x V1.x + V1.y e2.y)`, `y3 = (V2.x e2.x + V2.y e2.y) + V2.z e2.z`; `det = (x1 - x3)(y2 -
  y3) - (y1 - y3)(x2 - x3)`; `DZERO(det)`: -2 with the coordinates of **FS-366** (the original gives
  0, 0, 0; the default a third each, noted). `l1 = ((x3 - x2)(y - y3) + (y2 - y3)(x - x3)) / det`,
  `l2 = ((y3 - y1)(x - x3) + (x1 - x3)(y - y3)) / det`, `l3 = (1 - l1) - l2`. Returns 1 when all
  three are strictly between 0 and 1; else, with `d = min(l, 1 - l)` (`l < 1 - l ? l : 1 - l`)
  narrowed to `float` for each, -1 when one `d` is below 0 and not `FZERO`, else 0. The coordinates
  are always written. The surface form `face_barycentric_coords(mris, fno, which, cx, cy, cz, ...)`
  takes the face's three corners in the coordinate set `which` (`MRISvertexCoord2XYZ_float`, its
  refusal of an unsupported set ending the program) widened to `double`.
- **Samples on a face.** `MRISsampleFaceCoords(mris, fno, x, y, z, which_coords, which_bary, &px,
  &py, &pz)`: the barycentric coordinates in the set `which_bary` (a third each when negative), the
  outputs set to 0, then per corner `p = (double)(coord) * l + (double)p` narrowed to `float`, for
  x, y and z of the set `which_coords`; returns the barycentric answer. `MRISsampleFace(mris, fno,
  which, x, y, z, val0, val1, val2)` (`double`): the barycentric coordinates in `which` whatever
  their answer (FS-366's applies), then `val = 0`, per corner `val + val_k l_k` (compiled as `val_k
  l_k`); each corner's coordinates of `which` are read once more (so an unsupported set ends the
  program). `MRISsampleFaceNormal(mris, fno, x, y, z, &px, &py, &pz)`: per corner the canonical
  distance `d`: each difference `(double)c - x` narrowed, `sqrt(dz² + (dx² + dy²))`; `dtotal` the
  sum (as `d + dtotal`) of those not below 0; outputs set to 0; per corner `w = 1 - (d + d) /
  dtotal` (`d` recomputed), skipped when below 0, else `px = nx w + px`, `py = ny w + py`, `pz = w nz
  + pz`; returns 0.
- **`MRISrmsTPHeight(mris)`** (`double`): 0 for status `MRIS_PLANE`. Otherwise the tangent planes
  are recomputed (§94), then over every unripped vertex with `vtotal > 0` and each of its first
  `vtotal` unripped neighbours: `x, y, z` the neighbour's current position minus the vertex's (in
  `float`, widened); `d = (x² + y²) + z²`, skipped when `FZERO(d)`; `dot = (x nx + y ny) + z nz`
  (the vertex's normal widened); the sum as `dot² / d + sum`; returns `sqrt(sum / count)` (a NaN,
  0/0, with no term).
- **Analytic distances.** For `which` `MRIS_SPHERE` (4) or `MRIS_PARAMETERIZED_SPHERE` (5): a
  circumference `c`, computed at the first unripped vertex where it is still `FZERO` (and kept from
  then on) as `(float)(sqrt(oz² + (ox² + oy²)) * 2 pi)` of that vertex's original position; the
  distance to a neighbour is `(float)((double)(angle c) / 2 pi)` with `angle` the `float` magnitude
  of fs.core's `Vector3Angle` of the two original positions (as 3-vectors) and the product in
  `float` as `angle c`. Any other `which`: the straight original-position distance `sqrt(zd² + (xd²
  + yd²))` (`d = v - vn`). **`MRIScomputeAnalyticDistanceError(mris, which, fp)`**: over the
  unripped vertices' first `vtotal` unripped neighbours (index `n`), `odist` as above; the sums (in
  `double`, each as `sum + term`) of `dist_orig[n] - odist` (its magnitude and itself; the
  difference in `float`), the same for `dist[n]`, and `odist` (its magnitude for a sphere); each
  mean over the count; `pct = mean_error / mean`, `pct_orig = mean_orig_error / mean`; prints `mean
  orig = %2.3f mm (%%%2.2f), final = %2.3f mm (%%%2.2f)` (mean orig error, `pct_orig 100`, mean
  error, `pct 100`) and `signed mean orig error = %2.3f, final mean error = %2.3f` on standard output;
  with `fp`, `FS_DISTURB_DISTANCES` read with `atof` (0 without it), the percent distance error (an
  earlier part of this spec; its assertions apply) and the line `%2.3f  %2.3f  %2.3f  %2.3f  %2.3f
  %2.3f  %2.3f` (two blanks between): `(valid 100) / nvertices` in `float`, the disturbance, `100
  pct_orig`, the mean orig error, `100 pct`, the mean error, the percent distance error. Returns
  `pct` (NaNs with no neighbour). **`MRISstoreAnalyticDistances(mris, which)`**: each unripped
  vertex's `dist_orig[n]` set to `odist` for its unripped neighbours; returns 0.
  **`MRISdisturbOriginalDistances(mris, max_pct)`**: each unripped vertex's first `vtotal`
  original distances `(float)((double)d * (r + 1))`, `r = randomNumber(-max_pct / 100, max_pct /
  100)` (fs.core's, one draw per distance, its seeding message on first use); returns 0.
- **`MRIScomputeHausdorffDistance(mris, mode)`** (`mode` unused; `double`): over each unripped
  vertex's first `vnum` unripped neighbours: when `vn.val v.val < 0` (in `float`), the zero's
  fraction from `v`: for `vn.val < 0` `1 - f(vn.val, v.val)`, else `f(v.val, vn.val)`, where `f(a,
  b) = (double)(-a / (b - a))` in `float`; the term `dist |v.val2| + (1 - dist) |vn.val2|` (the
  magnitudes in `float`, widened); when `v.val2 vn.val2 < 0`, the same with `val2` for the fraction
  and the term `|v.val| dist + |vn.val| (1 - dist)`; the mean of the terms (each added as `sum +
  term`), 0 without any.
- **Curvature ratio** (`MRISuseCurvatureRatio`): per unripped vertex `k1` the principal curvature
  of larger magnitude (`|k1| > |k2|`, else swapped); where `k2` is not `FZERO`, `curv = |k1 / k2|`
  and the extremes from 10000 (min) and -10000 (max) updated (`curv < min`, `curv > max`); then
  where `k2` is `FZERO`: `curv = 0` when `k1` is too, else the smallest ratio for `k1 < 0` and the
  largest otherwise. **Contrast** (`MRISuseCurvatureContrast`): `m` the smallest `k1` or `k2` of the
  unripped vertices (from 10000); per unripped vertex `k1 >= k2` (`k1 > k2`, else swapped), both less
  `m`, `curv = (k1 - k2) / (k1 + k2)`, extremes as above. Both set `min_curv`, `max_curv`.
- **Brute-force distance to a triangle** (`MinDistToTriangleBF(p1, p2, p3, ptest, pmin, dL)`,
  `double`): `dmin = 1e11`; `l1` from 0 while below 1 by `dL` (`l1 + dL`), within it `l2` the same;
  `l3 = 1 - (l2 + l1)`; skipped outside [0, 1]; `r = (p1 l1 + p2 l2) + p3 l3` for x and y, `l3 p3.z +
  (l1 p1.z + l2 p2.z)` for z; `d = sqrt(((pr.x² + 0) + pr.y²) + pr.z²)`, `pr = ptest - r`; a smaller
  `d` is kept with `pmin = r`; returns `dmin` (`pmin` untouched when nothing is below 1e11).
  **FS-367**: a step below 2^-52 (zero, negative) can loop for ever in the original; both modes
  refuse it (`MinDistToTriangleBF: step <dL> is too small` on standard error). `StuffVertexCoords`
  and `StuffFaceCoords` give a vertex's (a face corner's) current position widened.

## 97. Metric properties, part b, third group: normals, closest vertices, thickness, curvature bookkeeping

- **Face normals of a set** (`mrisOrigNormalFace`, `mrisWhiteNormalFace`, `mrisPialNormalFace`;
  `(mris, fno, n, norm)`): with corner `n` of the face, `n0` the corner before it (2 for 0) and
  `n1` the one after (0 for 2), in the set's positions: `v0 = P(n) - P(n0)`, `v1 = P(n1) - P(n)`,
  each made unit (`mrisNormalize`: `d = sqrt((x² + y²) + z²)`, divided when `d > 0`); `norm =
  (v0.y v1.z - v1.y v0.z, v0.z v1.x - v1.z v0.x, v0.x v1.y - v1.x v0.y)`, not normalised.
  **Vertex normals of a set** (`mrisComputeOrigNormal`, `...White...`, `...Pial...`; `(mris, vno,
  norm)`): `norm` set to 0, the face normals of the vertex's unripped faces (in its face order,
  with its corner index) added (`norm + face`); none: -4 (`ERROR_BADPARM`); else normalised with
  `d = sqrt(z² + (x² + y²))` (divided when `d > 0`) and 0.
- **`MRIScomputeNormal(mris, which, vno, &nx, &ny, &nz)`**: the same sum over unripped faces with
  the current set's face normal (`mrisNormalFace`, an earlier part of this spec) for `which` 4, and
  the set's above for 0 (original), 9 (white) and 7 (pial); any other `which` ends the program at
  the first unripped face: `MRIScomputeNormal: which = <which> not supported` (`ERROR_BADPARM`).
  None: -4, the outputs untouched; else normalised with `(x² + y²) + z²` and widened, 0.
- **`MRIScomputeSurfaceNormals(mris, which, navgs)`**: `MRISsaveVertexPositions(TMP_VERTICES)` and
  `MRISrestoreVertexPositions(which)` (an earlier part of this spec, with their refusals); each
  unripped vertex's normal of the set (`which` 9: `wn`, 7: `pn`, 0: `on`, any other: the current
  normal `n`) set to `MRIScomputeNormal`'s answer narrowed. **FS-369**: a vertex without an unripped
  face gets, in the original, the previous unripped vertex's answer (0 for the first); by default it
  keeps its normal (noted). Then `navgs` times: for each unripped vertex `t` = its normal, plus each
  unripped immediate neighbour's (`vnum`), each sum `(float)((double)t + (double)n)`; `len` the
  `float` `sqrt((x² + y²) + z²)` widened; unless `FZERO(len)` (a NaN divides), `t = (float)((double)t
  / len)`; kept in `tdx..tdz`; after all vertices each unripped vertex's normal set to it. At the end
  `MRISrestoreVertexPositions(which)` again: **FS-368** (rule D, kept by default): the surface is left
  at the set's positions, not the saved current ones; the correction (restoring the temporary set)
  is on request (a switch, noted). Returns 0.
- **Closest-vertex searches** (`MRISfindClosestOrigVertices(mris, nbhd)`,
  `MRISfindClosestPialVerticesCanonicalCoords(mris, nbhd)`, and both passes of the thickness): for a
  vertex `v`, the starting distance `sqrt(z² + (x² + y²))` of its own offset (named below), `v`
  marked 1 and listed; for `ns` from 1 to `nbhd`: for each listed vertex (in list order; the list
  grows during the ring and the ring walks the list as it was at its start) that is unripped and
  not marked below `ns - 1` (marked 0 counts as unmarked), each immediate neighbour (`vnum`) that is
  unripped and unmarked is listed and marked `ns`; then, with `d` its offset (below), skipped when
  `(d.x n.x + d.y n.y) + d.z n.z < 0` (`n` the vertex's normal) or when the neighbour's normal dotted
  with `n` is below 0; else `dist = sqrt((x² + y²) + z²)` of `d`; when `dist < min`, `min`, its ring
  and vertex are kept (with verbose diagnostics and the ring equal to `nbhd`: `<vno> --> <nb> =
  %2.3f` on standard output). At the end every listed unripped vertex's mark is set to 0. The
  orig search: offset from `v`'s original position to the neighbour's current one, current normals;
  the vertex's curvature set to the nearest vertex's number (as a `float`). The pial search: from
  `v`'s white position to the neighbour's pial one, white normals; curvature as above and `v`'s
  current position set to the nearest vertex's canonical one. Both then print `<count> vertices at
  <n> distance` for `n` from 0 to `nbhd` (the counts of the nearest rings). **FS-370**: the
  original keeps 100 counts and 100,000 listed vertices: a size of 100 or more, or more than 100,000
  listed, reads and writes outside them; both modes count and list all (noted).
- **Cortical thickness** (`MRISmeasureCorticalThickness(mris, nbhd, max_thick)`): pass 1 over all
  vertices (`<vno> of <nvertices> vertices processed` at every multiple of 25,000, 0 included):
  ripped: curvature 0; else the orig search with the vertex's own offset `x - origx` (and its
  Gdiag_no line `vno=%d A %3d %6d (%g,%g,%g) (%g,%g,%g) %g %g`: original position, current
  position, `dist`, the smallest so far); the distance above `max_thick` becomes it (counted as a
  white-to-gray truncation); stored in the curvature. Pass 2 (the same progress lines): unripped
  vertices only; the search from the neighbours' original positions to the vertex's current one
  (offset `x - vn.origx`, current normals; Gdiag_no line with `B` and the neighbour's original
  position); with verbose diagnostics and `|curv - dist| > 4`, `v %d, white->gray=%2.2f,
  gray->white=%2.2f`; truncated likewise (gray-to-white); curvature `(dist + curv) * 0.5`; Gdiag_no:
  `vno = %d, final measurment %g`. Then `thickness calculation complete, <w>:<g> truncations.` and
  the ring counts (both passes counted). Returns 0.
- **Curvature bookkeeping.** `mrisTrackTotalDistance(mris)` / `...New(mris)`: each unripped vertex's
  curvature `nc + curv` with `nc = (d.x nx + d.y ny) + d.z nz` of its step `d` (`dx..dz`; the new form
  `odx..odz`). `MRIStotalVariationDifference(mris)` (`double`): the sum of `(delta delta) area`,
  `delta = |k1 - k2|` in `float`, widened; after each term a sum that is not finite prints the
  error `curvature at vertex <vno> is not finite!` (fs.core's `ErrorPrintf`). `MRIStotalVariation`:
  the same with `delta = k1² + k2²` in `float`, the term `delta area`. `MRIScurvatureError(mris,
  Kd)`: the sum of `((k - Kd)²) area` for `k1` then `k2` of each unripped vertex, `double`.
  `MRISuseCurvatureDifference`: curvature `|k1 - k2|`; `...Max`: `k1` when `|k1| > |k2|`, else `k2`,
  and `kmin = %2.2f, kmax = %2.2f` on standard output; `...Min`: `k2` when `|k1| > |k2|`, else
  `k1`; `...Stretch`: the largest of 0 and `dist[n] s - dist_orig[n]` over the first `vtotal`
  neighbours (a surface without original distances crashes FreeSurfer, **(observed)**: its caller stores the metric properties first, §28), `s = sqrt(orig_area / total_area)` in `float` (glibc's `sqrtf`: `errno` `EDOM` for a
  negative ratio); all four keep the unripped extremes from 100000 (min) and -100000 (max) in
  `min_curv`, `max_curv`. `MRISuseNegCurvature`: 1 for an unripped vertex with a face of negative
  area, else 0; extremes 0 and 1.
- **Point in a spherical triangle** (`containsAnotherVertexOnSphere(mris, vno0, vno1, vno2, mode)`,
  `double` from the canonical positions): for each rotation of the triangle (`(0,1,2)`, `(1,2,0)`,
  `(2,0,1)`) as `(V0, V1, V2)`: `o = (float)(V1.c + V2.c) / 2`, `t = V2.c - V1.c` (in `float`),
  `n = o x t` (`F_CROSS`), `sign = (V0.c - o) . n`. The candidates: the immediate neighbours of
  `vno0` (other than `vno1`, `vno2`), of `vno1` (other than `vno0`, `vno2`) and of `vno2` (other than
  `vno0`, `vno1`), unmarked ones only, with `mode` only those whose `fixedval` is set; each marked
  as listed, all unmarked after. Returns 1 for the first candidate with `sign ((p - o) . n) >= 0`
  for all three edges, else 0. **FS-371**: the original keeps 1,000 candidates; more write past
  them; both modes list all (noted).

## 98. Validation plan, part 16

The probe's `mpc` command (`validation/probes/fs-surfio/`): an empty work folder with `d`; Gdiag's
bits; `FREESURFER_SEED` always (1 to 10^6) and `FS_DISTURB_DISTANCES` one in three (`3.5`, `-2`,
`1e1`, `abc`, `0x1p3`, `nan`, `12.75x`, `inf`); a binary triangle file of `srd`'s meshes read by
`MRISread`; the status set one in three (2, 4, 0, 5, 1); the original area one in two; per vertex
(after `MRISmakeDistOrig`) a mask: ripped one in 8; original, canonical, pial, white, current
positions, values, principal curvatures, normals, white normals, steps, old steps, area each one
in 2 to 5; mark (1 to 3) one in 12; `fixedval` one in 2; up to 8 original and current distances
(those past `vtotal` dropped); per face ripped one in 8 and its area one in 4; then 1 to 6
operations of this part (barycentric coordinates on a face, of any triangle with now and then two
equal or nearly equal corners, the projection; the samples; the RMS height; the analytic distances
for statuses 0, 2, 4, 5 with and without `fp`; storing and disturbing them; the zero-crossing
distance; ratio and contrast; the brute-force distance with steps 0.05 to 1, and one in ten a NaN,
infinity, 0, -0.25, 1e-20 or 2; the stuffed coordinates; the vertex normals of every set and an
unsupported one; the surface normals of sets 4, 9, 7, 0, 3 with 0 to 3 averages; the three searches
with sizes 0 to 4 (one in 40: 100, 101, -1) and `max_thick` up to 10; the curvature bookkeeping;
the spherical-triangle test on a face's corners or three random vertices, `mode` one in three);
each prints its result and the fields it changes (curvatures and extremes, normals of every set
with the positions, original distances, marks, `errno` after the curvature choices). A case in
which the original reads memory outside its arrays (FS-370, FS-371) or would loop (FS-367, ended by
the probe's alarm) is counted, not compared. Observed (relay 18): the probe README.

## 99. The discrete curvatures and the angle-weighted vertex normal (queue item 3.1-50; relay 19)

These are `mris_curvature`'s discrete curvatures (its `-discrete` option) and the topology fixer's
vertex normal. Every quantity is a `float` unless said; a `float` sum is accumulated in order, one
term at a time; "a NaN kept" means a NaN argument passes through the limiting unchanged. A
**cached face normal** is the one the triangle properties (§21) store for the face. The **arc
cosine of a `float`** (`acosf`) is glibc's with `reproduce` and the correctly rounded one by
default (§99.9); a NaN argument gives itself (quieted) in both.

**99.1 The face's place of a vertex** (`FACE_vertexIndex_find(face, vno)`): the **last** of the
face's three places (0 to 2) holding `vno`; -1 when none does. **The vertex off a shared edge**
(`FACE_vertexIndexAtMask_find(face, common)`), with `common` the three numbers §94's common-vertex
search gives for two faces (their common vertices in the first face's order, as `float`s, -1 for
the rest): the first of the face's vertex numbers that is not among them (compared as `float`s);
-1 when all are.

**99.2 The marks** (`MRISsetMarks(mris, m)`, `MRISclearMarks(mris)` = mark 0): every unripped
vertex's mark becomes `m` (stored as a 16-bit integer); ripped vertices keep theirs. Return 0.
`MRIScountAllMarked(mris)`: the number of vertices, ripped ones included, whose mark is above 0.
`MRISdilateMarked(mris, n)`: `n` times: every unripped vertex's `tx` becomes 0; then each unripped
vertex's `tx` becomes, as a `float`, the largest of its own mark and its 1-hop neighbours' marks
(ripped neighbours included); then each unripped vertex's mark becomes its `tx` (truncated). Return
0. (`tx` is left holding that value.)

**99.3 The faces in order around a vertex** (`MRIS_facesAtVertices_reorder(mris)`): when any
vertex, ripped ones included, has a mark above 0, the program ends with the failed assertion
`MRIScountAllMarked(apmris) == 0` (§3's assertion, its source line 3178 of
`utils/mrisurf_topology.cpp`). Otherwise a newline on standard error, then for every vertex
(ripped ones too) the progress bar (§47) with the message `Determining geometric order for vno
faces...` and the vertex's **walk**:
- A vertex without faces ends the program: on standard error two newlines, `FATAL ERROR
  encountered in function ''FACES_aroundVertex_reorder'.`, a newline, `Mesh structural error.
  Vertex <vno> has no faces.` and two newlines; exit status 1.
- The walk places the vertex's faces (its face list, places `0 .. num-1`) in a sequence: place 0
  first. Step `i` (from 0) takes the face last placed (the sequence's entry `i`) and looks at the
  places `(i + j) mod num` for `j = 0, 1, ...`: the first face that shares exactly two vertices
  with it (§94's common-vertex count; a face never shares exactly two with itself) and is not yet
  in the sequence is placed next; the walk ends when all are placed. A step that places nothing
  leaves the next step without a face: see FS-372.
- The program counts its walks; when `BEVIN_TESTING_dumpFacesAroundVertex` is set at the moment
  the count (before this walk) equals a limit (first 1; doubled each time it is used), the faces are
  dumped (below) — i.e. at the 2nd, 3rd, 5th, 9th, ... walk of the program while it is set.
- When not every face was placed: the dump, then the error message `FACES_aroundVertex_reorder:
  packed / faces mismatch; vertex = <vno>, faces = <num>, packed = <placed>` (§2's error report,
  code -4); the vertex is marked (1) and its lists are unchanged. Otherwise its face list becomes
  the faces in the walk's order and its face-place list (`n`) each face's place of the vertex
  (§99.1's search from the first place; 255 when absent).
- **The dump**, on standard output: `Dumping faces around vno:<vno>`, then per face of the vertex
  (list order) `  vi:<vno> is face:<fno> with vertices` (the vertex's number, as FreeSurfer
  prints it, not the face's place) and ` <v>` for each of its three vertices, then a newline.
Then the marks are dilated once (§99.2). Returns the last vertex's walk's result: 1, or -4 when it
failed.

**FS-372** (class a: out of bounds). In FreeSurfer, after a step that places nothing (a vertex on
the surface's border whose walk did not start at an end of its faces, two fans of faces meeting at
the vertex, a face sharing only one vertex with the rest), the next step starts from a sequence
entry that was never written and reads before the vertex's face list; what follows depends on
memory contents (garbage faces, writes past the sequence, a crash). larmorx stops the walk at that
step in both modes, so the vertex fails as above (dump, message, mark), and notes FS-372. Closed
surfaces (every vertex's faces one closed fan) are never affected.

**99.4 The curvature sign of two faces** (`FACES_Hcurvature_determineSign(mris, fo, fi)`): the
faces must share exactly two vertices, else the program ends: `FACES_Hcurvature_determineSign:
During call <c>, the passed faces do not share an edge` (code -4; `c` the number of this function's
earlier calls in the program that completed). With `O` and `I` the current positions of each face's
vertex off the shared edge (§99.1), `nO`, `nI` the faces' cached normals: `dN = |(O + nO) - (I +
nI)|` and `dA = |(O - nO) - (I - nI)|`, each component `(P + n) - (Q + m)` in `float` and the length
`sqrt(z² + (x² + y²))` in `float`; the result is +1 when `dN < dA`, else -1 (a NaN gives -1). The
completed-call count then increases. **FS-373** (class a): when every vertex of a face is on the
shared edge (a face that names one vertex twice), FreeSurfer uses the position of the vertex before
the surface's first (memory outside the vertices); larmorx ends the program in both modes with
`FACES_Hcurvature_determineSign: a face has no vertex off the shared edge (a vertex named twice)`
(code -4) and notes FS-373.

**99.5 The face angles at a vertex** (`VERTEX_faceAngles_determine(mris, vno, angles)`): with `a` =
the vertex's normal (`nx`, `ny`, `nz`) and `|a| = sqrt(az² + (ax² + ay²))`, for each face of the
vertex (list order), `f` its cached normal, `|f| = sqrt((fx² + fy²) + fz²)`: `errno` set to 0;
`r = ((fy ay + fx ax) + fz az) / (|f| |a|)`; `r` above 1 taken as 1, below -1 as -1 (a NaN kept);
the angle `acosf(r)` stored at the face's place. (FreeSurfer then checks `errno` and would print
`VERTEX_faceAngles_determine: acos error - angle set to zero for vertex = <vno>, face = <k>.` and
use 0; `acosf` of a number in [-1, 1] or a NaN never sets it.) Returns the face count. **Its
extremes** (`VERTEX_faceMinMaxAngles_determine(mris, vno, &imin, &min, &imax, &max)`): a vertex
without faces ends the program (`VERTEX_faceMinMaxAngles_determine: error with determining face
angles.`, code -4); otherwise `min` and `max` start at the first angle, and for each later place `k`
an angle below `min` (above `max`) replaces it and sets `imin = k` (`imax = k`); the indices are
written only then (the caller's values stay otherwise). Returns the face count.

**99.6 The angle between two faces** (`FACES_angleNormal_find(mris, fi, fj)`): `i`, `j` the faces'
cached normals, `|i| = sqrt(iz² + (ix² + iy²))`, `|j| = sqrt((jx² + jy²) + jz²)`; when either length,
as a `double`, is above 1.0001, the program ends: `FACES_angleNormal_find: face normal not unit
length -- Ni: <|i|>, Nj: <|j|>` (each `%f`) and a newline (code -4). Then the sign `s` (§99.4, which
may end the program), `r = ((ix jx + iy jy) + iz jz) / (|j| |i|)` limited as in §99.5, and the result
`acosf(r) · s` (`s` as a `float`).

**99.7 The discrete K and H** (`MRIS_discreteKH_compute(mris)`): for every vertex the progress bar
(`Determining KH curvatures...`). A marked vertex (mark not 0) gets `K = H = 0` and is skipped.
Otherwise, over its faces in list order with `F_k` the face at place `k` and `G_k` the next
(`k + 1`, the last with the first): the angle `θ_k` = §99.6 of (`F_k`, `G_k`); the length `e_k` of
their shared edge (§94's `FACES_commonEdgeLength_find`, which ends the program when they do not
share exactly two vertices); `A = A + area(F_k)`; `F_k`'s place of the vertex (§99.1; -1 ends the
program: `MRIS_discreteKH_compute:`, a newline, a tab and `angleIndex lookup failure for vertex
<vno>, face <k>`, code -4); `D = D + angle(F_k)[place]`; `S = θ_k e_k + S`. Then, in `double`, `K =
q · (2π - D)` with `q = 3 / A` computed in `float` and `H = S · (0.75 / A)`; the vertex keeps both
as `float`s. The first vertex (number 0), when unmarked, sets `Kmin = Kmax` to its `K` and `Hmin =
Hmax` to its `H` (else they start at 0); every unmarked vertex then raises `Kmax` (`Hmax`) when its
`double` value is above it, lowers `Kmin` (`Hmin`) when below (the stored `float`s); `Ktotal = (K ·
area) + Ktotal` in `double`, kept as a `float` (`area` the vertex's). The surface's `Kmin`, `Kmax`,
`Hmin`, `Hmax` and `Ktotal` are set at the end. Returns 0.

**99.8 The principal curvatures** (`MRIS_discretek1k2_compute(mris, signed)`): for every vertex
(ripped ones too) the progress bar (`Determining k1k2 curvatures...`); `d = H H - K` (a negative `d`
counted and taken as 0; a NaN kept), `s = sqrt(d)`, `A = H + s`, `B = H - s`; with `signed`, `k1 =
A ≥ B ? A : B` and `k2 = A ≤ B ? A : B`; without, the same comparisons of `|A|` and `|B|`; a NaN
makes both `B`. With a count above 0 at the end: `cprintd("deltaViolations", count)` (§47). Returns
0. **The second fundamental form, discrete** (`MRIScomputeSecondFundamentalFormDiscrete(mris,
signed)`): the marks cleared (§99.2), the triangle properties (§21), the faces in order (§99.3, its
result not used), §99.7 and §99.8; returns 0. **The obsolete H sign**
(`MRIS_Hcurvature_determineSign(mris)`, not in FreeSurfer's headers): per vertex the progress bar
(`Determining H sign for vertex faces...`) and the sum of §99.4 over its consecutive faces (the last
with the first; none for a vertex without faces); `undefval` 1 when the sum is 0 or more, else -1.
Returns 1.

**99.9 The arc cosine of a `float` by default** (`acosf` with correctly rounded maths): the correctly
rounded `double` arc cosine of the argument rounded to `float` (ties to even), except for the two
floats in [-1, 1] where that `double` lies exactly halfway between two floats: `0x328885a3` gives
`0x3fc90fdb` and `0x39826222` gives `0x3fc907b5` (the true values lie above the halfway points;
established on all 2,130,706,434 floats in [-1, 1]: `validation/investigations/acosf-double-rounding/`).
glibc's (`reproduce`) differs from it on 0.25 % of floats (`docs/findings/freesurfer-libm.md`).

**99.10 The angle-weighted vertex normal** (`computeVertexPseudoNormal(mris, vno, norm, verbose)`):
`norm` starts at 0, 0, 0; for each face of the vertex (list order), with `n0` the face-place list's
entry (`n`), `n1` the next place (`n0 = 2` gives 0) and `n2` the previous (`n0 = 0` gives 2), `a_k`
the face's vertex at place `k`:
- when `a_n0` is not `vno`, or `a_n1` or `a_n2` is, or `a_n1 = a_n2`, and `verbose` is 3 or more, on
  standard error (no newlines between): `error for vno in face <f>` when `a_n0 ≠ vno`, `error for vn1
  in face <f>` when `a_n1 = vno`, `error for vn2 in face <f>` when `a_n2 = vno`, `error for vn in face
  <f>` when `a_n2 = a_n1`, then `face <f> (<a_n0>,<a_n1>,<a_n2>) != (<vno>)` and a newline; with
  `verbose` 3 also `computeVertexPseudoNormal: SHOULD NOT HAPPEN` and a newline; with 4 the program
  ends with that message (`ERROR_BADPARM`). The face is used all the same.
- `v1`, `v2`: the original positions of `a_n1` and `a_n2` less the vertex's (`float`); `r = (((v1x v2x
  + v1y v2y) + v1z v2z) / |v1|) / |v2|` with `|v| = sqrt(vz² + (vx² + vy²))`; `α = r` above 1 → 1, `r`
  of 0 or below → 0 (`+0`), a NaN kept; `α = acosf(α)`; `norm_c = n_c α + norm_c` for each component,
  `n` the face's cached normal.
The result is not normalized.

## 100. Validation plan, part 17

The probe's `mpd` command (relay 19): an empty work folder with `d`; Gdiag's show and verbose bits;
`BEVIN_TESTING_dumpFacesAroundVertex` one case in six; a binary triangle file read by `MRISread`:
the icosahedron subdivided once (42 vertices, 80 faces; 2 cases in 3) or twice (162, 320; 1 in 12)
on a sphere of radius 1, 10, 50 or 100 (each coordinate moved by k/64 one time in 12), an open grid
of 3 to 6 by 3 to 6 vertices with heights k/16 (1 in 12), or one of `srd`'s small meshes (1 in 12);
per vertex a mask (ripped 1 in 40, a mark of -1 to 2 1 in 50, current position 1 in 25, normal 1 in
12, original position 1 in 10, `K` and `H` 1 in 8, area 1 in 12; in half the cases each four times
rarer), values as `mpc`'s (one case in five with NaNs and infinities one value in four); per face
(ripped 1 in 40, area, angles and cached normal 1 in 12 to 15; the normal's components k/16 mostly);
then 1 to 3 operations: the discrete second fundamental form (signed or not), the faces' order, KH,
k1k2 (signed or not), the sign and the angle of two faces (sharing an edge 4 in 5, else any two),
a vertex's face angles and their extremes, the obsolete H sign, the pseudo-normal (verbose 0, or 0 to
4 one in three), the face-place helpers, the dilation (0 to 2), clearing the marks. Each prints its
result and what it changes (`K`, `H`, `k1`, `k2`, marks, the extremes and `Ktotal`; the face and
place lists; `undefval`; `tx`). A case noting FS-372 or FS-373, or FS-76 (an MGH header without
voxels read for a transform's volume, §101), is counted, not compared. With the default, a case may
differ from FreeSurfer's only by the arc cosine (§99.9): the probe's `check.py` counts those apart
(`fix_libm`). Observed (relay 19): the probe README.

## 101. The transform's volumes, validated (relay 19)

§92's source geometry from `mri/orig` and the transform reader's source and destination volumes
(its spec) are read with the volume library's `MRIreadHeader` (any format it recognizes; fs.io's).
The probe's `srd` command (part 14) now writes, for a case with a transform, each of the volumes
`orig.mgz` (the name the v8 stream's `%Generated by ... src <a> dst <b>` line gives), `t1.mnc.mgz`
and `v.mnc.mgh` (minctracc's and the other comment lines need `.mnc` in a name) one time in four
missing, as an MGH file (version 1, or 2 one in 15; each dimension 1 to 4, or -1 or 0 one in 20; one
frame; `UCHAR`, `FLOAT`, `INT`, `SHORT` or 77; the RAS flag 1, 0 or -1; voxel sizes k/4, axes a
signed permutation or any, centre k/8, each value one in 25 NaN, infinite, 0, -0 or 1e30; the voxels;
one file in 12 cut), gzip-compressed one time in two for `.mgz`; and one case in three with a
transform a regular file `mri/orig` (an MGH file, or random bytes one in five). Half the comment
lines name those volumes. A message naming the work folder's absolute path (the volume reader's
direction-cosine message) is compared with the path written `<w>` on both sides. A regular
`mri/orig` without an extension is never recognized as an MGH volume (the format is found by the
name, and no content test of the volume library recognizes MGH), so its read gives `ERROR: could
not determine type of <name>` and the centre stays 0; FreeSurfer's subjects have `mri/orig` as a
folder, which is not read. Observed (relay 19): seeds 7, 13 and 17 (2,000 cases each): reproduce
identical on every compared case; 66 compared outputs carry a geometry read from a volume header.

## 102. Curvature choices and statistics (queue item 3.1-51; relay 20)

Every quantity is a `float` unless said; sums accumulate in order, one term at a time; "the first
`vnum` neighbours" is the vertex's 1-hop neighbour list. NaN operands follow §14's rule (the left
operand of each written expression gives its NaN); where the order of a sum's operands differs
from the formula's as written, the formula below gives the order.

**102.1 Smoothed normals** (`MRISsmoothSurfaceNormals(mris, navgs)`): `navgs` passes; in each, every
unripped vertex's `tdx, tdy, tdz` become `(n + n1 + ... + nk) / (k + 1)` (its own normal plus its
unripped first-`vnum` neighbours' normals, `k` their count, the count kept as a `float` incremented by
1 each time), then every unripped vertex's normal becomes `td / |td|` with `|td| = sqrtf((x x + y y) +
z z)`; when `|td|` is below `FLT_EPSILON` the normal becomes `td` unchanged. Return 0.
`mrisComputeBoundaryNormals(mris)`: nothing; 0.

**102.2 The mean curvature** (`MRIScomputeMeanCurvature(mris)`): the tangent planes are recomputed
(§94's `mrisComputeTangentPlanes`, ripped vertices too); for each unripped vertex with normal `n`
and tangents `e1`, `e2`, over its unripped first-`vnum` neighbours, with `d` the neighbour's position
minus the vertex's: `u = (e1x dx + e1y dy) + e1z dz`, `w` likewise with `e2`, `rsq = u u + w w`; a
neighbour with `rsq` below `FLT_EPSILON` is skipped; else `q = z / rsq` with `z = dz nz + (dy ny + dx
nx)`, `H = H + q` and the count increases; with `Gdiag` holding both `DIAG_SHOW` and `DIAG_VERBOSE` and
`|q| > 5`, `<vno> --> <neighbour>: curvature = %2.1f` (q) on standard output. The vertex's `H` is
`(H * 0.5) / count` (0 with no counted neighbour). The surface's `min_curv`, `max_curv` are the
smallest and largest `H` (starting at 10000 and -10000; a NaN never replaces). With `DIAG_SHOW`:
`mean curvature range [%2.3f --> %2.3f]` on standard output. Return 0.

**102.3 Curvature choices.** Each sets every unripped vertex's `curv`:
- `MRISuseGaussianCurvature`: `K`; extremes `Kmin`, `Kmax`. `MRISuseMeanCurvature`: `H`; extremes
  `Hmin`, `Hmax`. `MRISusePrincipalCurvature`: `k1`; extremes `Hmin`, `Hmax` (sic). Return 0.
- `MRISuseAreaErrors`: `(A - A0) / n` with `A` the sum of the areas of the vertex's faces (its face
  list, in order) and `A0` the sum of their cached original areas (§27; a deferred cache entry is
  computed first). **FS-374** (class c, rule A): FreeSurfer's `n` is 0, so each value is ±infinity
  or a NaN (0/0 the default NaN). `reproduce`: as FreeSurfer. Default: `n` the face count, 0 for a
  vertex without faces; noted when a value differs. Return 0.
- `MRISusePrincipalCurvatureFunction(mris, f)`: `curv = f(k1, k2)`; `MRISuseK1Curvature` and
  `MRISuseK2Curvature` are the same with `f` giving `k1` or `k2`. The extremes are kept with `curv <
  min` and `curv > max` over the unripped vertices in order. **FS-375** (class c, rule A):
  FreeSurfer starts both extremes at vertex 0's `curv` as it was before the call, so the range can
  hold a value no vertex has any more (and a NaN there stays). `reproduce`: as FreeSurfer. Default:
  both start at the first unripped vertex's new value (vertex 0's old one when every vertex is
  ripped); noted when the extremes differ. **FS-376** (class a, memory): on a surface without
  vertices FreeSurfer reads a vertex that does not exist; both modes set the extremes to 0, noted.
  Return 0.

**102.4 Curvature indices** (`MRIScomputeCurvatureIndices(mris, &ici, &fi)`, in `double`): over
unripped vertices, `ici = (K area) + ici` when `K > 0`, `fi = ((area |k1|) (|k1| - |k2|)) + fi`;
then each divided by `4 pi`. Without vertices both 0. Return 0.

**102.5 Largest radius** (`MRISmaxRadius(mris)`, `double`): the bounding box of every vertex's
current position (ripped too; low ends from 10000, high ends from -10000; a NaN never replaces) is
stored in the surface's `xlo, ylo, zlo, xhi, yhi, zhi` (as `float`); the centre `c = (lo + hi) *
0.5`; the result is the largest `sqrt((x² + y²) + z²)` over every vertex of its offset from `c` (0
without vertices; a NaN never replaces).

**102.6 Mean and spread of the curvature** (`MRIScomputeAverageCurvature(mris, psigma)`, `double`):
over unripped vertices `total_sq = total_sq + c²`, `total = total + c`, `n = n + 1`; `mean = total /
n`, `var = total_sq / n - mean²` (both 0 when `n` is 0); when `psigma` is given it receives
`sqrt(var)` (a negative `var`: the default NaN and `errno` `EDOM`). Returns `mean`.

**102.7 Vertices of negative faces.** `MRISmarkNegativeVertices(mris, mark)`: the three vertices of
every face whose area is below 0 get the mark (16 bits). `MRISripNegativeVertices(mris)`: such
faces and their three vertices are ripped. Return 0.

## 103. The second fundamental form (queue item 3.1-51; relay 20)

`MRIScomputeSecondFundamentalForm(mris)` is `MRIScomputeSecondFundamentalFormThresholded(mris,
-1)`. For a plane (`MRIS_PLANE`) nothing happens; return 0.

**103.1 The threshold.** With `pct_thresh` at or above 0: `vmean` is the mean neighbour spacing of
§94's `MRIScomputeTotalVertexSpacingStats` (it recomputes the metric properties first, §38), `m = vmean *
0.25`, `m = m < 1 ? m : 1` (a NaN gives 1), `thresh0 = m m`; otherwise `thresh0 = 0`. Then the tangent
planes are recomputed (§94). `Kmin = Hmin = 10000`, `Kmax = Hmax = -10000`, `Ktotal = 0` (`double`).
With `DIAG_WRITE` and `DIAG_VERBOSE` the file `curv.dat` is opened for writing.

**103.2 The fit at a vertex.** For each unripped vertex with at least one neighbour in use
(`vtotal`), with `n`, `e1`, `e2` its normal and tangents (values from the start of this vertex's
step): a `vtotal` x 3 matrix `U` and a `vtotal`-vector `z`, both zeros. Passes, each starting with
`kmin = 10000`, `kmax = -10000`, a row counter `r = 0` and `thresh` (`thresh0` at the first pass):
for each neighbour in use, in order, skipping ripped ones, with `y` its position minus the
vertex's (`float`): `u = (double)((e1x yx + e1y yy) + e1z yz)`, `v = (double)((yy e2y + yx e2x) + yz
e2z)`; row `r + 1` of `U` becomes `(float)(u u)`, `(float)((u + u) v)`, `(float)(v v)` and `z`'s
entry `r + 1` becomes `(nx yx + ny yy) + nz yz` — **written before the test below, so a rejected
neighbour's values sit in row `r + 1` until an accepted one overwrites them**; `rsq =
(float)(v v + u u)`; the neighbour is accepted when `rsq` is not below `FLT_EPSILON` and `(double)rsq
> thresh`: `k = z_entry / rsq` updates `kmax` (`k > kmax`) and `kmin` (`k < kmin`), and `r`
increases. After the pass `thresh = 0.25 thresh`; the passes end after the 102nd or when `r` is 4 or
more.

**103.3 The solve.** `Uᵀ` (§fs.maths `MatrixTranspose`), `A = Uᵀ U` (`MatrixMultiply`, `float`),
`cond = MatrixConditionNumber(A)`, `A⁻¹ = MatrixSVDInverse(A)`. When the inverse fails (singular):
the eigenvalues are 0, 0 and the eigenvector matrix the identity, and the vertex goes on to 103.4;
the ill-conditioned count increases. Otherwise `c = A⁻¹ (Uᵀ z)` (two `MatrixMultiply`), the Hessian
`Q = [[c1 + c1, c2 + c2], [c2 + c2, c3 + c3]]`. When `cond >= 500000` (a NaN is not): `k1 = kmax`,
`k2 = kmin`, `K = k1 k2`, `H = (k1 + k2) * 0.5`, and nothing else for this vertex. Otherwise
`MatrixEigenSystem(Q)` gives the eigenvalues and eigenvectors; when it fails, `MatrixSVDEigenValues(Q)`
gives `k1`, `k2` (its first and second values), with `K` and `H` as above, nothing else for this vertex, and the
ill-conditioned count increases. **A matrix with a NaN or infinite entry:** see the fs.maths spec's
FS-48 (`MatrixConditionNumber` and `MatrixSVDInverse` refuse it; on some FreeSurfer hangs).

**103.4 The vertex's curvatures** (eigenvalues `k1`, `k2`, eigenvectors `a11 a12 / a21 a22`): `K = k1
k2`, `H = (k1 + k2) * 0.5`; with the file open, the line `<vno> %f %f %f %f` (`k1`, `k2`, `K`, `H`);
when the vertex is `Gdiag_no` and `DIAG_SHOW`: `v %d: k1=%2.3f, k2=%2.3f, K=%2.3f, H=%2.3f` on
standard output; the extremes (`K < Kmin`, `H < Hmin`, `K > Kmax`, `H > Hmax`); `Ktotal = ((double)k1
k2) area + Ktotal`; the area summed (`double`); the tangents: `e1x = e2x a21 + e1x a11`, `e1y = e1y
a11 + e2y a21`, `e1z = a21 e2z + a11 e1z`, `e2x = e1x a12 + e2x a22`, `e2y = e1y a12 + e2y a22`,
`e2z = a12 e1z + a22 e2z` (the old tangents' values).

**103.5 After the vertices.** The file closed. With `DIAG_SHOW` and `DIAG_VERBOSE`: `max H error=-1.000
at -1` and `total area = %2.3f`; with `DIAG_SHOW` and an ill-conditioned count above 0: `%d
ill-conditioned points` (standard output). With `pct_thresh` below 0: return 0.

**103.6 The outlier removal** (`pct_thresh` at or above 0), in `double`: over unripped vertices the
extremes of `k1` and of `k2` (from 1000 for the lows, -1000 for the highs; a NaN never replaces);
`scale = 999 / (max - min)` for each; two 1,000-bin histograms with `bin_size = (float)(1 / scale)`;
for each unripped vertex in order, `k1`'s bin `nint((k1 - min1) scale1)` counted (`1 + count`), then
`k2`'s. **FS-377** (class a, crash): a bin outside 0..999 (all values equal, so `scale` is infinite;
a value not finite) makes FreeSurfer write far outside the histogram (a segmentation fault).
`reproduce` ends the program as that crash (exit status 139); the default leaves that value out,
noted. Each bin's value `(float)(bin / scale + min)`. `nint((0 - min) scale)` is computed for each and
discarded (its notice for a NaN, fs.core's). Both histograms become PDFs (fs.core's `HISTOmakePDF` in
place); with `DIAG_WRITE` and `DIAG_VERBOSE` they are plotted to `k1.plt`, `k2.plt`. The peak of
each: `HISTOfindHighestPeakInRegion(h, 0, 1000)`. **FS-378** (class a, memory): without unripped
vertices there is no peak (-1) and FreeSurfer reads one place before the histogram; no vertex is
clipped, so both modes skip the read (noted) and the result is FreeSurfer's. The limits from a peak
`z`, for each histogram: `T` the sum of counts from `z` to the end, `t = T pct` (`pct` a `double` here, a `float` in §94); going up from `z`
(at most to bin 998), summing counts, the first bin where the sum exceeds `t` gives `max` = that bin's
value (none: bin 999's, so nothing is cut); likewise going down from `z` to bin 1 (stopping at 0) gives `min`. Then `Kmin = Hmin = 10000`,
`Kmax = Hmax = -10000`, and for each unripped vertex: `k1 > max1` → `max1`, `k2 > max2` → `max2`, `k1
< min1` → `min1`, `k2 < min2` → `min2` (each counted), `K` and `H` recomputed, the extremes updated as
in 103.4. When any was clipped: `%d vertices thresholded to be in k1 ~ [%2.2f %2.2f], k2 ~ [%2.2f
%2.2f]` (count, `min1`, `max1`, `min2`, `max2`) on standard error. Return 0.

**103.7 At one vertex** (`MRIScomputeSecondFundamentalFormAtVertex(mris, vno, vertices, vnum)`): 0
for a plane; -4 (`ERROR_BADPARM`) for a ripped vertex or `vnum` at or below 0. One pass of 103.2 over
the given vertices without a threshold: every unripped one's row taken (`r` increases for each), its
`k` kept for the extremes only when `rsq` is not below `FLT_EPSILON`. The solve as 103.3, except: a
singular `Uᵀ U` gives eigenvalues 0 with the eigenvector matrix **of the last call that computed
one** (the function keeps it between calls; zeros before the first) and goes on to the vertex's
curvatures; `cond >= 500000` sets `k1 = kmax`, `k2 = kmin` and `K`, `H` to the surface's `Kmin`, `Hmin`
when `kmin kmax < 0`, else `Kmax`, `Hmax`, and returns -4; a failed eigensystem gives the singular
values' curvatures and -4. The vertex's curvatures as 103.4 but `Ktotal = ((double)k2 k1) area +
Ktotal`, `e1z = a11 e1z + e2z a21`, `e2z = a12 e1z + e2z a22`; no file; with `DIAG_SHOW` and a
singular fit `1 ill-conditioned points`. Return 0.

## 104. The gradients' averaging (queue item 3.1-51; relay 20)

**104.1 `MRISaverageGradients(mris, num_avgs)`**: with `Gdiag_no` above 0 and `DIAG_VERBOSE`,
`MRISaverageGradients()` on standard output. Nothing more for `num_avgs` at or below 0. With
`Gdiag_no` at or above 0 (a vertex of the surface): `before averaging %d times dot = %2.2f ` (the dot
`(dx nx + dy ny) + dz nz` of that vertex's gradient and normal). The vertices that change are the
unripped ones with at least one unripped first-`vnum` neighbour (counted with repeats). `num_avgs`
passes: each such vertex's new gradient is `(d + d1 + ... + dk) * (1.0f / (k + 1))` (its own and its
unripped neighbours' gradients from the previous pass, summed in order; multiplied by the `float`
reciprocal, **not** divided); the other vertices keep theirs; `tdx`... are untouched. **FS-379**
(class a, memory): when a vertex's unripped neighbour has no unripped neighbour of its own (neighbour
lists that are not symmetric), FreeSurfer counts it but leaves it out of the vertex's list and reads
other vertices' neighbours (and past its list for the last); both modes average with that
neighbour's unchanged gradient, noted. With more than 150 passes, the first such call of the program
reads `FREESURFER_MRISaverageGradients_optimize_suppress` and, when it is set, writes
`FREESURFER_MRISaverageGradients_optimize_suppress so not optimizing` (standard output); the
numbers do not change. With `Gdiag_no` at or above 0: ` after dot = %2.2f D = (%2.2f, %2.2f, %2.2f),
N = (%2.1f, %2.1f, %2.1f)` (the dot `(nx dx + ny dy) + nz dz`, the gradient, the normal). Return 0.

**104.2 `MRISaverageGradientsFast(mris, num_avgs)`**: with `Gdiag_no` above 0 and `DIAG_VERBOSE`,
`MRISaverageGradientsFast()`. `num_avgs` passes in which each unripped vertex's gradient becomes `(d +
d1 + ... + dk) / (k + 1)` over its own and its unripped neighbours' previous gradients (a vertex
without unripped neighbours keeps its own); at the end each unripped vertex's `tdx, tdy, tdz` copy its
gradient. Return 0.

**104.3 `mrisAverageSignedGradients(mris, num_avgs)`**: nothing for `num_avgs` at or below 0. With
`Gdiag_no` at or above 0: `before averaging dot = %2.2f ` (as 104.1's). `num_avgs` passes: each
unripped vertex sums, in `double`, its own gradient and those of its unripped first-`vnum` neighbours
whose dot product with its own (`(v.dx n.dx + v.dy n.dy) + v.dz n.dz`, `float`) is not below 0 (a NaN
counts), divides by the count (as a `float`, then `double`) into `tdx, tdy, tdz` (`float`), then every
unripped vertex's gradient becomes its `td`. With `Gdiag_no` at or above 0: ` after dot = %2.2f
(%2.3f, %2.3f, %2.3f)`. Return 0.

## 105. Surface bookkeeping (queue item 3.1-51; relay 20)

**105.1 `MRISrescaleMetricProperties(surf)`**: 0 when `group_avg_surface_area` is 0. Else `scale =
sqrt((double)group_avg_surface_area / total_area)` (a negative ratio: NaN, `errno` `EDOM`), `scale =
%lf` on standard output, `s2 = scale scale`; each unripped vertex's area `(float)(area s2)` and its
distance to each unripped first-`vnum` neighbour `(float)(dist scale)`; `total_area = (float)(total_area
s2)`; `avg_vertex_dist = scale avg`, `std_vertex_dist = std scale`, `avg_vertex_area = s2 avg` (`double`).
Returns `scale`.

**105.2 `MRISnormalize(mris, dof, which)`**: `dof` at or below 0: `MRISnormalize: invalid dof %d` as
an error (§2), return -4. Else for each unripped vertex: `which` 2 (`VERTEX_AREA`): `origarea =
origarea / dof`; 3 (`VERTEX_CURV`): `curv = curv / dof`; anything else: `val = val / dof`; the result is
`m`; then `val2 = val2 / dof - m m` (`dof` as `float`). Return 0.

**105.3 `MRISupdateSurface(mris)`**: the metric properties (§38), then §103 with -1. Return 0.

**105.4 Orientation changes** (`MRISmarkOrientationChanges(mris)`; messages on standard error): every
unripped vertex's `curv` 0 (`MRISclearCurvature`, §22); then for each unripped vertex `v0`: `vertex %d
without neighbors ! ` + newline and `curv -5` when `vnum` is 0; `vertex %d without faces ! ` + newline
when it has no face; for each first-`vnum` neighbour `v1`: if ripped, `vertex %d connected to ripped
vertex %d !` + newline + a blank; the faces through the edge: for each other neighbour `v2 != v1` (in
order) whose triple `(v0, v1, v2)` is a face (a face of `v0` whose three vertices are all among the
three; the first such face in `v0`'s list), counted, the first one's face number `f1`, the latest
other one's `f2` (both kept across edges and vertices, 0 at the start). One face: `edge (%d<-->%d) has
one single face %d !` (`f1`), `curv -2`; none: `edge (%d<-->%d) has no face !`, `curv -3`; more than
two: `edge (%d<-->%d) has too many faces (at least : %d %d) !`, `curv -4`; two whose orientations agree
(the orientation of face `f` from `a` to `b`: 1 when its corners 0, 1 are `a, b`, or 1, 2 are `a, b`,
or `a` is at neither 0 nor 1 and corner 0 is `b`; else -1; the two orientations' product above 0):
`curv -1`, a newline then `defective orientation at vertex %d(%d) with faces %d and %d`, counted. At
the end a newline then `%2.3f %% of the vertices (%d vertices) exhibit an orientation change` with
`100 count / nvertices` (`double`; 0/0 the default NaN). Returns the count.

**105.5 `mrisCheckSurface(mris)`**: for each unripped face, for each of its corners whose vertex's
face list lacks the face: `mrisCheckSurface: %s: face[%d].v[%d] = %d, but face %d not in vertex %d face
list` (the surface's file name) on standard output. Return 0.

**105.6 `MRISsubsampleDist(mris, spacing)`** (`float`): every vertex's `d = 10000`, `val = 0`. Forward,
for each vertex `k`: for each first-`vnum` neighbour `m`, `d_m + 1 < d_k` → `d_k = d_m + 1`; then
`d_k >= spacing` → `d_k = 0`, `val = 1`, counted; then for each neighbour `d_m > d_k + 1` → `d_m = d_k +
1`. Backward, for each vertex from the last: for each neighbour both updates in that order. When
`spacing` is 2: for each vertex with `d > 0`: when at most two neighbours have `d == 0`, it becomes
`d = 0`, `val = 1`, `fixedval` 1, counted; and its neighbours' `d` lowered as above. Returns the count.

**105.7 `MRISextendedNeighbors(surf, targ, cur, thresh, list, dots, &n, max, type)`** (recursive,
depth first): returns 0 when `cur`'s `val2bak`, converted to an integer as x86-64 truncates (`INT_MIN`
for a NaN or out of range), equals `targ`, or when `cur` is ripped. At `cur == targ` the count `n`
becomes 0. With `type` 1: `p = |(double)((cy ty + tx cx) + tz cz)|` (`float` products and sums of
the two vertices' current positions), 0 when `p <= thresh` (a NaN goes on); otherwise `p =
|dx² + dy² + dz²|` (`double` squares of the `float` differences target minus current; `(x² + y²) +
z²`), 0 when `p >= thresh`. Returns 1 when `n >= max - 1`. Else `cur` and `p` are appended, `n`
increases, `cur`'s `val2bak = (float)targ`, and each first-`vnum` neighbour of `cur` is searched in
order; the first non-zero result is returned; else 0.

**105.8 `MRISunion(a, b)`**: when the volume geometries differ (fs.volume's `vg_isEqual`): `ERROR:
MRISunion() - VolGeom of both surface are not the same!!!` (standard output), no surface; when
`useRealRAS` differs: `ERROR:  MRISunion() - input surfaces are not in the same space!!!` (two
blanks), no surface. Else a new surface (`MRISalloc` of both counts) with `a`'s `useRealRAS` and
volume geometry, `a`'s then `b`'s vertex positions (only the positions, set as §14's `MRISsetXYZ`),
`a`'s faces then `b`'s with `b`'s vertex numbers plus `a`'s vertex count.

**105.9 `MRISclone(src)`**: a new surface (`MRISalloc`) receiving: type, status, `origxyz_status`,
`nsize`, `max_nsize`, `vtotalsMightBeTooBig`, `nsizeMaxClock`, hemisphere, centre, bounding box,
curvature extremes, total and original area, radius, average vertex area, average distance and its
spread, the transform and its two matrices (FreeSurfer shares them; a copy here), `free_transform` 0,
the three poles (the same vertex numbers), the volume geometry; per vertex: rip flag, current
position, normal, canonical position, curvature, face list and its places, `vnum` (§5's counter
with its maximum message), `v2num`, `v3num`, `nsizeMax`, `nsizeMaxClock`, `nsizeCur` (setting `vtotal`
as §88's `MRIS_setNsizeCur`), the neighbour list (its whole room), the distances and original
distances when the source has them, border, area, original area; every face whole (its normal
matrices copied). Every other field is the new surface's (zero).

**105.10 Vertex reports.** `MRISprintVertexStats(mris, vno, fp, which)` (standard output whatever
`fp`): nothing for `vno` below 0; `vertex %d spacing for %s surface` (`orig`, `current`, `white` for
those coordinate sets, else `unknown`); per first-`vnum` neighbour, a ripped one's `nbr %d = %d is
ripped`, else `\tvn %d: %d = %2.3f mm distant` with `sqrtf(dz² + (dx² + dy²))` of the `which`
positions' difference (§3's `MRISvertexCoord2XYZ_float`, which refuses some sets); `\tmean = %2.3f`
(the distances summed as `d + sum` in `double`, divided by the count; 0/0 a NaN). Return 0.
`MRISprintVertexInfo(fp, surf, vno)`: into `fp`: `vertexno %d`, `xyz  %7.4f %7.4f %7.4f`, `nxyz %7.4f
%7.4f %7.4f`, `vertex_area %lf`, `neighbors %d %d` (`vnum`, number of faces); then for `n` from 0 to
the number of faces (sic) `nbr %d  %5d %6.4lf %6.4lf %5d %6.4f`: `n`, the `n`-th entry of the neighbour
list, `sqrt((dx² + dy²) + dz²)` (`double` of the `float` differences vertex minus neighbour), the
neighbour's area, the `n`-th face and its area. **FS-380** (class a, memory): a vertex with more
faces than room in its neighbour list makes FreeSurfer read past the list; both modes stop at its
end (noted). Then, when the surface has edges, for each edge with the vertex at end 0 or 1: `Edge
%6d %d  %4d %4d %7.3lf %7.3lf` (edge, end, its two vertices, length, angle) on standard output. Return
0.

**105.11 Not yet specified here** (their items wait on other modules): `mrisFindMiddleOfGray`,
`mrisMarkIntersections`, `MRISprintSurfQualityStats`, `MRISprettyPrintSurfQualityStats`, the
volume users and the label users of `mrisurf_metricProperties.cpp` lines 11687-12041 and 12395-13180,
`MRISaverageGradientsFastCheck`.

## 106. Validation plan, part 18

The probe's `mpe` command (relay 20): an empty work folder with `d`; `Gdiag`'s show, verbose and
(one case in six) write bits; a binary triangle file read by `MRISread` (icosahedra subdivided once
or twice on a sphere of radius 1, 10, 50 or 100, open grids of 2 to 6 by 2 to 6, `srd`'s meshes);
the status (one case in four), `Kmin`, `Kmax`, `Hmin`, `Hmax` (one in three), `Gdiag_no` (one in five
a vertex) and `FREESURFER_MRISaverageGradients_optimize_suppress` (one in three) given before the
read; per vertex a mask (ripped, a mark, position, normal, curvature, `k1 k2`, `K H`, area, original
position, gradient, `val val2 origarea`), per face (ripped, area, cached original area, cached
normal), values as `mpd`'s (NaNs and infinities in one case in five); then 1 to 4 operations of
§102-105: smoothed normals (0 to 3), boundary normals, mean curvature, the curvature choices (three
functions for `MRISusePrincipalCurvatureFunction`: `k1 + 1`, `k2 * 0.5`, the larger), curvature
indices, largest radius, mean and spread (with or without the spread), negative faces' marks (-1 to
3) and rips, the second fundamental form (threshold -1 one in three, else 0.999, 0.99, 0.9, 0.5, 0, 1,
0.75 or a NaN), at one vertex (1 to 3 calls; the tangent planes first one in four; the neighbours of
the vertex's faces, none one in eight, random ones one in eight), the three averagings (-1 to 6
passes, 151 to 156 one in eight), rescaling (the group area 0, 100, 1000, 2.5, 50000 or -4), the
normalisation (`dof` -1 to 7, `which` 0 to 10), the update, orientation changes, the face-list
check, subsampling (spacing 0.5 to 4), extended neighbours (`val2bak` reset to -1 one in four; a
target; type 1 with thresholds 0 to 2500 or type 0 with 0.25 to 10000; at most 1 to 40), the union
with a clone (equal, `useRealRAS` flipped, the geometry changed), the clone, both vertex reports.
Each prints its result and what it changes; `DIAG_WRITE`'s files (`curv.dat`, `k1.plt`, `k2.plt`) by
length and FNV-1a hash. Counted, not compared: FS-376, FS-379, FS-380, and FS-48's matrices on which
FreeSurfer hangs (the probe's alarm ends it). FS-377's cases compare as FreeSurfer's crash.
Observed (relay 20): the probe README.

## 107. The GIFTI surface reader (queue item 3.1-26, its surface part; relay 21)

**107.1 What it does** (`mrisReadGIFTIfile(fname, mris, overlays, daNum, ctab)`, the same as
`mrisReadGIFTIdanum(fname, mris, daNum, overlays, ctab)`; `MRISread` calls it with no surface, no
overlays, every array and no colour table). The file is read with gifticlib 1.12 with its data
(gifticlib's own messages and failures as `larmorx_io::gifti` gives them, gifticlib's settings and
persistent state the run's), with FreeSurfer's two changes to gifticlib: an image's `Version` is
valid when `sscanf("%f")` reads the same `float` from it as from `1.0` (an absent version reads 0
and so does `1.0` then: valid), and a coordinate system is accepted under a
`NIFTI_INTENT_TIME_SERIES` array as under a `NIFTI_INTENT_POINTSET` one (gifticlib's message names
both: `** DA[<k>] has coordsys with intent <intent> (should be NIFTI_INTENT_POINTSET or
NIFTI_INTENT_TIME_SERIES)`). Messages naming the file name it as the caller did. In order:

1. A file gifticlib cannot read: `mrisReadGIFTIdanum: ERROR reading gifti <file>` on standard error
   (after gifticlib's own, e.g. `** failed to open GIFTI XML file '<file>'`), `NULL`.
2. A `Version` of exactly `1` becomes `1.0`. A file without a `Version` (FS-395): FreeSurfer crashes
   (signal 11); by default it is read on (gifticlib's check accepts it).
3. gifticlib's validity check with its messages; an invalid image: `mrisReadGIFTIdanum: GIFTI file
   <file> is invalid!`, `NULL`.
4. A label table with labels becomes a colour table (§107.3); its failure: `NULL` (no further
   message).
5. The last `NIFTI_INTENT_POINTSET` array is the coordinates, the last `NIFTI_INTENT_TRIANGLE` array
   the faces. With both (§107.2) a new surface is made; the data of the next steps go into it. With
   either missing they go into the surface the caller passed; without one: `mrisReadGIFTIdanum: mris
   is NULL! found when parsing file <file>`, `NULL`.
6. A caller's colour table (`ctab`) becomes the surface's (`mrisReadGIFTIdanum: Use Customized
   Colortable` on standard output); otherwise the label table's, when there is one. When the file has
   a label table, the surface's colour table must have as many entries (places not empty) as the file
   has labels, else `mrisReadGIFTIdanum: ct_entries:<n> != labeltable_entries:<m>`, `NULL`.
7. The data arrays (§107.4): all of them, or only array `daNum` (`daNum` -1: all). A `daNum` outside
   the file's arrays (FS-388): FreeSurfer reads outside its list of arrays (a crash); by default
   `mrisReadGIFTIdanum: data array <daNum> is not in file <file>`, `NULL`.
8. The surface: the new one, or the caller's (its data read in place). A failure in step 7 returns
   `NULL` with what was already stored in the caller's surface kept.

The rows and columns of an array are gifticlib's (`gifti_DA_rows_cols`): a one-dimensional array has
`Dim0` rows and 1 column; a row-major array `Dim0` rows and `nvals / Dim0` columns (1 when `Dim0` is
0); a column-major one `Dim<last>` rows and `nvals / Dim<last>` columns (1 when not positive). The
reader takes **rows as the vertex (or face) count and columns as the values per vertex for row-major
arrays, and the other way round for column-major ones**. A value is read with FreeSurfer's
two-dimensional accessor (`specs/freesurfer-io.md` §22: its messages; a place outside the array ends
the program with status 1), as a `double`, then made a `float` (coordinates, values) or an `int`
(vertex numbers: C's conversion, FS-17 beyond `int`).

**107.2 The new surface.** The coordinates must have at least one vertex and exactly 3 columns, else
`mrisReadGIFTIdanum: malformed coords data array in file <file>: num_vertices=<n> num_cols=<c>`
(both as `int`), `NULL`; the faces at least one face and 3 columns, else `mrisReadGIFTIdanum:
malformed faces data array in file <file>: num_faces=<n> num_cols=<c>`, `NULL`. The surface has
those counts (`MRISalloc`), the file's name (a name of 1,024 bytes or more: FS-356, kept whole by
default), type `MRIS_TRIANGULAR_SURFACE`, hemisphere from the coordinates' metadata
`AnatomicalStructurePrimary` (`CortexRight` right, 1; `CortexLeft` left, 0; anything else or absent
none, 2; compared exactly), `useRealRAS` 0. From the coordinates' metadata, each read only when the
entry exists and `sscanf` reads its number (the field keeps its value otherwise): `VolGeomWidth`,
`VolGeomHeight`, `VolGeomDepth` (`%d`), `VolGeomXsize`, `VolGeomYsize`, `VolGeomZsize`, `VolGeomX_R`,
`VolGeomX_A`, `VolGeomX_S`, `VolGeomY_R` ... `VolGeomC_S` (`%f`, 15 in all) and `VolGeomFname`
(copied: the volume geometry's 1,024-byte name gets the value and zeros after it, the first 1,024
bytes of a longer value: FS-381); the geometry is valid when all 19 were read. Then `SurfaceCenterX`,
`SurfaceCenterY`, `SurfaceCenterZ` (`%f`, the surface's centre), `TAG_GROUP_AVG_SURFACE_AREA` (`%f`).
The command lines: `NUM_TAG_CMDLINE` (`%d`, 0 when absent or unreadable); above 1,000 (`MAX_CMDS`):
`[WARN] mrisReadGIFTIdanum():  too many commands (<n>) in file. Only last 1000 will be saved!` on
standard output, then FreeSurfer never returns (FS-382); larmorx reads the last 1,000. For each `k`
from the first kept to `n - 1`, the entry `TAG_CMDLINE#<k>` is added to the surface's command lines
(`MRISaddCommandLine`, `specs/freesurfer-surfio.md` §8); a missing one (or one without a value) stops
them: `[ERROR] TAG_CMDLINE out of sync! No value found for TAG_CMDLINE#<k>` on standard output.

Each vertex: its face count 0, its coordinates the coordinate array's three values of its row (as
`float`). Each face: its three vertex numbers (as `int`); each counts one more face at its vertex (one
byte: FS-147, a vertex of more than 255 faces, refused by default: `mrisReadGIFTIdanum: vertex <v>
is in more than 255 faces in file <file>`, `NULL`). A vertex number outside the surface (FS-383):
FreeSurfer counts it in memory outside the surface; by default `mrisReadGIFTIdanum: face <f> vertex
<k>: <v> is not a vertex of the surface in file <file>`, `NULL`.

The coordinates' coordinate systems, in order: a `DataSpace` of `NIFTI_XFORM_SCANNER_ANAT` makes
`useRealRAS` 1; `NIFTI_XFORM_UNKNOWN` with a `TransformedSpace` of `NIFTI_XFORM_TALAIRACH` makes the
surface's scanner-to-Talairach matrix a new 4 x 4 matrix of the system's sixteen numbers (as `float`,
row by row; a later one replaces it). A system without a `DataSpace`, or with `NIFTI_XFORM_UNKNOWN` and
no `TransformedSpace` (FS-387): FreeSurfer crashes; by default the system is passed over.

**107.3 The label table as a colour table.** gifticlib's check of the table (its messages); invalid:
`readLabelTable(<file>): invalid labeltable found` on standard error, failure. The table has `maxkey
+ 1` places (the largest key; 0 places when every key is negative), all empty, version 2, the file's
name (at most 1,023 bytes). Without colours in the file, colours are made: the random generator
seeded with 12 (`setRandomSeed(12)`, `specs/freesurfer-core.md` §9), then for each
label three draws `randomNumber(0, 1)` (red, green, blue, as `float`) and alpha 1. With `Gdiag`'s
`DIAG_VERBOSE`: `[DEBUG] readLabelTable(<file>): ct->nentries=<maxkey + 1>, num_entries_to_read=<n>`
on standard output. Then each label in order: its key is its place. A place already filled keeps its
entry: `readLabelTable(<file>): Duplicate labelkey <key>:<label>, was <name>` on standard output; the
colour sets advance only when a place is filled, so the labels after a repeated key take the colours
one set earlier. A new place (with `DIAG_VERBOSE`: `[DEBUG] readLabelTable(<file>): created
ct->entries[<key>]`) gets the label's name (at most 1,023 bytes) and the colour set: each component
`c` kept as a float and as the integer `floor(c * 256)` (C's conversion, FS-17), at most 255. A colour
the file did not give (gifticlib's FS-80) reads 0. A negative key (FS-389): FreeSurfer writes before
the table (a crash or a later refusal); by default `readLabelTable(<file>): label key <key> is
negative` on standard error, failure. Finally the duplicate-name check (§107.5).

**107.4 The data arrays**, in file order (or the one asked for):
- A coordinate or face array: passed over.
- A **node index** (`NIFTI_INTENT_NODE_INDEX`, sparse storage): only as the file's first array, else
  `mrisReadGIFTIdanum: NODE_INDEX data array found but its not the first data array in file <file>`,
  `NULL`; its row count must be 1 to the surface's vertex count and its columns at most 1, else
  `mrisReadGIFTIdanum: malformed NODE_INDEX data array in file <file>: num_index_nodes=<n>
  num_cols=<c> max nvertices=<nv>, num_cols>1`, `NULL`. Its values (as `int`) are the vertices of the
  following shape, label and statistics arrays' rows.
- Every other array must have exactly the surface's vertex count of rows (at least 1) and at most
  the intent's columns (3 for `NIFTI_INTENT_VECTOR` and `NIFTI_INTENT_RGB_VECTOR`, 4 for
  `NIFTI_INTENT_RGBA_VECTOR`, 9 for `NIFTI_INTENT_GENMATRIX`, 1 otherwise), else
  `mrisReadGIFTIdanum: malformed data array [<k>] in file <file>: num_vertices=<n> num_cols=<c>
  expected nvertices=<nv>, num_cols=<e>`, `NULL`. With a node index this holds too: sparse arrays
  shorter than the surface are refused (FS-390, kept: rule C).
- **Shape** (`NIFTI_INTENT_SHAPE`): without overlays only the first shape array is read (later ones:
  `WARNING: a prior data array of shape data has already been read!  Skipping data in array #<k> in
  file <file>` on standard error); each row's value (as `float`) becomes its vertex's curvature (the
  node index's vertex, or the row's). With overlays every shape array is read: `INFO:
  NIFTI_INTENT_SHAPE data in array #<k> in file <file> saved as MRI` on standard error, the values
  also into a new `MRI_FLOAT` volume of the surface's vertex count by 1 by 1 by 1 frame (column =
  vertex), and an overlay is added: its name the `Name` metadata's last path component (POSIX
  `basename`: trailing slashes removed, `.` for an empty name, `/` for slashes only; a name of 1,024
  bytes or more cut to 1,023, FS-392) without a final `.gii`, no name without the entry; type 100
  (shape), intent `NIFTI_INTENT_SHAPE`, data type the `ShapeDataType` metadata (empty without it:
  FS-391, memory contents in FreeSurfer; 255 bytes of a longer one, FS-391), format `GIFTI_FILE`
  (27), one value per vertex, the volume.
- **Labels** (`NIFTI_INTENT_LABEL`): `parsing dataarray #<k> (NIFTI_INTENT_LABEL) ...` on standard
  output; without a colour table on the surface: `mrisReadGIFTIdanum: NULL colortable`, `NULL`; an
  array gifticlib gave no values (one it could not decode, such as ASCII `UINT32`; FS-396): FreeSurfer
  crashes, by default `mrisReadGIFTIdanum: label data array [<k>] has no data in file <file>`, `NULL`. For
  each vertex (or each node-index row, stopping after the last; the loop also stops once a vertex
  number at or past the vertex count has been visited) the value is the key: FreeSurfer reads the
  array's bytes as 32-bit unsigned integers whatever its type (FS-385; by default the value by its
  type made an `int`); a key among the label table's keys finds the colour entry at the place of
  that key in the surface's colour table, and the annotation is `(b << 16) + (g << 8) + r` of its
  integer colours (with `DIAG_VERBOSE`: `mrisReadGIFTIdanum(): vno: <v>, tkey: <key>, tidx: <label
  index>, name: <name>` on standard output); a key not in the label table gives 0. A key whose place
  the colour table does not have or holds empty (a caller's table, a table made from a colour array
  before, FS-386): FreeSurfer reads outside the table (a crash or an undefined annotation); by default
  0.
- **Vectors** (`NIFTI_INTENT_VECTOR`): each vertex's `dx dy dz` (rows by vertex, the node index not
  used).
- **Colours** (`NIFTI_INTENT_RGB_VECTOR`, `NIFTI_INTENT_RGBA_VECTOR`; only the first three columns
  read): each vertex's red, green and blue (as `float`) become integers: above 1 the value itself (C's
  conversion), else `floor(c * 256)`, at most 255 (FS-17 beyond `int`); the annotation is `(r & 255) |
  (g & 255) << 8 | (b & 255) << 16`. Then the surface's colour table is replaced by one made from the
  distinct annotations (§107.5).
- **A general matrix** (`NIFTI_INTENT_GENMATRIX`): `WARNING: ignoring unsupported data array
  NIFTI_INTENT_GENMATRIX in file <file>` on standard error.
- **Any other intent** (statistics): without overlays only the first such array is read (later ones:
  `WARNING: a prior data array of stat/val data has already been read!  Skipping data in array #<k>
  in file <file>`); each value becomes its vertex's `val` and `stat`. With overlays every such array
  is read (`INFO: <intent> data in array #<k> in file <file> saved as MRI`) into a new one-frame volume
  as for shapes; the first array of each run of one intent starts an overlay (type 200, the intent,
  the file's name, an empty data type, `GIFTI_FILE`, its volume), added to the list when an array of
  another intent starts the next run; the run's later arrays write their values at slice (dense) or
  frame (sparse) number `j - 1` for the run's `j`-th array of their own new volume, which is not kept,
  and the last run is never added. The array that starts a run is written at the number the run before
  has reached (0 where that run has one array). A write outside a volume is fs.mri's
  (`specs/freesurfer-mri.md` §5: `MRIsetVoxVal`, FS-53). **FS-394**, corrected by default: each run (a
  shape array ends one too) is one overlay in the order of the file, the last one included, its volume
  with a frame for each array, in their order.

**107.5 The colour table of a colour array; the duplicate names.** One entry per distinct annotation,
in increasing annotation order, named `Unknown_Label_<k>` (k from 0), its colours the first vertex's
with that annotation (the components as read, each also as `floor(c * 256)` at most 255); its alpha:
FreeSurfer reads it past the three stored components (FS-393: memory contents; larmorx 0). Each
entry printed on standard output: `<k> <name> <annotation> (<r> <g> <b> <a>)`. Version 2, the file's
name. Then the duplicate-name check: for every ordered pair of different places with equal names,
`ERROR: label name '<name>' is duplicated!` on standard output; when any, `CTABfindDuplicateNames:
<pairs / 2> duplicate names found in:` and `  <table's file name>`.

## 108. Validation plan, part 19

The probe's `gii` command (relay 21): an empty work folder with `d`; `Gdiag`'s show and verbose
bits; 1 or 2 GIFTI files (one in 25 random bytes): `srd`'s meshes as coordinate (`FLOAT32` mostly,
`FLOAT64`, `INT32`; NaN, infinite, large and -0 values in heavy cases) and face arrays (`INT32`,
`UINT8`, `FLOAT32`; vertex numbers outside the surface in heavy cases), in either order, one file in
four without them; ASCII, Base64Binary or GZipBase64Binary; one array in twelve column-major; the
coordinates' metadata (hemisphere, all or some of the 19 geometry entries with odd numbers in heavy
cases, centre, group area, 0 to 3 command lines with a wrong count one in five), 0 to 2 coordinate
systems (spaces missing one in twelve); a node index first one case in twelve (all or some vertices);
0 to 3 further arrays: shapes (with or without `Name`, `ShapeDataType`), labels (a label table of 1
to 5 labels, keys repeated or negative now and then, with or without colours; `INT32`, `UINT32`,
`FLOAT32` arrays; keys outside the table), vectors, colours (RGB or RGBA, in [0, 1] or 0 to 300, NaN
and large values in heavy cases), general matrices, runs of 1 to 3 statistics arrays; rows one off
the vertex count now and then; versions `1.0`, `1`, `2.0` or none; cut files in heavy cases. A
surface kept for the reads that pass one (`MRISalloc` of the first file's vertex count, another
count, or none), a caller's colour table one case in three (0 to 6 places, some empty); 1 to 3 reads
(a missing file one in 30; all arrays or one by number, outside the file in heavy cases; flags: pass
the kept surface, ask for overlays, give the colour table). Each read prints NULL, PASSED or NEW
with the surface (counts, type, hemisphere, name, real RAS, geometry, centre, group area, command
lines, Talairach matrix, colour table with each entry's names and colours, but no alpha for a colour
array's table, FS-393; per vertex coordinates, curvature, `val`, `stat`, `dx dy dz`, annotation, face
count; per face its vertices), the kept surface, then the overlays (name, type, intent, data type,
format, values per vertex, volume size and first slice). `srd` reads GIFTI surfaces too. Counted, not
compared: FS-382 to FS-384, FS-386, FS-388, FS-389, FS-391, FS-392, fs.mri's FS-53. FS-387's,
FS-395's and FS-396's cases compare as FreeSurfer's crash. Observed (relay 21): the probe README.

## 109. The GIFTI writers (queue item 3.1-26, its surface part; relay 22)

**109.1 Every file.** A writer builds a GIFTI image of version `1.0` whose metadata holds, in order,
`UserName` (the effective user's name from the password database; absent when it has none),
`Date` (`currentDateTime`: `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` when set, else the local
time as `specs/freesurfer-core.md` gives it) and, for the surface writers when the surface has a
subject name, `SubjectID`. The data arrays follow (§109.2-109.6). Then gifticlib's validity check
with FreeSurfer's version rule (§107.1) and its messages (`whine` on); an invalid image:
`<writer>: GIFTI file <file> is invalid!` on standard error, `ERROR_BADFILE` (-5), nothing written.
Then `gifti_write_image` with the data (gifticlib adds `gifticlib-version` to the image's metadata;
its own messages, e.g. `** failed to open '<file>' for gifti write`); a failure: `<writer>: couldn't
write image`, `ERROR_BADFILE`. The writer's name is `MRISwriteGIFTI` (both forms),
`MRISwriteGIFTICombined` or `mriWriteGifti`. A failure of an array writer returns its error with
nothing written and no further message. Every data array FreeSurfer writes is row-major,
`GZipBase64Binary`, little-endian, without an external file; `FLOAT32` unless said otherwise; its
value count is gifticlib's product of the dimensions (a count of 0, e.g. a surface without
vertices, gives gifticlib's `** bad Dim list in` display and an array the check refuses). The
compressed bytes are zlib's at gifticlib's level: larmorx's zlib-rs may give other bytes for the
same values (compare files by their decompressed values).

A value is stored with the two-dimensional setter (`gifti_set_DA_value_2D(array, row, col, value)`,
`value` a `double`): a one-dimensional array takes column 0 only (another column: `**
gifti_set_DA_value_2D, array dim is 1 but trying to access 2D data element (col=<c>)`, exit 1); an
array of another dimensionality than 1 or 2: `** gifti_set_DA_value_2D, array dim is <n>`, exit 1.
The place: row-major `row * dims[1] + col`, column-major `row + col * dims[0]` (the row and column
exchanged for the check). A row or column outside the dimensions: `** gifti_set_DA_value_2D,
invalid params: dim0_index=<i> (max=<n>), dim1_index=<j> (max=<m>)` on standard error, nothing
stored. The value is converted to the array's type (`FLOAT32` rounded to `float`; the integer types
by C's conversion, x86-64's results beyond their range, FS-17); another type: `**
gifti_set_DA_value_2D, unsupported type <t>-unknown, or can't convert to double`, nothing stored.
A NaN's bits in a `FLOAT32` array (relay 35 of track D, observed): the curvature and statistics
arrays (§109.2), their volume forms (§110) and `mriWriteGifti`'s values keep a `float`'s bits as
they are, a signalling NaN included; the surface's coordinates (§109.3) are quieted as a `float`
becomes a `double` on x86-64 (the quiet bit, `0x00400000`, set; the rest of the payload kept).

**109.2 The intents** (`MRISwriteGIFTI(mris, intent, file, curv_name)`): `NIFTI_INTENT_POINTSET` or
`NIFTI_INTENT_TRIANGLE` write the surface (§109.3), `NIFTI_INTENT_SHAPE` the curvature,
`NIFTI_INTENT_LABEL` the labels (§109.4), `NIFTI_INTENT_RGBA_VECTOR` the annotation's colours, a
statistics intent (`NIFTI_INTENT_CORREL` 2 to `NIFTI_INTENT_LOG10PVAL` 24, `NIFTI_INTENT_ESTIMATE`
1001) the `stat` values; any other intent writes a file with no data array. `MRISwrite` of a name
whose type is GIFTI (§79: `.gii`) writes the surface this way (`NIFTI_INTENT_POINTSET`).
- **Curvature**: one array `NIFTI_INTENT_SHAPE`, one dimension of the vertex count, each vertex's
  curvature. With a curvature file name: `Name` (the name) and `ShapeDataType` from the name, the
  last of these it contains winning: `.thickness` Thickness, `.curv` CurvatureRadial, `.sulc`
  SulcalDepth, `.area` Area, `.volume` Volume, `.jacobian` Jacobian (none of them: no entry).
- **Statistics**: one array of the intent, each vertex's `stat`, with `Intent_code` (gifticlib's name
  of the intent) and, for `NIFTI_INTENT_UNIFORM` (16), `Intent_p1` 0 and `Intent_p2` 1.
- **Colours**: one array `NIFTI_INTENT_RGBA_VECTOR` of the vertex count by 4: each vertex's
  annotation's red (low byte), green and blue bytes, each `(float) b / 255.0` (a `double` division
  stored as `float`), and 1.

**109.3 The surface.** First an array `NIFTI_INTENT_POINTSET` of the vertex count by 3 with one
coordinate system, then an array `NIFTI_INTENT_TRIANGLE` (`INT32`) of the face count by 3. The
coordinate system (`DataSpace`, `MatrixData`, `TransformedSpace`):
- real-RAS surface with a valid volume geometry: `NIFTI_XFORM_SCANNER_ANAT`, `TkrVox2RAS *
  inverse(vox2ras)` of the geometry (§76's space-tag matrices; `MatrixInverse` and `MatrixMultiply` as fs.core
  gives them: a singular geometry ends the program in the multiplication, `MatrixMultiply(): m2 is
  null` with its break line, `error: MatrixMultiply: m2 is null`, exit 252), `NIFTI_XFORM_UNKNOWN`;
- real-RAS surface without one: `NIFTI_XFORM_SCANNER_ANAT`, the identity, `NIFTI_XFORM_SCANNER_ANAT`;
- tkregister surface with a valid geometry: `NIFTI_XFORM_UNKNOWN`, `vox2ras * inverse(TkrVox2RAS)`,
  `NIFTI_XFORM_SCANNER_ANAT`;
- tkregister surface without one: the subject's Talairach transform is read for the output file's
  name (`MRISreadTransform`, §86 and §92: `<output folder>/../mri/transforms/talairach.xfm`, its messages and
  failures, the surface's Talairach matrices replaced when it reads); when the surface then has a 4 x
  4 scanner-to-Talairach matrix (read now or before): `NIFTI_XFORM_UNKNOWN`, that matrix,
  `NIFTI_XFORM_TALAIRACH`; else `NIFTI_XFORM_UNKNOWN`, the identity, `NIFTI_XFORM_UNKNOWN`.
The matrix's 16 `float`s are stored as `double`s, row by row. The coordinates are the vertices'
current `x y z`; the faces their three vertex numbers as stored (not checked).

With a surface name (its file name, not empty), whose parts are searched anywhere in it (C's
`strstr`), the last match winning in each list: `AnatomicalStructurePrimary` (`lh.` CortexLeft,
`rh.` CortexRight), `AnatomicalStructureSecondary` (`.orig`, `.smoothwm`, `.white` GrayWhite;
`.graymid` MidThickness; `.gray`, `.pial` Pial; in this order), `GeometricType` (`.orig`, `.smoothwm`
Reconstruction; `.white`, `.gray`, `.graymid`, `.pial` Anatomical; `.inflated` Inflated; `.sphere`,
`.qsphere` Spherical; `pial-outer` Hull; in this order) on the coordinates, `TopologicalType` (`Cut`
for a patch, else `Closed`) on the faces, `Name` (the surface name) on the coordinates and on the
faces, in that order. With a valid volume geometry, on the coordinates: `VolGeomFname`,
`VolGeomWidth`, `VolGeomHeight`, `VolGeomDepth` (`%d`), `VolGeomXsize` ... `VolGeomC_S` (`%f`, 15
entries in the order x, y, z sizes, then x_r x_a x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s) and
`SurfaceCenterX/Y/Z` (`%f` of the surface's centre). A group-average area not within `FLT_EPSILON` of
0 (NaN included): `TAG_GROUP_AVG_SURFACE_AREA` (`%.20f`). Command lines: `NUM_TAG_CMDLINE` (`%d`)
and each `TAG_CMDLINE#<k>` (at most 1,023 bytes; a missing line `(null)`). `UserName`/`Date`: §109.1.

**109.4 The labels.** The surface's colour table becomes the image's label table: one label per
entry that exists and has a name, in table order: key the entry's place, the name, the entry's
float colours with alpha 1. With `Gdiag`'s `DIAG_VERBOSE`: `[DEBUG] MRISwriteGIFTILabel():
mris->ct->entries=<n>, to_write=<m>` and for each label `[DEBUG] MRISwriteGIFTILabel(): idx=<i>,
name=<name>` on standard output. A table of no labels: `MRISwriteGIFTILabel: colortable is empty!`,
`ERROR_BADFILE`. Then an array `NIFTI_INTENT_LABEL` (`INT32`, one dimension of the vertex count)
with `Name` `node label`, replaced by the second label's name when the table has exactly two labels;
each vertex's value the place of the first entry whose integer colours are its annotation's red,
green and blue bytes (`CTABfindAnnotation`), -1 when none. FS-397: FreeSurfer sizes the table by
the entries that exist, so an entry without a name leaves an unnamed place at the end and the image
is refused (`** invalid nvpair label[<k>]`, then `MRISwriteGIFTI: GIFTI file <file> is invalid!`);
by default the table holds the named entries only (`reproduce`: FreeSurfer's). FS-398: a surface
without a colour table crashes FreeSurfer; by default `MRISwriteGIFTILabel: the surface has no colour
table` on standard error, `ERROR_BADPARM` (-4).

**109.5 Values from a volume** (`MRISwriteGIFTI(mris, mri, intent, file, name, type)`): the surface
(`NIFTI_INTENT_POINTSET`/`_TRIANGLE`) or the labels as above; `NIFTI_INTENT_SHAPE`: one array of the
vertex count with `Name` (the given name, when given) and `ShapeDataType` (the given type, when given,
even empty), the volume's first frame; a statistics intent: arrays with `Intent_code` (and the uniform
range) of the volume's frames; any other intent (colours included): no array. The voxels are taken
slice by slice, row by row, column by column. FS-399: FreeSurfer stores each voxel at the vertex of
its column, so the later rows and slices overwrite the first and a column past the vertex count gives
the setter's message; by default each voxel goes to the vertex of its place in the volume (`column +
width * (row + height * slice)`). FS-400: FreeSurfer writes one statistics array whatever the frames,
holding the last frame (a volume of no frames: one array without attributes, which the check
refuses); by default one array per frame (none for no frames).

**109.6 The combined file** (`MRISwriteGIFTICombined(mris, overlays, file)`): the surface (§109.3),
then each overlay with its intent from its overlay type (the shape types 100 to 104
`NIFTI_INTENT_SHAPE`, 201 to 223 the statistics intents 2 to 24, 224 `NIFTI_INTENT_ESTIMATE`, any
other `NIFTI_INTENT_NONE`, which writes nothing), written as §109.5 with the overlay's volume, name and
data type (an empty data type gives an empty `ShapeDataType`). FS-523: an overlay without its volume
crashes FreeSurfer (after its shape array's attributes and messages; at once for statistics); by
default `MRISwriteGIFTIIntent: the overlay has no values`, `ERROR_BADPARM`. FS-524: an overlay of the
generic statistics type 200 (the GIFTI reader's, §107.4) has no intent, so FreeSurfer drops it; by
default its own GIFTI intent is used when it is a statistics intent.

**109.7 Counting** (`getShapeStatIntentCount(file, &nvertices, &nfaces)`): the file read and checked
as §110.1's steps 1 to 3 (with `getShapeStatIntentCount()` as the name); 0 on a failure. Each array
in order: a `NIFTI_INTENT_POINTSET` array (rows and columns as §107.1) must have at least one row and
3 columns, else `getShapeStatIntentCount(): malformed coords data array in file <file>:
num_vertices=<n> num_cols=<c>`, 0; its rows go to `nvertices`; a `NIFTI_INTENT_TRIANGLE` array
likewise (`malformed faces ... num_faces=<n> num_cols=<c>`; `nfaces`); label, general-matrix, vector,
RGB and RGBA arrays are passed over; every other array counts. The outputs keep their values when no
array sets them.

## 110. GIFTI files as volumes (queue item 3.1-26; relay 22)

**110.1 Reading** (`MRISreadGiftiAsMRI(file, read_volume)`, `MRIread`'s reader of `.gii` names).
1. gifticlib's read with the data; a failure: `MRISreadGiftiAsMRI: gifti_read_image() returned
   NULL` (after gifticlib's messages), `NULL`.
2. A `Version` of `1` becomes `1.0`; none: FS-395 (§107.1).
3. gifticlib's check: `MRISreadGiftiAsMRI: GIFTI file <file> is invalid!`, `NULL`.
4. The intents `NIFTI_INTENT_TIME_SERIES`, `NIFTI_INTENT_SHAPE`, `NIFTI_INTENT_NONE`,
   `NIFTI_INTENT_NORMAL`, `NIFTI_INTENT_LABEL`, in this order: the arrays of the first one the file
   has are the volume's frames. The first array's rows (§107.1) are the vertex count; every further
   array must have that many rows and one column, else `MRISreadGiftiAsMRI: malformed time-series
   data array in file <file>: nvertices=<rows> ncols=<the first array's columns> expected
   num_vertices=<n>` (as `int`s), `NULL`. FS-521: FreeSurfer chooses correctly only when every array
   of the file has that intent (one array of a kind that is not in the list at all, `NIFTI_INTENT_NODE_INDEX`, before or after the overlay, is enough); otherwise it counts the arrays of every intent of the list (applying
   the same size check across them) and then uses an intent read from memory it never wrote (mostly 0, which is
   `NIFTI_INTENT_NONE` itself: the arrays of that intent are read and the other frames stay 0, or, in other runs of the same call, every
   value is 0; the printed name `NIFTI_INTENT_NONE` in both). By default the
   first intent found is chosen and only its arrays counted.
5. No array of these intents: `MRISreadGiftiAsMRI: no overlay data found in file <file>`, `NULL`.
6. `INFO: Found <frames> <gifticlib's name of the intent> DataArray` on standard output.
7. The volume: `<vertices>` columns, 1 row, 1 slice, one frame per array; labels: `MRI_INT` voxels,
   intent `MGZ_INTENT_LABEL` (1), the colour table from the file's label table (§107.3); shapes
   intent `MGZ_INTENT_SHAPE` (2); time series `MGZ_INTENT_TIME_SERIES` (5); the others
   `MGZ_INTENT_MRI` (0), `MRI_FLOAT`; the version `(intent << 8) | 1`. Without `read_volume`: the
   header only (`MRI_FLOAT` whatever the intent, the frames, intent, version, colour table, the
   repetition time). Else each array of the intent in file order fills the next frame: column `v` the
   array's row `v`, column 0 (§107.1's accessor, made a `float`; a label value of -1 stored as 0),
   stored with `MRIsetVoxVal`.
8. The repetition time: the first array's `TimeStep` read by `sscanf("%f")` (unchanged when absent
   or unreadable).

**110.2 Writing** (`mriWriteGifti(mri, file)`, `MRIwrite`'s writer of `.gii` names): one array per
frame, `NIFTI_INTENT_NONE` for a volume of one frame, `NIFTI_INTENT_TIME_SERIES` with `TimeStep`
(`%f` of the repetition time) for several, one dimension, each voxel's value (`MRIgetVoxVal`, as
`float`); §109.1's metadata (no `SubjectID`), check and messages with the name `mriWriteGifti`.
FS-522: FreeSurfer writes the first row of the first slice only (the array's length the width); by
default every voxel, column by column, row by row, slice by slice.

## 111. Validation plan, part 20

The probe's `gwr` command (relay 22): an empty work folder with `d` and `mri/transforms`; `Gdiag`'s
show and verbose bits; a creation-time replacement (a date, empty, a word); 0 to 2 generated GIFTI
files (§108's generator; random bytes one in 20) and a subject's `talairach.xfm` one case in three
(§93's generator); a surface from `MRISalloc` of 0 to 24 vertices and up to twice as many faces
(vertex numbers outside the surface in heavy cases), each vertex's coordinates (`tri`'s, §78), curvature,
`stat` (eighths, NaN and infinities in heavy cases) and annotation (a colour of the case's table or
any 24-bit value, -1 now and then); the surface's name (`lh.white`, `/s/surf/rh.pial`, `lh.inflated`,
`lh.orig`, `rh.sphere.reg`, `lh.smoothwm`, `lh.graymid`, `lh.pial-outer-smoothed`, `rh.qsphere.nofix`,
`x`, empty), subject, patch flag, real RAS, a volume geometry (`tri`'s, §78, singular ones included), centre,
group-average area (0, 1e-8, NaN, sixteenths), 0 to 3 command lines (1,000 to 1,100 bytes in heavy
cases), a 4 x 4 or 3 x 4 Talairach matrix one case in three; a colour table three cases in four (0 to
6 places, some empty, names empty one in eight); 1 to 3 volumes (`MRI_FLOAT`, `MRI_UCHAR`, `MRI_INT`,
`MRI_SHORT`; the vertex count or 1 to 30 columns, 1 to 3 rows and 1 to 2 slices one in four, 1 to 3
frames, a repetition time); then 1 to 4 of `MRISwriteGIFTI` (every intent kind, a curvature name or
none), its volume form, `MRISwriteGIFTICombined` (0 to 3 overlays of shape, generic, specific and
unknown types, with or without a volume), `mriWriteGifti`, `MRISwrite` of a `.gii` name,
`getShapeStatIntentCount` and `MRISreadGiftiAsMRI` (with or without the voxels) on the inputs, on the
files written before, or on a missing file; names in `d`, at the top or in a missing folder. Each
writer's answer and its file (absent: `NOFILE`) with the `UserName` value written `U` and each
`<Data>` payload decoded and inflated (the bytes compared, not zlib's stream); the count with both
outputs; the volume's extent, frames, type, intent, version, repetition time, colour table and
voxels. Counted, not compared: FS-521 (memory never written). FS-398's and FS-523's cases compare as
FreeSurfer's crash; fs.io's FS-214 address written `(nil)` on both sides. Observed (relay 22): the
probe README. The defaults are checked by `tests/gifti_writers.rs` (each against `reproduce`).

## 112. Volumes of one voxel per vertex: autocorrelation and kernel smoothing (queue item 3.1-51; relay 23)

A volume "of one voxel per vertex" has width x height x depth equal to the surface's vertex count
(products in `int`); vertex `v` is the voxel at column `v mod width`, row `(v / width) mod height`,
slice `v / (width height)` (columns fastest). Values are read and written as 32-bit floats at the
voxel's place (FS-525 below); sums are in `double`, each value made `double` first; NaN operands
propagate as x86-64 SSE2 does (the first operand's payload, quieted; 0/0 the default NaN with its
sign bit set), the operand order being the one stated.

**112.1 The vertex-to-voxel table** (`MRIScrsLUT(surf, vol)`): the three lists (column, row, slice)
of the vertices in that numbering; a volume of another voxel count: `ERROR: MRIScrsLUT: surf/src
dimension mismatch.` on standard output, no table (FS-528: FreeSurfer leaks the table it began).
`MRIScrsLUTFree` returns 0.

**112.2 Hop lists** (`SetSurfHopList(centre, surf, n)`): list 0 holds the centre; list `h` (1 to
`n - 1`) holds, in order, the neighbours (each vertex's first `vnum` neighbours, ripped ones
included) of the vertices of list `h - 1`, taken in their list order, that no list holds yet. Then
every listed vertex's `undefval` is set to its list number (the vertices in no list keep theirs).
`SurfHopListFree` returns 0. FS-530: fewer than one hop: FreeSurfer writes into empty lists and the
program crashes; by default refused (`SetSurfHopList: <n> hops: at least 1 is needed` on standard
error, no list).

**112.3 The variance and cross term.** A vertex's sum of squares over the frames,
`s = s + x * x` frame by frame from 0; a vertex whose sum is exactly 0 is skipped (a NaN sum is
not). Its variance `s / nframes`. With a neighbour: frame by frame `q = q + y * y` (the neighbour's
value `y`) and `p = p + x * y`; a neighbour whose `q` is exactly 0 is skipped; otherwise the term
`(p / nframes) / sqrt(nbrvar * vtxvar)` with `nbrvar = q / nframes` (the product in that order;
`sqrt` correctly rounded, no `errno`), added as `term + sum`. A vertex or neighbour is also skipped
when ripped, or when a mask volume is given and its voxel there, frame 0 (`MRIgetVoxVal`, made
`double`) is below 0.5.

**112.4 `MRISar1(surf, src, mask, ar1)`**: `src` not of one voxel per vertex: `ERROR: MRISar1:
Surf/Src dimension mismatch.` on standard output, `NULL`. The output: the given volume, else a new
one-frame `MRI_FLOAT` volume of `src`'s geometry (`MRIcloneBySpace`, zeros). For each vertex in order
(skipped as §112.3), the mean `sum / count` over its first `vnum` neighbours (skipped as §112.3), in
`double`, stored as a float at its voxel, frame 0, when the count is not 0.

**112.5 `MRISarN(surf, src, mask, arN, N)`**: the same with `ERROR: MRISarN: Surf/Src dimension
mismatch.`; the new output has `N` frames. For each vertex (skipped as §112.3): frame 0 set to 1;
its hop lists (§112.2, `N` hops; their `undefval`s set); for each hop `h` from 1 to `N - 1` the mean
term over that list's vertices (skipped as §112.3) stored in frame `h` when any counted. FS-530:
`N` below 1: FreeSurfer crashes at the first vertex not skipped (a new output of `N` frames is made
first: 0 frames for 0, `src`'s frames for a negative `N`); by default refused (`ERROR: MRISarN: <N>
hops: at least 1 is needed` on standard output, `NULL`).

**112.6 `MRISsmoothKernel(surf, src, mask, mrikern, globkern, &shl, out)`**:
1. Both kernels given: `ERROR: MRISsmoothKernel(): cannot spec both mrikern and globkern`, `NULL`.
2. `src` not of one voxel per vertex: `ERROR: MRISsmoothKernel(): Surf/Src dimension mismatch.`,
   `NULL`.
3. No output: a new `MRI_FLOAT` volume of `src`'s geometry and frames; the output `src` itself:
   `ERROR: MRISsmoothKernel(): cannot run in-place`, `NULL`; a given output is not cleared (FS-529,
   kept: the vertices skipped keep its values).
4. `nhops`: the per-vertex kernel's frames, or the global kernel's rows (0 without either);
   `nhops = <n>`. The weights: the global kernel's first column, rows 1 to `nhops` (as `double`).
5. FS-530: `nhops` below 1: FreeSurfer crashes making the hop lists (when it makes them); by default
   refused (`ERROR: MRISsmoothKernel(): <n> hops: at least 1 is needed`, `NULL`).
6. Without hop lists from an earlier call: `Allocating shl <nv>`, the hop lists of every vertex in
   order (§112.2, `nhops` hops, setting `undefval`s), kept for the next call; `Done allocating shl
   <nv>, <s> sec` (`%g` of the elapsed milliseconds / 1000).
7. `Starting loop over <nv> vertices`. For each vertex not ripped or masked (§112.3), each frame:
   over the hops `h` and their vertices not ripped or masked, `k = value * w_h + k` and, for frame 0
   only, `a = |w_h| + a` (`a` kept for the later frames); when any counted, `k / a` stored as a float
   at the vertex's voxel and frame. FS-526: with a per-vertex kernel FreeSurfer reads each vertex's
   weights (voxel `(vertex, 0, 0, h)`) but weighs by the global weights, all 0 then: every stored
   value is 0/0, NaN; by default the vertex's own weights are used. FS-533: hop lists from an earlier
   call with fewer hops than `nhops`: FreeSurfer reads past them; both modes count the missing hops as
   empty (noted).
8. An empty line, `Finished loop over <nv> vertices, <nhops> hops, t=<s> sec`, `vtxval <x>` (`%g` of
   the output's value at column 1031, row 0, slice 0, frame 0). FS-527: for an output narrower than
   1,032 columns FreeSurfer prints another voxel's value (the float at that offset from the first
   row, inside the output's memory) or memory outside it; by default 0 (the other voxel with
   `reproduce`; outside it 0 in both modes).

**112.7 FS-525 and FS-534.** The functions read `src` and write their output as 32-bit floats at
the float offset of the voxel's row (rows stepping by the volume's own voxel size): a volume of
another type gives floats made of other voxels' bytes. By default such a volume is read and written
by value (`MRIgetVoxVal`, `MRIsetVoxVal`); with `reproduce` the bytes FreeSurfer reads and writes.
FS-534: for a type smaller than a float the later places lie past the volume's memory: FreeSurfer
reads memory contents and corrupts memory by writing; with `reproduce` such reads give 0 and such
writes are dropped (both noted).

## 113. Surface RAS to voxel (`mriSurfaceRASToVoxel`; queue item 3.1-51; relay 23)

A process-wide matrix (`VoxelFromSRASmatrix`, unset in FreeSurfer: no program sets it) maps a
surface RAS point `(x, y, z)` to voxel coordinates.
1. At the first call, `FREESURFER_mriSurfaceRASToVoxel_both` set (any value) selects both ways,
   else `FREESURFER_mriSurfaceRASToVoxel_old` the old way alone, else the new way alone; later calls
   keep that choice.
2. The new way applies when chosen and the matrix is real 4 x 4: for rows `i` = 1 to 3,
   `((m[i][1] x' + m[i][2] y') + m[i][3] z') + m[i][4]` in `double`, with `x' y' z'` the point's
   coordinates rounded to `float` and the elements made `double`, the sum rounded to `float`.
3. The old way applies when chosen or when the new way does not: the matrix times the 4 x 1 float
   vector `(x, y, z, 1)` (`MatrixMultiply`, float arithmetic), its rows 1 to 3.
4. With both ways: the two are compared coordinate by coordinate (`a` and `b` agree when the larger
   magnitude is below 1e-6, or when `|a - b|`, in float, is below 1 % of it, compared in `double`).
   FS-531: FreeSurfer prints `<build folder>/utils/mrisurf_metricProperties.cpp:11755 not same answer`
   on standard error and crashes when they agree in any coordinate; by default the message is printed
   when they differ in some coordinate, and the old way's answer returned.
5. The answer (the old way's when it applied): returns `NO_ERROR` (0) with the three coordinates.
6. FS-532: no matrix: FreeSurfer crashes (with the old way alone, `MatrixMultiply`'s refusal of the
   missing matrix ends the program first: `MatrixMultiply(): m1 is null`, its break line, the error,
   exit status 252); a product `MatrixMultiply` refuses (a matrix of other than four columns: its
   messages) crashes it; a product of fewer than three rows is read past. By default no matrix gives
   `mriSurfaceRASToVoxel: no surface RAS to voxel matrix` on standard error and `ERROR_BADPARM`
   without coordinates, a refused product `ERROR_BADPARM` after `MatrixMultiply`'s messages; missing
   rows read as 0 in both modes (noted).

## 114. Validation plan, part 21

The probe's `mpf` command (relay 23): a surface read by `MRISread` from a binary triangle file
(subdivided icosahedra of 42 or 162 vertices on spheres of radius 1, 10 or 100, open grids of 2 to 6
by 2 to 6 vertices, `srd`'s small meshes), 0 to 3 vertices ripped; one case in three
`FREESURFER_mriSurfaceRASToVoxel_both`, `_old` or both set; 1 to 3 volumes (`MRI_FLOAT`, one in six
`MRI_UCHAR`, `MRI_INT` or `MRI_SHORT`) of the vertex count as one column, row or slice, or half
columns by two rows, one in eight a voxel more or fewer, 1 to 4 frames, values 0 (one in five),
eighths in [-2, 2], NaNs and infinities in heavy cases; then 1 to 3 of: `MRIScrsLUT` (the lists or
`NULL`), `MRISar1`, `MRISarN` (1 to 4 hops, 0 or -1 one in eight), `MRISsmoothKernel` (a per-vertex
kernel volume, a global kernel of 1 to 4 rows and 1 to 2 columns, both, or neither; the earlier
call's hop lists reused when they have the hops needed; a new output, a volume of the case (written
in place) or the input itself), `SetSurfHopList` (1 to 5 hops, 0 one in ten), `mriSurfaceRASToVoxel`
(no matrix one in six, else 4 x 4 or 3 to 5 rows by 3 to 5 columns of such values; 1 to 3 points of
quarters or any double). Each prints the volume's frames and every voxel's float bits (or `NULL`), the
lists, the vertices' `undefval`s, the answers and coordinates. `MRISsmoothKernel`'s elapsed times
and its closing value are written `<t>` and `<v>` on both sides (not compared; FS-527 is checked by
the defaults' tests). Counted, not compared: FS-534 (memory contents), FS-533 (never generated),
fs.mri's FS-53. FS-530's, FS-531's and FS-532's cases compare as FreeSurfer's crash. Observed
(relay 23): the probe README. The defaults are checked by `tests/props9_defaults.rs`.

## 115. Edges, corners and their measurements (queue item 3.1-51's leftovers; relay 24)

Behaviour of the surface's edge and corner tables and of the face, edge and corner measurements
without their gradients (FreeSurfer's `MRIScountEdges`, `MRISedges`, `MRIScorners`,
`MRISfaceNormalFace`, `MRISfaceMetric`, `SurfGradUnitVector`, `MRISedgeMetric(Edge)`,
`MRIScornerMetric(Corner)` with their gradient argument 0; fs.surf adds the gradients).

- **Edge count**: for every vertex, its first `vnum` neighbours whose number is at least its own.
- **Edge table**: that many edges, all fields zero, then filled vertex by vertex (vertex order, then
  neighbour order): edge `(v0, v1)` for each neighbour `v1 >= v0`. Its two faces are the faces of `v0`
  (in `v0`'s face order) that are also faces of `v1` (in `v1`'s order), found by a double loop. A
  third such face prints `ERROR: MRISedges(): too many faces: <v0> <v1> n=<i>, m=<j>, k=2` and the
  table stops (return 1); fewer than two prints `ERROR: MRISedges(): not enough faces <v0> <v1>
  k=<k>` and stops (return 1). On a stop the edge being built keeps what it has, the later edges stay
  zero (vertex 0 to vertex 0, faces 0 and 0), and no vertex gets its edge numbers (FS-535). Fields:
  `vtxno[0..1]` the ends, `vtxno[2]` (`[3]`) the first vertex of face 0 (face 1), in the face's order,
  that is neither end (0 when none); `corner[n][k]` the position (0 to 2) of `vtxno[n]` in face `k`
  (first match), except `corner[2][1]` and `corner[3][0]`, which are 9; before that fill, for each
  face `k` found, `corner[k][0]` and `corner[k][1]` are set from the face's first two positions only
  where they hold `v0` or `v1` (only visible where the later fill finds nothing). After a complete
  table every vertex gets `vtotal` edge numbers (zeros), and for every edge the entry of each end
  whose neighbour is the other end is the edge's number. Returns 0.
- **Corner table**: nothing when it exists; the edge table first when there is none; three corners
  per face (face order; corner `k` has vertices `v[k]`, `v[k+1]`, `v[k+2]`, wrapping), `cornerno`,
  `faceno`; for each of its two edges (vertex 0 to 1, 0 to 2): among vertex 0's first `vtotal`
  neighbours the first equal to the other vertex gives the edge (vertex 0's edge number there) and
  the direction (+1 when the edge's first end is vertex 0, else -1); none found prints
  `MRIScorners(): ERROR: could not find an edge for corner <c>, edge <e>, <v0>-><v>` (edge and
  direction 0). FS-535: a vertex without edge numbers (the table stopped) makes FreeSurfer crash
  (`reproduce`: the crash, signal 11); the default prints `ERROR: MRIScorners(): the surface's edges
  are not built (MRISedges failed): no corners`, leaves no corner table (0 corners) and returns 1.
- **Face normal**: a face outside `0..nfaces` prints `MRISfaceNormalFace(): faceno = <f> (0,<n>)`
  and returns 1. Else, in x87 extended precision (64-bit significand, round to nearest even, the
  x87's NaN rules: of two NaNs the quiet one, else the larger significand; the vertex coordinates
  are floats, the first vertex's and the third's taken as signalling-kept memory operands, the
  second's loaded): `a = p1 - p0`, `b = p2 - p1`; when the test vertex (default -1) is 0, `a -= d`;
  1: `a += d`, `b -= d`; 2: `b += d` (`d` the three extended test deltas, default zeros);
  `c = (a_y b_z - a_z b_y, a_z b_x - a_x b_z, a_x b_y - a_y b_x)`, `L = sqrt((c_x^2 + c_y^2) + c_z^2)`;
  the caller's length gets `L` (as a double) and its 3 x 1 matrix `c` (as doubles, the matrix made
  when absent) when asked; the face's normal (a 3 x 1 matrix, made when absent) `c / L` rounded to
  doubles. Returns 0. The face metric does every face in order and returns 0.
- **Unit vector**: `w = v1 - v0` in extended precision (doubles; `v1` a memory operand, `v0`
  loaded), `L = sqrt((0 + w_x^2 + w_y^2) + w_z^2)` extended; `L == 0` gives `u = 0`; else
  `u = w / L` rounded to doubles; returns `L`.
- **Edge measurement**: length (the unit vector's `L` as a double) and `u` from the two ends'
  current coordinates (floats as doubles); `area[k]` the faces' areas (floats as doubles),
  `maxarea` the first when it is larger, else the second; `dot` the dot product of the two faces'
  normals (fs.core's `DVectorDot`); `|dot| > 1000` (the dot product's -10e10 for a missing normal)
  prints `ERROR: MRISedgeMetricEdge(): edgeno=<e> DoGrad=0`, `   vno0=<a> vno1=<b> fno0=<f> fno1=<g>`
  and then (normals present) `   f0->norm (<x>,<y>,<z>) f0->norm (<x>,<y>,<z>)` (`%f`) and
  `   break <source>/utils/surfgrad.cpp:462`, returning 1; with a normal missing FreeSurfer crashes
  before that third line (FS-538, `reproduce`); the default computes a missing normal (as above)
  before the dot product. Otherwise `dot` clamped to [-1, 1] and `angle = acos(dot) * 180 / pi`
  (the product first, then the division; `acos` correctly rounded, glibc's default NaN for an
  argument beyond 1: FreeSurfer's glibc `acos` differs in the last bit on some arguments, GLIBC-07,
  kept so by the user's decision of 2026-11-04). The edge metric does every edge in order (0).
- **Corner measurement**: `dot = ((u1x d1)(u2x d2) + 0)`, then `+ (u1y d1)(u2y d2)`, then
  `+ (d2 u2z)(d1 u1z)` (doubles; `u1`, `u2` the corner's edges' unit vectors, `d1`, `d2` their
  directions; each new product is the first operand of its addition, the earlier sum the second);
  `angle = 180 acos(dot) / pi` as above (`dot` not clamped: beyond 1 gives the default NaN). The
  corner metric builds the corner table when absent, then does every corner; returns 0.

## 116. Surface statistics, the edge overlay, the quality summaries, curvature averaging, the middle of the grey matter (relay 24)

- **Statistics** (`[n, mean, stddev, min, max]`, fs.core's `DListStats`; `None` after its
  `ERROR: DListStats() nlist = 0` when nothing is kept): an element is kept when none of its
  vertices is ripped or has a mask value (voxel `(vno, 0, 0, 0)`, a float as double) below 0.5.
  *Triangle areas*: `MRIScomputeMetricProperties` first; the faces' areas (3 vertices).
  *Edges* (`metricid` 0 length, 1 dot, 2 angle): the edge table when absent,
  `MRIScomputeMetricProperties`, the edge measurement, then the 4 vertices of each edge; another
  `metricid` prints `ERROR: MRISedgeStats() metricid <m> unrecognized` at the first kept edge and
  gives `None`. FS-538: FreeSurfer measures the hinges on the faces' last normals (stale after the
  vertices move; none yet: crash); the default computes every normal for the current coordinates
  first (a notice when one changes or was missing). *Corners* (0 dot, 1 angle): the corner table
  when absent, `MRIScomputeMetricProperties`, the corner measurement, the 3 vertices of each corner;
  another `metricid` prints `ERROR: MRIScornerStats() metricid <m> unrecognized`. FS-537:
  FreeSurfer reads the edges' unit vectors from the last edge measurement (stale after the vertices
  move; none yet: zeros, every corner 90 degrees); the default computes the edges' lengths and unit
  vectors for the current coordinates first (a notice when one changes).
- **Edge overlay** (`MRISmaxEdgeStatToOverlay`): the face metric, the edge table when absent,
  `MRIScomputeMetricProperties`, the edge measurement; a float volume of `nvertices` x 1 x 1 (zeros);
  for each edge whose first 2 (length) or 4 (dot, angle) vertices are all kept: the value (length,
  dot or angle; another `metricid` prints `ERROR: MRISmaxEdgeStatToOverlay() metricid <m>
  unrecognized` and gives `None`), written (as a float) at each of the edge's two ends whose current
  value is smaller in magnitude (`|current| < |value|`), added to a double sum (`sum + value`) and
  counted; prints `MRISmaxEdgeStatToOverlay(): metric <m>   avg <sum / count>` (`%g`: `-nan` when no
  edge counts). Returns the volume.
- **One-line summary** (`MRISprintSurfQualityStats(fp)`): the triangle areas, the corner angles
  (degrees), the edge lengths and the hinge angles (degrees), computed in that order, then for each
  the mean, stddev, min and max as `%7.5f ` and one more space after each group, and a newline;
  returns 0. **Table** (`MRISprettyPrintSurfQualityStats(fp)`): the face metric first, the same four
  statistics, then the lines `Area   `, `Corner `, `Edge   `, `Hinge  ` followed by the count
  (`%7d`), mean and stddev (`%8.5f`), min (`%8.6f`) and max (`%8.4f`), single spaces between;
  returns 0. FS-536: when a statistic is `None`, FreeSurfer writes the groups (lines) before it and
  crashes (`reproduce`); the default writes nothing of the summary and returns 1.
- **Curvature averaging** (`MRISaverageCurvatures(n)`): `n` passes; in each, for every unripped
  vertex in order, `curv` plus its unripped 1-hop neighbours' curvatures (float sum from its own,
  each neighbour added to the sum as `sum + c`), divided by their count plus one (a float count from
  0, `count + 1` per neighbour, then `+ 1`), stored aside; then copied to the unripped vertices.
  Then the curvatures' extremes (`min_curv`, `max_curv`, as `mrisComputeCurvatureMinMax`).
- **Middle of the grey matter** (`mrisFindMiddleOfGray`): the averaging with 3 passes; the current
  coordinates saved as the temporary set; the original set restored; `MRIScomputeMetricProperties`;
  every unripped vertex moved (as `MRISsetXYZ` from line 13221) to `x = (t n_x) + orig_x`,
  `y = (n_y t) + orig_y`, `z = (n_z t) + orig_z` with `t = 0.5 curv` (floats, operands in that
  order: the product first in each addition).

## 117. Validation plan, part 22

The probe's `mpg` command (relay 24): `mpf`'s surfaces (icosahedra, closed; open grids of 2 to 5 by
2 to 5 vertices and `srd`'s small meshes, whose edge tables stop) read by `MRISread`, 0 to 3
vertices ripped (one case in four); curvatures (eighths in [-2, 2], NaNs and infinities in heavy
cases) in half the cases; a mask (none in half the cases, else one voxel per vertex, one more or
fewer one in six) of 0, 1, 0.5, 0.25 or 2; the face normal's test vertex -1 (seven cases in eight)
or -1 to 3 with sixteenths as deltas; then 1 to 5 of: the edge count, the edge table (the edges and
every vertex's edge numbers or `N`), the corner table, the face metric (every normal or `N`), one
face normal (faces -1 and `nfaces` one in eight; the length and the matrix asked or not), the edge
metric (the table first when absent), the corner metric, the three statistics (with or without
the mask; metric ids out of range one in ten), the overlay, the two summaries, the curvature
averaging (0 to 3 passes), the middle of the grey matter, a vertex moved, `MRIScomputeMetricProperties`.
Each prints its numbers' bits or text. Comparison: `reproduce` gives FreeSurfer's lines except
those whose only differences are numbers at most 2 units in the last place apart from glibc's
`acos` (counted apart, the check's `reproduce_differ_acos_last_bits`); FS-535's, FS-536's and
FS-538's crashes compare as FreeSurfer's crash. Observed (relay 24): the probe README. The defaults
are checked by `tests/props10_defaults.rs`.

## 118. A surface's RAS and a volume's voxels: the maps and the cached conversions (fs.surf's piece taken early; relay 32 of track D)

The matrix of a surface and a volume, *surface RAS to voxels*, and the two direct conversions
(`MRISsurfaceRASToVoxel`, `MRISsurfaceRASFromVoxel`) are `specs/freesurfer-io.md`'s (the label
conversions' section): the surface's volume geometry when it is valid, else the volume, gives the
tkregister-to-scanner matrix; the volume's scanner-to-voxel matrix times it, in `float`. A point
`(r, a, s)` goes through a matrix as the `float` vector `(r, a, s, 1)` (each coordinate rounded to
`float`; the product in `float`, `specs/freesurfer-maths.md`), its first three elements returned
as `double`s; a missing matrix ends the program (`MatrixMultiply(): m1 is null`, its break line,
the error, status 252).

- **A map** (`MRIS_SurfRAS2VoxelMap`) holds a volume's header and a matrix. *Loading* it for a volume
  and a surface (`MRIS_loadRAS2VoxelMap(map, mri, mris)`): when it holds a header that compares
  equal to the volume's (`specs/freesurfer-volume.md`'s header comparison: voxel sizes, field of
  view, thickness, pixel size, starts and ends, TR, TE, TI, direction cosines and centre within
  `FLT_EPSILON`, the flip angle likewise, `ptype`, location and `ras_good_flag` exactly), nothing;
  otherwise the header and matrix are dropped, a copy of the volume's header is kept and the matrix
  of the volume and the surface is made. *Making* one (`MRIS_makeRAS2VoxelMap(mri, mris)`): an empty
  map, loaded. *Using* it (`MRIS_useRAS2VoxelMap(map, mri, r, a, s)`): the point through its matrix
  (the volume is not read). *Unloading* and *freeing* drop it.
- **FS-604.** The comparison ignores the volume's extent (which places its centre voxel) and the
  surface, so FreeSurfer keeps a matrix made for another surface whose volume geometry differs, for a
  volume of another extent whose header was copied from the first (a new volume's starts, ends and
  field of view follow its extent, so it compares different), or for a header within `FLT_EPSILON`: later points land in the wrong
  voxels. By default, when the header compares equal but the exact geometry the matrix depends on
  (the volume's extent, voxel sizes, direction cosines and centre; the surface's too when its
  geometry is valid) is not the one the matrix was made from, the matrix is made again when it would
  differ (noted; a computation that would end the program counts as differing and ends it as a fresh
  load would); `reproduce` keeps it.
- **The cached conversion to voxels** (`MRISsurfaceRASToVoxelCached(mris, mri, r, a, s)`): one map
  for the whole program, loaded for the call's volume and surface, then used; returns `NO_ERROR`.
- **The cached conversion from voxels** (`MRISsurfaceRASFromVoxelCached(mris, mri, x, y, z)`): one
  matrix for the whole program, the inverse of *surface RAS to voxels* made at the first call (one
  that cannot be inverted leaves none, so the next call makes it again; the product then ends the
  program); the voxel through it. **FS-605.** FreeSurfer keeps the first call's matrix for every
  later surface and volume; by default it is made again when the geometry (as for FS-604) changes
  and it would differ (noted); `reproduce` keeps it.

## 119. Validation plan, part 23

The probe's `fli` command (relay 32 of track D): one or two surfaces read by `MRISread` (`d/lh.s0`
and `d/lh.s1`: icosahedra subdivided once or twice on spheres of radius 2 to 6 mm, open grids of 2
to 5 by 2 to 5 vertices, `srd`'s small meshes scaled into 8 mm; moved by quarters up to 3 mm; one
case in eight a face's second corner moved onto its first; the second surface most often the first
shrunk to 0.5, 0.6 or 0.75 about its offset), each with a volume geometry of the case (valid four
times in five; 8 to 20 voxels a side; sizes 1, 0.5, 2, 1.5, 0.75, isotropic half the time; LIA, RAS,
LPS, a permutation or a rotation by (0.6, 0.8) about S, one in 40 a singular frame; centres in
eighths up to 8 mm; zero sizes and NaN or infinite centres in heavy cases), `Gdiag`'s show and
verbose bits one case in eight, `Gdiag_no` 1 one case in eight; 1 to 3 volumes (`uchar` four in
seven, else `int`, `float`, `short`; the first surface's geometry, the same with another extent, or
their own; zeros, or the pattern `(c + 2 r + 3 s + k) % 4`); then 1 to 4 of: the four conversions
(sixteenths up to 10 mm, special values in heavy cases), a map made and used, loaded again for
another pair and used, the shell (a new volume, or another volume of the source's extent four
times in five; cleared or not), the ribbon (the last surface inside, the first outside), the
bounding volume, the interior (new or into a volume of the case) and the bounding volume filled
(`specs/freesurfer-filter.md` §33); each prints its coordinates' bits, or the volume (extent,
type, frames, geometry, `ras_good_flag`, the voxels' bits as runs). `MRISfillInterior`'s elapsed
time is written `<t>` on both sides. `real.py` runs the interior, the ribbon and the filled
bounding volume on three recorded heads (§34 of the filter spec). Observed (relay 32): seeds 7, 13
and 17, 100 cases each: 0 different with `reproduce`; the default different only with notices
(FS-604, FS-605, FS-608).

## 120. The signed distance volume, the label masks, the edge marks, the laminar fractions and the outside distance map (the rest of queue item 3.1-51; relay 33 of track D)

**120.1 The other face of an edge** (`findOtherEdgeFace(mris, fno, vno, vn1)`): the first face in
`vno`'s face list (its first `num`) other than `fno` that `vn1`'s face list also holds; `fno` itself
when there is none (an edge of one face).

**120.2 The signed distance volume** (`MRISbinarizeVolume(mris, region, resolution, distance)`):
`region` is a box in tkregister RAS (`x, y, z` its low corner, `dx, dy, dz` its size, integers in
mm). Single precision throughout; `MIN(a, b)` is `a < b ? a : b` and `MAX(a, b)` is `a >= b ? a :
b`; C's `(int)` truncates (a NaN or a value beyond `int` gives `INT_MIN`).

- `resolution` below 1 becomes 1 and `distance` below 2 becomes 2 (a NaN stays); `delta = (int)
  (distance / resolution)`, at least 2.
- The volume: floats, `(int) ceilf(dx * resolution)` by `(int) ceilf(dy * resolution)` by `(int)
  ceilf(dz * resolution)` voxels (§§ of `specs/freesurfer-mri.md` for the allocation and its
  messages); then `mri volume size : <w> by <h> by <d> (resolution = <(int) resolution>)` and a
  newline on standard error. Its `xstart`, `ystart`, `zstart` are the region's corner (as floats)
  and its `xsize`, `ysize`, `zsize` are `resolution`: here voxels per mm, so voxel `i` is at
  `xstart + i / xsize` (`(float) i / xsize`) and a point `x` at voxel `(int)((double)(xsize * (x -
  xstart)) + 0.5)` (the product in single precision, the sum in double). Every voxel 1000.
- Every face's normal and original area are computed and stored in the face-normal cache (§27, as
  "compute the normal": nothing deferred after).
- For each face (face order), with corners `p0, p1, p2` (current positions): the bounding box of the
  corners per axis (`MIN(p0, MIN(p1, p2))`, `MAX(p0, MAX(p1, p2))`) taken to voxels as above, the low
  corner less `delta`, the high plus `delta` (wrapping `int` arithmetic), clamped to the volume
  (`low >= 0 ? low : 0`, `high < n - 1 ? high : n - 1`). The face's normal `nf` (cache); the edges
  `e0 = p1 - p0`, `e1 = p2 - p1`, `e2 = p0 - p2`; `n_k = nf x e_k` (`(a1 b2 - b1 a2, a2 b0 - b2 a0,
  a0 b1 - b0 a1)` for `a x b`); each edge's pseudo-normal `ne_k = nf + n_other` (componentwise,
  `n_other` the cached normal of the edge's other face by 120.1: `ne_k = 2 nf` for an edge of one
  face); the corners' pseudo-normals `nv_k` (§99.10, verbose 0).
- For each voxel of the box (z outermost, then y, then x), its point `q`; `w_k = q - p_k`; `val_k =
  w_k . n_k` (dot products `(a0 b0 + a1 b1) + a2 b2`). When all three `val_k >= 0`: the distance is
  `nf . w` with `w = (w0 + w1 + w2) / 3` componentwise (`(w0 + w1) + w2`, divided by 3). Otherwise
  the distance starts at 1000 and, for `k = 0, 1, 2` in turn when `val_k <= 0`, with `a = w_k`, `b
  = w_(k+1)` (the edge's second corner's; `w0` after `w2`), `t = a . e_k`:
  - `t < 0`: `d = |a|` (`sqrtf` of `(a0 a0 + a1 a1) + a2 a2`), its sign from `nv_k . a`;
  - `t < e_k . e_k`: `d = sqrtf(MAX(0, |a|^2 - t t / |e_k|^2))` (the squares as sums of squares),
    its sign from `ne_k . a`;
  - otherwise: `d = |b|`, its sign from `nv_(k+1) . b`;
  and the distance becomes `MIN(|distance|, d)`, negated unless the sign's dot product is above 0.
  The voxel takes the distance when `|distance| < |voxel|` (so a NaN never enters the volume).
- The volume is returned (the caller frees it).

**120.3 The label masks.** `MRISmaskLabel(mris, area)`: for each of the label's first `n_points`
points, its vertex's values `curv`, `stat`, `val`, `imag_val`, `val2`, `valbak`, `val2bak` set to
0. `MRISmaskNotLabel(mris, area)`: the label's vertices marked (1); every vertex not marked gets
those values 0; then the label's vertices' marks set to 0. Both return 0 (`NO_ERROR`). FS-611: a
point naming no vertex of the surface (-1, as a volume label's points do, or a number at or beyond
`nvertices`): the official code writes outside the surface's vertices; both modes leave the point
out (noted). FS-612: in `MRISmaskNotLabel` a vertex marked before the call keeps its values, and a
label vertex marked before ends unmarked: kept in both modes (rule C), noted.

**120.4 The edge marks** (`MRISmarkEdge(surf, mask, metricid, thresh, FillHoles)`): the face
metric (§115), the edge table when there is none (§115), the metric properties, the edge metric
(§115); every unripped vertex's mark cleared. Then for each edge (edge order): skipped when one of
its vertices (its two ends for `metricid` 0, all four for the others) is ripped or, with a mask (a
volume of one voxel per vertex), has a mask value below 0.5 (§116's mask reads). `metricid` 0
marks its two ends when its length is below `thresh`; 1 its four vertices when `|dot| > thresh`; 2
its four vertices when its angle (degrees) is above `thresh`; each edge marked counts 1. Another
`metricid` prints `ERROR: MRISmaxEdgeStatToOverlay() metricid <m> unrecognized` and a newline on
standard output at the first edge not skipped and returns -1. Returns the count. `FillHoles` other
than 0 then fills the holes of the marks (the surface clusters, `MRISfillHoles`: queue item 3.4-03
and 3.4-04) and adds the vertices filled; this part comes with them.

**120.5 The laminar volume fractions** (`MRIcomputeLaminarVolumeFractions(mris, resolution, src,
fractions)`): the current positions saved (`TMP2_VERTICES`). `nvox = nint(MAX(MAX(xsize /
resolution, ysize / resolution), zsize / resolution))` (`src`'s sizes; double); with `Gdiag`'s
verbose bit `packing each voxel with <(int) nvox^3> voxels to compute laminar fractions` and a
newline on standard output. The layer volume: `src` upsampled `nvox` times (`MRIupsampleN`,
`specs/freesurfer-volume.md`); a clone of it for the pial interior. The white interior: positions
restored from `WHITE_VERTICES`, metric properties, `MRISfillInterior(mris, resolution, layers)`
(`specs/freesurfer-filter.md` §33). The pial interior: positions from `PIAL_VERTICES`, metric
properties, `MRISfillInterior` into the clone. Then `tmp = MRInot(layers)`, `MRIand(pial, tmp,
tmp, 1)`, `tmp`'s voxels equal to 1 set to 2 (`MRIreplaceValuesOnly`), `tmp`'s voxels of label 2
copied into `layers` (`MRIcopyLabel`), `layers`' voxels equal to 0 set to 3; the voxel-to-voxel
matrix from `layers` to `src` (`MRIgetVoxelToVoxelXform`); without `fractions` a float volume of
`src`'s extent, 3 frames, with `src`'s header; `MRIcomputeVolumeFractions(src, vox2vox, layers,
fractions)`. Then the saved positions restored (`TMP2_VERTICES`) and the metric properties computed.
Returns `fractions` (the given one or the new). FS-613: the official code keeps the first call's
white interior for the whole program and copies it into every later call's layer volume (no white
restore, metric properties or interior then: `MRIcopy` into a layer volume of another extent follows
that function's rules, FS-163); `reproduce` does so; the default computes each call's own (noted at
every later call in both modes).

**120.6 The label's box** (`mriFindLabel(mri, label, offset)`, the outside distance map's): over
`mri`'s voxels (z outermost), those whose byte equals `label` (FS-609 for a volume not of bytes, as
`specs/freesurfer-filter.md` §35), each taken to tkregister RAS (`MRIvoxelToSurfaceRAS`): the
smallest and largest coordinates (double; starting at 100000 and -100000). None ends the program:
`No labels <n> could be found in the volume` and a newline (status 1): FS-610, the official code
names the count (0); the default names the label, `reproduce` 0. The box: `x = (int) floor(xmin -
offset)`, `dx = (int) ceil(xmax - xmin + 2 offset)`, the same for y and z (double).

**120.7 The outside distance map** (`MRISextractOutsideDistanceMap(mris, src, label, offset,
resolution, max_distance)`): `resolution` below 1 becomes 1, `max_distance` below 1 becomes 1,
`offset` below 0 becomes 0. The label's box (120.6); the signed distance volume over it at
`resolution` with distance 5 (120.2, its message printed); a float volume of its extent and header,
all 0; the march within the label to the limit `2 * resolution * max_distance` (single precision;
`specs/freesurfer-filter.md` §35, its distance map the signed distance volume); then every voxel
whose signed distance is below 0 set to -0.1 (single). Then for each vertex: `curv = 1`; for `n = 0`
to 4, `t = (float)(n * 0.1)`, the point `(1 - t) * white + t * pial` per axis (single; the white and
pial positions), its voxel as in 120.2; a voxel outside the volume is passed; the first voxel inside
whose value over `resolution` (single) is at least 0 gives `curv = MIN(value, max_distance) /
max_distance` and ends the search.

## 121. Validation plan, part 24

The probe's `bvl` command (relay 33 of track D): a surface read by `MRISread` (`d/lh.s0`:
icosahedra subdivided once on spheres of radius 2 to 6 mm or twice of 3 or 4.5 mm, open grids of 2
to 4 by 2 to 4, `srd`'s small meshes scaled into 8 mm; moved by quarters up to 2 mm), its white
positions those read, its pial positions a second surface's (half the cases: the first grown by
1.2, 1.4 or 1.6 about its offset, or moved by 0.5 mm one time in five) or the white ones; a volume
geometry of the case (as §119); every vertex's values `curv = (v + 1) / 4`, `stat` to `val2bak` that
plus 1 to 6; up to 3 vertices marked one case in three; a label of up to 8 vertex numbers; `Gdiag`'s
verbose and show bits one case in eight, `Gdiag_no` 1 one case in eight; 1 or 2 volumes (bytes
mostly, else floats or ints; most often the surface's extent and geometry, else their own; zeros,
the pattern `(c + 2 r + 3 s + k) % 4`, or a ball of label 1 to 3 about the centre, radius 2 to half
the smallest extent less 2; now and then the second a float volume of the first's extent with 3
frames); then 1 to 3 of: the signed distance volume (resolutions 0.5, 1, 1.5, 2, a NaN in heavy
cases; distances 1, 2, 3, 5; the region the surface's box widened by 0 to 3 mm, one size in 30 zero),
the outside distance map (a ball's volume and label mostly; offsets 0 to 2, -1 or 3 one time in
ten; resolutions 0.5, 1, 2; distances 0.5 to 3), the two label masks, the laminar fractions (one
resolution per case, 0.5, 1 or 2; a new volume or the float one); each prints the volume (as §119,
then `xstart`, `ystart`, `zstart`), the vertices' values and marks, or the vertices' `curv`; the
fractions are followed by every vertex's position. The `mpg` command (§117) gained `mke` (120.4,
`FillHoles` 0; `metricid` 0 to 2, -1 or 3 one time in ten; thresholds in mm, of the dot product or
degrees; with or without the mask). Expected: every line identical under `reproduce` except the
cases noted FS-614 (counted, not compared); the default identical but where a noted defect it
corrects changed the result (FS-609, FS-610, FS-613). Observed (relay 33): `bvl` seeds 7, 13 and
17, 200 cases each: 0 different with `reproduce` (16 to 20 counted per seed), the default
different only with notices; `mpg` (with `mke`) seeds 7, 13 and 17, 200 cases each: 0 different
beyond one case per seed of glibc's `acos` last bits (§117).

## 122. Curvature files by name (queue items 3.1-47 and 3.1-48; relay 35 of track D)

**122.1 Writing** (`MRISwriteCurvature(mris, name, curv_name)`, `curv_name` absent by default).
The file and its type are those of §80's curvature writer's name (`MRISwriteCurvature_getfilename`,
FS-126 for names of 1,024 bytes or more, `FS_GII`'s rule). With `Gdiag`'s show bit: `writing
curvature file <file> type <type>` (standard output, the type as a number) first. Then by type:
- MGH (3: `.mgh`, `.mgz`) or NIfTI (`.nii`, `.nii.gz`): a float volume of `<vertices>` x 1 x 1, one
  frame, voxel `v` the curvature of vertex `v` (its bits as they are), its version `(2 << 8) | 1`
  (the shape intent; an MGH file writes it in its header's first `int`), written by `MRIwrite` (the
  volume formats' own rules: `specs/freesurfer-io.md` §84); `MRIwrite`'s status returned. A surface of
  no vertex gives the volume's message `MRI::Shape::Shape(): volume size must be greater than 0 in
  every dimension` and whatever the writer does with it.
- VTK: §54's VTK surface writer, then its curvature appender, on the same name (their messages);
  `NO_ERROR` (0) whatever they gave.
- ASCII (`.asc`): §57's text curvature writer's status.
- GIFTI: §109's writer with `NIFTI_INTENT_SHAPE` (2005) and `curv_name`; its status.
- any other name (the new binary format): the file created (`wb`); the bytes `ff ff ff`, the vertex
  count, the face count and 1 as big-endian 32-bit integers, then each vertex's curvature as a
  big-endian 32-bit float with its bits as they are; `NO_ERROR`. A file that cannot be created:
  the text of `errno` (`error: <text>`) then `MRISwriteCurvature: could not open <file>` as an error
  (`specs/freesurfer-core.md` §2's `ErrorPrintf` form), `ERROR_NOFILE` (-1), nothing written.

**122.2 Reading** (`MRISreadCurvatureFile(mris, name, curvmri, overlays)`, both last absent by
default). The file and its type are those of §80's curvature reader's name
(`MRISreadCurvatureFile_getfilename`, FS-126, FS-148, `FS_GII`'s rule). By type:
- VTK: §62's VTK reader into the surface (its counts and faces must be the file's; its coordinates
  kept; the fields' values in `curv` and `val`); `curvmri` is not given to it. No surface back
  (an error, its messages printed): `ERROR_BADFILE` (-5); else `NO_ERROR`.
- MGH, NIfTI, or the new binary format: §122.3.
- ASCII: §57's text curvature reader with `curvmri`; its status.
- GIFTI: §107's reader with the surface given and the overlays' list (`-1`: every array, no colour
  table): a file of shapes fills the surface's curvature (and the list); a surface file makes a new
  surface, which the caller never sees (its own surface as the reader left it). No surface back:
  `ERROR_BADFILE`; else `NO_ERROR`.
- anything else: §58's old binary format reader with `curvmri`; its status.

**122.3 A volume of values.** The frame read is `MRISgetReadFrame()`'s (§47: the frame set, else
`MRIS_READVAL_FRAME` read as a decimal number, else 0). The volume: for MGH and NIfTI the whole
volume as `MRIread` reads it (below); for the new binary format `specs/freesurfer-io.md`'s curvature-as-volume reader (`MRISreadCurvAsMRI`)
(`<vertices>` x 1 x 1). Nothing read: `ERROR_BADFILE`. A frame not below the volume's frame count:
`ERROR: attempted to read frame <f> from <file>` and `  but this file only has <n> frames.`
(standard output), `ERROR_BADFILE`. The volume's width x height x depth (32-bit integer product)
not the surface's vertex count: `ERROR: number of vertices in <file> does not match surface
(<n>,<vertices>)` (standard output), status 1. Else each voxel of that frame, slices outermost,
then rows, then columns, goes to the next vertex's `curv` (as a `float`, its bits kept), and, given
`curvmri`, to `curvmri`'s voxel at the same column, row and slice of frame 0 (a type smaller than
float clamps and rounds as a voxel store does; a voxel outside `curvmri`'s extent is memory the
program does not own: fs.mri's FS-53, nothing written in either mode); the surface's `max_curv`
and `min_curv` from the values (the first voxel starts both; a NaN never replaces either after
that; 10,000 and -10,000 when the volume has no voxel); `NO_ERROR`. A negative frame reads before
the volume's first frame (FS-52 or FS-53).

**The surface's `max_curv` and `min_curv`** come from the volumes above, the old binary format and VTK files only: a text or a GIFTI file
leaves them as they were (0 and 0 after `MRISread`) (**(observed)**).

**122.4 `MRIread`** as the MGH and NIfTI branch uses it: a name holding `*` becomes the first path
the C library's `glob` finds for it (sorted; none: the name as it is); the volume is read with every
frame and its voxels (`specs/freesurfer-io.md` §42's `mri_read`, its messages); then every voxel that is
not finite (columns outermost, then rows, slices, frames) is counted and set to 0 unless
`FS_LEAVE_NANS` is set (to any value); the first such voxel in the process prints `NaN found at
voxel (<c>, <r>, <s>, <f>)` (standard output, once per process); a count above 0 then gives
`WARNING: <n> NaNs found in volume <name>...` as an error (`specs/freesurfer-core.md` §2's form: the text of `errno` first
when it is set; `Gerror` `ERROR_BADPARM`), `<name>` the name as read.

**122.5 Not translated.** `MRISreadBinaryCurvature` and `MRISreadNewCurvatureFile`: no FreeSurfer
8.2.0 program or library function calls them.

## 123. Validation plan, part 25

The probe's `crv` command (relay 35 of track D): an empty work folder with `d` and `d/s`; `Gdiag`'s
show and verbose bits one case in four; `FS_POSIX` one case in six, `FS_GII` (`.gii`, `x` or empty)
one in six, `MRIS_READVAL_FRAME` (`0`, `1`, `2`, `-1`, `x`, `3`) one in eight, `FS_LEAVE_NANS` one in
four; `FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING` and `SURFER_SIDEDOOR` always; the read frame
set (-2 to 2) one case in eight; 0 to 3 input files in `d` (most after `lh.`), `d/s` or the top,
by their names' formats: MGH and MGZ volumes and NIfTI-1 files (`.nii`, `.nii.gz`) of mostly one
voxel per vertex (now and then along another axis, split in two rows, or one voxel more or fewer;
1 to 3 frames; bytes, shorts, ints or floats with NaNs and infinities; a NIfTI scale now and then;
now and then cut), text curvature files, VTK files, GIFTI files (§108's), the old and new binary
formats, and for the non-volume names random bytes one time in twelve; a surface from `MRISalloc`
of 0 to 6 vertices (coordinates in eighths, NaNs and infinities in heavy cases; curvature and `val`
with signalling and quiet NaNs of both signs) and 0 to 3 faces, half the cases a left surface named
`d/lh.white`, else of another hemisphere or name; then 1 to 4 writes and reads: names of the 14
formats' last parts alone, after `lh.` or `rh.`, with `d/`, `d/s/` or `./`, odd names (empty, a
dot at their first or second byte, a folder that does not exist, wildcards, `both.`), names of
about 1,024 bytes when the seed is not 1; a read takes the name just written one time in two, else
an input's name (whole, or its last part) or a new one; a read gives a volume of the values (float,
bytes, shorts or ints) one time in three and the overlays' list one time in four. Each status, the
volume's values, the overlays (name, type, intent, shape type, format, values per vertex, the
volume's extent and first row); then every vertex's position, `curv` and `val`, `max_curv`,
`min_curv`, the counts, and every file in the folder (a `.gii` file with its `UserName` written `U`
and its data inflated: §111). Expected: every line identical under `reproduce`, except cases noted
with fs.io's or fs.mri's memory defects (counted, not compared); the default identical but where a
noted defect it corrects changed the result. Observed (relay 35): seed 7, 400 cases: 0 different
with `reproduce` (15 counted), the default different only with notices; seeds 13 and 17, 1,000
cases each: 0 different (29 and 32 counted). On recorded heads (the probe's `flr crv`, three heads,
both hemispheres): `curv`, `sulc`, `thickness`, `area`, `curv.pial`, `jacobian_white`, `volume` and
the MGH overlay `w-g.pct.mgh` read into the white surface, written in the new binary format, MGZ,
compressed NIfTI, GIFTI and VTK and read back: 48 of 48 identical, and every new-format file written
is the recorded file byte for byte (observed). A clean-room implementer's black-box form: the
recorded heads' per-vertex files are §122.1's new binary format as recon-all's programs wrote them
(`mris_curvature -w` writes its `.H` and `.K` files through it): read one, write it back, compare
the bytes.


## 124. Patches, vertex values, normals, positions and annotations (queue items 3.1-47 to 3.1-49; relay 36 of track D)

**124.1 The patch** (`MRISwritePatch(mris, name)`). By the name's surface type (§80's type test
`MRISfileNameType`): ASCII (`.asc`): §83's ASCII patch; movie.byu (`.geo`): §63's writer; STL
(`.stl`): §71's writer, the status 1 written, 0 not. Any other name (volume names included): the
binary patch: the file created (`wb`), -1 and the count of vertices whose rip flag is 0 as
big-endian 32-bit integers, then per such vertex, in order, its number plus 1 (negated when its
border flag is set) as a 32-bit integer and its x, y, z as big-endian 32-bit floats (their bits
kept); `NO_ERROR`. With `Gdiag`'s show and verbose bits: `writing surface patch with npts=<n> to
<file>` (standard output) first. A file that cannot be created: the text of `errno`, then
`MRISwritePatch: can't create file <file>` (with its newline) as an error, `ERROR_NOFILE` (-1).

**124.2 One field into a volume** (`MRISwriteIntoVolume(mris, mri, which)`). `which`: 1 or 10
(`val`), 2 (`area`), 3 (`curv`), 5 (the annotation, an integer converted to `float`), 6, 7, 8 (`dx`,
`dy`, `dz`). For each vertex whose rip flag is 0, in order: another `which` ends the program
(`MRISwriteIntoVolume: unsupported type <which>`, `ERROR_UNSUPPORTED`: §2's `ErrorExit`); the value
goes to column `vno` of frame 0 when the volume's width is the vertex count, else to frame `vno`
of voxel (0, 0, 0) when its frame count is; else the error `MRISwriteIntoVolume: nvertices <n>
doesn't match with in MRI <w> x <h> x <d> x <f>` (with its newline; `ERROR_BADPARM`) and no volume
back (the values set so far stay in a volume given). A volume given is returned; without one a
float volume of one voxel per vertex is made: FS-619 (rule A): FreeSurfer makes it 1 x 1 x
`<vertices>`, so a surface of two vertices or more is refused at its first unripped vertex (no
volume back); the port makes `<vertices>` x 1 x 1 by default and FreeSurfer's with `reproduce`
(both the same for one vertex or none).

**124.3 Three vectors per vertex.** `MRISwriteNormals(mris, name)` (the normals `nx`, `ny`, `nz`),
`MRISwriteWhiteNormals` (`wnx`, `wny`, `wnz`), `MRISwritePrincipalDirection(mris, k, name)` (`e1x`,
`e1y`, `e1z` for `k` 1, else `e2x`, `e2y`, `e2z`): a float volume of `<vertices>` x 1 x 1 and 3
frames, frame `f` of column `vno` the vector's component `f`, written by `MRIwrite` (its messages;
its status not looked at); `NO_ERROR`. `MRISreadNormals(mris, name)`: the volume read by `MRIread`
(§122.4), each vertex's normal from column `vno` of frames 0, 1, 2 (a voxel outside the volume as
fs.mri's voxel reader answers: FS-52, FS-53); `NO_ERROR`, or `MRISreadNormals(<name>): could not
open volume` as an error and `ERROR_NOFILE` when no volume was read.

**124.4 The values** (`MRISreadValues(mris, name)`: the values of 124.5 for the vertex count into
each vertex's `val`, in order; the reader's status). **124.5** `MRISreadValuesIntoArray(name, n)`
(no name: `Parameter was NULL.`; a negative `n`: `in_array_size was negative.`; both errors with
`ERROR_BADPARM`), tried in turn:
1. a volume, when `specs/freesurfer-io.md`'s format test (`mri_identify`) knows the name's type:
   the frame of §47 (with show and verbose: `MRISreadValues: frame=<f>` on standard output); the
   header (`MRIreadHeader` of that type; none: `ERROR_BADFILE`, -5); a frame not below the header's
   frame count: the error `ERROR: attempted to read frame <f> from <file>` and `but this file only
   has <n> frames.` (two lines), `ERROR_BADFILE` (FS-620, rule A: FreeSurfer crashes with signal 11
   before printing; `reproduce` ends so); a voxel count (width x height x depth, a 32-bit product)
   other than `n`: the error `ERROR: Reading <name> as volume encoded scalar file, but size doesn't
   match expected size of <n>` (with its newline), `ERROR_BADFILE`; then the volume by `MRIread`
   (none: `ERROR_BADFILE`) and that frame's voxels, slices outermost, then rows, then columns, as
   the values; `NO_ERROR`. FS-623: a voxel count that overflows to `n` writes past the values in
   FreeSurfer; the port keeps the first `n`.
2. the old or new binary curvature of §58 (`MRISreadCurvatureIntoArray` of the name, its messages
   when the file cannot be opened); when it reads: `reading values from curvature-format file...`
   on standard output, `NO_ERROR`.
3. a w file: the name, with `.w` added unless the character after its last dot is `w`; not opened
   (`rb`): the text of `errno`, `MRISreadValuesIntoArray: File <file> not found` (with its newline),
   `ERROR_NOFILE`. Two bytes (ignored), a 3-byte big-endian count (missing: `MRISreadValues(<file>):
   could not read # of vertices`, `ERROR_BADFILE`), then per entry a 3-byte vertex number (missing:
   `MRISreadValues(<file>): could not read <i>th vno`, `ERROR_BADFILE`, no values) and a big-endian
   float; values not named are 0. A vertex number outside `[0, n)`: `MRISreadValues: vertex index
   out of range: <k> f=<value as %f>` on standard output; FS-621 (rule A): FreeSurfer prints the
   previous entry's value (0 before any) and does not read this entry's float, so every later entry
   is read three bytes out of step; the port reads it and prints it by default, FreeSurfer's with
   `reproduce`. `NO_ERROR`.
Names: a name of 1,023 bytes or more (FS-622: FreeSurfer's copy of it has no end, the format test
reads past it: undefined) is taken whole in both modes; a w-file name of 1,024 bytes or more after
`.w` ends FreeSurfer with its buffer-overflow abort (`*** buffer overflow detected ***:
terminated`, status 134; FS-126: the port takes it whole by default, the abort with `reproduce`).

**124.6 Another file's positions** (`MRISreadVertexPositions(mris, name)`). The neighbour
distances are freed first (§ dist's free of the current distances, the original ones kept). The
name is completed as §80's readers complete it (`MRISbuildFileName_read`: the surface's folder and
hemisphere for a name without `/`); a type (§80's test) that is not ASCII, icosahedron, movie.byu,
STL, VTK, GIFTI or a volume may become a GIFTI name (`FS_GII`'s rule, §80). Then: movie.byu: §67's
positions reader; icosahedron (`.tri`, `.ico`): the icosahedron reader's file (§63's format; its
messages; its failure returns `Gerror`), refused with `ICOreadVertexPositions: different size
surfaces` (`ERROR_BADPARM`) when its vertex or face count is not the surface's, else its vertices'
positions (the distances freed first); GIFTI: `Reading <file> as a gii file` (standard output, first, also when the file is missing),
the file read whole (§85's `MRISread`, its messages; no surface: status 1), `MRISreadVertexPosition(<file>):
dim mismatch <n> <m>` and status 1 when its vertex count is not the surface's, else its positions
and 0. Any other type (ASCII, STL and VTK names included) is read as a binary surface file: not
opened (`rb`): the text of `errno`, `MRISreadVertexPosition(<name>): could not open file <file>`,
`ERROR_NOFILE`; the 3-byte magic number: a triangle file (`ff ff fe`) gives §68's positions reader
of the completed name (its failure: the error `mrisReadTriangleFile failed.` with its newline and
its code); else the vertex and quadrangle counts (3 bytes each; a file without a magic number is
read from its start: the old format); a vertex count other than the surface's or twice the
quadrangle count other than its face count: the error `` (an empty line), `ERROR: ` and, on a line that begins with six blanks,
`MRISreadVertexPositions(<file>): surfaces differ. Main: <n> verts <m> faces, <name>: <n'> verts
<m'> faces`, `Surfaces may be out-of-date` and an empty line (`ERROR_BADFILE`); then per vertex
three 2-byte hundredths (`ff ff ff`: the value / 100 in double, stored as float) or three
big-endian floats (`ff ff fd` and the old format), and for the old format one byte and one 3-byte
number per face the vertex has, skipped; `NO_ERROR`. With show and verbose: `new surface file
format`, `surfer: old surface file format`, `reading <n> vertices and <m> faces.`.

**124.7 Coordinate sets from files.** `MRISreadWhiteCoordinates(mris, name)` (no name: `white`),
`MRISreadPialCoordinates` (`pial`), `MRISreadCanonicalCoordinates(mris, name)`: the current
positions saved, 124.6 of the name (its failure returns `Gerror`, which may be 0 when the reader
failed without an error message: the call stops there either way), the positions saved as the
white, pial or canonical set, the current ones restored; the canonical reader then computes the
spherical coordinates (radius the rounded mean canonical radius; per vertex `theta` = `atan2f(cy,
cx)` (plus 2π in double when negative) and `phi` = `atan2f(√(r² − cz²), cz)`, as §(canonical
coordinates) defines: glibc's `atan2f` with `reproduce`, correctly rounded by default).
`MRISreadOriginalProperties(mris, name)` (no name: `smoothwm`): the current positions saved; the
status set to a patch's while 124.6 reads the file (its failure: `MRISreadOriginalProperties:
could not read surface file <name>` as an error, `ERROR_BADFILE`, the status left a patch's);
those positions become the original ones; the metric and triangle properties computed and stored
as the original ones; the status back; the current positions restored, the metric and triangle
properties computed again, the surface oriented, `orig_area` its total area; `NO_ERROR`.

**124.8 Annotations.** `MRISreadAnnotation(mris, name, da, ct)` (`da` -1, `ct` none by default):
§81's reader name and type; every unripped vertex's annotation 0; then: an annotation file (124.9),
an MGH or NIfTI surface segmentation (124.10), GIFTI (§107's reader with the surface given, data
array `da` and `ct`: `ERROR_BADFILE` when it gives no surface), else `ERROR: unknown annotation
file format <file>` (standard output), `ERROR_BADFILE`. **124.9** An annotation file (`r`; not
opened: the text of `errno`, `could not read annot file <file>`, `ERROR_NOFILE`): a big-endian
32-bit count (not the vertex count: `# elements (<n>) in <file> and # vertices (<m>) don't
match`, `ERROR_NOFILE`), then per entry a vertex number and its annotation (a vertex outside the
surface: `vertex out of range: annot file <file> entry <j> (vno=<v> annot=<a>)` with its newline,
`ERROR_NOFILE`, the entries before it kept). A colour table given becomes the surface's
(`NO_ERROR`). Else the next 32-bit number: the file's end, `NO_ERROR`; 1 (`TAG_OLD_COLORTABLE`): the
binary colour table that follows (`specs/freesurfer-io.md`'s `CTABreadFromBinary`, its messages;
with verbose: `reading colortable from annotation file...` and `colortable with <n> entries read
(originally <name>)`) becomes the surface's when it reads; `NO_ERROR`. FS-49: the numbers a short
file cuts are memory contents in FreeSurfer. **124.10** A segmentation: `__mrisreadseg2annot():
reading <file> as a surface seg` (standard output); the volume by `MRIread` (none: `ERROR_NOFILE`);
a colour table given replaces the volume's (`__mrisreadseg2annot: Use Customized Colortable`;
FS-625: FreeSurfer then frees the caller's table when it is done with the volume, so a later use
of that table reads freed memory; the port leaves it alone, noted); neither: `ERROR:
__mrisreadseg2annot(): <file> does not have a colortable`; a width other than the vertex count:
`ERROR: __mrisreadseg2annot(): dimension mismatch <file>=<w>, surf=<n>` (each `ERROR_NOFILE`); then
each vertex's annotation from its column's voxel (as an integer, as C converts it) through the
program's annotation table (`specs/freesurfer-io.md`'s `set_atable_from_ctable` from the table,
then `index_to_annotation`; a number without an entry gives 0), `WARNING: MRISseg2annot: no voxels
matching ctab` when no voxel other than 0 had an entry, `WARNING: MRISseg2annot: found <n> voxels
with no entry in ctab` when some had none (with `Gdiag_no` a vertex: `<vno> <segid> <annot>
<name>`, `%5d %2d %2d %s`); a copy of the table becomes the surface's; `NO_ERROR`. FS-624 (rule A):
the program's table is set only while it has none, so a second segmentation with another colour
table is mapped through the first; the port maps it through its own by default (the program's
table kept as FreeSurfer keeps it), FreeSurfer's with `reproduce`.

**124.11** `MRISwriteAnnotation(mris, name, writect)` (`writect` true by default): §81's writer
name and type: an annotation file: created (`wb`; not: the text of `errno`, `could not write annot
file <file>`, `ERROR_NOFILE`), the vertex count, then each vertex's number and annotation (32-bit
big-endian), and with a colour table the number 1 and the table (`CTABwriteIntoBinary`; with show
and verbose: `writing colortable into annotation file...` first); `NO_ERROR`. GIFTI: §109's writer
with the label intent (1002) when `writect`, else the RGBA vector intent (2004); its status. MGH or
NIfTI: `MRISurfAnnotation::writeAnnotation((): writing <file> as a surface seg` (standard output),
an `int` volume of `<vertices>` x 1 x 1 (a copy of the surface's colour table; its voxel sizes,
directions and centre from the surface's volume geometry), each vertex's voxel the entry of its
annotation's colour in the surface's table (without one, in the program's annotation table), 0 when
there is none, `MRISannot2seg(): nhits = <n>` (the vertices whose annotation is not 0, standard
output); its version `(1 << 8) | 1`; written by `MRIwrite`, its status. Else `ERROR: unknown
output annotation file format <file>` (standard output), `ERROR_BADFILE`.

**124.12 The group-average area** (§85, `MRISread`): when `<file>.avg.area.mgh` is readable, with
`Gdiag_no` and verbose `Reading in average area <file>`; the volume by `MRIread` (none: `ERROR:
reading in average area <file>` on standard output and no surface back); its frame 0 into every
vertex's `group_avg_area` (`MRIScopyMRI`: the voxel count, a 32-bit product, not the vertex count:
`ERROR: MRIScopyMRI: Surf/Src dimension mismatch.`, nothing copied; with `Gdiag_no` above 0
`MRIScopyMRI` first); `group_avg_vtxarea_loaded` 1; else 0.

## 125. Validation plan, part 26

The probe's commands of relay 36 (each in an empty work folder; `Gdiag`'s bits one case in four;
the environment's `SURFER_SIDEDOOR` and `USER=U` always):
- `pvw`: `FS_POSIX`, `MRIS_READVAL_FRAME`, `FS_LEAVE_NANS` now and then; the read frame set now and
  then; 0 to 3 input files (MGH, MGZ, NIfTI volumes of mostly one voxel per vertex and 1 to 3
  frames, binary curvature files, w files whose vertex numbers fall outside the surface now and then,
  cut now and then; random bytes for other names); a surface from `MRISalloc` of 0 to 6 vertices
  (22 values each, signalling and quiet NaNs in heavy cases, an annotation's bits, rip and border
  flags) and 0 to 3 faces; 1 to 4 of 124.1-124.5's calls with names of the formats above (alone,
  in `d`, after `lh.`, odd names, about 1,024 bytes when the seed is not 1), `which` of every value
  including unsupported ones, a volume given (float, byte, int, short; widths and frame counts that
  fit or not) or none, sizes of the array that fit or not; each status, volume and array; then the
  vertices' positions, normals and values and every file in the folder.
- `vps`: a mesh (§85's probe's shapes) as the surface's own file, a binary triangle file (without its
  creator's line under `TRIANGULARSURFACE_NOEXTRA_READ`) or, one case in three, a quadrangle file; one
  case in six a group-average area beside it; 1 to 4 files of the same mesh moved (or now and then of
  another mesh) in every format (§85's probe's writer: triangle, the three quadrangle kinds, ASCII,
  movie.byu, STL, VTK, GIFTI, icosahedron); `FS_GII`, `FS_FASTER_MP`,
  `TRIANGULARSURFACE_NOEXTRA_READ` now and then; 1 to 4 of 124.6-124.7's calls with those names
  (whole, or by their last part, completed by the surface's folder and hemisphere) or odd ones;
  then the coordinate sets, `theta`, `phi`, the areas, the normals, the status, the areas' totals,
  the radius and the group-average areas.
- `ann`: 0 to 3 files in `s/label` (annotation files with odd counts, vertices out of range, a tag
  with a cut or odd colour table, cut files; MGH segmentations; random bytes); a surface named in
  `s/surf` (left or right) of 0 to 8 vertices with annotations (of the case's colours mostly) and rip
  flags; the surface's colour table and a caller's (0 to 6 entries, empty places now and then) or
  none; 1 to 4 writes (124.11, every format by name, `writect` either) and reads (124.8, the written
  and generated files, a data array and the caller's table or none); then the annotations, the
  surface's colour table and every file (GIFTI files with their date and user lines normalised).
Compared with the official build with `reproduce`: identical but where FreeSurfer reads memory it
never wrote or freed, or the machine's memory decides (FS-49, FS-167, FS-191, FS-622, FS-623, and
`FS-625u`: a caller's colour table FreeSurfer has freed, used again; counted, not compared); the
default identical but where a noted correction changed the result or the default's correctly rounded
`atan2f` changed `theta` or `phi` in their last bits. Observed (relay 36): `pvw` seeds 7, 13, 17
(1,000 cases each), `vps` seeds 7, 13, 17 (1,000, then 500 each after the quadrangle files) and `ann`
seeds 7, 13, 17 (1,000 each): 0 different in both modes. On recorded heads (the probe's `flr pvw`,
`flr vps`, `flr ann`; three heads, both hemispheres): `thickness`, `curv`, `sulc`, `area` and
`w-g.pct.mgh` read as values, the patch, normals and values written and read back: 30 of 30
identical in both modes; the white surface's sphere, smoothwm, pial and white files: 6 of 6
identical with `reproduce`; `aparc`, `aparc.a2009s`, `aparc.DKTatlas` and `BA_exvivo` read, written
as an annotation file, a segmentation and GIFTI and read back: 24 of 24 identical in both modes
(observed). A clean-room implementer's black-box form: recon-all's `label/?h.aparc.annot` written
back by 124.11 is the recorded file byte for byte when read by 124.8 first.

## 126. The Talairach move, the vertex-to-voxel conversions, two distributions and Ashburner's energy (queue items 3.1-49/50; relay 37 of track D)

**126.1 The move to Talairach space** (`MRIStalairachTransform(src, dst)`). Without a destination,
the destination is a copy of the source (§105.9's copy). A source without a Talairach transform
(`lta`): the destination is returned unchanged. Otherwise the destination's distances are freed
(§15), then for each of the source's vertex numbers `vno` below the
source's vertex count, the destination's vertex `vno` is moved through the source's
surface-RAS-to-Talairach matrix (`freesurfer-volume.md` §46's point through a 4 x 4 `float` matrix: the
coordinates as `float`, the result stored as `float`); the bounding box of the moved positions starts from 10000 and
-10000 and takes each new coordinate above its high or below its low end (NaN never), every vertex
counted, ripped ones too; the box and its centre (`0.5 (lo + hi)` in `float`) are stored. With no
vertex the box is (10000, -10000) on each axis and the centre 0. The destination is returned.
FS-629 (rule A for the crash): a source with a transform, vertices and no matrix: FreeSurfer
crashes; the port gives the error `MRIStalairachTransform: the surface has a Talairach transform but
no matrix from surface RAS to Talairach space` and no surface (status `ERROR_BADPARM` for the
in-place form), `reproduce` the crash (exit status 139). A destination with fewer vertices than the
source: FreeSurfer writes past it; the error `MRIStalairachTransform: the destination has <n>
vertices, the source <m>` and no surface in both modes. Every FreeSurfer caller moves one surface in
place.

**126.2 Vertex to voxel.** Each converts one vertex's coordinates (`float`, widened to `double`) to
the volume's voxel coordinates through §118's cached map (`MRISsurfaceRASToVoxelCached`, FS-604),
except the second: `MRISvertexToVoxel` (the current position), `MRISvertexToVoxelNotCached` (the
current position through §118's uncached conversion), `MRISorigVertexToVoxel` (the original
position), `MRISwhiteVertexToVoxel` (the white position), `MRISvertexCoordToVoxel(.., which)` (the
coordinate set `which` as §3's selector gives it, widened: an unsupported set ends the
program), `MRISvertexNormalToVoxel` (the voxel of `position + normal`, each sum in `float`, minus the
voxel of the position, in `double`), `MRISvertexNormalToVoxelScaled` (that difference divided by its
length `sqrt((nx² + ny²) + nz²)`; a length below `FLT_EPSILON` returns `ERROR_BADPARM` and leaves
the outputs unwritten). Each returns `NO_ERROR` otherwise.

**126.3 The normal-dot distribution** (`mrisComputeNormalDotDistribution(mris, h)`). The current
positions are saved into the temporary set (§25), the original ones restored and the metric
properties computed (§38). For each vertex whose rip flag is 0 and each of its `vnum` neighbours: the
offset `d = neighbour - vertex` (`float`) and the dot `(dy ny) dz nz + dx nx` (FS-627: a product
where the sum of the three terms is meant; kept, rule D: to be measured at `mris_fix_topology`'s
port; the order of the operations as written decides a NaN); the smallest and largest dot from
100000 and -100000 (NaN never). The histogram's bin size is `(max - min) / (nbins - 2)` (`float`),
its bins `min - bin_size`, then each the previous plus the bin size. Each dot is then counted
(`+= 1`) in bin `(dot - bins[0]) / bin_size`, truncated toward 0 (a NaN or a value beyond the `int`
range gives -2147483648), negative ones in bin 0, those at `nbins` or beyond in bin `nbins` (FS-626
below). Then each count in use that is 0 becomes 0.01 and every count is divided by the number of
offsets counted (`float`; 0 offsets give infinities and NaNs); the histogram is then smoothed into
itself from a copy (`freesurfer-maths.md` §5's `HISTOsmooth`, sigma 2, the copy's bin size set to the histogram's). With
`Gdiag`'s write and verbose bits the smoothed and the copy are plotted to `ndot.plt` and `rdot.plt`
(`freesurfer-maths.md` §5's plot). The current positions are restored from the temporary set and the metric
properties computed again; `NO_ERROR`. FS-626 (rule B): with fewer than 3 bins the bin size divides
by 0 or a negative count, and with one bin the largest dots are counted one past the last bin,
outside the counts: by default the error `mrisComputeNormalDotDistribution: a histogram of <n> bins
(3 or more are needed)`, `ERROR_BADPARM` and nothing changed; `reproduce` computes as FreeSurfer
does (a count past the histogram's allocation is lost). With 3 bins or more a dot at bin `nbins`
(possible only through rounding) goes to the last bin by default, past it with `reproduce`.

**126.4 The principal-curvature distributions** (`mrisComputePrincipalCurvatureDistributions(mris,
h_k1, h_k2, mri)`). The second fundamental form is computed (§103). Over the vertices whose rip flag
is 0: the smallest and largest `k1` and `k2` (from 100000 and -100000), each low end raised to -3
and each high end lowered to 3 when beyond. Each histogram's bin size is its range over its bin
count (`float`), its bins from the low end, each the previous one plus the bin size (`float` sums, not the low end plus a multiple); the
volume's `xsize` and `ysize` become
the ranges over its width and height, its `xstart` and `ystart` the low ends (the volume's other
geometry untouched). Each such vertex is counted (`+= 1`) in its `k1` bin and its `k2` bin
(`(k - low) / bin_size` truncated as in 126.3, kept within 0 and the last bin) and at voxel
(`(k1 - xstart) / xsize`, `(k2 - ystart) / ysize`) of the volume's first slice and frame, each kept
within the volume's columns and rows. The counts are then normalised as in 126.3 (0 becomes 0.01, then
all divided; **no smoothing**) by the number of vertices counted. In the volume's first slice, every voxel whose magnitude is below `FLT_EPSILON`
becomes 0.1; their sum (`float`, column by column, each column's rows in order) then divides each.
With `Gdiag`'s write and verbose bits the histograms are plotted to `k1.plt` and `k2.plt` and the
volume written to `mri_k1_k2.mgh`. `NO_ERROR`. FS-628: FreeSurfer floors and normalises the first
100 x 100 voxels whatever the volume's size (every caller passes 100 x 100 floats): a volume narrower
or lower than 100, or not of floats, is refused in both modes (`mrisComputePrincipalCurvatureDistributions:
the k1-k2 volume must hold floats and be 100 x 100 or larger (<w> x <h>, type <t>)`, `ERROR_BADPARM`,
nothing changed); a larger one is floored and normalised over its whole first slice by default (rule
A), over its 100 x 100 corner with `reproduce`. FS-626: a histogram without bins (FreeSurfer counts
every vertex one before its first bin) is refused by default (`...: a histogram of 0 bins`,
`ERROR_BADPARM`); `reproduce` computes, those counts lost.

**126.5 Ashburner's triangle energy** (`mrisSampleAshburnerTriangleEnergy(mris, vno, parms, cx, cy,
cz)`, of the integration parameters only `l_ashburner_lambda`, a `float`). The point is projected
onto the sphere of the surface's radius (§6's projection, the radius as `float`),
the vertex moved there; for each of its `num` faces the energy below, summed in `double` (each new
energy plus the sum so far); the vertex's position restored (its bits); the sum over the face count,
as `float` (no face: the NaN of 0 / 0). A face's energy: its tangent axes from the current positions
in `double`: `e1` the first edge (vertex 1 minus vertex 0) over its length, `e2` the second edge
(vertex 2 minus vertex 0) over its length with its component along `e1` removed (`e2 - e1 (e1 . e2)`,
the z product taken as `dot e1z`) and over its new length; any of the three lengths below
`FLT_EPSILON` gives the first vertex's own tangent axes (`e1x` .. `e2z`, their bits) instead; the axes
as `float`. Each vertex's canonical position and current position in that plane (`float`):
`x1 = (cy e1y + cx e1x) + cz e1z`, `x2 = (cx e2x + cy e2y) + cz e2z` for the canonical rows,
`y1 = (y e1y + x e1x) + z e1z`, `y2 = (x e2x + y e2y) + z e2z` for the current rows, except that the
third vertex's current rows are `e1z z + (e1y y + e1x x)` and `e2z z + (e2y y + x e2x)` (the operand
orders decide which NaN is kept). The canonical rows with a row of ones make the 3 x 3 matrix X, the
current ones Y; `X` inverted (`freesurfer-maths.md` §8.8's `MatrixInverse`; it fails: the energy is `log(1e-8)²`, glibc's
`log` with `reproduce`), `Y X⁻¹` (§8.1's product), its upper-left 2 x 2 block `J`, its determinant
(§8.8, `float`); negative: `log(1e-8)²`; `J`'s eigenvalues (`freesurfer-maths.md` §17's `MatrixEigenSystem`; a matrix the
eigensystem never returns on: `log(1e-8)²`); either not finite: `log(1e-8)²`; else each eigenvalue
`s` at most 0 becomes 1e-8 (`float`), then `logf(s)²` (`float`; glibc's `logf` with `reproduce`,
correctly rounded by default), and the energy is `((s22 + s11) ((det + 1) lambda)) / 2` in `double`
(each `float` factor widened).

## 127. Validation plan, part 27

The probe's command of relay 37, `mpx` (an empty work folder; `SURFER_SIDEDOOR`): a mesh (§85's
probe's shapes: subdivided icosahedra, open grids, small random meshes) read by `MRISread`, 0 to 3
vertices ripped, the radius (the icosahedron's, others, NaN, 0 or infinity in heavy cases), the
canonical positions zero or the positions scaled (now and then disturbed, now and then special
floats), 0 to 4 per-vertex overrides of the current, original and white positions, the normals and
the tangent axes (signalling and quiet NaNs in heavy cases), `Gdiag`'s write and verbose bits one
case in six (set after the read), the surface's volume geometry as read or the case's, one volume
(bytes or floats, 2 to 6 voxels a side, §119's probe's geometries), a Talairach transform and its 4 x
4 matrix or not; then 1 to 4 of: 126.1 in place or into a copy, one of 126.2's seven conversions
(an unsupported coordinate set now and then), 126.3 with 100 bins mostly (0, 1, 2, 3, 10, 50 now and
then), 126.4 with 100 bins mostly (1, 7, 50 now and then) and a 100 x 100 float volume mostly (120 x
100, 100 x 130 x 2, 101 x 103; 50 x 100 floats and 100 x 100 bytes written `G` on both sides: memory
FreeSurfer does not own), 126.5 at a vertex with a point near it and lambda 1, 0.5, 2, 0 or a special
float; each result printed in full (126.4's volume by its voxels' FNV-1a), and with `Gdiag`'s bits the
folder's files by name, length and FNV-1a. Compared with the official build with `reproduce`:
identical; the default identical but where a noted correction changed the result or the default's
correctly rounded `logf` and `log` moved an energy's last bits. Observed (relay 37): seeds 7 (300
cases), 13 and 17 (1,000 each): 0 different in both modes; on recorded heads (the probe's `flr mpx`;
three heads, both hemispheres: 126.4 and 126.3 on the white surface with the sphere's canonical
coordinates, 126.5 at 64 vertices of the sphere with the point 0.5 mm along x, 126.1 in place with
the head's `talairach.xfm`): 6 of 6 identical with `reproduce`; the default differs only in the
energies' last bits (`logf`). A clean-room implementer's black-box form: a binary built on FreeSurfer
8.2.0's `libutils` that calls these functions by name on the recorded heads' `surf/?h.white` and
`surf/?h.sphere`.

## 128. A label's vertices on a surface (fs.surf's piece of `label.cpp`, taken early; relay 37 of track D)

The label (`freesurfer-io.md` §76-78: places `max_points`, points `n_points`, each point a vertex
number, a position, `deleted`, `stat`, voxel coordinates; a vertex index table and a surface and
template handle, or none) and a surface. FS-630 (class a): every function here that reads or
writes a point's vertex skips a point naming no vertex of the surface (-1, as a volume label's
points, or a number beyond the surface's), with a notice, in both modes; FreeSurfer reads or writes
outside the surface's vertices there. Where FreeSurfer itself checks, its message is kept (below).
A label's surface handle is taken to be the surface given, as every FreeSurfer caller sets it.

**128.1 Marks and area.** `LabelMark(label, surf)`: each point not deleted sets its vertex's
`marked` to 1 (ripped vertices too). `LabelMark2`: likewise `marked2`. `LabelUnmark`: each point's
vertex (deleted points too; a negative vertex skipped) gets `marked` 0. `LabelMarkSurface`: each
point not deleted whose vertex is not negative: a vertex beyond the surface's stops with `ERROR:
LabelMarkSurface: label point <v> exceeds nvertices <n>` (standard output) and 1, the points before
it marked; else its vertex marked 1 unless ripped. Each returns `NO_ERROR` (0) otherwise.
`LabelArea(label, surf)`: the sum in `double` (each vertex's `float` area added in the points'
order) over the points not deleted whose vertex is not ripped.

**128.2 Filling the marked** (`LabelFillMarked(label, surf)`). Passes until one adds nothing or the
label is full; each pass goes through the points present before it, while the points and those
added in the pass are fewer than the places: the point's vertex gets mark 2; when that vertex is not
ripped, each of its `vnum` neighbours in order that is not ripped and has mark 1 gets mark 2 and is
added at the label's end (its vertex number and current position; the place's other fields as they
were), the pass stopping as soon as the label is full. `NO_ERROR`.

**128.3 Erosion and dilation.** `LabelErode(label, surf, n)` and `LabelDilate(label, surf, n,
coords)`: `n` below 1 gives `LabelErode: num_times < 1` (`LabelDilate: ...`) as an error and
`ERROR_BADPARM`. The surface's marks are cleared first (§99.2: ripped vertices keep theirs). Each of
`n` passes marks the label (128.1), then:
- erosion: every point not deleted whose vertex is not negative is deleted (`deleted` 1) when one of
  its `vnum` neighbours (not negative) has mark 0; a vertex or neighbour beyond the surface's ends
  the program (`LabelErode: label vertex <v> too big for surface (<n>)`, `LabelErode: neighbor label
  vertex <v> too big for surface (<n>)`, `ERROR_BADPARM`);
- dilation: every vertex in order whose mark is not 1 and one of whose `vnum` neighbours has a mark
  above 0 (ripped vertices included) is added at the label's end: a full label first grown to
  `nint(1.5 x places)` places (`freesurfer-io.md` §78's `LabelRealloc`: the new places zeroed); the
  point's vertex number, its coordinates of the set `coords` (§3; an unsupported set ends the
  program, after the point was counted); its place written at its vertex in the index table when
  there is one; with surface and template handles, its voxel in the template (§118's uncached
  conversion of the position, each coordinate `nint`ed);
then the label is unmarked (128.1). After the passes the index table is rebuilt when the label has
one and a surface handle (each entry for the surface's vertices -1, then each point not deleted
writes its place at its vertex; entries outside the table skipped with FS-630), and erosion clears
the surface's marks again. `NO_ERROR`. FS-631 (class a): a full label whose growth does not enlarge
it (no places: `nint(0)` is 0; such a label gains points when a ripped vertex keeps a mark) gets its
points written past its places by FreeSurfer; in both modes one more place is made, noted.

**128.4 The mask and the inversion.** `MRISlabel2Mask(surf, label, mask, frame, statflag)`: without
a mask, a new float volume of one voxel per vertex (width the vertex count, height and depth 1) and
`frame + 1` frames of zeros (`freesurfer-volume.md` §38's `MRIconst`); a frame the mask lacks gives
`ERROR: MRISlabel2Mask(): frame=<f> >= mask->nframes-1=<n-1>` (standard output) and no mask; each point
in order: a vertex at or beyond the vertex count gives `ERROR: MRISlabel2Mask(): label vertex <v> is
>= nvertices <n>` and no mask (a given mask keeps what was set before); else its voxel (the vertex,
0, 0, `frame`) set to 1, or to its `stat` with `statflag` (the volume's own setter: a negative vertex
goes where that setter puts it). `MRISlabelInvert(surf, label)`: the mask of the label (frame 0, no
stat); a new label (`LabelAlloc` with the label's subject name: `SUBJECTS_DIR` must be set) of the
vertices whose mask value is below 0.5, in order, each with its current position and `stat` 0, as
many points as places. FS-632 (class a): when the mask is refused (a point beyond the surface)
FreeSurfer crashes; the port gives no label by default, the crash (exit status 139) with `reproduce`.

## 129. Validation plan, part 28

The probe's command of relay 37, `lbl` (an empty work folder; `SURFER_SIDEDOOR`; `SUBJECTS_DIR` set
five cases in six): §127's meshes read by `MRISread`, 0 to 3 vertices ripped, 0 to 4 vertices'
`marked` (-1, 0, 1, 2) and `marked2` (0 to 2) set; a label of 0 to 12 places and as many points or
fewer (vertices of the surface mostly, -1 or beyond it in heavy cases; positions, `stat`, one point in
five deleted; coordinate kinds 1 to 3; the subject name `subj` one case in three), a vertex index
table of one entry per vertex with the surface handle one case in three, a template volume (bytes,
4 to 8 voxels a side, §119's geometries) one case in four; then 1 to 4 of 128.1-128.4's functions
(erosion and dilation by 0 to 3, the dilation's coordinate set current, original, canonical, pial,
an unsupported one; the mask with frames 0 to 2, `statflag` either, a given mask of 1 or 2 frames or
none), after each the label's every place, the vertices' marks and the index table. An operation
whose label has a point FreeSurfer would read or write outside the surface's vertices for (FS-630),
or a dilation of a label without places (FS-631), is written `G` on both sides. Compared with the
official build with `reproduce`: identical; the default identical but where a noted correction
changed the result. Observed (relay 37): seeds 7 (300 cases), 13 and 17 (1,000 each): 0 different in
both modes. On recorded heads (the probe's `flr lbl`; three heads, both hemispheres, `cortex.label`,
`BA1_exvivo.label`, `BA44_exvivo.thresh.label`, `MT_exvivo.label` on `?h.white`: the area, the marks,
erosion and dilation by 2, the mask, the inversion): 24 of 24 identical in both modes. A clean-room
implementer's black-box form: `mri_label2label --label-dilate` and `--label-erode` of a recorded
label onto its own subject's white surface.

## 130. The values written: MRIcopyMRIS, MRISwriteValues, the area error (queue items 3.1-47/48; relay 37 of track D)

**130.1 A vertex field into a volume** (`MRIcopyMRIS(mri, surf, frame, field)`). Without a volume:
a new float volume of `vertices` x 1 x 1 and `frame + 1` frames. A volume whose width x height x
depth (an `int` product) is not the vertex count: `ERROR: MRIcopyMRIS: Surf/Src dimension mismatch.`
and no volume; a frame not below its frame count: `ERROR: MRIScopyMRI: requested frame number is too
large.` and `ERROR:   requested = <f>, max = <n>` (FreeSurfer's wording, naming the other function)
and no volume (all on standard output). Then, in slice, row, column order, each voxel of frame
`frame` set (the volume's own setter) to the next vertex's `field`: `val`, `curv`, `border`,
`marked`, `marked2`, `marked3`, `stat`, `d`, `valbak`, `val2`, `val2bak`, `imag_val`, `curvbak`,
`fsmask`, `fieldsign`, `nc`, `undefval`, `x`, `y`, `z`, `vnum` (the neighbour count), `ripflag`,
`annotation`, `area`, `group_avg_area`, `K`, `H`, `k1`, `k2`, `nx`, `ny`, `nz`, `tx`, `ty`, `tz`,
`tdx`, `tdy`, `tdz`, `dx`, `dy`, `dz`, `mean` (integer fields converted to `float` to nearest); any
other name gives `ERROR: MRIcopyMRIS(): field <name> not supported` at the first voxel and no volume
(a given volume keeps what was set; a surface without vertices never checks the name). The volume
is returned.

**130.2 Writing the values** (`MRISwriteValues(mris, name)`). A name fs.io's format test knows as a
volume (`freesurfer-io.md`'s `mri_identify`): 130.1 of `val` at frame 0 written by `MRIwrite` (with
`Gdiag`'s show and verbose bits `Saving surf vals in 'volume' format to <name>` first), its status
returned. Otherwise a w file: the name, with `.w` added unless its last dot is followed by `w`
(FS-126: a name of 1,024 bytes or more, with `.w` added, ends FreeSurfer with a buffer-overflow abort;
taken whole by default); with `Gdiag`'s show bit `writing surface values to <file>.`; a file that
cannot be created ends the program (`Can't create file <file>` with its newline, `ERROR_NOFILE`);
with show and verbose `num = <n>`. The file: 0 (2 bytes), the count of vertices whose value is not 0
(a NaN counts; -0 does not) (3 bytes), then for each of them in order its number (3 bytes) and value
(a big-endian `float`); a value that is not finite gives the error `MRISwriteValues(<file>): val at
vertex <k> is not finite` and is written anyway. Then on standard output `avg = %2.3f, stdev =
%2.3f, min = %2.3f, max = %2.3f`: the mean of the written values in `double` (each widened and added
to the sum), the standard deviation `sqrt(sum2 / n - mean²)` with `sum2` the sum of the `float`
squares (each square widened and the sum added to it: the order decides a NaN), 0 when that variance
is not above 0; min and max from 1000 and -1000 (NaN never taken); with no value written `Warning:
all vertex values are zero`. `NO_ERROR`.

**130.3 The area error** (`MRISwriteAreaErrorToValFile(mris, name)`). Each vertex whose rip flag is
0 gets `val = (sum of its faces' areas - sum of its faces' original areas) / (its face count)`
(`float`, each sum in order; no face: NaN), the original areas from the face-normal cache (§26),
then 130.2 (its status ignored); `NO_ERROR`. FS-633 (rule A): FreeSurfer sums the original areas of
the surface's faces numbered 0 to `count - 1`, not of the vertex's own faces; the port takes the
vertex's own faces by default, FreeSurfer's with `reproduce`, noted where they differ. FS-634
(class a): a vertex listing more faces than the surface has (a face listed twice) makes FreeSurfer
read the cache past the faces; the vertex's own face is taken there in both modes, noted (§131's
probe counts such a case, not compared).

## 131. Validation plan, part 29

The probe's command of relay 37, `wvl` (an empty work folder with `d`; `SURFER_SIDEDOOR`): §127's
meshes read by `MRISread`, 0 to 3 vertices ripped, `Gdiag`'s show and verbose bits one case in four,
the values given (a third 0, special floats in heavy cases) or not; then 1 to 4 of 130.2 and 130.3 to
the names `v.w`, `v`, `v.wq`, `d/v`, `d/v.w`, `v.mgh`, `v.nii`, `nodir/v`, `nodir/v.mgh` (a folder that
does not exist), `MRISstoreMetricProperties` (the faces' original areas 130.3 reads), 130.1 of 19
field names (one unknown) at frames 0 to 2 into a new volume or a given one (the vertex count, one
more, or half of it in two rows; 1 or 2 frames); then the values and every file in the folder by
its bytes. Compared with the official build with `reproduce`: identical; the default identical but
where a noted correction changed the result. Observed (relay 37): seeds 7 (300 cases), 13 and 17
(1,000 each): 0 different in both modes (one seed-17 case of FS-634 counted). A clean-room
implementer's black-box form: `mris_calc`'s
or `mri_surf2surf`'s value output (`--tfmt w`, `.mgh`) of a recorded `?h.thickness`.

## 132. A surface's clusters (fs.surf's `surfcluster.cpp`, taken early; relay 38 of track D)

A cluster lives in the vertices' `undefval` (an `int`): 0 outside every cluster, its number (from 1)
inside. A value is **in range** for `(thmin, thmax, thsign)` when, after taking its magnitude
(`thsign` 0) or its negation (`thsign` -1; any other sign leaves it), it is at least `thmin` and,
when `thmax` is above 0, at most `thmax` (a NaN is never in range). All sums below are in vertex
order; `float` sums round each step to `float`, `double` sums to `double`; where a NaN can reach a
printed or stored result, its sign and payload are x86-64's (a NaN operand quieted, of two the one
named first below; `0/0` the default NaN with its sign set).

**132.1 Growing.** `sclustGrowSurfCluster(c, seed, surf, thmin, thmax, thsign)`: `c` 0 prints `ERROR:
clustGrowSurfCluster(): ClusterNo is 0` (standard output) and returns 1. Otherwise the seed gets
`undefval = c` (whatever its value), then the growth goes depth first: at each vertex, its `vnum`
neighbours in list order; a neighbour is taken when its `undefval` is 0 at that moment, its value's
magnitude is not below `thmin`, and its value is in range; a taken neighbour gets `c` and its own
neighbours are all looked at before the next neighbour of the vertex that took it. Returns 0.
`sclustMapSurfClusters(surf, thmin, thmax, thsign, minarea, &n, T, fwhmmap)`: every `undefval` 0;
then each vertex in order whose `undefval` is 0 and whose value is in range seeds cluster `k`
(from 1); with `minarea` above 0 a cluster whose area (132.2) is below `minarea` gets its vertices'
`undefval` back to 0 and its number is reused. `n` = the clusters made; none: no list. Otherwise the
summary (132.3), sorted (132.4; with `Gdiag_no` above 1 both lists printed by 132.5 between `---
Surface Cluster Summary (unsorted) ---------------` and `---------- sorted ---------------`), the
vertices renumbered to the sorted order (132.4); the sorted list. **FS-901** (class a): the official
build's growth needs one stack frame of 80 bytes per vertex of the current depth-first path; when
the path passes what its 8 MiB stack holds (§133's measurement) the program crashes (signal 11). The
port grows the whole cluster in both modes, in the same order, and notes the case.

**132.2 Per-cluster measures.** `sclustSurfaceArea(c, surf, &n)`: the `float` sum of the cluster's
vertex areas (`area`, or `group_avg_area` when `group_avg_vtxarea_loaded` is not 0) and their count;
when `group_avg_surface_area` is above 0 and the vertex areas are not loaded, the sum times
`(group_avg_surface_area / total_area)` (that quotient in `float`). `sclustWeight(c, surf, mri,
useArea)`: the `double` sum of each member's value (`val`, or `MRIgetVoxVal(mri, vertex, 0, 0, 0)`),
times its area (as above, each area widened to `double` and scaled by the widened quotient) with
`useArea`, returned as `float`. `sclustSurfaceMax(c, surf, &v)`: the first member's value, replaced by
each later one of larger magnitude; `v` its vertex (left unchanged with no member; then 0 is
returned). `sclustSurfaceCentroid(c, surf, xyz)`: the `float` sums of x, y, z divided by the member
count as a `float` (0/0 for no member), widened; returns 0. `sclustZeroSurfaceClusterNo(c)` (members'
`undefval` 0), `sclustZeroSurfaceNonClusters` (non-members' `val` 0), `sclustSetSurfaceValToClusterNo`
(`val` the cluster number as `float`) return 0. `sclustCountClusters`: the largest `undefval` (at least
0) as a `float`. `sclustSetSurfaceValToCWP(surf, list)`: each vertex's `val` 0 outside clusters; else
its list entry's `pval_clusterwise` narrowed to `float`, `p`: 50 if `p` is ±0, else `-log10f(p)`
(glibc 2.35's `log10f` with `reproduce`, the correctly rounded one by default; the two differ in the
last bit on some arguments; a negative `p` sets `errno` to EDOM); negated unless the entry's
`maxval` is above 0; returns 0.

**132.3 The summary** (`SurfClusterSummary(surf, T, &n, fwhmmap)`). The mean vertex area `a` =
`group_avg_surface_area` (loaded) or `total_area`, divided in `float` by the vertex count, widened.
`FS_CLUSTER_USE_AVG_VERTEX_AREA` read with `sscanf("%d")` (unset or no number: 0). With `Gdiag_no`
above 0: `ClusterUseAvgVertexArea = <u>, avgvertexarea = <a %g>`. `n` = 132.2's count (none: no
summary). With a FWHM map: the `double` sum, in order, of its values above 0 (each widened, the new
value first: `f + sum`) divided by their count (none: 0/0), `m2` its square; with `Gdiag_no` above 0
`fwhm mean = <%g>`. Then one pass over the vertices with `undefval` `k` not 0: member count +1; the
first member sets `maxval` and its vertex, and zeroes the two weights and the centroid sums; the
vertex area `A` is its `area` / `group_avg_area` (as 132.2, no scaling) or, with the variable not 0,
`a` narrowed; with a map, `A = (float)((double)A x q)` with `q = m2` where the map's value `f` is 0
and `q = m2 / (f x f)` (in `double`) otherwise; `area += A` (`float`); a value of larger magnitude
than `maxval` replaces it and its vertex; `weightvtx = (double)val + weightvtx`; `weightarea =
(double)(A x val) + weightarea` (the product in `float`, `A` first); the centroid sums `+= x, y, z`
(`float`). Then per cluster: `clusterno` its number, the largest value's vertex's position, the
weights narrowed to `float`, the centroid sums divided by the member count as `float`; with `T`, the
position and the centroid each as `T x [x y z 1]'` (`MatrixMultiply` into a 4 x 1 matrix: a `T` of
another shape leaves the previous product, after `MatrixMultiply`'s messages), its first three rows.
With `Gdiag_no` above 0 finally `SurfClusterSumFast: n=<n>, t = <seconds>`.
**`SurfClusterSummaryOld(surf, T, &n)`**: the above without a map unless `USE_FAST_SURF_SMOOTHER` is
`0`; then (with `Gdiag_no` above 0 `SurfClusterSummary()` first) each cluster 1 to `n` by 132.2's
functions (area and count, the two weights, the largest value, the centroid narrowed), the
transforms as above, and `SurfClusterSum: n=<n>, t = <seconds>`.

**132.4 Sorting, renumbering, pruning.** `SortSurfClusterSum(list, n)`: a copy sorted by glibc
2.35's `qsort` (`specs/glibc-qsort.md`, the merge order of 104-byte elements) with the comparison:
smaller `pval_clusterwise` first, then larger `area`, then larger `|maxval|`, else 0 (a NaN decides
nothing). `sclustReMap(surf, n, list)`: each vertex's number `k` replaced by the place (from 1) of
the entry whose `clusterno` is `k` (0 stays 0), then the entries numbered 1 to `n`; returns 0.
`sclustReMap0`: each vertex whose number equals the `clusterno` of an entry gets the first such
entry's place (with `Gdiag_no` above 1 `sclustReMap:` and `new = %3d old = %3d` per entry first).
`sclustMaxClusterArea` (the largest area, `double`), `sclustMaxClusterCount` (the largest count),
`sclustMaxClusterWeightVtx(list, n, sign)` (from `(float)(-sign x 10e10)`, 0 for sign 0: the
`weightvtx` of largest magnitude for 0, the largest for +1, the smallest for -1, the start kept for
any other sign; a NaN never taken); each 0 for `n` 0. `sclustPruneByCWPval(list, n, thresh, &m,
surf)`: the entries with `pval_clusterwise <= thresh`, in order; each vertex of an entry above
`thresh` gets `undefval` and `val` 0, each vertex of a kept entry its new place. **FS-904** (class a):
more than 10,000 clusters are written past FreeSurfer's renumbering table; any number is renumbered
in both modes, noted. **FS-905** (class a, memory never written): an entry whose p-value is NaN is
neither kept nor removed in FreeSurfer (its vertices keep their value and get a number from memory
never written); default: its vertices removed (rule A); `reproduce`: value kept, number 0; noted.

**132.5 Output.** `DumpSurfClusterSum(fp, list, n)`: per entry `%4d  %4d  %8.4f  %6d    %6.2f  %4d
%5.1f %5.1f %5.1f   %5.1f %5.1f %5.1f` (its index from 0, `clusterno`, `maxval`, its vertex, `area`,
count, position, transformed position); returns 0. `sclustAnnot(surf, n)`: the surface's colour
table replaced by `CTABalloc(n + 1)` (random colours: `FREESURFER_SEED` decides them), entries 1 to
`n` named `cluster-%03d`; each vertex's annotation 0 for number 0 or above `n`, else its entry's.
`sclustSaveAsPointSet(name, list, n, surf)`: a text file, per entry `%g %g %g` of its largest value's
vertex's position, then `info`, `numpoints <n>`, `useRealRAS 0`; returns 0. **FS-906** (class a): a
file that cannot be created crashes FreeSurfer; default: `ERROR: sclustSaveAsPointSet(): could not
open <name>` (standard output) and 1 (rule A); `reproduce`: the crash (status 139).

**132.6 Growing by distance** (`sclustGrowByDist(surf, seed, dthresh, shape, vtxno, list)`). No
list: `ERROR: vtxlist is NULL`, -1. The function keeps a state between calls (seed, sphere radius and
its square, the count listed, the visits). A call with `vtxno` not negative before any first call:
`ERROR: set vtxno to a negative value when calling this function!`, -1. A first call (`vtxno`
negative) takes the seed (for `shape` 1, spherical, `r2 = (float)(y² + x² + z²)` widened and `r =
sqrt(r2)`; another shape keeps the earlier radius), clears every `undefval`, zeroes the count and
visits from the seed; a later call continues from `vtxno`. A visit: a vertex whose `undefval` is not
0 returns 0; its distance to the seed is, spherical, `r x acos((double)(float)(x1 x2 + y1 y2 + z1 z2)
/ r2)` (`acos` outside [-1, 1] sets EDOM; correctly rounded in both modes, as larmorx's `acos`),
flat, `sqrtf((x1 - x2)² + (y1 - y2)²)` in `float`; above `dthresh` returns 0 (a NaN distance is not
above); otherwise the vertex is listed at the count's place, the count grows, its `undefval` becomes 1
and each of its `vnum` neighbours is visited in order (depth first). The call returns the count (0
when its own first visit returned). **FS-901** as 132.1 (96 bytes per nested visit). **FS-907**
(class a): a continuation reads the earlier seed through FreeSurfer's pointer; one whose seed is not
a vertex of the surface given returns -1 in both modes, noted.

**132.7 The label clean-ups** (`label.cpp`). `LabelRemoveIslandsSurf(surf, label)`: every `val` 0,
each point's vertex (deleted points too) 1 (FS-630 for a point naming no vertex); 132.1's map with
`(0.5, 2, +1, 0)`, no transform, no map; then on standard output 37 dashes, 132.5's table, the dashes,
each cluster's count as `<n> ` on a line of its own, and `n = <k> <count>` for the first entry (in the
sorted order) with the most members; the result: `LabelAlloc(count + 1)` with the label's subject name
(`SUBJECTS_DIR` must be set), its coordinate kind and space copied, `count` points: the vertices whose
number is `k + 1`, in order, each with its current position and the vertex's `stat`. The surface
keeps the numbers and values. **FS-902** (class a): a label without points makes no cluster and
FreeSurfer crashes after the table; default: an empty label (one place; rule A); `reproduce`: the
crash (status 139). `LabelRemoveHolesSurf(surf, label)`: §128.4's inversion, its islands removed,
inverted back; each point's `stat` then the original label's `stat` at that vertex (through a
`double` table: a signalling NaN comes back quiet; 0 where the original has no point); a label
covering every vertex has an empty inversion (FS-902). `LabelRemoveHolesAndIslandsSurf`: `Removing
label holes`, the hole removal, `Removing label islands`, the island removal of its result, the
original `stat`s as before. **FS-903** (class a): every function above that indexes the cluster list
or the vertices by a cluster number or a seed (the summary, `sclustSetSurfaceValToCWP`, `sclustReMap`,
the pruning, `sclustAnnot`, the growths' seeds) reads or writes outside its arrays in FreeSurfer for
a negative number, a number beyond the list, or a seed that is not a vertex; the port skips such a
vertex (left as it was; annotation 0 in `sclustAnnot`) in both modes, noted.

## 133. Validation plan, part 30

The probe's command of relay 38, `scl` (an empty work folder; `SURFER_SIDEDOOR`, `FREESURFER_SEED`
1234): §127's meshes (grids of up to 6 x 5, icosahedra of 1 or 2 subdivisions, srd's small meshes)
read by `MRISread`, every vertex's value from {0, ±0.25 ... ±3} (NaN, ±inf, -0 and a signalling NaN
in heavy cases), the group-average flag one case in four, the group-average surface area (0, 100,
1000, -5), the total area (0, 50, 500, -1) one case in five, per-vertex group-average areas one in
three, preset cluster numbers (-1 to 3) one in six, `Gdiag_no` -1 to 2, `FS_CLUSTER_USE_AVG_VERTEX_AREA`
unset, 1, 0, x, 2, `USE_FAST_SURF_SMOOTHER` unset, 0, 1; then 1 to 5 of 132.1-132.6's functions (the
map with `thmin` in {0.5, 1, 0, 1.5, -1}, `thmax` in {-1, 2, 0, 3, 1.5}, signs {0, ±1, 2}, `minarea` 0
to 50, a 4 x 4 or 3 x 4 transform, a FWHM map; growths from any vertex, cluster numbers -2 to 5; the
measures of clusters -1 to 4; p-values set by hand, NaN and negative ones in heavy cases; pruning at
0 to 1; annotations of 0 to 4 clusters; growths by distance of 0.5 to 1000 mm, flat and spherical,
continued now and then; point sets to `p.txt`, `d/p.txt`, `nodir/p.txt`), after each the vertices'
numbers, values and annotations, the whole list and `errno`. An operation FreeSurfer would make read
or write outside its arrays for (FS-903; FS-905's NaN p-values) is written `G` on both sides. The
probe's `lbl` (§129) gained 132.7's three functions (`ri`, `rh`, `rhi`; `G` for a point naming no
vertex in `ri`, a negative one in `rh`/`rhi`), with some vertices' `stat` set first. Compared with the
official build with `reproduce`: identical; the default identical but where a noted correction
changed the result. Observed (relay 38): `scl` seeds 7 and 13 (500 cases each): 0 different in both
modes; `lbl` seeds 7 and 13 (500 each; 74 of FS-902's crashes compared as crashes): 0 different.
FS-901's depth (`validation/probes/fs-surfio/stack.py`, flat grids and the recorded heads' white
surfaces, the official build at an 8 MiB stack): growths 103,500 deep complete, 104,000 and deeper
crash (observed); one cluster of a whole recorded hemisphere (119,164 to 148,828 vertices) goes 71,053
to 87,414 deep (observed). On recorded heads (`flr scl`; observed 24 of 24 identical in both modes): the three label clean-ups of
`cortex.label` and Brodmann labels, the clusters of `|x| >= 20 mm` with `minarea` 10 and a transform,
the clusterwise-p values, the old summary, a flat growth by distance of 25 mm from vertex 0. A
clean-room implementer's black-box form: `mri_surfcluster --in <thickness> --thmin 2.5 --sum` on a
recorded white surface, and `mri_label2label --annot-fill-holes`.

## 134. Copies between vertex fields; fields written through the curvature (queue items 3.1-47/48; relay 38 of track D)

**134.1 The copies** (each returns `NO_ERROR`). Over the vertices whose rip flag is 0 (ripped
vertices unchanged): `MRISsetCroppedToZero` (`cropped` 0), `MRISaddToValues(mris, x)` (`val = val +
x` in `float`, `val`'s NaN first), and the copies `val` from `mean`, `mean_imag`, `std_error`, `stat`,
`imag_val`, `val2`, `curv`, `val2bak`; `stat`, `imag_val`, `val2`, `val2bak`, `valbak` from `val`;
`imag_val` from `curv`; `curv` from `val`, `imag_val`, `origarea`, `area`, `d`, and from the mark as a
`float`; `d` from `curv`; the mark from `fixedval` (its low 16 bits) and from `(int) curv` (x86-64's
conversion: `INT_MIN` for NaN and out of range, then the low 16 bits); `MRIScopyFromCropped(mris, w)`
and `MRIScopyToCropped(mris, w)`: `val` (`w` 1) or the mark (`w` 11) from or to `cropped` (`val` to
`cropped` as `(int) val`); any other `w` ends the program at the first vertex not ripped with
`MRIScopyFromCropped: <w> unsupported target` (both functions' wording; `ERROR_UNSUPPORTED`). Over
every vertex: the mark to `marked2`, `marked3` and back, `annotation = (int) val`; `MRISclearFaceMarks`:
every face's mark 0. The names with two forms (`MRIScopyValuesToCurvature` /
`MRIScopyCurvatureFromValues`, `MRIScopyImagValuesToCurvature` / `MRIScopyCurvatureFromImagValues`,
`MRIScopyValuesToVal2Bak` / `MRIScopyValToVal2Bak`) are the same copy.

**134.2 Vectors.** `MRISimportCurvatureVector(mris, v)`, `MRISimportValVector(mris, v)`: each
vertex's `curv` / `val` from `v` (every vertex); `MRISimportValFromMatrixColumn(mris, m, c)`: `val`
from row `vertex + 1` of column `c`; `MRISexportValVector`: the values; `MRISexportValVectorDouble(mris,
v, k)`: each value widened into `v[vertex + k]`. **FS-908** (class a): a vector of fewer values than
vertices, or a matrix of fewer rows or without column `c`, is read outside in FreeSurfer; the vertices
beyond it are left alone in both modes, noted.

**134.3 Through the curvature.** `MRISwriteD`, `MRISwriteMarked`, `MRISwriteArea(mris, name)`: the
curvatures saved, `d`, the mark or the area copied into them (134.1, vertices not ripped),
§122's `MRISwriteCurvature(mris, name)` (its status not returned), the curvatures restored;
`NO_ERROR`. `MRISreadMarked(mris, name)`: the curvatures saved, §122's `MRISreadCurvatureFile`; its
failure returns `Gerror` (the curvatures as the read left them); else the marks from `(int) curv`
(134.1) and the curvatures restored, `NO_ERROR`. `mris_place_surface --area-map <surface> <out>` is
`MRISread`, `MRIScomputeMetricProperties`, `MRISwriteArea`.

## 135. Validation plan, part 31

The probe's command of relay 38, `vcp` (an empty work folder with `d`; `SURFER_SIDEDOOR`): §127's
meshes read by `MRISread`, 0 to 3 vertices ripped, every vertex's 13 `float` fields (`val`, `curv`,
`stat`, `mean`, `mean_imag`, `std_error`, `imag_val`, `val2`, `val2bak`, `valbak`, `d`, `area`,
`origarea`: -5 to 5 in eighths; NaN, ±inf, -0, a signalling NaN, 1e10, -3e9 in heavy cases) and 6
integer fields (`marked`, `marked2`, `marked3`, `cropped`, `fixedval`, `annotation`: -3 to 5; ±70,000,
32,768, `INT_MAX`, `INT_MIN` in heavy cases), every face's mark; then 1 to 6 of 134.1-134.3's
functions by name (vectors of the vertex count, two more or one fewer; matrices of the vertex count
of rows, one more or one fewer, columns 0 to 4 of 1 to 3; `w` 1, 11 or 3; the writers to `c`,
`c.asc`, `c.vtk`, `c.mgh`, `d/c`, `nodir/c`; the reader from a name written before, `none`, `c`, `d/c`),
after each its status, `errno`, every field and face mark; at the end every file in the folder by its
bytes. An import FreeSurfer would read outside its vector or matrix for (FS-908) is written `G` on
both sides. Compared with the official build with `reproduce`: identical; the default identical but
where a noted correction changed the result. Observed (relay 38): seeds 7, 13 (500 cases each) and 17
(1,000): 0 different in both modes. On recorded heads (`flr war`, `mris_place_surface --area-map` of
each white and pial surface of three heads): the twelve files written are recon-all's `?h.area` and
`?h.area.pial` byte for byte, in the official build and the port (observed). A clean-room
implementer's black-box form: `mris_place_surface --area-map` of a recorded `?h.white` against its
`?h.area`.

## 136. The surface hash table, the intersections, the holes (fs.surf's `mrishash.cpp`, `tritri.cpp`, `MRISfillHoles`, taken early; relay 39 of track D)

**136.1 The table.** A grid of 2000 x 2000 x 2000 buckets of `res` millimetres (default 1), the
origin's bucket 1000 on each axis: a coordinate `x`'s bucket is `(int)(x / res + 1000)` in `double`
(truncated toward 0). A bucket is made the first time something is listed in it and lists face (or
vertex) numbers, each once, in the order they were added; a bucket emptied by removals still
exists. A store into a voxel outside 0 to 1999 on an axis is clamped onto the table's edge. A face
table (`MHTcreateFaceTable_Resolution(surf, which, res)`; `MHTcreateFaceTable(surf)` is the current
positions at 1 mm) first takes every face's centroid (the three corners' `which` coordinates summed
in `float`, each sum divided by 3 in `float`; a `which` the coordinate accessor does not know ends
the program with its message), then lists each face whose rip flag is 0, in face order, in every
voxel its triangle touches (136.2). A vertex table (`MHTcreateVertexTable_Resolution(surf, which,
res)`, `MHTcreateVertexTable` at 1 mm) takes the same centroids, then lists each vertex whose rip
flag is 0 in the voxel of its `which` position, here computed in `float` (`x / res` then `+ 1000`). **A point given in `float` is looked up the same way, in `float`** (the bucket of a vertex, `MHTacqBucket`: the
repulsions of the surface placement, `specs/mris_place_surface.md` §9.2 and §9.4); only the points of a triangle's sampling (136.2) and the searches of §148 are `double` **(observed**: with the lookup in `double` the placement's first error differs by 0.4 in 1,831,639).

**136.2 The voxels a triangle touches.** For corners `a`, `b`, `c` (the face's first, second and
third, `double`): `recip = 1 / res` (1 when `res` is 0). The longer of `|a - b|` and `|a - c|`
(their squares `sb`, `sc` compared as `sb >= sc ? sb : sc`, so a NaN `sb` gives `sc`) gives `M = ceil(2 L recip)` main steps
(1 when not above 0). Two points start at `b` and `c` and move by `(a - b) / M` and `(a - c) / M`
(each step added to the running point), for steps 0 to `M`. Step 0 lists the two points' voxels
(`b`'s, then `c`'s). At each later step, for each point in turn (`b`'s side first), when its voxel
differs from that side's voxel last recorded, the box from the recorded voxel to the new one is
listed (x outermost, then y, then z, each axis stepping from the recorded towards the new; the
recorded voxel itself left out); if either side moved, both sides' recorded voxels become their
new ones. Then, unless both points are in the same voxel, a rung from the `b`-side point to the
`c`-side point: `R = ceil(2 l recip)` steps (1 at least) for its length `l`, each step `0.9995 / R`
of the rung added to a running point that starts at the `b`-side point; at each step whose voxel
differs from the rung's last recorded voxel (starting at the `b`-side point's), the box between them
is listed as above and recorded. Listing a voxel already in the face's list does nothing; the list
holds 10,000 voxels (FS-911).

**136.3 Removing and adding a vertex's faces.** `MHTremoveAllFaces(mht, surf, vno)` and
`MHTaddAllFaces(mht, surf, vno)` (face tables only: a vertex table ends the program with
`checkConstructedWithFaces: MRIS_HASH_TABLE_NoSurface not initialized for faces`, `ERROR_BADPARM`)
take each of the vertex's faces in its face order (ripped faces skipped), sample its triangle at the
surface's present positions (136.2) and remove the face from (add it to) each voxel's bucket
(removal keeps the rest in order; a voxel without a bucket is skipped). Both return `NO_ERROR`.

**136.4 Does a face intersect another?** `MHTdoesFaceIntersect(mht, surf, fno)` (face tables only, as
136.3): 0 for a ripped face. Else the faces to ignore: `fno`, then for each of its corners in turn
each of that corner's faces not yet listed. The face's triangle is sampled (136.2); the faces listed
in the buckets of those voxels, in the voxels' and the buckets' orders, each once, the ignored ones
left out, are tested in turn against it (136.6): 1 at the first that intersects, else 0. A voxel
outside 0 to 1999 is looked up nowhere (FS-910). More than 10,000 such faces end the program
(FS-912). `MHTisVectorFilled(mht, vno, dx, dy, dz)` (face tables of the current positions only:
another `which` ends the program with `isVectorFilled: mht not loaded using CURRENT_VERTICES`,
`ERROR_BADPARM`): the vertex moved by `(dx, dy, dz)` (added in `float`), each of its faces in turn
(its corners at the table's positions, the vertex's at the moved one) tested as above with that
face's ignored faces: 1 at the first that intersects, else 0. `MHTtestIsMRISselfIntersecting(surf,
res)`: a face table of the current positions at `res`; 1 at the first face that intersects, else 0.

**136.5 Marking the intersections** (`mrisMarkIntersections(surf, FillHoles)`). A face table of the
current positions at 1 mm; every unripped vertex's mark cleared (ripped vertices keep theirs:
FS-916); each face, in order, that intersects (136.4) counted and its three vertices marked 1. With
`FillHoles` not 0: `mrisMarkIntersections(): Filling any holes`; each vertex's `val` set to 1 if its
mark is 0, else 0; the surface clusters of `val` above 0.5 (§132.1's map: no upper threshold,
positive sign, no minimum area, so the largest area is cluster 1); `  Found <n> holes` with `n` the
cluster count (FS-914); with `n` above 0 every vertex of a cluster numbered above 1 marked 1.
Standard output. Returns the faces counted. `mris_remove_intersection <in> <out> [--fill-holes]`
calls it first.

**136.6 Two triangles** (`tri_tri_intersect(V0, V1, V2, U0, U1, U2)`, Möller 1997, in `double`).
`N1 = (V1 - V0) x (V2 - V0)`, `d1 = -N1 . V0`; the signed distances `du_i = N1 . U_i + d1` (the dot
products `x x + y y + z z` left to right). If any `|du_i| > 1e-6` and `du0 du1 > 0` and `du0 du2 > 0`:
0. Each `|du_i| < 1e-6` becomes 0 (the magnitudes kept from before); the products recomputed; when
`|du0| < 1e-5`, `|du1| < 1e-5` and `|du2| < 1e-6` (the old magnitudes) all distances and products
are 0. The same for `V` against `U`'s plane (`N2`, `d2`, `dv_i`). The line's direction `D = N1 x N2`;
`index` its first largest magnitude component (x unless y's is greater, then z's if greater than
the running maximum). Each triangle's interval on the line from its corners' `index` components
`p0, p1, p2` and distances `d0, d1, d2` (products `d0 d1`, `d0 d2`): `d0 d1 > 0`: from corner 2
(`p2 + (p0 - p2) d2 / (d2 - d0)` and `p2 + (p1 - p2) d2 / (d2 - d1)`, each `((p - q) d) / (d - e)`);
else `d0 d2 > 0`: from corner 1; else `d1 d2 > 0` or `d0 != 0`: from corner 0; else `d1 != 0`: from
corner 1; else `d2 != 0`: from corner 2; else the triangles are coplanar: the answer is the coplanar
test with `N1`. Each interval sorted; 0 if they do not overlap (one's end below the other's start),
else 1. The coplanar test projects onto the axis plane where `N1` is largest (`|N0| > |N1|`: `|N0| >
|N2|` drops x, else z; otherwise `|N2| > |N1|` drops z, else y), tests each edge of V against each
edge of U (Antonio's test: `A` the V edge, `B = U0 - U1`, `C = V0 - U0` in the plane's two axes, `f =
Ay Bx - Ax By`, `d = By Cx - Bx Cy`; when `f > 0` and `0 <= d <= f`, or `f < 0` and `f <= d <= 0`,
`e = Ax Cy - Ay Cx` in `[0, f]` (or `[f, 0]`) is an intersection), then whether `V0` lies in U or `U0`
in V (the three edge-line values all of one sign, strictly).
**A triangle whose corners lie on one line** never comes here as it stands in a program that reads a surface (relay 57, the seventh chain's 37): when the surface is read its metric properties move every vertex without a normal, and that vertex's neighbours, by up to 0.001 mm on each axis (§40: a fixed rule by a hash, no random state), so the test sees a thin, proper triangle. That is why FreeSurfer says "crossing" exactly where the line really runs through the other face: 1,150 made pairs with at most one face on a line: all 591 proper ones by the test alone, 556 of the other 559 with a move of that size (118 of them hang on the move's digits); by the test on the corners as they were given 255 are otherwise. Two faces count as neighbours to be tested only when they share a voxel (136.4), **and then they are always tested**: no question of boxes or of distance comes before. It matters for faces nearly in one plane: with corners within some 6e-6 mm of it the test says "meet" for two faces that lie 0.09 mm apart (relay 58, the library chain's 560).

**136.6a A ray and a face** (`triangle_ray_intersect(p, n, U0, U1, U2)`; `mris_expand -norm`, §158.9; relay 56). `p`, `n` and the
corners in `double`, but **how far the plane lies is worked out in single precision**:
1. `b1 = U1 - U0`; `b2 = b1 x (b1 x (U2 - U0))`; each over its length (`sqrt((x² + y²) + z²)`; a length below
   `FLT_EPSILON`: no hit), all `double`.
2. The 3 x 3 matrix of `float`s with the columns `b1`, `b2`, `-n` (each number rounded), its inverse by
   `specs/freesurfer-maths.md` §17.5's "SVD inverse" (`float`), times `p - U0` rounded to `float` (§8.1's
   product): the third number of the product is `t` (a `float`).
3. The hit `q = p + t n` (`double`). (A `t` below 0 is a hit too: §158.9 asks for its side.)
4. For each edge in turn, from `A` to `B` with the third corner `C` (U0 U1 U2, then U1 U2 U0, then U2 U0 U1):
   `l = (B - A) / |B - A|`, `f = l (l . (C - A))`; `(C - A - f) . ((q - A) - f)` (`double`, dot products left to
   right) below 0 and not within 1e-15 of it: no hit.
`intersect_RayTriangle` (softsurfer's test): `n = (V1 - V0) x (V2 - V0)`, length 0: -1; `a = -n . (p - V0)`, `b = n . d`
(rounded to `float`); `|b| < 1e-8`: 2 when `a` is 0, else 0; `r = a / b` (`float`) below 0: 0; `q = p + r d`; then with
`uu, uv, vv, wu, wv` (`float`, `w = q - V0`) and `D = uv uv - uu vv`: `s = (uv wv - vv wu) / D` outside `[0, 1]`: 0;
`t = (uv wu - uu wv) / D` below 0 or `s + t` above 1: 0; else 1.

**136.7 Filling holes** (`MRISfillHoles(surf, fieldname, mri, thresh)`). Both a field name and a
volume: `ERROR: MRISfillHoles(): fieldname=<name> and mri is non-null`, -1; neither: `ERROR:
MRISfillHoles(): both fieldname and mri are null`, -1. A field name: the field copied into a new
volume of one voxel per vertex (`MRIcopyMRIS`, §130.1; its failure: -1). For each vertex the map's
value `v` (`float`, widened): the map set to 1 if `v > thresh` else 0, the vertex's `val` set to 1 if
`v < thresh` else 0 (FS-915). The clusters of `val` (as 136.5); `MRISfillHoes(): found <n - 1> holes`
(FreeSurfer's spelling); with `n` above 1 every vertex of a cluster above 1 set to 1 in the map and
counted. A field name: the map copied back into the field (`MRIScopyMRI`) and `  MRISfillHoles()
field <name>, found <n - 1> holes, filled <k> vertices`; a volume: `  MRISfillHoles() found <n - 1>
holes, filled <k> vertices`. Standard output; returns `k`. `MRISmarkEdge(surf, mask, metric, thresh,
FillHoles)` (§121) with `FillHoles` not 0 then fills the holes of `marked` at 0.5 (the mask not
applied) and adds the vertices filled (or the -1) to its count.

**136.8 Defects.** **FS-909** (class a): a resolution not above 0 (or NaN), a coordinate not finite
or so far that `x / res + 1000` passes the `int` range, or a step count beyond it: FreeSurfer takes
`INT_MIN` (the store clamps it to bucket 0; a lookup finds nothing; a step count becomes 1). By
default a clear error (`ERROR_BADPARM`, rule B); `reproduce` as FreeSurfer. **FS-910** (class c): a
lookup of a voxel outside the table is clamped as the stores are (rule A); `reproduce` looks nowhere.
**FS-911** (class c): a face touching more than 10,000 voxels: with `reproduce` each voxel beyond
prints `mhtVoxelList_Add(<x>, <y>, <z>): complete list too big!` on standard error and as an error
(`ERROR_NOMEMORY`) and is left out; by default every voxel is listed (rule A). **FS-912** (class a):
more than 10,000 faces near one face: with `reproduce` `mhtDoesTriangleVoxelListIntersect:
MHT_MAX_FACES exceeded!` as an error (`ERROR_NO_MEMORY`) and exit status 1; by default any number
(rule A). **FS-913** (class a, a hang): a face whose sampling passes 2^28 steps (main steps, rung
steps and listed box voxels), 2^22 voxels (by default) or a million voxels left out of the full list
(`reproduce`): refused in both modes, `surface hash table: a face too large for its voxels (...)`,
`ERROR_BADPARM` (FreeSurfer runs for hours, two messages per voxel). **FS-914** (class f, rule C,
kept in both modes): the hole counts printed (136.5's count includes the region around the holes;
136.7's is -1 with no vertex below the threshold). **FS-915** (class c): a map value equal to the
threshold, or NaN, is in neither map, so it is never filled and separates holes; by default the
inverted map is the binarized map's complement (rule A), `reproduce` as FreeSurfer. **FS-916**
(class c, rule C, kept): ripped vertices keep their old marks in 136.5 and count by them in the
hole filling.

## 137. Validation plan, part 32

The probe's command of relay 39, `mht` (an empty work folder with `d`; `SURFER_SIDEDOOR`): grids of
up to 6 x 5 with vertices moved by up to 3 mm in quarters, srd's small meshes scaled into 12 mm,
icosahedra of 1 or 2 subdivisions (radius 3 to 8) crumpled the same way, two grids crossing, a
triangle of 20, 150 or 160 mm over a small grid (FS-911), a triangle over a 76 x 76 grid of 0.25 mm
(FS-912); now and then every vertex moved 1,001.5, -1,000.75 or 1,600 mm along an axis (FS-910), in
heavy cases a coordinate NaN, infinite, 1e12 or -3e9; `Gdiag_no` -1 or 2; 1 to 3 faces and 1 or 2
vertices ripped, marks 0 to 2, original positions (the current ones scaled by 0.5, 1 or 2, plus
0.25) now and then; then 1 to 5 operations: a face table at `which` 4 (0 with original positions;
1, 2, 3 or 99 now and then) and resolution 1, 0.5, 2 or 0.25 (0, -1, -0.5, NaN in heavy cases; 1 or
2 for the large triangles), the default table, a vertex table, every face's test, a vertex's moved
test (each move -3 to 3 mm), its faces removed or added, a vertex moved by -3 to 3 mm in each
coordinate, the self-intersection test, 136.5 without or with holes filled, 136.7 of `marked`,
`val`, `curv`, `undefval`, `nosuch` or a volume (both now and then) at 0.5, 1, 0 (NaN in heavy cases)
with volume values in {0, 1, 0.5, 2, -1}, `MRISmarkEdge` (metrics 0, 1, 2, 5; thresholds 0.5 to 150;
with or without holes filled), the table freed; after a table operation the table's `which`,
resolution and kind and every bucket in the box of the vertices' voxels (the defined voxels clamped,
one voxel of margin; a box of more than 400,000 voxels written as its size), after 136.5, 136.7 and
`MRISmarkEdge` each vertex's mark, `val` and `undefval`, then `errno`. A test without a table is
written `G` on both sides. Compared with the official build with `reproduce`: identical; the default
identical but where a noted correction changed the result; FS-913's cases (the official build
stopped by the probe's 5-second alarm) counted, not compared. Observed (relay 39): seeds 7, 13 (500
cases each) and 17 (1,000): 0 different in both modes (16 FS-913 cases counted). On recorded heads
(`flr mki`, `real.py --mki`: three heads' `orig.nofix`, `orig`, `white`, `pial` and `inflated`
surfaces, with and without holes filled: the faces counted, the vertices marked, each cluster's
size): identical where the official build completes; it crashes (stack overflow, FS-901) filling
the holes of `orig.nofix` surfaces, which the port grows in full (observed). A clean-room
implementer's black-box form: `mris_remove_intersection` (with and without `--fill-holes`) on a
recorded `?h.orig`, and `mris_info`'s `num_intersecting_faces`.

## 138. Marks, settings, rip flags and face tests of a surface's vertices (fs.surf's `mrisurf_vals.cpp`, taken early; relay 40 of track D)

**138.1 Counts and marks** (each returns `NO_ERROR` unless said). `MRIScountMarked(mris, t)`: the
vertices not ripped whose mark (a 16-bit integer) is at least `t`; `MRISmarkedVertices`: those whose
mark is above 0. `MRISsetAllMarks(mris, m)`: every vertex's mark `m` (ripped ones too; the low 16
bits). Over the vertices not ripped: `MRISinvertMarks` and `MRISnotMarked` (the same): a mark of 0
becomes 1, any other 0; `MRISthresholdValIntoMarked(mris, t)`: the mark 1 where `val >= t`, else 0
(NaN: 0); `MRISmarkVerticesWithValOverThresh(mris, t)`: 1 where `val > t`, else 0; `MRISclearMark2s`:
`marked2` 0. `MRISexpandMarked`: in vertex order over every vertex (ripped ones too), a vertex whose
mark is 1 gives each 1-hop neighbour whose mark is 0 the mark 2 (a neighbour marked 2 in this pass
does not spread); then every mark 2 (those set before too) becomes 1. `MRISerodeMarked(mris, n)`: `n`
steps; in each, every vertex not ripped takes the smallest mark of itself and its 1-hop neighbours
(ripped ones included), all computed from the step's start (stored as a `float` in `tx`, which keeps
it). `MRIScloseMarked(mris, n)`: §99.2's dilation then the erosion, `n` steps each; `MRISopenMarked`:
the erosion then the dilation. `MRISsetFlags(mris, f)` and `MRISclearFlags(mris, f)`: the bits `f`
set in, or cleared from, every vertex's flags.

**138.2 Settings.** `mrisSetVal(mris, x)`: every vertex's `val` (ripped ones too; no status);
`mrisSetValAndClearVal2(mris, x)`: and `val2` 0; `MRISclearD`: every `d` 0. Over the vertices not
ripped: `MRISclearGradient` and `mrisClearGradient` (the same): `dx dy dz` 0; `mrisClearMomentum`:
`odx ody odz` 0; `mrisClearExtraGradient`: when the surface has its extra gradients, their three
entries 0; `MRISsetVals` and `MRISsetValues` (the same): `val`; `MRISsetVal2`: `val2`;
`MRISclearFixedValFlags`: `fixedval` 0; `MRISnegateValues`: `val`'s sign bit flipped (a NaN's too:
the official build flips the bit); `MRISabsVals`, `MRISabsCurvature`: `val`'s or `curv`'s sign bit
cleared; `MRISscaleVals(mris, s)` and `MRISmulVal(mris, s)` (the same): `val * s` in `float`, `val`'s
NaN first; `MRISsqrtVal`: a `val` above 0 replaced by its square root. `MRISextractCurvatureVectorDouble
(mris, v, k)`: each vertex's `curv` widened into `v[vertex + k]`; `MRISextractCurvatureDoubleVector(mris,
v)`: into `v[vertex]`.

**138.3 Rip flags.** `MRISripLabel(mris, label)`: each label point's vertex ripped (deleted points
too). `MRISripNotLabel(mris, label)`: each point's vertex marked 1; every vertex whose mark is then 0
ripped (ripped ones again, counted); each point's vertex's mark 0 again; `MRISripNotLabel() ripped
<n>/<nvertices> vertices (<k> unripped)` on standard output (`n` the vertices ripped by it, `k` the
others). **FS-917** (class a): a label point naming no vertex of the surface (-1, or beyond it) is
written outside the vertices by FreeSurfer; both modes skip the point, noted. `MRISripMarked`: every
vertex whose mark is not 0 ripped; `MRISripUnmarked`: every one whose mark is 0;
`MRISripZeroThicknessRegions`: every vertex not ripped whose white and pial positions differ by less
than `FLT_EPSILON` (1.1920929e-7) along each axis (the `float` differences; NaN: no) ripped.

**138.4 Face tests and the rest.** `mrisAnyVertexOfFaceMarked(mris, f)` and `triangleMarked` (the
same): 1 when a vertex of face `f` has a mark other than 0. `findNonMarkedFace(mris, v, w)`: the first
face of vertex `v`'s list whose mark is 0 and that has `w` as a vertex, else -1; a `v` outside the
surface, or `w` equal to `v`, is a failed assertion (`ASSERTION FAILED: <official source
folder>/utils/mrisurf_vals.cpp:1768 (0 <= vno) && (vno < mris->nvertices)`, or `:1769 vno != vn1`;
FS-03). `mrisMarkBadEdgeVertices(mris, m)`: for each vertex not ripped, its first 1-hop neighbour of a
number at least its own whose edge with it lies in a number of faces other than 2 (the vertex's other
1-hop neighbours that are neighbours of that one and make a face with the two, §105's face test):
both marked `m`; the vertex's other edges not looked at; returns twice the vertices that found one.
`detectContrast(mris)`: `Detecting contrast direction:` on standard error, then the means of the
vertices not ripped of `val2` (white matter) and `val2bak` (grey matter), summed in vertex order in
`double`: ` right direction [ GM (<gm>) < WM (<wm>) ]` and 1 when the white mean is the larger, else `
inverted [ WM (<wm>) < GM (<gm>) ]` and -1 (`%3.2f`; no vertex: `0 / 0`, printed `-nan`).

## 139. Filters of the vertices' values (fs.surf's `mrisurf_vals.cpp`, taken early; relay 40 of track D)

Each filter step reads the values of the step before (its new values in `tdx` first, then copied),
but the soap bubbles, which update in place in vertex order. All return `NO_ERROR` unless said.

**139.1 Averages** (`float`). One step's new value of a vertex: its own value plus its 1-hop
neighbours' that count, in list order, the running sum the first operand (its NaN passed on), over
their count plus one (counted in `float` from 0); a vertex whose 1-hop count is not above 0 keeps its
value undivided (the official build skips the division by 1: a signalling NaN stays signalling).
`MRISaverageVals`, `MRISaverageVal2s`, `MRISaverageVal2baks`, `MRISaverageD`, `MRISaverageCurvatures`
(§116; then the curvature extremes): `navgs` steps of `val`, `val2`, `val2bak`, `d`, `curv`, over the
vertices not ripped and their neighbours not ripped. `MRISaverageMarkedVals`: of `val`, a vertex
unmarked (mark 0) neither changing nor counted. `MRISaverageMarkedCurvatures`: of `curv` at the marked
vertices, every neighbour not ripped counted; then the extremes. `MRISaverageMarkedStats`: of `stat`
as `MRISaverageVals`, each step then marking 2 every vertex not ripped of mark 0 whose new `stat` is
not within `FLT_EPSILON` of 0 (NaN included). `MRISminFilterCurvatures` and `MRISmaxFilterCurvatures`:
`n` steps of `curv` replaced by the smallest (largest) of it and its neighbours not ripped (by `<`, `>`
in list order: a NaN neighbour never wins, a vertex's own NaN is kept); then the extremes.

**139.2 Medians.** `MRISmedianFilterVals`, `...Val2s`, `...Val2baks`, `...Curvature` (`n` steps of
`val`, `val2`, `val2bak`, `curv`) and `MRISmedianFilterD(mris, n, t)` (of `d`; over the neighbours in
use when `t` is not 0, else the 1-hop ones): the vertex's value and its neighbours' not ripped, in
list order, sorted by glibc 2.35's `qsort` (`specs/glibc-qsort.md`'s merge order, the comparison 1, -1
or 0 by `>` then `<`: a NaN compares equal to everything); the middle one of an odd count, else
`(a[n/2 - 1] + a[n/2]) * 0.5` in `float`, the lower one first. **FS-971** (class a): more than 1,023
values are written past FreeSurfer's list of 1,024; both modes sort them all, noted.
`MRISgaussianFilterD(mris, w)`: one step of `d`: `(d w + sum of the neighbours' d (1 - w)) / (w +
their count (1 - w))` in `double` (each product the value first; `1 - w` computed once), stored as a
`float`.

**139.3 Modes.** The table's last entry `max`: from 0, raised by every vertex's `val` (ripped ones
too) above it (`max` as a `float`), truncated as x86-64 does (`INT_MIN` for NaN and beyond the `int`
range). `max + 1` below 0: `Cannot allocate memory` and `MRISmodeFilterVals: could not allocate histo
array of <max + 1> ints` on standard error (`ErrorExit`, `ERROR_NOMEMORY`: status 254; both filters'
wording). A vertex's mode: its 1-hop neighbours' values rounded (`nint`, §8: FS-12), those below 0
skipped, each counted; from 0 (`MRISmodeFilterVals`) or 1 (`MRISmodeFilterZeroVals`) upwards to `max`,
the value of the largest count, the first of a tie, at 1 a count of 0 never winning; 0 when none
wins. **FS-972** (class a): a value that rounds above `max` (2.6 next to a largest value of 2.6) is
counted outside FreeSurfer's table: `reproduce` drops it (FreeSurfer's result); by default the table
covers every rounded value, noted. The passes: the marks cleared (§99.2); each vertex not ripped and
of mark 0 counted as zero when its `val` rounds to 0 and given its mode in `valbak`
(`MRISmodeFilterZeroVals`: only those rounding to 0; the others' `valbak` their `val`); then each
vertex not ripped marked 0 when its `val` differs from `valbak` (`!=`: a NaN always differs), counted
as changed, else 1, and given `valbak`; each vertex not ripped of mark 0 then unmarks its 1-hop
neighbours; `iter <k>: <changed> changed, <zeros> zero` on standard output. `MRISmodeFilterVals(mris,
n)`: up to `n` passes, ending after one without change; `MRISmodeFilterZeroVals`: while a pass changed
some vertex and processed some zero. The marks cleared at the end. **FS-973** (class a: a hang): with
`reproduce`'s `nint` (NaN gives `INT_MIN`), a NaN value next to a lasting zero changes at every pass
and FreeSurfer never ends (a line per pass); both modes end at the first pass that leaves every
value, `valbak` and mark as the pass before did, noted.

**139.4 Soap bubbles.** `MRISsoapBubbleVals(mris, n)` and `MRISsoapBubbleD` (`val`, `d`): with
`Gdiag`'s show and verbose bits `performing soap bubble smoothing of vals for <n> iterations.` (`D
vals`) on standard output; `n` passes in vertex order, in place: each vertex not ripped whose mark is
not 1 and whose 1-hop neighbours include marked ones (any mark but 0, ripped ones too) takes their
mean (`double`, from 0, stored as a `float`) and the mark 2.

## 140. The long-range neighbours (fs.surf's `mrisurf_vals.cpp`, taken early; relay 40 of track D)

**140.1** `MRISsampleDistances(mris, counts, m)` (for `mris_register`, `mris_sphere`,
`mris_curvature`): `m` of 100 or more ends the program (`MRISsampleDistances: temporaries are too
small`, `ERROR_OUT_OF_BOUNDS`). With `VDIAG1` set, `\nlooking for vertex pair <VDIAG1>, <VDIAG2>`
(`atoi`; -1 when unset). With `Gdiag`'s heartbeat bit, `\nsampling <k> dists/vertex (<a> at each dist)
= <b>MB` (`k` the counts of the distances beyond the surface's neighbourhood size; `a = k / (m -
nsize)`, `b = k * vertices not ripped * 4 * 3 / 1048576`, `float`, `%2.1f`). For each vertex in order:
with the heartbeat bit, `%<p> done` at every tenth vertex (`p = 100 vno / nvertices`, `%1.0f`);
**FS-974** (class a): fewer than 10 vertices make FreeSurfer divide by 0 (signal 8), as `reproduce`
ends; by default every vertex is reported. A ripped vertex skipped. Otherwise: its neighbours in use
set to its largest neighbourhood (an assertion that it is above 0, line 3604); the surface's size
`nsize` that one (the first vertex's; another size ends the program: `MRISsampleDistances: different
vertexs had different nsizeMax`); its neighbour list and distance arrays given room for `capacity` =
its count in use + the counts summed, the new places 0 (**FS-976**, class a: counts summing below 0
make FreeSurfer read and write outside the list, and so would more than 32,767 neighbours **stored** for one vertex, the most its count can hold; both modes stop with
`MRISsampleDistances: cannot sample ...`, `ERROR_BADPARM`, noted. The room alone is no danger: counts far above what the rings hold are answered, `samplec 4 0 0 0 0 40000` like a count of the whole ring (**observed**)). The walk: the vertex marked 1;
ring `r` from 1 to `m`: every vertex not ripped and not marked among the 1-hop neighbours of the
ring before's (in order) marked `r` and appended (more than 20,000 walked end the program:
`MRISsampleDistances: too many neighbors`); then each ring vertex's `d`: the smallest, over its
neighbours not ripped of a mark other than 0 and `r`, of their straight distance (`float`; beyond ring
1 divided by 1.09, or 1.2071068 on a quadrangle surface) plus their `d`, from 1,000,000; rings 1 and 2
then the straight distance to the vertex instead; a `d` of 500,000 or more prints `***** WARNING -
surface distance not found at vno <v>, vall[<n>] = <w> (vnb[<n>] = <u> ******` (no newline; `<n>` the place in the walk, the vertex itself at place 0; `<u>` the vertex of the ring before from which `<w>` was reached) and
ends with status 1; the `VDIAG` pair prints `vn <w> is <d> mm from v <v> at ring <r>` (`%2.3f`).
Then, in place, each ring vertex's `d` the smaller of it and, over its neighbours of mark `r`, their
`d` plus their straight distance (divided as before). A ring asked for (count above 0) with no more
vertices than asked is appended whole (each with its `d` as the original distance; the room checked:
an assertion, line 3844): **also a ring the list holds already**, whose vertices then stand in it twice (rings 1 to 3 after a read, when they are
asked for: `mris_curvature -distances 10 10`; **(observed)**); else `count` vertices drawn: an index `nint(randomNumber(0, found - 1))`
(drawn again while it names one taken), kept unless its angle with one taken from this ring
(`Vector3Angle` of the two vertices' `float` offsets from the vertex, as a `float`) is below
`0.9 * 2 pi / count` (as a `float`; the offsets current positions, `Vector3Angle` `specs/freesurfer-maths.md` §8.5's). Every index drawn (but one already taken) counts as a try, **the one that is
taken too: its own try can shrink the angle for the next vertex**; when the tries for one of the `count` vertices pass `found`, the angle is multiplied by 0.75 (`float`) and the tries start again from 0 (they also do for the next vertex; the
angle stays small for the rest of the ring), and an angle below `FLT_EPSILON` then keeps the draw (the room: line 3889). With `Gdiag_no` the vertex and the
verbose bit: `v<n>` (the walk's count and vertices) and `vn<n>` (the neighbours in use) written in
the work folder, every vertex's `curv` its `d` and §122's `MRISwriteCurvature` of `lh.dist`
(`rh.dist`). The walked vertices' marks and `d` 0. **140.2** Then each vertex's immediate neighbours
(its first `v3num`, `v2num` or `vnum` by its largest size) take their straight distances as original
distances, but for a neighbour that is ripped, which keeps the original distance it had (0 where there was none); `vtotalsMightBeTooBig` 1; for each pair (a vertex not ripped and each of its neighbours in
use not ripped, the first place of the vertex in that one's list) both original distances their mean
(`(a + b) * 0.5`, `float`, the neighbour's first). On standard error, for each original distance not
below 1e-15 in size (NaN counts as not zero) at a vertex other than 0 before any such: `first zero
distance at v <v>, n <n> (vn = <w>)` (FreeSurfer's wording), and the zero ones: `zero distance at v
<v>, n <n> (vn = <w>)` for the first 49, `further zeroes elided` at the 50th, then, only when there is a zero one, `Of <n> neighbours,
<k> are at distance zero`. Current distances that had been freed are there again afterwards for the neighbours the vertex already had, with their old numbers, and 0 for the added places (**observed**). With `Gdiag_no` (0 or more): `v<n>.log` with `<i>: <neighbour>, <distance>`
(`%f`) per neighbour in use (**FS-977**, class a: a `Gdiag_no` beyond the vertices, or a ripped one
without original distances, is read outside; the second is FreeSurfer's crash (signal 11), as
`reproduce` ends; otherwise both modes skip the log, noted). `avg_nbrs` the neighbours in use summed
over the vertices not ripped, as a `float` quotient; with the show and verbose bits `avg_nbrs = <a>`
(`%2.1f`); with the heartbeat bit ` done.`. **140.3** `MRISsampleAtEachDistance(mris, n, k)`: nothing
for `n` 0; with the heartbeat or show bit `sampling long-range distances` (no newline); then 140.1 with
`k` at each distance up to `n` (**FS-975**, class a: `n` of 200 or more writes past FreeSurfer's array
of 200; both modes go on, and 140.1 stops at 100, noted).

## 141. Validation plan, part 33

The probe's command of relay 40, `vls` (an empty work folder with `d`; `SURFER_SIDEDOOR`, and
`FREESURFER_SEED` from the case): grids of 2 to 5 x 2 to 5, srd's small meshes, icosahedra of 1 or 2
subdivisions read by `MRISread`, now and then (grids and icosahedra) the neighbourhood set to 2 hops
(`MRISsetNeighborhoodSize`), 0 to 3 vertices ripped, `Gdiag`'s show and verbose bits one case in four,
the extra gradients one in three, every vertex's 13 `float` values (`val val2 val2bak valbak curv d
stat dx dy dz odx ody odz`: -5 to 5 in eighths, or whole numbers 0 to 4; NaN, ±inf, -0, signalling
and negative NaNs, 1e10, -3e9 in heavy cases), white and pial positions (equal, 1e-8 or 2e-7 apart,
or eighths apart; a NaN in heavy cases), 5 integers (mark, `marked2`, annotation, flags, `fixedval`:
-1 to 3; ±70,000, 32,768, `INT_MAX`, `INT_MIN` in heavy cases) and its extra gradients, every face's
mark, the seed (1 to 999), `Gdiag_no` (-1, a vertex one case in ten), the heartbeat bit one case in
eight, the `VDIAG` pair one in eight, a label of 0 to 6 points (in heavy cases now and then -1 or
beyond the surface); then 1 to 6 of 138-140's functions by name (counts 0 to 3; marks and flags as
the integers; thresholds and factors as the values; the Gaussian weight 0, 0.25, 0.5, 0.75 or 1, NaN
in heavy cases; faces in the surface; `findNonMarkedFace`'s vertex now and then -1 or beyond, its
second vertex now and then the same; the sampling to 0 to 4 rings (100 one case in twenty) with
counts 0 to 20, at each distance to 0 to 3 (150 or 250 now and then) with 0 to 8;
`MRISmodeFilterZeroVals` only in cases without special values: FS-973's NaN would make the official
build print for the probe's whole 5-second alarm); after each its status, every vertex's 15 values
(with `tx` and `tdx`), rip flag, mark, `marked2`, flags, `fixedval`, annotation and extra gradients,
every face's mark and the curvature extremes; after a sampling also every vertex's neighbours in use,
their size and original distances, the surface's size, `avg_nbrs` and flag; at the end every file in
the folder but the surface by its bytes. A rip by a label with a point outside the surface (FS-917)
is written `G` on both sides. Compared with the official build with `reproduce`: identical; the
default identical but where a noted correction changed the result. Observed (relay 40): seeds 7, 13
(500 cases each) and 17 (1,000): 0 different in both modes. `tests/vals_defaults.rs` checks FS-917,
FS-971 (1,100 neighbours in use), FS-972, FS-973, FS-974, FS-976, an undivided lone vertex, a
median's NaN order and `detectContrast`'s `-nan` (the reproduce values observed from the official
build's arithmetic). A clean-room implementer's black-box forms: `mris_register` and `mris_sphere`
(their long-range distances and averages), `mris_ca_label`'s and `mris_fix_topology`'s smoothing,
against the recorded heads.

## 142. The rest of the vertex-value functions: rip dilation, the vector registration's values, the mode filter of the annotations, disks of a target sum (fs.surf's `mrisurf_vals.cpp`, taken early; relay 41 of track D)

Each of these serves one program, or none on the default paths. All return 0 (`NO_ERROR`) unless
said.

**142.1 Rips and faces.** `MRISsetRipInFacesWithRippedVertices(mris)`: every face ripped (flag 1)
when one of its three vertices is ripped (flag not 0), else not (0); every vertex then a border
vertex (`border` 1) when it is a vertex of a ripped face, else 0. `MRISdilateRipped(mris, n)` (for
`mri_surf2surf`'s patch dilation, `mris_map_cuts`, `mris_register_to_volume`): `n` times (none for `n`
not above 0), every vertex's new flag is its own, but a vertex of flag 0 next (1 hop) to a vertex of
flag not 0 gets 1; the flags are kept through `tx` (each vertex's `tx` ends as its flag, as a
`float`); then the faces as above. `MRISerodeRipped(mris, n)` (`mris_nudge`, the surface deformation):
`n` times, every vertex's new flag the smallest of its own and its 1-hop neighbours' (as signed
bytes: -1 is below 0), through `tx`; then the faces. `MRISripZeros(surf, mri)` (`mri_fieldsign`):
with a volume whose width is not the vertex count, `ERROR: MRISripZeros(): dimension mismatch` on
standard output and 1; else every vertex of flag 0 whose value (frame 0 of the volume's first row at
its column, as a `double`; without a volume its `val`) is below 1e-5 in magnitude gets flag 1 (NaN:
not); 0. `MRISripUnknown(surf)` (`mri_gtmpvc`'s surfaces): every vertex (ripped ones too) whose
annotation's colour is not in the surface's colour table, or is its first entry's, gets flag 1. An
annotation's colour: its low byte red, the next green, the next blue; its index the first entry of
those three components (an empty place never matches), else -1. **FS-984** (class a: memory never
written): for a surface without a colour table FreeSurfer prints `CTABfindAnnotation: ct was NULL`
(standard error) for each vertex and decides by an index it never computed; both modes take -1 (every
vertex ripped), noted.

**142.2 The vector registration's values** (`mris_register`'s vector mode, `mris_make_template`):
each vertex may carry two arrays of `nvals` floats, the values in use and the original ones.
`MRISsetCurvaturesToValues(mris, f)`, `MRISsetCurvaturesToOrigValues`, `MRISsetOrigValuesToCurvatures`,
`MRISsetOrigValuesToValues`, `MRISsetValuesToCurvatures`: for every vertex of rip flag 0 in order, the
named copy at field `f` (values in use `<-` curvature, originals `<-` curvature, curvature `<-`
originals, values in use `<-` originals, curvature `<-` values in use). No return value. **FS-980**
(class a): a field outside a vertex's arrays reads or writes outside them in FreeSurfer; both modes
skip that vertex, noted. **FS-981** (class a: a crash): an unripped vertex without arrays crashes
FreeSurfer (signal 11; the vertices before it already set): `reproduce` ends so; by default it is
skipped, noted.

**142.3 The mode filter of the annotations** (`MRISmodeFilterAnnotations(mris, n)`: `mris_ca_label`
with its default of 10 passes). The program's annotation table (`annotation.cpp`: entries of an
index, a name and an annotation; the default table file `$FREESURFER_HOME/Simple_surface_labels2009.txt`,
`./` without `FREESURFER_HOME`, read on the first lookup while the program has none; a colour table
sets it, entry `k` index `k`, only while the program has none). (1) `max`, from 0: the largest table
index of every vertex's annotation (ripped ones too; -1 for one the table does not hold). (2) `max + 1`
below 0 (an index of 2^31 - 1): `Cannot allocate memory` and `MRISmodeFilterVals: could not allocate
histo array of <max + 1> ints` on standard error (`ErrorExit`, `ERROR_NOMEMORY`). (3) With a surface
colour table, the program's table set from it (`set_atable_from_ctable(): <k> entries` on standard
output when it had none). (4) Up to `n` passes: for every vertex of rip flag 0, in order, its
neighbours in use (`vtotal`: ripped ones too) and then itself counted by table index (the
annotations the table does not hold skipped), each index remembering the last annotation counted
under it; the candidate first the vertex's own (its index's count and its annotation; count 0 and
annotation 0 when the table does not hold it); then indices 1 to `max` in order, a larger count
replacing the candidate (ties to the earlier); the candidate is the vertex's new annotation (kept in
`undefval`). Then every vertex of flag 0 takes its new annotation, those that changed counted; a pass
without a change ends the passes. (5) `<k> filter iterations complete (<n> requested, <changed>
changed)` on standard output, `k` the pass that changed nothing (from 0), or `n`. **FS-978** (class
c): (1) runs before (3), and (3) sets nothing when the program has a table, so a surface whose
annotations come from its own colour table is filtered through the default file's table or one used
before; without a table and without a default file every lookup of (1) fails (`could not open
translation file ./Simple_surface_labels2009.txt` on standard error, one per lookup), `max` stays 0,
and (4) can change only the annotations the table does not hold (to 0). By default, for a surface
with a colour table of entries, (3) is done first and every lookup goes through a table built from
the surface's own colour table (the program's table set as FreeSurfer sets it); noted when
FreeSurfer's lookups would differ (a program table of other indices or annotations, or none with
vertices to filter). `mris_ca_label` sets the table from the same colour table first: its results are
the same in both modes. **FS-979** (class a): in FS-978's second case FreeSurfer counts the indices
above 0 outside its counts of one entry (memory corrupted); `reproduce` gives the result its defined
part decides (each vertex keeps an annotation the table holds, the others become 0), noted.

**142.4 A disk of a target sum** (`MRISdilateVertexToSum(vno, surf, measure, target)`:
`mri_binarize --dilate-vertex-sum` with a measure volume, `--dilate-vertex` with the areas and a
target of pi r^2). `MRISdilateVertexToSum(): vno=<vno>, targetSum = <target>` (`%g`) on standard
output; no mask after `ERROR: MRISdilateVertexToSum(): surf is NULL`, `... vno=<vno> out of range 0 to
<n>`, `... measure->width=<w> != nvertices = <n>`; without a measure the surface's metric properties
are computed (§38, its areas) and a target not above 0 gives `... targetSum = <target>, must be > 0
with area`. Then passes of 1, 2, ... hops: each pass lists the vertices within `h - 1` links of `vno`
(§112.2's hop lists, which set every listed vertex's `undefval` to its hop) and sums their values
(the measure's frame 0 of its first row, as `float` widened to `double`, each value added before the
running sum; or each vertex's `area` added after it), from 0; a vertex counted; then `hop <h> <sum>
<count>` (`%3d %8.3f %6d`); the passes go on while the sum is below the target (NaN ends them). The
count is never reset between passes: **FS-982** (class c): FreeSurfer reports `ERROR:
MRISdilateVertexToSum(): not possible to achieve target sum <target>` (no mask) as soon as its count
over every pass reaches the surface's vertex count, though the last pass holds fewer (on recon-all's
white surfaces a disk of 50 mm, 7,854 mm^2, about 11,000 to 12,600 vertices, is reported as not
possible at pass 45 or 46, the count past 119,000); and when the vertex's part of the surface is used
up it goes on with a pass per vertex counted. By default the check uses each pass's own count (a pass
holding every vertex reports it), a pass that adds no vertex reports it at once, and the hop lines
keep FreeSurfer's running count; noted when the outcome differs. The mask: a new `float` volume of
one voxel per vertex (`MRIalloc`), 1 at the vertices of the last pass's hop lists, 0 elsewhere.
**FS-983** (class a: a crash): with a target no pass is needed for (not above 0 with a measure, not a
number) FreeSurfer builds the mask from hop lists of no hops and crashes (signal 11; FS-530):
`reproduce` ends so; by default `ERROR: MRISdilateVertexToSum(): targetSum = <target>, must be > 0`
(` with area` without a measure) and no mask.

**142.5 The rest.** `MRISdilateConfined(surf, mask, a, n, id)` (`annotation.cpp`'s area-32 split): two
copies of the mask (one voxel per vertex); `n` times: every vertex in order, with `a` above -1 one whose
annotation's colour-table index (142.1) is not `a` set to 0 in the second copy; else one set (not 0)
in the first copy set to 1 in the second; else set to 1 when one of its 1-hop neighbours of flag 0 is
set in the first; then the second copied into the first. With `id` above 0 every vertex set in the
result gets the annotation of colour-table index `id` (its blue byte, green, red). The result. FS-984
for a surface without a colour table and `a` above -1; **FS-985** (class a: memory never written): an
index the table has no annotation for (no table: `CTABannotationAtIndex: ct was NULL`; outside it:
`... index <id> was OOB`; an empty place: no message) leaves FreeSurfer's annotation unwritten; both
modes change no annotation, noted. `MRISannotation_to_label(mris, k)` (`mris_hausdorff_dist`): the
vertices of flag 0 whose annotation is that of colour-table index `k`, in vertex order, as a new label
of exactly as many places named as the entry; none when there are none; FS-985 likewise (no label).
`MRISaccumulateMeansOnSurface(mris, t, d)`, `...ImaginaryMeans...` (`mean`, `mean_imag`):
`(x t + val d) / (t + d)` at every vertex of flag 0, in `float` (each product the count first, the
counts as `float`, the sum `t + d` in `int`, wrapping); `...StandardErrors...` (`std_error`): `(x t^2
+ val d^2) / (t + d)^2`, the squares in `int` (wrapping). `MRISclearWhichAndVal2(mris, w)`: `w` 2
clears the original area and `val2` of every vertex of flag 0, 3 its curvature and `val2`, 1 and 10
every vertex's `val` and `val2`; any other `w` fails an assertion at the first vertex of flag 0
(`ASSERTION FAILED: .../utils/mrisurf_vals.cpp:4137 false`; FS-03). `MRISmarkRandomVertices(mris, p)`:
every vertex of flag 0 in order marked 1 when a draw of `randomNumber(0, 1)` (`specs/freesurfer-core.md` §9, as a `float`) is
below `p`. Not ported: `MRISlogOdds` (waits for `MRISdistanceTransform`), `MRISgetHistogram` and
`MRIScomputeAverageCircularPhaseGradient` (no program calls them).

## 143. Validation plan, part 34

The probe's command of relay 41, `vlr` (an empty work folder with `d`; `SURFER_SIDEDOOR`, and
`FREESURFER_SEED` from the case): vls's grids, srd's small meshes and icosahedra read by `MRISread`,
now and then at 2 hops; every vertex's rip flag (0; 1, 2 or -1 in one case in three), annotation (one
of six colours of the case, now and then 0, -1, `0xffffff` or another), curvature, `val` (eighths; 0,
-0, 5e-6, -9e-6, 2e-5 or NaN one time in four), `val2`, original area, `mean`, `mean_imag`, `std_error`,
mark and vector-registration values (0 to 3 pairs; none for some vertices in one case in six); every
face's rip flag; the program's table: none, a table file where FreeSurfer looks for its default one
(lines `<index> <name> <r> <g> <b> 0` of the case's colours; indices repeated, 70,000 or negative now
and then; a line it cannot read; none), or a colour table set as the table; the surface's colour table
(none one case in four; 0 to 6 entries, empty places); `Gdiag_no`; a seed; a measure volume (float,
`uchar`, `int` or `short`; its width now and then one off) of eighths (NaN, -NaN, inf, -2 in heavy
cases); then 1 to 4 of 142's functions (filter passes 0 to 10; dilations and erosions 0 to 3; fields
0 to 2, now and then -1, 3 or 7; disks around a vertex (now and then -1 or beyond) with the measure,
the areas or no surface, targets 0.5 to 1,000, now and then 0, -1, NaN, inf or 1e9; the accumulation
counts 0 to 50,000 and -1; the clear's fields 0, 1, 2, 3, 5, 10; probabilities -1 to 2; label indices
-1 to 5); after each its status, every vertex's flag, border, annotation, `undefval`, curvature, `tx`,
area, values, mark and value arrays, every face's flag, a disk's or a confined dilation's mask, a
label's size, places, name and vertices. `G` (both sides) where FreeSurfer would read memory it never
wrote (FS-980, FS-984, FS-985). Compared with the official build with `reproduce`: identical; the
default identical but where a noted correction changed the result. Observed (relay 41): seeds 7, 13
(500 cases each) and 17 (1,000): 0 different in both modes. On the recorded heads (`real.py --vlr`, 3
heads, both hemispheres): `mris_ca_label`'s filter of `aparc`, `aparc.a2009s`, `aparc.DKTatlas` and
`BA_exvivo` and disks of 5, 20 and 50 mm around vertices 0, 1,000 and 50,000: 78 of 78 identical with
`reproduce`; by default the 18 disks of 50 mm, which FreeSurfer reports as not possible (FS-982), are
found (11,002 to 12,639 vertices, 55 to 59 hops; observed). `tests/valrest_defaults.rs` checks
FS-978 to FS-985 in both modes, indices of 2^31 - 2 and 2^31 - 1, the rips and faces and the unknown
field's assertion. A clean-room implementer's black-box forms: `mris_ca_label` (its filter, on the
recorded heads), `mri_binarize --dilate-vertex` and `--dilate-vertex-sum`, `mri_surf2surf`'s patch
dilation.

## 144. The rest of the topology: Euler counts, edge and link removal, the surface check, the removal and renumbering of ripped vertices, the eversion (fs.surf's `mrisurf_topology.cpp`, taken early; relay 42 of track D)

A vertex's neighbour list holds its 1-hop neighbours first (`vnum` of them), then those at 2 and 3
hops (`v2num`, `v3num` counted from the start), then any sampled ones; `vtotal` are in use (the
count of its current size `nsizeCur`, or more after a sampling); `nsizeMax` the largest size it
knows. Its face list holds `num` faces and, for each, the vertex's place (0 to 2) in that face.

**144.1 Counts.** `MRIScomputeEulerNumber(mris, &nv, &nf, &ne)` (`mris_euler_number`,
`mris_fix_topology`, `mri_segstats`'s surface counts): `nf` the unripped faces, `nv` the unripped
vertices, `ne` for each unripped vertex its 1-hop neighbours of a larger number that are unripped;
returns `nv - ne + nf`. `MRIStopologicalDefectIndex(mris)`: with the same counts `e`, `|2 - e| + |2 ne -
3 nf|`. `mrisCountTotalNeighbors(mris)`: over the unripped vertices, `vtotal + 1`.
`MRIScountTotalNeighbors(mris, n)`: over the unripped vertices, 1 each (`n` 0) or `vnum`, `v2num`,
`v3num` (`n` 1, 2, 3); each such vertex must know `n` hops (`nsize <= vt->nsizeMax`, an assertion,
line 931 of `utils/mrisurf_topology.cpp`, FS-03); any other `n` (negative) ends the program with
`MRIScountNeighbors(<n>): max nbhd size = 3` (`ErrorExit`, `ERROR_UNSUPPORTED`). `edgeExists(mris,
a, b)`: 1 when `b` is among `a`'s 1-hop neighbours. `vertexInFace(mris, v, f)`: 1 when `f` is in
`v`'s face list. `mrisCountValidLinks(mris, a, b)`: the unripped faces of `a`'s list in which `b`
follows `a` (the vertex after it in the face, the first after the third), each place of `a` counted;
the other direction is not counted (FS-990). `MRISgetNeighborsBeginEnd(mris, v, inner, outer)`: the
places of the neighbours from `inner` to `outer` hops: begin 0, `vnum`, `v2num` (inner 1, 2, 3), end
`vnum`, `v2num`, `v3num` (outer 1, 2, 3), each count read as a signed 16-bit value widened to an
unsigned 64-bit one; `(0, 0)` when `inner > outer`; otherwise, unless `outer` is at most 1, the
vertex's clock must be the surface's (assertion, line 1009), and another `inner` or `outer` fails one
(lines 1015, 1021).

**144.2 Edges and links.** `mrisAddEdge(mris, a, b)`: each of the two gets the other at the end of
its 1-hop ring (its list made exactly `vnum + 1` long, so neighbours beyond one hop are dropped), its
count in use its 1-hop count, its sizes 1 (§87's edge addition, with its messages).
`mrisRemoveEdge(mris, a, b)`: the first `b` among `a`'s 1-hop neighbours removed, the later 1-hop
neighbours moved one place down; `vnum` one less; `vtotal`, `v2num` and `v3num` left as they were,
so the old last 1-hop neighbour also stands after the ring (FS-989). Nothing when `b` is not there.
`mrisRemoveVertexLink(mris, a, b)`: the first `b` among `a`'s 1-hop neighbours removed from the
neighbours in use (those after it, up to `vtotal`, moved down one place); `vnum` and `vtotal` one
less; `v2num` and `v3num` as they were (FS-989); returns 0. **FS-992** (class a: memory corrupted):
when `vtotal` is below the place after `b` (a neighbourhood size of 0), FreeSurfer moves a negative
count of entries: its memory copy then writes over the memory around the list (observed: the program
goes on with other vertices' lists corrupted); both modes move the 1-hop ring's later entries down
and lower `vnum` only, noted. `MRISremoveTriangleLinks(mris)`: only for a quadrangle surface (type
0, `MRIS_BINARY_QUADRANGLE_FILE`) whose links are not yet removed (`triangle_links_removed`, then set
to 1): with `DIAG_SHOW` and verbose diagnostics `removing non-quadrangular links.` on standard output;
then for every unripped face of an even number (0, 2, ...), with `s` = `nint(sqrt(1.9 v0) + sqrt(3.5
v1))` of its first two vertices (§4's repeatable face-split choice, with FS-12), the link between its second
and third vertices removed both ways when `s` is even (C's truncating division: `(s / 2) * 2 == s`),
else between its first and third; returns 0. `mrisRemoveFace(mris, f)`: the face ripped (flag 1);
for each of its edges in face order `(v_k, v_k+1)`, when `mrisCountValidLinks(v_k, v_k+1)` is 0 the
edge removed both ways (`mrisRemoveEdge`); returns 0. **FS-990** (class c, kept: rule D, to be
measured at the programs that tear surfaces, `mris_inflate`'s and `mris_flatten`'s explosion): on a
consistently ordered surface the face beside it holds the same edge in the other direction, which
the count misses, so the face's links are removed though another face holds them. `mrisRemoveLink(mris,
a, b)`: the edge removed both ways; each face of `a`'s list that holds `b` ripped (flag 1); each face
of `a`'s list whose flag is then 2 or more removed (`mrisRemoveFace`: never one it ripped, FS-990: so
the other links of the ripped faces stay, though no unripped face may hold them); then each of `a` and
`b` ripped (flag 1) when no face of its list is unripped; returns 0.

**144.3 Neighbourhood resets.** `mrisStoreVtotalInV3num(mris)`: every vertex's `v3num` set to its
`vtotal`. `mrisVertexReplacingNeighbors(mris, v, n)`: the surface's `max_nsize` 1, its `nsize` -1
unless it was 1, every vertex's distances released (§15); the vertex's
sizes 1, its list made `n` long (new places 0; not changed for `n` 0 or less), `vnum` `n` (§5's
setting, with its message), `v2num` and `v3num` 0, `vtotal` `n`. `mrisForgetNeighborhoods(mris)`:
that for every vertex with its own `vnum`, then `nsize` 1.

**144.4 The surface check.** `MRISisSurfaceValid(mris, patch, verbose)` (`mris_topo_fixer`): every
vertex and face whatever its flags. (1) Border vertices: those whose `vnum` is not their `num`; with
`verbose` 2 first `\nchecking for border faces...\n`, and for each (when `patch` is 0) `vertex <v> :
vnum = <vnum> num=<num>`. (2) With `verbose` 2 `\nchecking for single or multiple faces...\n`; for each
vertex `n` and each 1-hop neighbour `p` in order, the faces of `n`'s list that hold `p`: fewer than 2 a
single-face edge (with `verbose` 2 and `patch` 0: `edge <n> <--> <p> : single face`), more than 2 a
multiple-face edge (`... : multiple face`, `verbose` 2); `ne` the sum of every vertex's `vnum`, halved
(C's integer division); `euler = nvertices - ne + nfaces`. (3) With `verbose` 2 `\nchecking for
corner configurations...\n`; for each vertex `n`: its 1-hop neighbours' marks set to 0; the mark of
the vertex its list's first entry names set to 1; then passes over `n`'s faces in list order until a
pass marks nothing: a face holding a marked vertex other than `n` marks its first unmarked vertex
other than `n` (one per face per pass); a 1-hop neighbour left unmarked makes `n` a corner
configuration (`vertex <n> : corner configuration` with `verbose` 2). The marks stay as set. **FS-991**
(class a: memory never written / a crash): for a vertex without neighbours FreeSurfer reads the first
entry of an empty list (the mark of an arbitrary vertex set) or, without a list, crashes; both modes
set no mark for an empty list, `reproduce` ends the program without a list (signal 11), noted; a
list that still holds an entry (its neighbours removed) is used as it is. (4) With `verbose` not 0,
on standard error: `Surface Diagnostics:       \n   eno=<euler> (nv=<nvertices>, nf=<nfaces>, ne=<ne>)\n
  # of border vertices [ #v ~ #f ]     <n> \n   # of edges with single face          <n> \n   # of
edges with more than 2 faces    <n> \n   # of corner configurations           <n>\n` (the spaces as
written). Returns 0 when `patch` is not 0 and there are multiple-face edges or corners; otherwise 0
when any of the four counts is not 0 (a patch with border vertices or single-face edges therefore
returns 0 too); else 1.

**144.5 Removing the ripped vertices from the lists** (`MRISremoveRipped(mris)`: `MRISreadPatch`, the
label rips of `mri_surf2surf`, `mris_flatten`, the integrator's tearing). (1) Every ripped vertex
(flag not 0): its `vtotal` must equal its count at `nsizeCur` (assertion, line 2905; a `nsizeCur`
not 1 to 3 fails §5's count at `i` hops), its faces ripped (flag 1). (2) Every ripped face (those ripped
before too): its three vertex numbers checked (each in `[0, nvertices)`, assertion line 3038) and
set to 0. (3) Every vertex of a ripped face that is unripped keeps in its face list only the unripped
faces (in order, with their places). **FS-986** (class c): the function is meant to find again the
rings of the unripped vertices near the ripped ones, but FreeSurfer's selection of those vertices
selects none, so the unripped vertices keep the ripped ones (and their distances) among their
neighbours. By default the vertices within one hop more than the largest `nsizeMax` of an unripped
vertex from a ripped vertex (found ring by ring from the ripped vertices, the most recently found
first) have their rings found again to their own `nsizeMax` through unripped vertices only (§88's
neighbour search with its FS-357 correction; the surface's clock and `vtotal` at `nsizeCur` set as
that search sets them), their sampled neighbours beyond those rings kept but the ripped ones, and
their distances (current and original, where they have them) carried by neighbour number; then (2)
and (3). `reproduce` leaves the lists. Noted when a ripped vertex has an unripped 1-hop neighbour.

**144.6 Renumbering without the ripped faces and vertices**
(`MRISrenumberRemovingRippedFacesAndVertices(mris)`: `mris_inflate`'s explosion). The surface must
keep no distances (`dist_alloced_flags` 0, assertion line 2859; every surface `MRISread` gives keeps
its distances: they must be released first, §15). (a) The faces: the unripped ones moved down over
the ripped ones in order (with their face-normal cache entries; not their deferred entries); every
vertex's face list renumbered, its removed faces dropped; `nfaces` the unripped count. (b) The
vertices: the unripped ones moved down in order; every kept vertex's list filtered: each entry of its
first `vtotal` that is not ripped kept and renumbered, `vnum` and `v2num` the kept ones among the
first `vnum` and `v2num`, `v3num` all kept, `nsizeMax` its `nsizeCur`, then `vtotal` and `nsizeCur`
those of the surface's `nsize` (2, 3; 1 for any other); each kept vertex must know `nsize` hops
(assertion, line 2829). Every face's vertices renumbered; `nvertices` the unripped count. **FS-987**
(class c): FreeSurfer drops the removed faces from each vertex's face list but not their places, so
after a removed face each kept face is paired with the place of the face before it. **FS-988** (class
c): FreeSurfer moves each kept vertex's data to its new number but not its neighbour and face lists:
the vertex now numbered `k` keeps the lists of the vertex numbered `k` before, its neighbours are
tested by the flags of the vertices that have their numbers after the move, and only a flag of 1
drops one. By default both lists move with their vertex and every ripped neighbour (any flag not 0)
is dropped by its own flag. **FS-995** (class a): kept faces that hold ripped vertices, and (in
FreeSurfer's order, often) neighbours dropped as ripped by FreeSurfer's test but numbered for
removal, get the vertex number -1; the program's later reads through them go outside the surface's
vertices. `reproduce` writes -1, noted; by default the faces holding ripped vertices are ripped first
(removed with the others), noted. **FS-994** (class a): the moved faces' normal matrices and the moved
vertices' user data are shared by two places, so releasing the surface releases them twice; larmorx
keeps one copy each, noted.

**144.7 Eversion and ordered neighbours.** `MRISevertSurface(mris)` (`mris_sphere`, `mris_register`
with `-reverse`/`-evert`): every unripped face's first two vertices swapped and each of the two
vertices' places in that face set again in its face list (as §16's face reversal sets them); returns 0.
`MRISgetSpatOrderedNeighbors(mris, c)` (`mris_skeletonize`): the two vertices after `c` in its first
face (the next and the one after, cyclically), then, `vnum - 2` times, the first 1-hop neighbour of
`c` (in list order) that is not yet in the list and has both `c` and the list's last vertex among its
own 1-hop neighbours (each matching entry counted, two hits needed), if any.
`MRISisNextSpatOrderedNeighbor(mris, c, t, list)`: that test. **FS-993** (class a): a vertex without
faces reads its first face from memory never written, and one its first face does not hold reads past
the face's three vertices; both modes return the list found so far (none), noted.

Not here: `mrisDivideEdgeTopologically` and `mrisDivideFace` (`mris_fix_topology`'s retessellation,
with fs.defect's item) and `MRISfromVerticesAndFaces` (FreeSurfer's Python bindings only).

## 145. Validation plan, part 35

The probe's command of relay 42, `top` (an empty work folder with `d`; `SURFER_SIDEDOOR`): vls's
grids (2 to 5 by 2 to 4), srd's small meshes and icosahedra (1 subdivision; 2 one case in thirty)
read by `MRISread`; the neighbourhood set to 1, 2 or 3 hops, with its distances in one case in three
(`MRISsetNeighborhoodSizeAndDist`); the type 3, or 0 (a quadrangle surface) one case in four; every
vertex's flag (0; 1, 2 or -1 in one vertex in six of half the cases) and mark (0 or 1); every face's
flag (1 for one face in eight of a quarter of the cases); `Gdiag` 0 or `DIAG_SHOW | DIAG_VERBOSE`
(one in eight); then 1 to 6 of 144's functions and `MRISsetRipInFacesWithRippedVertices`,
`MRIS_setNsizeCur` (sizes 0 to 3), a rip of one vertex, and `freedists` (the two distance releases,
before most renumberings, which are mostly preceded by the faces' rips too); the edges mostly the
mesh's (either direction), now and then any two vertices; after each: `nvertices`, `nfaces`, `nsize`,
`max_nsize`, `triangle_links_removed`, `dist_alloced_flags`, `dist_nsize`, and for every vertex its
flag, mark, faces with their places, the four counts, `nsizeMax`, `nsizeCur`, the list's `mrisVertexVSize`
entries and its distances, for every face its vertices and flag. `G` (both sides) for a vertex or
face number the surface no longer has (after a renumbering); after a renumbering that wrote -1 into a
face or a kept list (FS-995) the state and `STOP` (both sides). Compared with the official build with
`reproduce`: identical; the default identical but where a noted correction changed the result.
Observed (relay 42): seeds 7, 13 (500 cases each) and 17 (1,000): 0 different with `reproduce` (17 of
2,000 counted, not compared: FS-121, FS-991, FS-992, FS-993); the default differs only with notices.
On the recorded heads (`real.py --top`, 3 heads, both hemispheres, `orig.premesh`, `orig.nofix`, `orig`
and `white`, each with its `cortex.label`): the Euler counts, the defect index, the neighbours in use,
the surface check, the removal of the vertices outside the label (`LabelRipRestOfSurface`'s steps),
the renumbering and the eversion: 24 of 24 identical with `reproduce`; every `orig.premesh`'s Euler
counts equal recon-all's `mris_euler_number` lines in `recon-all.log` (6 of 6; observed). The default
differs in every case (FS-986: the removal's rings found again; FS-988: the renumbering's lists).
`tests/toprest_defaults.rs` checks the counts of closed and open surfaces, FS-986's corrected rings
(against rings found through the unripped faces) and distances, FS-987/988's consistent renumbering
(every face held at its place, symmetric rings, the same Euler counts), FS-995, FS-992, FS-991, FS-993,
the surface check's messages, the ordered neighbours, the triangle links and FS-990. A clean-room
implementer's black-box forms: `mris_euler_number` (its counts and defect index on any surface),
`mris_topo_fixer`'s check, `mris_flatten` and `mri_surf2surf` with patches or labels (the removal),
`mris_inflate -explode` (the renumbering).

## 146. The soap bubbles (fs.surf's `mrisurf_deform.cpp`, taken early; relay 42 of track D)

The marks: 1 a fixed vertex, 0 one never computed, 2 one computed by an earlier pass, 3 one
computed in this pass (not yet usable). `%2.1f` below is C's `printf` of the `float` widened to
`double`.

**146.1** `MRISsoapBubbleVertexPositions(mris, n)` (`mris_fix_topology`'s smoothing of the
retessellated vertices, `mris_make_surfaces`, `mris_smooth`): every vertex's mark saved in `marked3`;
then `n` passes (none for `n` not above 0), each: (a) when `Gdiag_no` is not negative and that vertex
is unmarked, `v <d> @ (<x>, <y>, <z>) will be moved during soap bubble:` and for each 1-hop neighbour
`\tnbr <k>=<vno>, marked = <m>, (<x>, <y>, <z>)` on standard output (`%2.1f`); (b) every unripped
vertex whose mark is not 1, in order: `tdx tdy tdz` the mean of its own position and its unripped
1-hop neighbours' (in list order): the sum and the count in `float` (the count from 1), the sum
divided by the count in `float`; counted when its mark was 0; its mark 3; (c) every unripped vertex
whose mark is not 1, in order: for `Gdiag_no`, `iter <i>: moving v <vno> from (<tdx>, <tdy>, <tdz>) -->
(<x>, <y>, <z>)` (`%2.1f`; the new position printed first); a marked vertex takes `tdx tdy tdz` as its
position; a mark of 3 becomes 2; (d) with `DIAG_SHOW` and verbose diagnostics `<i>: <counted> vertices
marked` when some were counted. Then every mark restored from `marked3`. Returns 0. **FS-996** (class
a): (a) reads the diagnostic vertex with no check that the surface has it: one beyond the surface's
vertices reads memory outside them in FreeSurfer; both modes skip (a) then, noted.

**146.2** `MRISweightedSoapBubbleVertexPositions(mris, n)` (`mris_make_surfaces`): `n` passes, each:
(a) as 146.1 (FS-996 likewise); (b) every vertex in order: a ripped one or one of mark 1 gets its
position in `tdx tdy tdz`; every other one: a weight 1 for itself, and for each 1-hop neighbour (in
list order, ripped ones too) a weight of 1, or 20 for a ripped one; each coordinate's sum a `float`
from the vertex's own, to which each neighbour's term `weight x` (in `double`) is added in `double`
and the result rounded to `float`; the weights summed in `double`; `tdx tdy tdz` each sum (widened)
divided by the weights' sum, rounded to `float`; counted when its mark was 0; its mark 3; (c) and (d)
as 146.1; (e) with verbose diagnostics `MRISprintVertexStats` of `Gdiag_no` on the current positions
(§105; none for a negative `Gdiag_no`; FS-996: none beyond the surface). The marks are not saved or
restored. Returns 0.

**146.3** `MRISsoapBubbleOrigVertexPositions(mris, n)` (the surface deformation's ico
retessellation) and `MRISsoapBubbleTargetVertexPositions(mris, n)`, on the original (`origx origy
origz`) or target (`targx targy targz`) positions: up to `n` passes, each: (b) every unripped vertex
whose mark is not 1, in order: the sum (in `float`, from 0) of its own position when its mark is 2
and of its unripped 1-hop neighbours' of mark 1 or 2 (in list order), with their count (in `float`);
when the count is above 0, `tdx tdy tdz` the sum over the count (in `float`), counted when its mark
was 0, its mark 3; (c) every unripped vertex whose mark is not 1, in order: a marked one takes `tdx
tdy tdz` as the positions (the original ones through `MRISsetOriginalXYZ`, §16: a surface that keeps
its original distances reports the logic problem `dist_orig not freed when setOriginalXYZ called.
Add call to MRISfreeDistOrigs(MRIS*)` for the call at line 2760 of `utils/mrisurf_deform.cpp`), a mark
of 3 becomes 2; (d) with `DIAG_SHOW` (verbose or not) `<i>: <counted> vertices marked`; after a pass
that counted none, the sixth such pass ends the passes. Then every unripped vertex whose mark is not 1
gets the mark 0. Returns 0.

## 147. Validation plan, part 36

The probe's command `sbl` (relay 42): vls's grids (2 to 6 by 2 to 5), srd's small meshes and
icosahedra read by `MRISread`, now and then at 2 hops; every vertex's rip flag (1 for one vertex in
eight of a third of the cases), mark (mostly 1 or 0 in a case's proportion; 2, 3 or -1 one time in
twelve), current, original and target positions (the position read plus thirty-seconds in [-0.5,
0.5], NaN in heavy cases); `Gdiag` 0, `DIAG_SHOW`, `DIAG_SHOW | DIAG_VERBOSE` or `DIAG_VERBOSE`;
`Gdiag_no` -1, a vertex (one case in six) or beyond the surface (heavy cases); then 1 to 3 of the four
bubbles (passes 0, 1, 2, 3, 5, 10, 25), the distances released or the case's marks set again; after
each its status and every vertex's positions, `tdx tdy tdz`, mark and `marked3`. Compared with the
official build with `reproduce`: identical; the default identical but where a noted correction changed
the result. Observed (relay 42): seeds 7, 13 (500 cases each) and 17 (1,000): 0 different in both
modes (27 counted, not compared: FS-996, FS-121). On the recorded heads (`real.py --sbl`, 3 heads, both
hemispheres, `white` and `orig`, the vertices of `cortex.label` free and the others fixed, 25 passes
of the plain and the weighted bubble): 12 of 12 identical in both modes. `tests/soap_defaults.rs`
checks the relaxation (free vertices the mean of their neighbourhood, fixed ones unmoved, the marks
restored), the weight of a ripped neighbour, FS-996 and the diagnostic report, the target bubble's
end after six idle passes. A clean-room implementer's black-box forms: `mris_smooth -n <n>` with its
soap bubble, `mris_fix_topology` (its smoothing of the retessellated vertices, on the recorded heads).

## 148. The closest searches of the surface hash table (fs.surf's `mrishash.cpp`, taken early; relay 43 of track D)

The table is 136.1's. `vres` is its resolution (a `float`), `which` its position set. Distances are
in millimetres.

**148.1 The generic search.** `MHTfindClosestVertexGeneric(mht, px, py, pz, max_d, max_shells,
&vno, &dist)` (the point and `max_d` in `double`) and the face search of 148.4 share one procedure:
(a) *the limits*: with `max_shells` -1, the distance limit is `max_d` and the shells are 0 when
`2 max_d <= vres`, else `ceil(max_d / vres)` converted to `int` as x86-64 converts (`INT_MIN` for NaN
or values beyond the `int` range: no shells); otherwise the shells are `max_shells` and the limit is
`max_d`, lowered to `max_shells x vres` (`max_shells` 1 or more) or `vres / 2` (0 or less) when it is
above that (a NaN `max_d` stays NaN). The vertex search then lowers the shells to 5 when above; the
face search has no such limit. (b) *the probe's voxel*: on each axis `vol = p / vres + 1000` in
`double`, its voxel `(int) vol` (truncated toward zero) and its place `vol - voxel`; the near
neighbours' offset on that axis is -1 when the place is at most 0.5 (a NaN place: 0) and 0 above.
(c) *the best*: a squared distance starting at 10^6 (nothing beyond 1,000 mm is ever taken) and no
candidate. (d) *the scan of one voxel*: its bucket (none outside 0 to 1999 on an axis, FS-999), each
listed number in the bucket's order: for the vertex search a vertex whose rip flag is 0, its
position `which` (`float`); for the face search a face's centroid stored when the table was made
(136.1), skipped (with a positive `project_into_face`) when the probe's barycentric coordinates in
the face at the table's position set (§96's `face_barycentric_coords`) give a negative answer; the
squared distance `(x - px)^2 + (y - py)^2 + (z - pz)^2` in `double` (each `float` widened, the
differences squared, summed left to right); taken when it is below the best (`!(d >= best)`: a NaN
is taken, and replaces any best). (e) *the order*: the 8 voxels `voxel + offset + (i, j, k)` for i,
j, k in 0, 1 (x outermost); stop when the shells are 0; stop when the limit is at most `vres / 2`, or
when the best's distance (`sqrt` of its square) is at most `vres / 2`; the rest of the 3 x 3 x 3 block
around the probe's voxel (x, then y, then z from -1 to 1, those already scanned skipped); then for
`R` from 2 to the shells: stop when the best's distance is at most `(R - 1) vres`, or the limit is at
most `(R - 1) vres`; scan the shell at Chebyshev distance `R` (x from -R to R, y from -R to R, z from
-R to R, but where neither x nor y is on the shell's wall only z = -R and z = R). (f) *the answer*:
the best's number and distance, or -1 and 1000 when there is none or its distance is above the limit.
Equal distances keep the first found. **Not always the nearest**: a vertex was put into its bucket by a `float` division (136.1), so one beside a wall may lie in the next bucket, and the early ends of (e) can then answer with a vertex that is not the nearest (seen with voxels of 2 mm: 1.0 mm in place of 0.99996): the buckets and the ends together decide.

A shell beyond the farthest bucket of the table (by Chebyshev distance from the probe's voxel) holds
no bucket, so an implementation may stop there with the same answer (FreeSurfer looks at every voxel
up to its shells: a point near no face searched at 1,000 mm at 1 mm looks at 8 x 10^9 voxels).

**148.2 The vertex searches.** On a vertex table (`checkConstructedWithVertices: mht not initialized
for vertices`, `ERROR_BADPARM`, ends the program for a face table, where named):
- `MHTfindClosestVertexNoXYZ(mht, surf, x, y, z, &dist)` (checked): 148.1 at the `float` point
  widened, `max_d` 1000, 1 shell (the limit `vres`); the distance stored as `float`. **FS-997** (kept,
  rule C): a point with no vertex within `vres` gets -1 and 1000; the programs take that as "far from
  the surface".
- `MHTfindClosestSetVertexNo(mht, surf, x, y, z)` (checked): 148.1 with 1000 and 3 shells; when none,
  148.3's brute-force search.
- `MHTfindVnoOfClosestVertexInTable(mht, surf, x, y, z, global)` (checked) and
  `MHTfindClosestVertexInTable(mht, surf, x, y, z, global)` (unchecked, the vertex or NULL): 148.1
  with 1000 and 1 shell; when none and `global` is not 0, with 2, 3, then 4 shells, then 148.3.
- `MHTfindClosestVertexNo2(mht, surf, surf_for_v, v, &dist)` and `MHTfindClosestVertex2` (the vertex
  or NULL; unchecked): vertex `v` of `surf_for_v` (its number checked `0 <= vno < nvertices`: else
  `ASSERTION FAILED: <build>/utils/mrishash.cpp:2501 0 <= vno && vno < mris_for_v->nvertices`, FS-03)
  at the table's position set, then as `MHTfindClosestVertexNoXYZ` in the table's surface (FS-997).
- `MHTfindClosestVertexSet2(mht, surf, surf_for_v, v)` (unchecked; the assertion's line 2527): as
  `MHTfindClosestSetVertexNo`.
- `MHTfindClosestVertexGeneric` itself is unchecked.

**148.3 The brute-force searches.** The vertex one (the fallback above): every vertex in order, those
ripped skipped, its position `which`, the differences, squares and sums in `float`, from a best of
10^8; taken when below (`!(d >= best)`); the vertex, or -1 (its distance `sqrt` of the best, 10,000
for none). `MHTBruteForceClosestFace(surf, x, y, z, which, &dist)`: every face in order (ripped ones
too), its centroid at `which` (the corners' coordinates summed in `float` from 0, divided by 3 in
`float`), the squared distance in `float` as above, taken when the best is not at most it
(`!(best <= d)`); the face or -1, `*dist` the `float` square root of the best (10,000 for none).

**148.4 The face searches.** `MHTfindClosestFaceNoGeneric(mht, surf, px, py, pz, max_d, max_shells,
project_into_face, &fno, &dist)` (face tables only: `checkConstructedWithFaces:
MRIS_HASH_TABLE_NoSurface not initialized for faces`) and `MHTfindClosestFaceGeneric(..., &face, &fno,
&dist)` (unchecked; `*face` the face or NULL): 148.1's face search.

**148.5 Defects.** **FS-998** (rule B): the unchecked searches on a table of the other kind read its
numbers as numbers of the kind searched for; by default FreeSurfer's own check's message and the end
of the program; `reproduce` goes on: a number within the surface's vertices (faces) is used, one beyond
(**FS-576**, FreeSurfer reads memory outside them) skipped. **FS-999** (rule A): a probe whose voxel is
beyond the table (of a table that holds something) is searched from the table's nearest voxel (each
coordinate clamped into 0 to 1999; the distances are still the probe's own), and a voxel beyond the
table is scanned at the table's edge (its coordinates clamped), as the stores clamp (136.1), each such
edge bucket once per search; `reproduce` scans nothing there. With `reproduce`, a probe beyond the
table looks at nothing until a shell reaches the table; an implementation may pass those shells over
when 148.1 (e)'s two tests, which only grow true with the radius, hold at neither end of the range. **FS-909** (rule B): a probe
voxel number that is not an `int` (148.1 (b)) ends the program by default (`surface hash table: a
search's probe voxel number <v> is not finite or too large for its voxels ...`, `ERROR_BADPARM`);
`reproduce` takes `INT_MIN` (nothing is found). Nothing else of these searches prints, and they
change neither the table nor the surface.

## 149. Validation plan, part 37

The probe's command `mcl` (relay 43): mht's crumpled grids, srd's small meshes, icosahedra and two
sheets crossing read by `MRISread`, now and then moved beyond the table along one axis (1001.5,
-1000.75, 1003 mm: FS-999); faces and vertices ripped, original positions now and then; a second
surface (the same file, each vertex moved by quarters up to 2 mm, its original positions its current
ones); then 1 to 6 operations: face and vertex tables (positions current, original, canonical or an
unknown set; resolutions 0.25 to 10 mm, 0, -1, NaN in heavy cases), the searches at a point near a
vertex, on it, up to 25 mm away, or (heavy cases) not finite or 10^9 mm away, with distances 0.25 to
1000 mm (NaN, -1, 10^300, 0 in heavy cases) and shells -1 to 8 (100 in heavy cases), the projection
test -1, 0 or 1; the vertex-to-vertex searches; every vertex of the second surface searched; a vertex
moved or ripped after the table was made. Compared with the official build with `reproduce`:
identical; the default identical but where a noted correction changed the result. Observed (relay
43): seeds 7, 13 (500 cases each) and 17 (1,000): 0 different in both modes (65 counted, not
compared: FS-576, FS-121). On the recorded heads (`real.py --mcl`: three heads, both hemispheres:
the calls of `mri_surf2volseg`, `mri_surf2surf`, `mri_relabel_hypointensities` and
`mrisProjectOntoSurface` on `white`, `pial` and `sphere.reg`): 6 of 6 identical in both modes (observed).
`tests/mhtfind_defaults.rs` checks the searches against a full scan where they cover the space
exhaustively (three resolutions, five limits, 400 points), FS-997, FS-998 and FS-576, FS-999, FS-909,
the projection test and the shells' early end on an empty table. A clean-room implementer's black-box
forms: `mri_surf2volseg` (its closest white and pial vertices of each voxel), `mri_surf2surf` (the
registered spheres' closest vertices), `mris_place_surface` (its projection onto the surface).

## 150. A label's points placed on and ripping a surface (fs.surf's piece of `label.cpp`; relay 43 of track D)

**150.1** `LabelToFlat(area, surf)`: a vertex table of the current positions at 1 mm (136.1); each of
the label's `n_points` points in order: one naming a vertex of the surface (0 to `nvertices - 1`) takes
that vertex's current position (deleted points too); any other point (-1, or beyond the surface) the
closest vertex of its position within one voxel (`MHTfindVnoOfClosestVertexInTable` without the global
search, 148.2) and that vertex's number and position, or stays as it is when there is none. Returns
`NO_ERROR`. The table is released.

**150.2** `LabelRipRestOfSurface(area, surf)` (`mris_make_surfaces -highres`, `mris_deform`,
`mri_cnr`, `mris_rf_label`): 150.1; every vertex's rip flag 1; each point naming a vertex of the surface
(deleted points too) sets that vertex's to 0; then `MRISsetRipInFacesWithRippedVertices` (142's) and
`MRISremoveRipped` (144's, FS-986). `LabelRipRestOfSurfaceWithThreshold(area, surf, thresh)`: the same,
but a point whose `stat` is below `thresh` does not unrip its vertex (a NaN `stat` or threshold: it
does). Both return `NO_ERROR`.

**150.3** `LabelRip(surf, area, outside)` (`mris_expand -label`): every vertex's rip flag set to `outside` (stored as a C
`char`), then each point naming a vertex of the surface (deleted points too) sets its vertex's to 1 when
`outside` is 0, else 0; then `MRISsetRipInFacesWithRippedVertices`. Returns `NO_ERROR`. The surface is
not otherwise changed (no removal).

## 151. Validation plan, part 38

The probe's command `lbl` (relay 37) gains `tf` (150.1), `rr` (150.2), `rrt` with thresholds 0, 0.5,
-1, 2, NaN, and `rp` with `outside` 0, 1 or 2 (150.3), the rips followed by the surface's topology
(each vertex's rip flag, mark, faces, neighbour counts and lists, distances; each face's vertices and
rip flag, as `top`'s). Compared with the official build with `reproduce`: identical; the default
identical but where a noted correction (FS-986) changed the result. Observed (relay 43): seeds 7, 13
(500 cases each) and 17 (1,000): 0 different in both modes (8 counted, not compared: FS-121). On the
recorded heads (`real.py --lrr`: three heads, both hemispheres, `white` with `cortex.label`,
`BA1_exvivo.label`, `BA44_exvivo.thresh.label` and `MT_exvivo.label`; every odd point's vertex cleared
before `LabelRipRestOfSurface`, so that 150.1 finds it; the threshold at 0.5; `LabelRip`): 24 of 24
identical with `reproduce`, the default different by FS-986 in all 24 (observed). `tests/labelsurf_defaults.rs` checks 150.1's search and 150.2-150.3's rips. A clean-room
implementer's black-box forms: `mris_make_surfaces -highres <label>`, `mris_expand -label <label>`.

## 152. Projections onto a sphere, a cylinder and an ellipsoid (fs.surf's `mrisurf_project.cpp`, taken early; relay 43 of track D)

`FZERO(x)` is `|x| < FLT_EPSILON` (1.1920929e-7), in the type of `x`. `%f` and `%2.2f` are C's.

**152.1** `mrisSphericalProjectXYZ(xs, ys, zs, &xd, &yd, &zd)`: twice: `s = xs² + ys² + zs²` in `float`
(summed left to right), `dist` its `float` square root widened to `double`, `lambda = 100 / dist`,
each output `(float)(x lambda)` in `double`; the second time from the first's outputs.
`mrisSphericalProjection(surf)`: each unripped vertex's current position so projected, then copied to
its canonical position (`cx cy cz`).

**152.2** `MRISprojectOntoSphere(surf, r)` (`mris_fix_topology`'s `MRISprojectOntoSphere(mris, mris,
100)`, `mris_spherical_average`, the classifiers' spheres): `r` 100 when `FZERO(r)` (in `double`);
unless the status is a sphere (4) or a parameterized sphere (5), the surface is centred (§16's centre); `radius = r`; the distances released but the original ones; each unripped vertex, in `double`:
`dist = sqrt(x² + y² + z²)` (summed left to right), `d = 0` when `FZERO(dist)` else `1 - r / dist`,
the position `p - d p` rounded to `float`; with `DIAG_SHOW` and verbose diagnostics `sphere_project:
total dist = %f` (the sum of each move's length) on standard output; the status becomes a sphere (a
parameterized sphere stays one); then `MRISupdateEllipsoidSurface` (§42's orientation on the surface itself, with the faces' areas, normals and angles as they were
**before** the projection: an angle of 0 of a face turned round becomes -0; `total_area` is then the sum of the outward faces' areas, not §38's `4 π r²`). The two-surface form
`MRISprojectOntoSphere(src, dst, r)` asserts `src == dst` (`ASSERTION FAILED: <build>/utils/
mrisurf_project.cpp:165 mris_src == mris_dst`, FS-03); the `MRIS_MP` form is
`ASSERTION FAILED: ...:158 false`.

**152.3** `mrisAssignFaces(surf, mht, which)` (the spherical integrations' face lookup): each
unripped vertex's current position moved onto the sphere of the surface's radius (rounded to
`float`; §6's projection of a point onto a sphere), then its `fno` the face of `MHTfindClosestFaceGeneric`
(148.4) at 8 mm, 8 shells, projected into, or when none at 1,000 mm unprojected. `which` is unused.

**152.4** `MRISprojectOntoCylinder(surf, radius)`: centred; each vertex (ripped ones too) in `float`:
`d = radius / sqrt(x² + z²) - 1` (the root in `float`); a `d` that is not finite prints `point
(%2.2f,%2.2f,%2.2f) cannot be projected on cylinder` (no newline) as an error (`ERROR_BADPARM`) and is
used; `x += d x`, `z += d z`; then `MRISupdateSurface` (metric properties and the second fundamental
form, §105's `MRISupdateSurface`). Returns `NO_ERROR`.

**152.5** `MRISprojectOntoEllipsoid(src, dst, a, b, c)` (`mrisProjectSurface` of an ellipsoid: `(mris,
mris, 0, 0, 0)`): `a b c` 122 mm each when `FZERO(a)`; a `NULL` destination is a copy of the source
(`MRISclone`, §105); the destination centred, its `a b c` set; each vertex (ripped ones too) in `float`: `f =
x²/a⁶ + y²/b⁶ + z²/c⁶`, `g = 2 (x²/a⁴ + y²/b⁴ + z²/c⁴)`, `h = x²/a² + y²/b² + z²/c² - 1` (each sum left to
right; `a⁶ = a² a⁴`), `d = ((float) sqrt((double)(g² - h 4f)) - g) / (f + f)`; a `d` that is not finite
prints `point (%2.2f,%2.2f,%2.2f) cannot be projected on ell (%2.0f,%2.0f,%2.0f...` and a newline as
an error and the rest is 152.6 from the source into the destination (the vertices already moved stay
moved where the two are one surface); else `x += d x / a²` (and `y`, `z`). With `DIAG_SHOW` and verbose
diagnostics `ellipsoid_project: avgdist = %f` (the mean move, in `float`) on standard output. Then
`MRISupdateEllipsoidSurface`, and the status a sphere (4) when `FZERO(a - b)` and `FZERO(b - c)` (in
`float`), else an ellipsoid (3).

**152.6** `MRISradialProjectOntoEllipsoid(src, dst, a, b, c)`: the axes as 152.5; a `NULL` destination
a copy; each vertex (ripped ones too) of the source relative to the destination's centre (`xctr
yctr zctr`), in `float`: `x1 = x - x0` ..., `denom = sqrt(b²c² x1² + a²c² y1² + a²b² z1²)` (the root in
`float`; the products `((b b) c) c`, `((a a) c) c`, `((a a) b) b`; the sum `(y-term + x-term) +
z-term`), the destination's position `abc x1 / denom` (`abc = (a b) c`); then
`MRISupdateEllipsoidSurface` and the status as 152.5.

## 153. Validation plan, part 39

The probe's command `prj` (relay 43): icosahedra of radius 5 to 120 (now and then crumpled or off
centre), open grids and srd's small meshes (heavy cases: a coordinate NaN, infinite or a vertex at the
origin); the status 0, 2, 3, 4 or 5, the radius 0 to 100, a vertex or two ripped, `Gdiag` 0,
`DIAG_SHOW`, or with verbose diagnostics; then 1 to 4 of: 152.1's point projection (NaN, 0 and 10^30
in heavy cases) and surface projection, 152.2 (r 0 to 100; NaN, -50, 10^-9 in heavy cases) and its
two-surface form, 152.3 with face tables of the current or canonical positions at 1 to 10 mm, 152.4
(radius 5 to 100; NaN, 0, -5), 152.5 and 152.6 (axes 0 to 122; NaN, -10, 10^-30) into the surface or a
new copy; after each the surface (status, radius, axes, centre, areas; each vertex's positions,
canonical positions and face; each face's area; after 152.4 the vertices' areas, normals and
curvatures). Compared with the official build with `reproduce`: identical; the default identical but
where a noted correction changed the result. Observed (relay 43): seeds 7, 13 (500 cases each) and 17
(1,000): 0 different in both modes (162 counted, not compared: FS-06, FS-121, FS-122, the metric
properties of a surface a projection left not finite; 34 that FreeSurfer runs past the probe's 5-second
alarm: face tables of faces made huge by an axis of 0). On the recorded heads
(`real.py --prj`: three heads, both hemispheres, `mris_fix_topology`'s `MRISprojectOntoSphere(qsphere,
100)` on `?h.qsphere.nofix` against the recorded `?h.qsphere.nofix` read and projected, the radial and
orthographic ellipsoids of `?h.sphere`, the spherical projection, `mrisAssignFaces` on the sphere's
canonical table, the cylinder of 60 mm): 6 of 6 identical in both modes (observed). A clean-room implementer's black-box forms:
`mris_fix_topology` (its sphere), `mris_sphere` and `mris_register` (the projections between steps).

## 154. The projection back onto a surface's kind, the flattening of a patch, the removal of self-intersections (fs.deform's `mrisurf_deform.cpp`, taken early) and the signed distance to a surface (fs.surf's `mrisurf_mri.cpp`; relay 44 of track D)

`FZERO(x)` is `|x| < FLT_EPSILON` (1.1920929e-7), in the type of `x`. A NaN produced from two NaN
operands carries the first operand's sign and payload (quieted); the orders below are the ones that
decide it. Status numbers: surface 0, patch 1, plane 2, ellipsoid 3, sphere 4, parameterized sphere 5,
rigid body 6, spherical patch 7, unoriented sphere 8, pial 9.

**154.1 The rotation** (`transform(&x, &y, &z, nx, ny, nz, d)`, all `float`): `z' = (nx x + ny y) + nz
z`, `y' = ((-ny) / d) x + (nx / d) y`, `x' = c1 x + c2 y - d z` with `c1 = (nx nz) / d`, `c2 = (ny nz) /
d` (each quotient formed as written, then multiplied). For a vertex's position the sum is formed as
`((y c2) + (x c1)) - (z d)` (each product with the coordinate first), for its normal as `((c1 x) + (c2
y)) - (z d)`; `y'` and `z'` as written, the coefficient first.

**154.2 `MRISflattenPatch(surf)`** (`mris_flatten`; `mrisProjectSurface` of a plane): a surface whose
status is already a plane has each unripped vertex's `z` set to 0 and nothing else; returns 0.
Otherwise: the vertex normals and areas (§40); over the unripped vertices, in `float` and in vertex
order, the sums of `x`, `y`, `z` and of the normals' `nx`, `ny`, `nz`, and their count `an`; the mean
position `(x, y, z) / an` (each sum divided by `(float) an`; 0/0 when every vertex is ripped). With
`DIAG_SHOW` and verbose diagnostics: `flatten: avg p = {%2.1f, %2.1f, %2.1f}` (the mean) and `flatten:
sum n = {%2.2f, %2.2f, %2.2f}` (the sums) on standard output. Then `d0 = sqrt((nx² + ny²) + nz²)` in
`float` and `n = (nx, ny, nz) / d0`; `d = sqrt(nx² + ny²)` of the unit normal, in `float`. When `d` is
not `FZERO` (a NaN `d` is not): with the diagnostics `flatten: norm n = {%2.2f, %2.2f, %2.2f}`; each
unripped vertex in order: its position minus the mean (stored), `d1 = sqrt((x² + y²) + z²)`, the
position rotated by 154.1, `d2 = sqrt(z'² + (x'² + y'²))`, its normal rotated by 154.1; when `|d1 -
d2|` (in `float`) exceeds 0.0001, `flatten: d1=%f, d2=%f` on standard output. With the diagnostics after
the loop: `flatten: transformed n = {%2.1f, %2.1f, %2.1f}`, the unit normal rotated (its `z'` formed as
`nz² + (nx² + ny²)`, its `y'` as `(nx / d) ny + ((-ny) / d) nx`, its `x'` as `(c1 nx + ny c2) - nz d`).
When `d` is `FZERO` nothing is centred or rotated. Then every vertex's `z` (ripped ones too) set to 0,
with `DIAG_SHOW` the diagnostic vertex `Gdiag_no` reported as `vertex %d flattened @ (%2.2f, %2.2f,
%2.2f)`; the status a plane (2); the metric properties (§38). With `DIAG_SHOW` and `Gdiag_no >= 0`, the
report of 154.8 (FS-1002, FS-1003, FS-1005). Returns 0. FS-1004: when the unripped vertices' normals
sum to exactly zero (`d0 = 0`), FreeSurfer's `n` is NaN and every unripped position becomes NaN; by
default such a patch is treated as one already facing z (no centring, no rotation), noted; `reproduce`
gives FreeSurfer's NaNs.

**154.3 `mrisProjectSurface(surf)`** (the deformation steps' projection back onto the surface's kind):
by status: a plane, 154.2; a spherical patch, §152.1's spherical projection; a sphere or a
parameterized sphere, §152.2 with the surface's radius; an ellipsoid, §152.5 into the surface itself
with the axes 0 (the default 122 mm); the pial status, 154.4 with the pial positions; any other status
(a rigid body included, and numbers outside 0 to 9) nothing. Returns 0.

**154.4 The pial projection** (`mrisProjectOntoSurface(surf, PIAL_VERTICES)`): each unripped vertex
in order, through the face table the surface carries: the closest face within 8 mm and 8 shells that
the vertex projects into (148.4, `project_into_face` 1; the probe point the current position widened
to `double`). When there is none, or its distance exceeds 0.5 (a NaN distance does not), the closest
face within 1,000 mm with no limit on the shells and no projection test (148.4, -1, -1); the vertex's
barycentric coordinates in it at the pial positions (§96's barycentric coordinates, surface form); negative ones set
to 0; `norm = sqrt((l0² + l1²) + l2²)` in `double`; when `norm` is `FZERO`, `l0 = 1`, else `l0 = l0 /
norm`, `l1 = l1 / norm`; `l2 = 1 - (l1 + l0)`; when `l2 < 0`: `l2 = 0`, `l1 = 1 - l0`, and when that is
negative too `(l0, l1) = (1, 0)`; the new position `Σ l_n p_n` over the face's corners at the pial
positions, in `double` from 0, in corner order, each term formed `x_n l_n`, `y_n l_n`, `l_n z_n`. With
`Gdiag_no` at the vertex: `v %d:  lambda = (%2.2f %2.2f %2.2f)`. Otherwise (a face found within 0.5)
the position projected onto that face's plane at the pial positions (§96's projection onto a triangle's plane;
the corners widened to `double`). With `Gdiag_no` at the vertex: `v %d: (%2.2f %2.2f %2.2f) projected to
(%2.2f %2.2f %2.2f), delta = (%2.2f %2.2f %2.2f)` (the old position, the new one in `double`, the old
minus the new in `double`). The new position rounded to `float`. FS-1001: a surface without a face
table (with an unripped vertex), or a vertex with no face within 1,000 mm, crashes FreeSurfer's program
(status 139, `reproduce`); by default the program ends with `mrisProjectOntoSurface: the surface has no
face table (FreeSurfer reads through a null pointer)` or `mrisProjectOntoSurface: vertex <n> has no face
within 1000 mm (FreeSurfer reads through a null pointer)` as an error (`ERROR_BADPARM`), noted. A table
of vertices (148's FS-998) answering a number beyond the surface's faces: FS-576, an error in both
modes.

**154.5 The `MRIS_MP` projection** (`mrisProjectSurface` of the metric-property copy, and its
`canDo`): the projection never returns: a sphere ends with §152.2's `MRIS_MP` assertion
(`mrisurf_project.cpp:158 false`), every other status with `ASSERTION FAILED:
<build>/utils/mrisurf_deform.cpp:328 false` (FS-03). Whether it can take a status: a sphere only; for
any other status, the first time in the program for that status (one bit per status number modulo 32),
`debug: need to process surface status <n>` on standard error when verbose diagnostics are on. No
FreeSurfer 8.2.0 program takes this path.

**154.6 `MRISremoveIntersections(surf, FillHoles)`** (`mris_fix_topology`, `mris_remove_intersection`,
`mris_place_surface`, `mris_remesh`, `mris_topo_fixer`): the intersecting faces' vertices marked
(§136.5 with `FillHoles`); none: returns 0 at once, silent. Otherwise `removing intersecting faces`;
`old = min = nvertices`; the positions saved (`TMP2_VERTICES`, §25); the marks cleared and counted
again (§136.5); `nbrs = 0`, `no_progress = 0`, the step `n = 0`. While the count `num > 0`: if `num >
old` or (`num == old` and `no_progress >= nbrs`): `no_progress` + 1, `step %d with no progress
(num=%d, old_num=%d)`, and (`nbrs` is always 0 here, below 5) the search ends when `no_progress > 15`;
else `no_progress` reset to 0 when `num < old` (else + 1) and, when `num < min`, `min = num` and the
positions saved again. Then the marks dilated `nbrs` times (none), `old = num`, `%03d: %d intersecting`
(the step, the count), the marks inverted (§138's `MRISnotMarked`: the intersecting vertices become
the free ones), the soap bubble of §146.1 with 100 passes; the search ends after the step numbered
101 (102 steps at most), **before** the marks are cleared and counted again (so with `FillHoles` nothing is said of holes there, and the count told is the one before that last move unless the best positions are put back; relay 60, the seventh chain's); else the marks cleared and counted again. After the loop, when `num > min`, the
saved positions restored (§25) and counted once more without hole filling. `terminating search with %d
intersecting`. Standard output; returns 0.

**154.7 `MRIScomputeDistanceToSurface(surf, dist, resolution)`** (`mri_relabel_hypointensities`,
`mri_ca_label`, `mri_normalize`, `mri_aparc2aseg`: a `float` clone of their volume at its voxel size;
the deformation's: no volume, 0.5 mm): with a volume `dist`, a volume of its extent, type, frames and
header with voxels 0 (`MRIclone`), the surface's interior drawn into it (`MRISfillInterior` at
`resolution`, filter spec's interior), and the mask a copy of that; without one, the interior drawn
into a new volume of the surface's bounding box and the mask that volume with 10 voxels of margin on
every side (volume spec's `MRIextractRegionAndPad` without a region, with its messages). Then the signed
distance of label 1 in the mask (filter spec §6, `DTRANS_MODE_SIGNED`: negative inside), up to
`nint(10 / xsize)` voxels (the quotient in `float`, the mask's voxel size), into `dist` (cleared
first) or a new `float` volume of the mask's header, which is returned.

**154.8 The flattening's report** (154.2, with `DIAG_SHOW` and a diagnostic vertex `v`): `%d @ (%2.1f,
%2.1f, %2.1f): area %2.3f, oa %2.3f, nz=%2.3f, vnum=%d` (its number, position, area, original area,
normal's z, 1-hop count); then for each 1-hop neighbour `u` in list order `%d @ (%2.1f, %2.1f, %2.1f):
area %2.3f, oa %2.3f, nz=%2.3f, vnum=%d, d=%2.2f, od=%2.2f` (`u`'s number, position, area, original
area, normal's z and 1-hop count, then `v`'s distance and original distance to its `n`th neighbour);
an empty line. FS-1003: FreeSurfer prints `v`'s original area on every neighbour's line; by default
each neighbour's own, noted where they differ. FS-1002: a diagnostic vertex beyond the surface's
vertices: FreeSurfer reads memory outside them; no report in either mode, noted (likewise distances
fewer than the neighbours: the report ends there). FS-1005: a vertex with neighbours on a surface
holding no distances (or no neighbour list): FreeSurfer crashes (status 139 with `reproduce`); by
default the report ends with its first line and an empty line, noted.

## 155. Validation plan, part 40

The probe's command `dfm` (relay 44): icosahedra of radius 5 to 100 (often crumpled: self-intersecting),
off centre now and then, open grids and srd's small meshes (heavy cases: a coordinate NaN or a vertex
at the origin); the radius 10 to 100, now and then a vertex or two ripped, `Gdiag` 0, `DIAG_SHOW`, or
with verbose diagnostics, `Gdiag_no` none, 0, 3 or beyond the surface; then 1 to 5 of: 154.3 after
setting a status 0 to 9 or 12 (the pial status with or without a face table, and with its set-up: the
current positions saved as the pial ones, moved by a fixed pattern of 0.25 to 1 mm, a face table of
the pial or current positions at 2 to 8 mm), 154.2 after setting the status 0 to 4, 154.6 with and
without hole filling, the move, the positions saved (pial, canonical, flattened), a face table set or
removed, 154.7 at 1 to 4 mm without a volume or into a new `float` volume of 8³ or 16³ voxels (its type,
extent, voxel size, centre and the FNV-1a of its voxels in column order); after each the surface
(status, radius, total and negative area; each vertex's position, normal, area and mark; each face's
area). Compared with the official build with `reproduce`: identical; the default identical but where a
noted correction changed the result. Observed (relay 44): seeds 7, 13 (300 cases each) and 17 (500): 0
different in both modes (68 to 131 counted, not compared: the metric properties' FS-121 after a flattening that
leaves faces without a normal, FS-996 and FS-1002's diagnostic vertex beyond the surface, FS-06; 2 to 4
that FreeSurfer runs past the probe's 5-second alarm: hash-table voxel lists of huge faces, a large
interior). On the recorded heads (`real.py --rmi`: three heads, both hemispheres: 154.6 on `?h.orig.nofix`,
`orig.premesh`, `orig` and `white` without and with hole filling; 154.7 of `white` into a `float` clone of
`aseg.presurf.mgz` at its voxel size and into a new volume at 0.5 mm): 54 of 60 identical in both
modes; the other 6, hole fillings, crash FreeSurfer's program by overflowing its stack (FS-901), and
the port completes them (observed). A clean-room implementer's black-box forms: `mris_remove_intersection`
(154.6 on any surface), `mri_relabel_hypointensities` (154.7 into its volume), `mris_flatten` (154.2).

## 156. The patch readers (fs.surfio's `MRISreadPatchNoRemove` and `MRISreadPatch`; relay 45 of track D)

A patch is a subset of a surface's vertices with their positions and border flags. Both readers
take a surface, a patch name `pname` and the conversion flag of the GIFTI case (`dotkrRASConvert`,
default true).

**156.1 The file and its kind.** The file to read is §60's name for reading (`MRISbuildFileName_read`:
a name with a `/` as it is; else in the surface name's folder, after the hemisphere's `lh.` or `rh.`
unless the name starts with one; `FS_POSIX` puts it in `./`). Its kind is §79's type of a name: `.asc`
an ASCII patch; `.label` a label; a volume name (`.mgz`, `.mgh`, `.nii`, `.nii.gz`, `.img`, ...) a
volume; `.gii` GIFTI; anything else (no extension, `.patch`, `.3d`, `.geo`, ...) a binary patch. The
surface's current vertex distances are then released (`MRISfreeDistsButNotOrig`, §15; the original
ones kept), whatever follows.

**156.2 ASCII** (each line read as `fgetl` reads it: at most 255 bytes, lines empty, blank or starting
with `#` after their leading white space skipped, everything from a `#` on cut, the newline removed; a
longer line's rest is the next line). A file that cannot be opened: `MRISreadPatchNoRemove(<file>):
could not open file` as an error (`errno`'s text first), returns `ERROR_NOFILE` (-1). The first line's
leading integer (`%d`, C's `sscanf` with `%d %*s`) is the point count `n`. With `DIAG_SHOW`: `reading
.ASC patch <pname> with <n> vertices (<p>% of total)` on standard output, `p = 100 * n / nvertices` in
`float` (each operand converted to `float`; `%2.1f`: `inf`, `-nan` as glibc prints them). Every vertex
is ripped. Then for each point `j` from 0 to `n - 1`: a line whose leading integer `i` is the point's
number (a missing line: `MRISreadPatchNoRemove(<file>): could not read line for point <j>` and a
newline, as an error, returns `ERROR_BADPARM` (-4), the surface as far as read); `i < 0` a border vertex
`k = -i - 1` (two's-complement wrapping: `i` = -2147483648 gives 2147483647), else `k = i - 1` with the
border flag cleared; `k` outside `[0, nvertices)` ends the program: `MRISreadPatch: bad vertex #
(<k>) found in patch file` (the zero-based `k`, FS-1009, kept), status `ERROR_BADFILE` (-5). The vertex
is unripped, its border flag set. Then a line of three numbers (`%lf %lf %lf`; a missing line:
`MRISreadPatch(<file>): could not read 3 floating values line for point <j>` and a newline,
`ERROR_BADPARM`), each rounded from `double` to `float` (a NaN keeps its sign and upper payload bits,
quieted) and set as the vertex's current position; with `DIAG_SHOW` and `Gdiag_no` that vertex,
`vertex <k> read @ (%2.2f, %2.2f, %2.2f)` on standard output. A point may name a vertex again: the last
one wins.
- **FS-1007**: a file holding no line but comments and blank lines crashes FreeSurfer's program
  (status 139, `reproduce`); by default `MRISreadPatchNoRemove(<file>): the file holds no line
  (FreeSurfer reads through a null pointer)` as an error, `ERROR_BADFILE` returned (rule B).
- **FS-1008**: a point line without a leading integer, or a coordinate line with fewer than three
  numbers: FreeSurfer keeps the previous point's number or the previous point's missing coordinates
  (`reproduce`). By default `MRISreadPatchNoRemove(<file>): point <j> holds no vertex number` or `...:
  point <j> holds fewer than 3 coordinates` as an error, `ERROR_BADFILE` returned (rule B).
- **FS-1010**: the same for the first line's count or the first point (no previous values): FreeSurfer
  uses memory it never wrote. The same errors by default (`... the first line holds no vertex count`);
  `reproduce` takes 0 for the missing values, noted as memory.

**156.3 Binary.** A file that cannot be opened: as 156.2's (`ERROR_NOFILE`). Its first big-endian `int`:
when not negative, the point count of the old form; when negative, a version, and the next `int` the
count of the new form. With `DIAG_SHOW`: `reading binary patch <pname> ...` (old) or `reading new surface
format patch <pname> ...` (new), the rest as 156.2's. Every vertex ripped. Each point: a big-endian `int`
number (as 156.2's, the same exit), then its position: three big-endian `short`s, each `s / 100.0` in
`double` rounded to `float` (old), or three big-endian `float`s (new). A file that ends early gives the
missing numbers the memory contents of fs.io's FS-49 and FS-167 (`freadInt`: no message; `freadFloat`:
`freadFloat: fread failed` as an error per number; read here as 0, noted).

**156.4 A label.** `Reading label <file> as a patch` on standard output; the label read as fs.io's
`LabelRead` without a subject (`specs/freesurfer-io.md`'s labels; its open failure: its `perror` line, then `<program>:
could not open label file <file>` as an error) — a label that cannot be read ends the program with
status 1. Every vertex ripped; each of the label's points unrips its vertex: a negative number prints
`ERROR: MRISreadPatch(): vno=<n> < 0`, one not below the vertex count `ERROR: MRISreadPatch(): vno=<n> >
nvertices=<nv>` (also for `n == nv`, FS-1009, kept), each on standard output, and ends the program
(status 1). Positions and border flags are not changed.

**156.5 A volume.** `Reading volume <file> as a patch, thresh=0.5` on standard output; the volume read
(fs.io's `MRIread`; failure ends the program, status 1); a width other than the vertex count prints
`ERROR: MRISreadPatch(): dimension mismatch, width=<w>, nvertices=<nv>` and ends the program (status 1).
Vertex `k` is kept when voxel `(k, 0, 0)` of frame 0, as a `double`, is above 0.5 (a NaN is not), else
ripped.

**156.6 GIFTI** (FS-1006). FreeSurfer reads the file with §85's surface reader (GIFTI: §107) into a new surface it
never gives back: the caller's surface keeps its vertices (only its distances released) and the call
returns success; the new surface goes through 156.7 and is lost; a file the reader cannot read crashes
the program (status 139). That is `reproduce`'s behaviour (the reader's messages included). By default
(rule A): `MRISreadPatchNoRemove(<file>): a GIFTI patch is read into a new surface FreeSurfer does not
return (the surface given stays whole): refused` as an error, `ERROR_UNSUPPORTED` (-3) returned.

**156.7 The end of `MRISreadPatchNoRemove`** (after 156.2 to 156.5 read without returning an error):
every vertex without faces (`num` 0) or without 1-hop neighbours (`vnum` 0) ripped; the ripped vertices
removed (§144's `MRISremoveRipped`, with its FS-986); the surface's bounding box and centre (§16's `mrisComputeSurfaceDimensions`); the patch flag
set, the status a patch (1); the metric properties and second fundamental form (§105.3's
`MRISupdateSurface`). Returns `NO_ERROR` (0). (Despite its name it removes the ripped vertices.)

**156.8 `MRISreadPatch`**: `MRISreadPatchNoRemove` (its error code returned as it is); then the ripped
vertices removed again, every vertex without faces or neighbours ripped (after the removal), the metric
properties and second fundamental form again. Returns `NO_ERROR`.

## 157. Validation plan, part 41

The probe's command `ptc` (relay 45): an empty work folder with `d`; a surface read from `d/lh.s0`
(icosahedra of radius 10 to 100, now and then crumpled, open grids, srd's small meshes; heavy cases a
NaN coordinate), `Gdiag`'s show bit one case in five, `Gdiag_no` (none, 0, 2, the last vertex or beyond),
`FS_POSIX` one case in six; 0 to 3 input files at their read names (`d/lh.<name>` for a bare name): ASCII
patches (with or without the header comment, comments and blank lines between points, a count above
the points or -1, a number line `vno=missing`, two coordinates only, `x y z`, a line longer than 255
bytes, NaN, inf, -0, 1e40 and hexadecimal numbers, cut files, files of comments only), binary patches of
both forms (vertex numbers 0, beyond, `INT_MIN`, `INT_MAX` now and then; NaN, inf, -0 floats; counts
above the points; cut files), labels (numbers -1, the count, beyond), MGH volumes of one voxel per
vertex (compressed or not, their types and widths varying), GIFTI surfaces of the mesh or of one vertex
less, random bytes; then 1 to 4 of: a vertex ripped, a border flag set, the current positions moved by
a fixed pattern, the patch written (§124's `MRISwritePatch`: binary, ASCII, GIFTI names), a patch read by
either reader with or without the conversion, by names that exist or not (a folder, `./d`). After each:
the vertex and face counts, patch flag, status, total area, the box, each vertex's position, normal,
area, rip and border flags and its face and neighbour counts, each face's rip flag and area. With
`reproduce` identical to the official build; by default identical but where a noted correction changed
the result. Observed (relay 45): seeds 7, 13 and 17 (500 cases each): 0 different in both modes (80, 83 and 71 counted, not compared: binary patches that end before their numbers, FS-49 and FS-167; ASCII patches' first numbers, FS-1010; labels that cannot be opened, `PE`; the metric properties' FS-121; one case past the probe's 5-second alarm at seed 13).

## 158. The sampled energies, the ray along a normal, the overlapping faces (fs.surfio's pieces of the metric properties; relay 45 of track D)

All arithmetic in `float` unless said; "widened" is `float` to `double`, "rounded" `double` to `float`
(round to nearest; a NaN keeps its sign and upper payload bits, quieted). Sums are left to right in the
order written; a NaN made from two NaN operands takes the first one's sign and payload (quieted), so the
orders below decide the bits. `FZERO(x)` is `|x| < FLT_EPSILON` in `float`. The searches are §148.4's
closest-face search (`MHTfindClosestFaceGeneric`) of a face table: "the face found within `mm` and
`k` shells" is that search with `project_into_face` 1; "else within 1,000 mm" a second search with
1,000 mm and no shell or projection limit (-1, -1). The energies read the integration parameters'
face table only.

**158.1 Projection onto the sphere** of a point `c`, radius `R` the surface's radius rounded to `float`:
`dist = sqrt((x² + y²) + z²)` (form A) or `sqrt(z² + (x² + y²))` (form B); `d = 0` when `FZERO(dist)`,
else `1 - R / dist`; the point `c - d c` per coordinate (`x - (d x)`, the product formed `d x`).

**158.2 `MRISsampleFaceCoordsCanonical(mht, surf, x, y, z, which)`**: `norm = sqrt((x² + y²) + z²)`;
when `|widened norm - radius|` (in `double`, the radius unrounded) is not below `FLT_EPSILON` (a NaN is
not), the point projected by 158.1 (form A, the same `dist`). Then the face found within 8 mm and 8
shells (the point widened): its barycentric coordinates at the canonical positions (§96's surface form,
whatever its answer; its answer is the call's return value); none: the face within 1,000 mm with a
third for each coordinate (returns 0). The coordinates `which` (§3's selector: an unsupported set ends
the program as it does there) of the face's three corners in corner order, accumulated from 0 per
coordinate as `rounded((widened c) λ + widened p)`. **FS-1011**: no face within 1,000 mm either (a point
that is not finite, a table of no face): FreeSurfer's program crashes (status 139, `reproduce`); by
default the program ends with `MRISsampleFaceCoordsCanonical: no face within 1000 mm of (<x>, <y>, <z>)
(FreeSurfer reads through a null pointer)` as an error (`ERROR_BADPARM`).

**158.3 `mrisSampleMinimizationEnergy(surf, vno, parms, cx, cy, cz)`**: the point projected (158.1, form
B); `p` the pial positions sampled there (158.2); `w` the vertex's white position; `d = p - w`; the
energy `(dx² + dy²) + dz²`.

**158.4 `mrisSampleNormalEnergy`**: the point projected (form B); `d = p - w` as 158.3; `len = sqrt((dx² +
dy²) + dz²)`; 0 when widened `len < 0.01`. Else `dz, dx, dy` divided by `len`; `e1 = 1 - ((wnx dx + wny
dy) + wnz dz)` with the vertex's white normal, each product the normal's component first; `n` the pial
normals sampled at the projected point (158.2 with the pial normals); `|n| = sqrt(nz² + (nx² + ny²))`; 0
when widened below 0.01; else `n / |n|`, `e2 = 1 - (nz dz + (dy ny + dx nx))`. The energy
`rounded(widened sqrt(e1 e1) + widened sqrt(e2 e2))`.

**158.5 `mrisSampleSpringEnergy(surf, vno, cx, cy, cz, parms)`**: `v = avg_vertex_dist` (1 when it is
0); the point projected (form A); its face: the face found within 4 mm and 4 shells, else within 1,000
mm; `p` the pial positions sampled on that face at the canonical positions (§96's `MRISsampleFaceCoords`
with the widened point); then over the vertex's 1-hop neighbours in list order, the unripped ones, each
neighbour's pial position sampled on its own assigned face (`fno`) at its widened current position,
summed per coordinate (`xc + xn`), divided by their count (`float`) when there is one. The energy
`rounded(widened((dx² + dy²) + dz²) / v)` with `d = mean - p`.

**158.6 `mrisSampleParallelEnergyAtVertex(surf, vno, parms)`**: `d` from the vertex's white position to
the pial position sampled on its assigned face at its current position (`p - w`); `len = sqrt((dx² +
dy²) + dz²)`; 0 when `FZERO(len)`; else `d / len`. Over the unripped 1-hop neighbours in order: `dn` from
the neighbour's white position to its pial position sampled on its assigned face when that is not
negative, else by 158.2 at its current position; `ln` as `len`; a neighbour with `FZERO(ln)` is passed
over; else `dn / ln`, `e = 1 - ((dxn dx + dyn dy) + dzn dz)` (each product the neighbour's component
first), `sse = widened sqrt(e e) + sse` in `double`, counted. The energy `rounded(sse / count)` (`sse`
itself, 0, without one).

**158.7 `mrisSampleParallelEnergy(surf, vno, parms, cx, cy, cz)`**: the point projected (form A); its
face as 158.5's; the vertex's face and current position set to them; `sse` = widened 158.6 at the vertex
plus, in order and in `double`, 158.6 at each unripped 1-hop neighbour (`sse + e`), the count from 1; the
vertex's position and face restored; the energy `rounded(sse / count)` (with an empty neighbour list the
vertex's own energy).

**158.8 FS-1012**: 158.5 to 158.7 sample a face whose number is outside the surface's faces when both
searches find none or when a vertex's (or neighbour's) assigned face is -1 (158.5, 158.6's vertex) or
beyond the faces: FreeSurfer reads memory outside them. The program ends in both modes: `<function>:
face <n> is outside the surface's <nf> faces (FreeSurfer reads memory outside them)` as an error
(`ERROR_BADPARM`; `<function>` is `mrisSampleSpringEnergy` or `mrisSampleParallelEnergyAtVertex`).

**158.9 `mrisDirectionTriangleIntersection(surf, x0, y0, z0, nx, ny, nz, mht, &dist, vno)`**: the point
`q = rounded(widened n * dist + widened p)` per coordinate; its bucket of the table (the table's voxel
of each `float` coordinate, §136's; beyond the table nothing with `reproduce`, the table's edge by
default: §136's FS-910); no bucket: returns 0. Else the bucket's faces in its order, skipping a face that
has vertex `vno` as a corner (-1: none skipped): the ray from the widened `p` along the widened `n`
against the face's current positions (§136.6a); for a hit, `o` its offset from
`p` rounded per coordinate, `s = (ox² + oy²) + oz²`, `dot = (ox nx + oy ny) + oz nz`; a hit with `dot >= 0`
whose widened `sqrt(s)` is below the nearest so far (from 10,000) becomes the nearest and is stored in
`dist`. Returns 1 when a hit was taken, else 0 (`dist` unchanged). FS-1012: a table of vertices lists
vertex numbers, read as faces: one beyond the faces ends the program in both modes
(`mrisDirectionTriangleIntersection: the face table lists <n>, outside the surface's <nf> faces (a
table of vertices: FreeSurfer reads memory outside them)`).

**158.10 `MRISdistanceToSurface(surf, mht, x0, y0, z0, nx, ny, nz)`**: `len = widened sqrt((nx² + ny²) +
nz²)`; `n = rounded(widened n / len)` per coordinate; then 158.9 (no vertex skipped) at `dist` 0, 0.25,
0.5, ... (`dist = 0.25 + dist` in `double`) while `dist < 128`: the first hit's `dist`, rounded; 0 after
the last.

**158.11 `mrisFindAllOverlappingFaces(surf, mht, fno, flist)`**: the face's bounding box over its
three corners' current positions, widened, from 100,000 (low) and -100,000 (high): `low = c < low ? c :
low`, `high = c > high ? c : high` (a NaN coordinate leaves the bound). Then for `x` from the low corner
while `x <= high` in steps of 0.5 (`double`), inside it `y`, inside that `z`, the bucket of the point
(each coordinate rounded to `float`; FS-910 as 158.9): a missing bucket passed over; the same bucket as
the last one taken passed over; else each face it lists in its order whose rip flag is clear collected
once (its rip flag set as the mark; collecting the 1,000,001st ends the program with `Too many faces`,
`ERROR_BADPARM`). Every collected face's flag cleared. Then for each collected face `g` in order, for
each edge `(v_n, v_{n+1 mod 3})` of face `fno`, for each edge `(u_m, u_{m+1 mod 3})` of `g` while `g` is
not marked: edges sharing a vertex are passed over; edges that cross on the sphere (§36, on the
canonical positions) mark `g` and list it (the 100,001st listed ends the program: `Too many intersected
faces for face <fno> (<v0>, <v1>, <v2>)`, `ERROR_BADPARM`). The list: `fno` first, then the faces found.
Every listed face's rip flag (`fno`'s too) cleared at the end. Returns the list's length. FS-1012 as
158.9 for a table of vertices. **FS-1013**: a walk of more than 2^28 steps (each loop's steps over the
outer loops' steps, an empty outer loop running none: a face kilometres across, or an infinite
coordinate under non-empty outer loops; FreeSurfer runs for hours or never ends) is refused in both
modes with
`mrisFindAllOverlappingFaces: face <fno>'s bounding box (...) to (...) needs <n> lookups at 0.5 mm
(FreeSurfer runs for hours or never ends): refused` as an error (`ERROR_BADPARM`).

## 159. Validation plan, part 42

The probe's command `smp` (relay 45): a surface read from `d/lh.s0` (icosahedra of 1 or 2 subdivisions
and radius 10 to 100, a third of them crumpled; open grids; srd's small meshes; heavy cases a NaN or
zero coordinate), the radius (the icosahedron's, now and then 1 or 50), the mean vertex distance (0, 1 or
2.5); the set-up: the canonical positions saved, the current ones moved by a fixed pattern now and
then, the pial positions and normals saved, moved again, the white positions and normals saved; a face
table (one case in thirty with heavy inputs a vertex table) of the canonical or current positions at 1
to 8 mm; the vertices' faces by a pattern (now and then -1 or beyond), left at 0, or assigned
(§152's `mrisAssignFaces`); then 1 to 6 of: 158.2 with the pial, pial-normal, white, canonical, current
or an unsupported set; 158.3, 158.4, 158.5, 158.6, 158.7 at a vertex and a point near a vertex's position
(scaled by 1, 0.5, 2 or -1, moved by up to 2 mm; now and then the origin, NaN or 1e30); 158.9 from a
vertex along its normal at `dist` 0 to 5, its own vertex skipped or not; 158.10 along a vertex's normal
or its opposite; 158.11 of a face, with every face's rip flag after it; a new table; the faces assigned;
a vertex or a face ripped. At the end each vertex's position and face. With `reproduce` identical to the
official build; by default identical but where a noted correction changed the result. Observed (relay
45): seeds 7, 13 and 17 (500 cases each): 0 different in both modes (30, 23 and 22 counted, not compared: FS-1012's faces outside the surface, the tables of vertices' FS-576, the metric properties' FS-121; 8, 5 and 10 cases past the probe's 5-second alarm: the face tables' voxel lists of huge faces, FS-911 and FS-913, and overlap walks of huge boxes, FS-1013). On the recorded heads (`real.py --smr`): three heads, both hemispheres (each `?h.sphere` with its `white` and `pial` positions and normals, a canonical face table at 1 mm and its faces assigned: 158.2 to 158.7 at 64 vertices; 158.10 along 64 white vertices' normals both ways; 158.11 of 200 faces of `?h.qsphere.nofix`): 6 of 6 identical in both modes (observed; official 22 s, port 20 s). A clean-room implementer's
black-box forms: `mris_register` and `mris_sphere` (158.3 to 158.7 through their sums), `mris_fix_topology`
(158.11), `mris_convert -p` and `mri_surf2surf --patch` (156).

## 170. Validation plan: a surface file read and written (black box)

Made ready for the clean rooms by the spec finisher's relay 44 (2026-12-23): §60's rule for GIFTI names, §73 to §77 (the binary
triangle and quadrangle files and their tags), §79 (the type a name gives), §82 (a surface written), §83's
`MRISreadVerticesOnly`, §85 and §86 (a surface read), §90's change to tkregister space, §92's messages and §124.6 (another
file's positions). (Sections 160 to 169 are left to the replica tracks.) The other formats a name can choose (ASCII,
icosahedron, movie.byu, VTK, STL, GIFTI: §54, §62, §63, §66, §67, §70, §71, §89, §107, §109) are stated but have no open cases yet.
A read also computes neighbour lists, distances, normals, areas and the mean radius (§86, steps 4, 5 and 7): the
probe does not print them; they have a part of their own later.

**What a program needs.** Counting vertices, faces and edges (an Euler number, `mri_segstats --euler`): §73 to §75,
§79, §85 and §86's steps 1 and 2, the messages included. A program that writes a surface (`mris_sphere`): §76 and §82
besides.

### 170.1 The probe

`validation/investigations/freesurfer-surfio-probe/` (its README: every command and encoding), the prebuilt
`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe`: the fs.volume probe with this part's commands added:
`snt` (§79), `srd`, `srf` (§85), `svo` (§83), `spo` (§124.6), `swr` (§82), `srw` (a surface read, then written).

### 170.2 The groups and their reference hashes

`compare.py refs` on the probe `5c1500d9...` (built from larmorx `91660c2a4`), five passes (2026-12-23: the cache refreshed, twice from
it, twice without it; log `oracles/logs/fs-surfio-probe-r44-2026-12-23.log`); they agree:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `stri` | 73, 74, 85, 86 | 260 | 1 | 31 | 0 | `85bf592d1698b203aa8f4e8d650aa5f6da9b96372e7eda52931d0899cce51e83` |
| `squa` | 73, 75, 85, 86 | 200 | 21 | 13 | 0 | `f23a5085c3196f3ac42b2bf8458a15b6ad34527519ca8541562dc664900db950` |
| `snam` | 60, 79, 85, 86 | 251 | 6 | 14 | 0 | `761a2b1305163aa035f7a5750fcdb71bd600cb15bfaf361e24bc1ad9afb4faab` |
| `swri` | 76, 77, 82 | 225 | 0 | 24 | 0 | `e5e850c1260eb84e840968a4c29e9005591ec93e1b0f16163cc67ddccf8461ef` |
| `srwt` | 73 to 77, 82, 85, 90 | 140 | 0 | 1 | 0 | `8198bf500624ebfb12309b7bc5a81c0a78cdfad49d3d11926f853f0578f9464f` |
| `spos` | 83, 124.6 | 125 | 0 | 0 | 0 | `1489ae6faf8a27cafa74c4ceba7cced2d67f17929e9c6849af61f618f8817967` |
| `srules` | 73, 74, 86, 90, 92 | 98 | 15 | 9 | 0 | `56d5413ec9124d26be7f7323784f5611d6eef613a09617927ddd4776d62d0e4d` |
| `sreal` | 73, 74, 76, 85 | 36 | 0 | 0 | 0 | `c0f970d17b7e11d8046dab00dbc9d47861822209b90b689a7b8f1c5cdb5a170a` |
| all | | 1,335 | 43 | 92 | 0 | |

(`snam`, `srules` and `sreal` hold fixed cases only: the same hash at every seed.) With `--seed 13`, without the cache: `stri` `c7816c50...` (0); `squa` `51714094...` (27); `swri` `b580958b...` (0); `srwt` `07534da4...` (0); `spos` `38ecfd18...` (0) (**(observed)**).

The groups: `stri` (260: triangle files of 4 to 66 vertices, closed or open, renumbered; the tags as FreeSurfer writes
them or in any order with others among them, now and then cut; creator lines of five kinds; coordinates at and past
10,000, NaN, infinite; face vertices outside the surface; negative counts). `squa` (200: the same surfaces as
quadrangle files, in hundredths, floats and one in eight in the old format, a quadrangle per triangle or per pair of
triangles; no vertex; more than four quadrangles a vertex). `snam` (250: 28 endings after six names, 14 more; names
without a file, folders, empty files; the GIFTI rule with four values of `FS_GII`; the hemisphere's letter; names up
to 1,023 bytes). `swri` (225: surfaces of both kinds written under seven names, 5 more: valid and invalid geometries,
a voxel size of 0, Talairach matrices of four shapes, eight group-average areas, command lines, the user's name from
three places, the older file or the GIFTI form there already). `srwt` (140: read, then written). `spos` (125: the
positions alone, and put into another surface; another count). `srules` (98, fixed: a Talairach transform beside the
surface, five texts of it; the real-RAS flag, the geometry and the conversion in every combination; every tag's edges;
creator lines around 199 bytes; counts whose bytes are white space; no vertex, no face, a lone vertex, a face twice;
the verbose lines). `sreal` (36: eight surfaces of each hemisphere of two recorded heads, printed as hashes, and
`?h.white` written again).

### 170.3 The comparison

`compare.py compare`: a line must be the same as the probe's (the result, both streams), except where FreeSurfer did
not finish and the candidate did, on a memory line, with `--mode fix` on a line where the candidate noted a defect,
and in both modes on a line where it noted one of FS-49, FS-126, FS-167, FS-346, FS-347, FS-352, FS-354, FS-356,
FS-359, FS-360. The crashes: the old format's files (FS-359), a face with a vertex twice, a surface without a face or
without a vertex (failed assertions of the computations that follow the reading: a reader alone gives the surface).
The probe as its own candidate: no unexplained difference in either mode (**(observed)**, the same log).

The spec finisher read the sections as a clean-room reader and compared that reading with the probe's lines (a model
outside the repository, under `reproduce`): the 1,174 lines of every group but `spos` and `sreal`, at the seeds 7 and 13. At
seed 7: 852 lines equal in every byte of the result and of both streams; 217 equal but for the last digits of coordinates moved to
tkregister space or of the matrix tag's text (the model computes those in double: the exact products are fs.mri's and fs.maths',
compared there); 21 where a vertex of a zero normal has moved by at most 0.007 mm, 0.012 at seed 13 (§86 item 7, not modelled); 38
memory or crash lines; 46 not modelled (files cut inside a number: fs.io's rules; the Talairach transform's texts; names of 300 bytes
or more; a geometry whose matrix has no inverse when written). At seed 13 likewise: 839, 229, 14, 43 and 49. No other difference.

### 170.4 For speed (what is free)

Everything but the contents. A surface of 130,000 vertices is 4.7 MB: one read of the whole file, the two arrays
converted from big-endian in one pass each (the check of the 10,000 mm limit in the same pass, the first offender
found again only when there is one), the tags parsed from memory; the same for writing. FreeSurfer reads number by
number and then computes neighbours, distances, normals and areas on every read, wanted or not: a clean room computes
each when a program asks for it. An edge count for an Euler number needs no neighbour lists: in a closed surface it is
`3 F / 2`; in any other the distinct pairs, by sorting or by a table per vertex.

## 171. Validation plan: what a read computes, and the steps the surface programs repeat (black box)

Made ready for the clean rooms by the spec finisher's relay 46 (2026-12-23): §16 (the coordinate operations), §18's averaging of
positions, §19 (centring a sphere), §20 (the neighbour distances), §21's areas and sets, §25 and §26 (positions saved and put back; the mean
canonical radius), §27 and §28 (the faces' cached normals; the metric properties stored and put back), §38 to §42 (**the default
computation** of the metric properties), §87 and §88 (the neighbours), §90's mean radius, §104.1 (the gradients' averaging) and §152.2 (the
projection onto a sphere).

**What need not be written.** The other routes that only an environment variable of FreeSurfer's own tests chooses, and no script sets: the old and the
faster metric properties and their comparison (§38's first two cases, §43's comparison lines, §44), `mrisCompleteTopology_new` (§87),
`MRISfindNeighborsAtVertex_old` (§88), the vertex-vertex check's variables (§88), the logic problems' reports; the buffers' capacities and the copy
itself (§15, §39: what matters is which distances exist, and what §39 says stays memory); the deferral bytes (§27: that a deferred normal
is computed from the original positions when first asked for does matter). The diagnostic lines wait for a program that shows them.

**What each program needs.**

| Program | at the start | at every step |
|---|---|---|
| `mris_inflate` (kind 0, two rings) | the read; two rings with their straight distances; areas and distances stored as the original ones; positions averaged; the surface scaled to its area | the vertex normals; the straight distances of the two rings; the total area; the box's centre (its quick form); the gradient averaged 16, 8, 4, 2, 1, 0 times |
| `mris_sphere` (kind 4 once projected) | the same; the projection onto the sphere; the original surface's distances to three rings and to the sampled vertices (§140) | the distances along the sphere to all of those; the faces' areas with their sign; the vertex normals; the gradient averaged up to 1,024 times; the projection |
| `mris_register` (kind 5; 6 while it searches its first rotation) | the projection; the smoothed white surface's first-ring distances and areas as the original ones; its normals and three rings (the second feature) | the first ring's distances along the sphere; the signed areas; the vertex normals; the gradient averaged up to 16,384 times; the projection |
| any program that writes the surface it read | the read, vertices without a normal moved (§40) | |

**Traps**, each seen in the probe's lines:

1. The vertices without a normal **move** inside the vertex normals (§40), so the metric properties are not only read: a library that computes
   lazily must still do this step where FreeSurfer computes them. On a surface whose vertices all have a normal nothing moves.
2. The faces' **angles** stay as they were (FS-120): 0 after a read, whatever the surface.
3. After a read the surface knows its neighbours to three hops, uses one, and its distances were computed for three (`dist_nsize` 3); the metric
   properties computed again know those of the size in use only.
4. A sphere's `total_area` is `4 π r²` with the surface's **radius** (§38), not the sum of its faces; a surface read has the mean radius there
   until a program sets it; the mean vertex area is the faces' sum before the orientation, the same for every kind.
5. In a plane, a vertex whose faces lie half up and half down has a normal of 0: it moves within the plane five times and
   keeps a normal that is memory contents (FS-121).
6. Saving the positions into the canonical set changes the **radius** (§26: the mean canonical radius, rounded to a whole number).
7. `MRISpercentDistanceError` needs stored areas (its assertion), and `MRISrestoreMetricProperties` stored distances.

### 171.1 The probe

`fs_surfio_probe` (§170.1's, built again): the command `smp`: a surface read, then any of 34 steps in order, then every
measure (its README, "OPS" and "MEASURES").

### 171.2 The groups and their reference hashes

`compare.py refs` on the probe `f5ebc294...` (built from larmorx `28f9f1a02`), five passes (2026-12-23: the cache refreshed, twice from it, twice
without it; log `oracles/logs/fs-surfio-probe-r46-2026-12-23.log`); they agree, and §170's groups keep their hashes:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `smread` | 38 to 42, 87, 88, 90 | 200 | 6 | 0 | 0 | `34bbb0c229d65a5c6e4bf3d62267b83b1279088a94d1435ad2fa95c51777133a` |
| `smnbr` | 88 | 200 | 26 | 0 | 0 | `ddf20220f667ea8fbcac5f42af6f998f273e2c610523b0045c1f7166a61ec278` |
| `smkind` | 20, 28, 38 to 42 | 240 | 18 | 0 | 0 | `cead736acced58e8dd23a50a5de1360c57e1e903c9a8dc05d09539fa480490a8` |
| `smstep` | 16, 18 to 20, 25, 26, 28, 104.1, 152.2 | 240 | 14 | 0 | 0 | `1aa49214485eb1624ff6825940ea5a0ff8babb693039310bb2082902d48c1306` |
| `smrules` | all | 127 | 48 | 0 | 0 | `674cdc028bcdd7d36cd36ed5cc1b107205657c3ca68512becb3b73b5c8b8ebcf` |
| `smreal` | all | 20 | 0 | 0 | 0 | `c344d2ea76ad55cbfe8d9a37abae70255ff1ac90ee71cdb738b90c045826a110` |
| all | | 1,027 | 112 | 0 | 0 | |

The groups: `smread` (200: closed and open surfaces of 4 to 66 vertices from triangle and quadrangle files, some with two faces back to back, a face
twice, a flap of two faces or faces turned round: what the read leaves). `smnbr` (200: one to four calls that set the size in use, forget it,
or look for one vertex's neighbours up to 12 hops, now and then after a vertex was ripped). `smkind` (240: every kind of §4 at new positions, on a sphere of
three radii, in a plane, on a cap or anywhere, with folds; ripped vertices and faces; one to three hops; the metric properties, then stored,
moved, computed and compared or put back). `smstep` (240: one to four of all the steps, in any order). `smrules` (127, fixed: every kind
and two that are none; every face turned round; everything ripped; vertices at one point, on a line, at the centre, 1e-24 or 1e18 mm away, NaN,
infinite; the limits of the sizes and of the search; every set saved and put back; one face alone, two back to back). `smreal` (20: `orig`,
`smoothwm`, `inflated`, `sphere` and `white` of both hemispheres of two recorded heads, with the first steps of the three programs, as hashes).

### 171.3 The comparison

As §170.3, with FS-121 and FS-357 besides in both modes. The memory lines: the normal of a vertex kept after the fifth round, a
plane's sign from it, a ripped face's area in a plane (all FS-121); a search after a neighbour was ripped (FS-357). The crashes: the failed
assertions the sections name; the arctangent's table read for NaN, infinite or 1e18 mm coordinates (FS-06); `MRISrestoreMetricProperties` without stored
distances. The probe as its own candidate: no unexplained difference in either mode (**(observed)**, the same log).

**The check of this text.** A model written from these sections alone (outside the repository, in Python, under `reproduce`) was compared with the probe's lines of the five
groups of made surfaces: at seed 7, of the 925 calls on triangle files it gives 815 lines equal in every bit of every list, and stops where FreeSurfer stops with a
message in 39; every other line is a memory line or a crash of the kinds above. At seed 13 likewise (793 of 915). It found one mistake of the text (the patch mark of §20's
error) and the three additions marked (observed) in §40, §42 and §88.

### 171.4 For speed (what is free)

Everything but the values. For **a library** compared by the probe the values are FreeSurfer's bits (`reproduce`); a **program-level** clean room (its own
specification says so) may compute them its own way.

- One pass over the faces gives everything a face has: its three corner normals and areas, its own area, normal and sign; one pass over the vertices adds up what
  their faces hold, in face-list order. The straight distance is the same from both ends of an edge, so an edge needs it once; the distance along the
  sphere is not, in its last bits (the unit vector is one vertex's, the position the other's).
- For a program-level clean room a face's three corner normals are one vector (they differ in the last bits only), so a vertex normal is the mean of its faces' unit
  normals: one cross product a face.
- The sums over at most 128 ranges fix the total area's last bits: the same ranges serve as the threads' pieces.
- The averaging passes are where the time goes (1,024 or 16,384 passes a step): vertices renumbered so that neighbours lie together, several
  passes per block of vertices.
- What nobody asks for need not be computed: FreeSurfer computes the angles, the mean distance and the box at every step.

## 172. Validation plan: files of one number per vertex, annotations, GIFTI surfaces (black box)

Made ready for the clean rooms by the spec finisher's relay 46 (2026-12-23): §57 and §58 (curvatures as text, the old binary format, the
arrays), §60 and §80 (the names; `FS_GII`), §122 (`MRISreadCurvatureFile`, `MRISwriteCurvature`), §124.4 and §124.5 (`MRISreadValues`), §81 and §124.8 to
§124.11 (annotations read and written), §107 and §109.1 to §109.4 (GIFTI surfaces read and written). Of the other formats a surface can be written in, `sgwr` reads back what was written:
text, VTK, STL, movie.byu and `.tri` (§54, §62, §63, §66, §67, §70, §71, §89); files of those formats made by others have no cases of their own. Not here: §109.5 to §109.7 and §110 (volumes), overlays, a
group-average area's volume (§124.12), an annotation's GIFTI form with colours (`writect` false: two cases in a hundred).

**What each program needs.** `mris_register`: `?h.sulc` read (the new binary format). `mris_inflate`: `?h.sulc` written. `mris_ca_label`, `mris_anatomical_stats`: annotations written and
read, with their colour table. `mri_segstats`, `mri_surf2surf`, `mris_convert` (fMRIPrep's GIFTI surfaces and shapes): the rest.

**Traps.**

1. The new binary format is known by its first three bytes, **the name's ending decides everything else**: `?h.curv.mgh` is a volume whatever it holds.
2. The text of `errno` stands before many messages, and an earlier test of a file leaves it: a curvature of the old format with a wrong count says `No such file or directory` first,
   because the GIFTI rule had looked for `<name>.gii`.
3. The frame number stays set for the process (§47), and a file that stops short of what it announces gives `freadFloat: fread failed` once per missing number (FS-167).
4. Written GIFTI files are compared by their values: zlib's bytes are free (§109.1).

### 172.1 The probe

`fs_surfio_probe` (§170.1's, built once more): `crd`, `cwr` (curvatures), `cvv`, `cvw` (the arrays), `vrd` (values), `ard`, `awr` (annotations), `srr` (a surface read,
written under another name, and that read again); `srd` and `swr` with GIFTI names. A written `.gii` file is printed with its data decompressed and the user's name as `u`, a compressed volume
decompressed; the working folder's own path as `<work>` in the two streams.

### 172.2 The groups and their reference hashes

`compare.py refs` on the probe `705a1245...` (built from larmorx `7b3fe2e52`), five passes (2026-12-23: the cache refreshed, twice from it, twice without it; log
`oracles/logs/fs-surfio-probe-r46b-2026-12-23.log`); they agree, and the groups of §170 and §171 keep their hashes on this build:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `scrd` | 57, 58, 60, 80, 122.2, 122.3 | 260 | 0 | 0 | 0 | `28ab78c6d5f444b73cd170e999ae183f2e7d7996e4a5265bc212d80923a24c7c` |
| `scwr` | 60, 80, 122.1 | 160 | 0 | 3 | 0 | `4660c166ecb90ff68d9cc6db2701f8359dc92d4acacb257880aacf9e478ced76` |
| `svec` | 58, 124.4, 124.5 | 200 | 3 | 0 | 0 | `a630f71b7556dd259e28a1b4d2a1578ca301832b3a4a7a528654c0870cbbd4fa` |
| `sgii` | 107 | 240 | 11 | 0 | 0 | `f17c90f2d498da0663620d5f6571834303d72d3f271f353fd71e281bc5606508` |
| `sgwr` | 109, 54, 63, 66, 71 | 160 | 0 | 0 | 0 | `f7a81071ef67fce3e053db50dba1dbccd584192d7bfc49771e59d6396f696800` |
| `sand` | 81, 107.3, 107.4, 124.8 to 124.10 | 200 | 1 | 0 | 0 | `2fc49c4bda0639dd9156731c05869e04411ad0772b4f4e1a05d8800f02d6418e` |
| `sanw` | 81, 109.4, 124.11 | 120 | 9 | 0 | 0 | `a7e664ebb8f277621ebb66d5a0c0ffd49785db47d6fc96119f4114202e414bcc` |
| `svreal` | all | 36 | 0 | 0 | 0 | `af4c8daaa12a7288963e34904df284a8b57a64239318a587f10a3be1f17cbefd` |
| all | | 1,376 | 24 | 3 | 0 | |

With `--seed 13`, without the cache: `scrd` `5fba82ee...` (0 memory or crash lines, 0 exits), `scwr` `372136c6...` (0 memory or crash lines, 5 exits), `svec` `5ad52097...` (12 memory or crash lines, 0 exits), `sgii` `35a1085c...` (6 memory or crash lines, 0 exits), `sgwr` `38ec2871...` (0 memory or crash lines, 0 exits), `sand` `73602260...` (2 memory or crash lines, 0 exits), `sanw` `a9d23c93...` (5 memory or crash lines, 0 exits) (**(observed)**).

The groups: `scrd` (260: curvature files in the new, old, text, MGH, MGZ, GIFTI and VTK forms, of six number types, one or two frames, under ten names that need the hemisphere, the folder, both or
neither; wrong counts, files cut anywhere, NaN and infinite values, missing files, the frame from the call or from the environment). `scwr` (160: the same written in eight forms for left, right, both and no hemisphere; a GIFTI form
there already; `FS_GII`). `svec` (200: the arrays and `MRISreadValues`; w files with vertices left out or outside the surface). `sgii` (240: GIFTI surfaces with and without their geometry, hemisphere, command lines and
coordinate systems, by rows or columns, three encodings, both byte orders, faces outside the surface; shapes, labels, statistics or colours beside them, arrays of a wrong length or missing; two other versions; cut files). `sgwr` (160: surfaces written
as GIFTI, and in five other forms, and read back). `sand` (200: annotations with tables of both versions or none, entries out of order or outside the surface; GIFTI labels; volumes of labels; a table given by the
caller). `sanw` (120: written in four forms, with and without a table). `svreal` (36: six curvature files, two annotations and the white surface of each hemisphere of two recorded heads, as hashes).

### 172.3 The comparison

As §170.3, with FS-53, FS-138, FS-148, FS-149, FS-381, FS-391, FS-392, FS-393 and FS-625 besides in both modes. `sgii` and `sgwr` run without the guard allocator: FreeSurfer copies 1,024 bytes of a
volume geometry's name whatever its length (FS-381), and the guard would stop it at every file. The crashes: `cvw` of a missing file (FS-138), a GIFTI file without a version or a data space (FS-395, FS-387) or with a
face outside the surface (FS-383), labels written without a colour table (FS-398), a cut colour table. The probe as its own candidate: no unexplained difference in either mode (**(observed)**, the same log).

**The check of this text.** A model of the readers of curvatures and values, written from §57, §58, §60, §80, §122 and §124.5 (outside the repository), gives 182 of `scrd`'s 260 lines and 183 of `svec`'s 200 equal in
every byte of the result and of both streams at seed 7; no line differs but two whose message begins with the text of an `errno` the model does not carry (trap 2); the rest are forms it does not model (GIFTI, VTK, cut files).
The annotations and GIFTI surfaces were read through, not modelled.

### 172.4 For speed (what is free)

A curvature file is one read and one conversion of the byte order; its range comes from the same pass. A GIFTI surface's time is in base64 and zlib: both arrays at once on two threads. Annotations: a table from colour to
entry instead of a search per vertex.

## 173. Validation plan: sampled neighbours, curvatures, the table of faces or vertices (black box)

Made ready for the clean rooms by the spec finisher's relay 47 (2026-12-23), in two parts. **Part A**: §140 (the sampled neighbours), §94's tangent planes, scale and histogram threshold of the curvature, §97's choices and total variation, §99.2 to §99.9 (the discrete curvatures), §102 (choices, indices, smoothed
normals, the mean curvature, the largest radius, negative faces), §103 (the second fundamental form), §22's zero mean and normalizations, §116's averaging, §139.1 and §139.2 for the curvature. **Part B**: §136.1 to §136.6 (the table of faces or vertices, intersecting faces, two triangles), §148 (the closest searches), §158.11
(overlapping faces). Curvature files by name are §172's.

**What need not be written.** The files `curv.dat`, `k1.plt`, `k2.plt`, `curv.plt`, `v<n>`, `vn<n>`, `v<n>.log` and the lines that only the diagnostic bits or `Gdiag_no` ask for; the heartbeat's lines of §140 only for a program that sets that bit (two fixed cases show them). Not in the groups: §99.10, §102.6's error, §136.7, §148.2's `...No2`,
`...Vertex2` and `...Set2` forms, §158.1 to §158.10.

**What each program needs.**

| Program | from part A | from part B |
|---|---|---|
| `mris_sphere` | the sampled neighbours (§140.1: its own counts per ring) and their original distances; along the sphere the same lists (§171) | |
| `mris_curvature` | all of it but the discrete forms (those: its `-curvs` family) | |
| `mris_register` | tangent planes, the second fundamental form, `H` as the curvature, averaging, normalization | |
| `mris_smooth` | the second fundamental form, `H`, averaging, for a run without `-nw` | |
| `mris_curvature_stats` | the discrete forms | |
| `mris_fix_topology` | the second fundamental form | the table of faces at 1 mm, the overlapping faces, the intersections and their removal |
| `mris_expand`, `mris_place_surface` | | the table of faces, a vertex's faces taken out and put back, a step tested |
| `mris_surf2surf`, `mris_label2annot`, `mri_label2label`, `mri_aparc2aseg`, `mri_vol2surf` | | the table of vertices, the closest searches |

**Traps**, each seen in the probe's lines:

1. **The lists are what they are**: after a read, `sampled 10 10` gives a vertex its three rings whole and then ten vertices of **each** of the ten rings, the first three included: those stand twice. The loops over "the neighbours in use" (`vtotal`) take them twice, in this order.
2. A draw that is refused has used up a random number, and a vertex takes up the generator where the vertex before it left it: the first difference changes every later list. Compare list by list (`lists`): the first vertex that differs tells where.
3. A seed of 0 is no seed: the clock's (§9 of `specs/freesurfer-core.md`).
4. `MRISpercentDistanceError` and the curvature `stretch` need stored metric properties before them: without an original area the first ends the program, without original distances the second crashes.
5. The second fundamental form leaves a rejected neighbour's row in its matrix until an accepted one takes its place (§103.2): the row after the last accepted one can be such a leftover at the end, and it counts in the fit.
6. The discrete forms print a progress bar, which divides by zero on a surface of fewer than 20 vertices (FS-118).
7. The table's voxels are found in `double` for a face, in `float` for a vertex (§136.1), and a search looks at a voxel's neighbours in a fixed order: among equal distances the first wins.
8. With a face table a search answers the face whose **centroid** is nearest, not the nearest face; with `project` 1 only faces the point projects into.

### 173.1 The probe

`fs_surfio_probe` (§170.1's, built once more): `smp`'s new steps (its README, "OPS: curvatures and sampled neighbours", "OPS: the table of faces or vertices").

### 173.2 The groups and their reference hashes

`compare.py refs` on the probe `77110e46...` (built from larmorx `34f90798b`), five passes (2026-12-23: the cache refreshed, twice from it, twice without it; log
`oracles/logs/fs-surfio-probe-r47b-2026-12-23.log`); they agree, and the groups of §170 to §172 keep their hashes on this build:

| group | sections | calls | memory or crash | exit | timeout | SHA-256 |
|---|---|---|---|---|---|---|
| `scsamp` | 140 | 200 | 0 | 0 | 0 | `d618122198edbcc4f4aa9c69626bdf9d60f536396a6bbe457f665aa3f780a250` |
| `scfund` | 94, 97, 102, 103 | 240 | 11 | 0 | 0 | `dd5f88429b530a1b93b9d2ffd76ca7a39b908ab0650a53c4015c91a4445af3df` |
| `scdisc` | 99, 102.3 | 140 | 5 | 0 | 0 | `1848312c6818ac9ff8c7a6135c7ce84a976ef9729e638e67a9a0f018424ef878` |
| `sccurv` | 22, 94, 102.6, 116, 139.1, 139.2 | 240 | 3 | 0 | 0 | `40c174c4ce5aa5152d01b41cc9e1c260c7d178ba07ef2843e40e0896cbc3d670` |
| `scrules` | all of part A | 197 | 20 | 3 | 0 | `29c55eda1d836651a949ea268c8f531e095a86ed66d806a39dda73b46b53c809` |
| `screal` | 94, 97, 99, 103, 116, 140 | 8 | 0 | 0 | 0 | `7e08175c40e6e9a90189049e12aebea8350b25297fa60fdb26c08600dfca890b` |
| `stnear` | 136.1, 136.2, 148 | 240 | 0 | 0 | 0 | `df983115d05f833a24baebbe6a8b984bd09baed60960e377a04b5b45f0f94b50` |
| `sthits` | 136.1 to 136.6, 158.11 | 240 | 0 | 0 | 0 | `185002a693b763d447dad26363c1c40421f2791c5f5f6999ed4b7b8fc7704545` |
| `strules` | all of part B | 205 | 2 | 17 | 0 | `0907820f65bb93a805e0ac8beddfad76db39a2d7c173ce68dcc00025aa9b84ab` |
| `streal` | 136, 148, 158.11 | 16 | 0 | 0 | 0 | `878481ca65eb2ff47e0b541357846ccdc78ba39f6dc4e08008a63e47c5a01ede` |
| all | | 1,726 | 41 | 20 | 0 | |

With `--seed 13`, without the cache: `scsamp` `9800a9f4...` (0 memory or crash lines), `scfund` `f8de3f4d...` (12 memory or crash lines), `scdisc` `d993e702...` (7 memory or crash lines), `sccurv` `629f6d57...` (2 memory or crash lines), `stnear` `0eaa85e1...` (0 memory or crash lines), `sthits` `0219ee2e...` (0 memory or crash lines) (**(observed)**; the other groups are fixed cases, the same at every seed).

The groups: `scsamp` (200: surfaces of 4 to 130 vertices, one to three rings known, seeds of both signs, one count for every distance or a count for each, a vertex ripped now and then; the lists, then new positions on a sphere and the distance error). `scfund` (240: closed surfaces and open sheets, some with folds; the fit with and without a threshold, at one vertex,
the mean curvature; the thirteen choices, the indices, the variation). `scdisc` (140: both discrete forms with the marks they leave). `sccurv` (240: one to three edits of given curvatures, NaN and infinite ones among them). `scrules` (197, fixed: every size to start from, more rings than there are, the limits of the counts, a surface at one point, all ripped but one; a ball, an ellipsoid, a
plane, a half cylinder, a line, a point, special values with each fit; each choice with and without a fit; every kind; surfaces of 3 to 6 vertices; six sets of curvatures through each edit). `screal` (8: the steps of `mris_curvature`'s two calls and the sampling of `mris_sphere`, on two recorded heads, as hashes). `stnear` (240: tables of vertices or faces at five resolutions,
on three sets of positions; four to twelve searches of every kind, near and far). `sthits` (240: surfaces pushed through themselves: every face tested, steps tested, a vertex's faces taken out and put back, the intersections marked with and without holes filled; overlapping faces on a sphere with folds). `strules` (205, fixed: resolutions from
-1 to 5000 and not finite, every set of positions, eleven limits by five counts of shells, points on a voxel's edge, past the table and not finite, a table of the other kind, all ripped, all at one point; 300 pairs of triangles, most of them touching or in one plane). `streal` (16: two heads' white surfaces and spheres, as hashes).

### 173.3 The comparison

As §171.3, with FS-971, FS-974, FS-976 and FS-977 (`scsamp`), FS-48, FS-372, FS-373, FS-376 and FS-378 (the curvatures) and FS-576, FS-913, FS-1012 and FS-1013 (the table) besides in both modes. The memory lines: a normal kept after the fifth round (FS-121) and what is fitted with it. The crashes: a histogram of curvatures that are all equal or not finite (FS-364, FS-377), the
progress bars (FS-118, FS-974), counts that sum below 0 (FS-976), `stretch` without original distances. The probe as its own candidate: no unexplained difference in either mode (**(observed)**, the same log).

**The check of this text.** Part A: a model written from these sections (closed: `validation/investigations/freesurfer-mris-curvature-spec-check/`) gives `mris_curvature`'s 48 recorded files bit for bit and the sampled lists of `screal`'s hashes. It found the two gaps of §140.1 marked there. Part B was read through against the source's behaviour, not modelled.

### 173.4 For speed (what is free)

- **The sampling**: `specs/freesurfer-mris-curvature.md` §5: a refused draw needs no angle, only the smallest angle of that vertex to the ones taken; rings on every thread, the draws in order on one.
- **The fit**: the six sums of `UᵀU` and three of `Uᵀz` in the list's order, many vertices side by side; the matrices' decompositions as `specs/freesurfer-maths.md` has them, no memory taken per vertex.
- **The table**: FreeSurfer makes a list per voxel, one at a time. Free: two passes (count, then fill) into one array, or a table of only the voxels in use; faces in any order as long as each voxel's list ends in face order. For a search the voxels near the point sorted once by their distance; the order of §148.1 (e) decides only between equal distances.
- **Intersections**: when every face is asked (`hitall`, the marks), a pair stands in both faces' searches, and §136.6's answer hardly ever depends on which of the two comes first (its limits and roundings can make it so when they only touch): test a pair once and again the other way round only where a number was near a limit. Boxes first: most pairs of one voxel
  do not even overlap.
