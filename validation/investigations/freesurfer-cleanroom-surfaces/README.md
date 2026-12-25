# The clean rooms of FreeSurfer's surface programs, compared with FreeSurfer 8.2.0

`larmorx-fs-surfaces` ([`crates/larmorx-fs-surfaces/`](../../../crates/larmorx-fs-surfaces/PROVENANCE.md)): `mris_inflate`, written from
[`specs/freesurfer-mris-inflate.md`](../../../specs/freesurfer-mris-inflate.md) and [`specs/mris_inflate.md`](../../../specs/mris_inflate.md) alone, and `mris_sphere`, from
[`specs/freesurfer-mris-sphere.md`](../../../specs/freesurfer-mris-sphere.md) and [`specs/mris_sphere.md`](../../../specs/mris_sphere.md) alone, each beside FreeSurfer's program as a
black box.

- `candidate/`: a small program that runs any of the crate's programs with FreeSurfer's arguments (`fs-surfaces-candidate mris_inflate ...`), the defects' mode from
  `LARMORX_UPSTREAM_DEFECTS`, the threads from `OMP_NUM_THREADS`: for the open tool of the program's spec and for timings, without larmorx's Python package.
- `golden.py`: the golden cases of `crates/larmorx-fs-surfaces/tests/inflate.rs` beside FreeSurfer's program: 8 of 8 the same (every coordinate, face, depth and line).
  `golden.py --told`: the cases of `tests/inflate_told.rs` (`-v`, `-w`) beside a prebuilt program that makes the same calls of FreeSurfer's library: 6 of 6 the same.
  `golden.py --sphere`: the cases of `tests/sphere_literal.rs` beside FreeSurfer's `mris_sphere`: 15 of the 15 with `reproduce` the same: status, lines, every energy, every coordinate.
- `same_spheres.py`: whether another build of the program gives the spheres of a judged trial, every coordinate and face.
- `sphere_energies.py`: two things FreeSurfer's `mris_sphere` does that no text said, found from the energies it prints (below).
- `kernels/`: the loops tried for the pass over the neighbours, side by side, on data made up (below).

```sh
cd validation/investigations/freesurfer-cleanroom-surfaces/candidate && cargo build --release
C='env LARMORX_UPSTREAM_DEFECTS=reproduce <target>/release/fs-surfaces-candidate mris_inflate'
T="scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-mris-inflate-compare/inflate.py"   # PYTHONPATH=validation/src
$T cases --candidate "$C"; $T recorded --candidate "$C"; $T speed --candidate "$C" --threads 1,4,8
PYTHONPATH=python:validation/src scripts/orchestration/boxed.sh 12 python -m larmorx_validation parity freesurfer-inflate --tier standard   # the suite
```

## `mris_inflate` (2026-12-23): equal

| what | cases | the same |
|---|---|---|
| recon-all's four calls on the six recorded heads (every coordinate, face and tag of the surfaces, every sulcal depth) | 24 | 24, in both modes |
| the open tool's short calls on fsaverage5 (every option that changes a number, the lines that end early) | 58 | 58 with `reproduce` (one of them FreeSurfer's crash); by default all but the two whose message has FS-01's byte 0 |
| the parity suite's chosen lines (every option, flag, kind of surface and failure, the sphere, the exploding form) | 217 | 217: 203 the same in both modes, 14 where FreeSurfer crashes, answers from memory, or the default corrects a defect |
| surfaces and options drawn by seed (12 to 642 vertices, some with two vertices at one place) | 4,640 | 4,640 |

Its two ways (term by term for every option, one pass over the neighbours for recon-all's) give the same numbers on 1, 3 and 8 threads and with vectors of 16, 32 and
64 bytes (the crate's tests).

Since 2026-12-24 also: surfaces as GIFTI, VTK, text (`.asc`), quadrangle, `.geo`, `.tri`/`.ico` and STL files, read and written ([the library's comparison](../freesurfer-cleanroom-surf/README.md)); the
lines about a vertex (`-v`), the log and the snapshots (`-w`). The open tool's 70 cases and 17 diagnostic calls: 87 of 87 (`gifti-output` but for the date in the file). The parity suite's group `forms`: 41
lines, 39 the same, 2 where FreeSurfer ends at a failed assertion. Left out, with an error: the snapshots of `-explode`, which need the surface's curvatures.

## `mris_sphere` (2026-12-24): as near to FreeSurfer's as its own seeds are to each other

A program-level clean room: its spheres are judged as a whole, against FreeSurfer's own spread over seeds (the specification's §6.3, final before the first line was written). Trials of 36 spheres a call (six
heads, both hemispheres, three seeds each; `sphere.py trial`), averages over the surfaces:

| call | what | larmorx to FreeSurfer | the limit | FreeSurfer to itself |
|---|---|---|---|---|
| full (recon-all's) | the same vertex, mm along the sphere, after the best rotation: mean; 95th percentile | 1.310; 2.706 | 1.654; 3.427 | 1.334; 2.741 |
| | the distances' error less FreeSurfer's (points of a percent) | +0.007 | 0.101 | 0.066 |
| | the areas' error less FreeSurfer's | +0.003 | 0.016 | -0.006 |
| | folded faces less FreeSurfer's | -20.4 | 20.8 | 6.5 |
| quick (`-q -p 6 -a 128`) | the same vertex, mm: mean | 0.456 | 0.545 | 0.413 |
| | the folded faces' overlap (Dice) | 0.883 | 0.862 | 0.882 |

**The judged trial (2026-12-24): passed.** 72 of our spheres, each followed by FreeSurfer's own next programs (after the full call the registration to the average brain and the two parcellations, after the quick one the repair of the
surface's holes): every condition of the rule holds, those on the spheres alone (above) and those on what comes after them:

| call | what, averages over the surfaces | from larmorx's spheres to FreeSurfer's results | the limit | FreeSurfer to itself |
|---|---|---|---|---|
| full | the registered sphere, the same vertex, mm: mean; 95th percentile | 0.641; 1.808 | 0.780; 2.094 | 0.641; 1.707 |
| | the parcellation `aparc`: vertices with the same label; Dice | 98.20 %; 0.9765 | 98.00 %; 0.9733 | 98.25 %; 0.9767 |
| | the parcellation `aparc.a2009s`: vertices with the same label | 95.69 % | 95.26 % | 95.70 % |
| | the correlation with the atlas less FreeSurfer's: depth; curvature | -0.0020; -0.0019 | -0.0042; -0.0046 | 0.0049; 0.0027 |
| quick | the defects found (Dice) | 0.9510 | 0.9401 | 0.9515 |
| | the repaired surface, mm | 0.0084 | 0.0101 | 0.0085 |

No surface lies far off (the farthest 1.89 mm, limit 7.09; quick 0.81, limit 3.45). As the rule says, ds005454-sub-16's right hemisphere is left out of the averages after the registration, where FreeSurfer's own runs end in two places; our
registered spheres there lie within 0.8 to 2.4 mm of one of its runs (limit 5). The program judged is the one delivered: built again from the final code, it gives the trial's 72 spheres vertex for vertex
(`same_spheres.py`).

Its short command lines (`sphere.py cli`, 25): the same status, files and lines, but FS-01's byte 0 by default and what FreeSurfer writes before it crashes.

**What decided the distance** (`sphere_energies.py`; before, our full spheres lay 1.6 times as far from FreeSurfer's as its seeds do from each other, each of our own seeds near the others):

1. **The first and the last vertex of a ring are drawn half as often as the others** when the eight distant neighbours of a ring are chosen. In 60 runs on `fsaverage4` the first and the last of ring 4 were drawn 9 and 12
   times, the others 18.5 on average (rings 5 to 7: 12 and 7 of 15.1, 6 and 6 of 13.3, 8 and 2 of 11.5): a number between 0 and n - 1 is rounded, not cut.
2. **The energy of the distances is scaled by the sphere's area less its folded faces**, the pull by the whole sphere. On a surface with 19,699 mm² of folds the program prints 1.0928e7 for the start; computed with the folded area
   left out 1.0928e7, with the whole sphere 8.3064e6. It is what makes the line search refuse steps that fold faces.
3. The pull loses its part along each vertex's own normal, not along the sphere's radius: in folds the two differ.
4. One of ours: many averages computed as a polynomial of few must be nearly exact (1e-7), since the pulls at the end of a run are a few spikes; 2e-4 was too coarse.

A few faces stay folded (none on 24 of the 36 full spheres, at most 23, in all 86 where FreeSurfer's 36 have 819): a pocket of faces behind an edge that two faces share twice cannot be unfolded on a sphere; FreeSurfer leaves such pockets, and more, as well.

### Operation by operation: FreeSurfer's own sphere (2026-12-24)

The program has a second way (`crates/larmorx-fs-surfaces/src/mris_sphere/literal.rs`): the options specification word by word, on the library's exact measures. Every option that recon-all does not give takes it, and so does any call with
FreeSurfer's variable `FREESURFER_logSSE` set, which prints the energy of every surface tried (a full call of recon-all's looks at some 3,300). It gives **FreeSurfer's sphere bit for bit**:

| what | cases | the same |
|---|---|---|
| recon-all's full call on one hemisphere of each of the six recorded heads (79,909 to 172,151 vertices), against the file recon-all kept | 6 | 6: every coordinate |
| recon-all's quick call on one hemisphere of each | 6 | 6: every coordinate |
| the parity suite's chosen lines (every option with a value, every flag, folded, inside-out, ring-shaped and quadrangle surfaces, transforms, failures), most with every energy it prints | 219 | all, but where FreeSurfer crashes or the default corrects a defect |
| surfaces and options drawn by seed | 672 | 672 |

What the comparison of energies found that no text said, or said otherwise:

1. A draw of the distant neighbours that is taken counts as a try too: it can make the angle smaller for the next one. A neighbour that was taken out of the surface keeps the distance it had.
2. The surface is scaled to 75 mm, and after the inflation, around the middle of its box, not around 0: the last bits of every place.
3. `-d` moves x and y alone, never z.
4. The first removal of folds makes at most 30 steps or as many as `-n` says, whichever is less; the nonlinear area weight is put back after it unless it was the one that removed them.
5. The angles are never measured on the sphere: the term compares the original surface's angles with the **input** surface's, whose signs are turned at each projection where a face is folded.
6. When the parabola has no lowest point (`singular matrix in quadratic form`), standing still is not among the choices: the best of the three steps is taken even when it raises the energy.
7. The smoothing of the last folds counts its fifty steps without progress from the program's first step, so it widens at once when the first step does not help.
8. The list `>>> dump of head zeroes` goes to standard error, each line with its count.
9. With a nonlinear and a parallel area weight and no other, the nonlinear one takes the folds out.

Its time (first estimates, one thread, a busy machine, load 45): the full call on ds005454-sub-16's right hemisphere 147 s; FreeSurfer's program took 522 to 1,027 s
on one thread in four runs of that call with other seeds, at other hours.

**Speed** (a first estimate: a busy machine, load 50): ds000005's right hemisphere, 123,000 vertices, the whole program, seconds:

| | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| larmorx, full call | 18.0 | 8.3 | 6.5 |
| larmorx, quick call | 4.4 | 3.2 | 2.8 |
| FreeSurfer, quick call (the specification's) | 91 | 56 | 47 |

FreeSurfer's full call took 286 to 1,713 s on one thread on the recorded heads (the specification's figures). Memory: 193 to 218 MiB for the full call, 76 to 89 for the quick one (FreeSurfer 190 to 250 MB). The same sphere, bit for
bit, for every number of threads and every vector width.

Where the time goes on one thread: drawing the neighbours 3 s; some 450 looks at every pair of neighbours (9.5 million), 25 ms each and 40 ms with the pull; the averages (1,024 of them in 60 ms, as a Chebyshev sum of 185).

## Speed of `mris_inflate` (a first estimate: a busy machine, load 30 to 45, other jobs on every core)

`lh.smoothwm` of a recorded head, 123,004 vertices, the whole program, seconds:

| | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| larmorx, the fastest of 12 | 0.80 | 0.37 | 0.28 |
| side by side in turns (`inflate.py speed`, the median of 3, load 34 to 65): larmorx, recon-all's two calls | 1.15, 1.07 | 0.61, 0.92 | 0.77, 1.12 |
| the same: FreeSurfer | 21.0, 28.8 | 13.2, 14.5 | 17.3, 21.8 |
| FreeSurfer with fewer jobs beside it (the spec's estimate) | 6 | 3.8 | 3.4 |

Where larmorx's 0.80 s go on one thread: reading 0.02; the patches 0.07; the pass over the neighbours 0.29 (4.4 ms a step, 2.3 million places); the normals and the area
0.21 (3.1 ms a step); the averages 0.12 (0.36 ms each, 310 of them); the steps themselves 0.08; the mean along the normals, one sum in the file's order, 0.01; writing 0.01.
Peak memory: 77 MiB on one thread, 90 on eight (FreeSurfer 177 to 179), on a ring of 120,000 vertices (`tests/parity/test_memory_peak.py`).

**What the pass over the neighbours cost while it was written**, nanoseconds a neighbour, AVX-512 (`kernels/`, made-up data in the nearest memory, the best of 400):

| way | ns |
|---|---|
| each neighbour fetched four floats at a time and turned at once | 3.3 |
| all rows of a pack fetched first, then turned row by row | 2.5 |
| one long loop over all the places | 2.0 |
| all fetched, all turned in one long loop, then operations on rows of sixteen (**chosen**) | 1.2 |

The compiler makes the last one of the widest vectors on every platform (with vectors of 16 bytes 2.1, of 32 bytes 1.5); in the others it mixed single numbers in.
