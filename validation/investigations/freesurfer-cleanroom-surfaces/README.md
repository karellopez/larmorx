# The clean rooms of FreeSurfer's surface programs, compared with FreeSurfer 8.2.0

`larmorx-fs-surfaces` ([`crates/larmorx-fs-surfaces/`](../../../crates/larmorx-fs-surfaces/PROVENANCE.md)): `mris_inflate`, written from
[`specs/freesurfer-mris-inflate.md`](../../../specs/freesurfer-mris-inflate.md) and [`specs/mris_inflate.md`](../../../specs/mris_inflate.md) alone, and `mris_sphere`, from
[`specs/freesurfer-mris-sphere.md`](../../../specs/freesurfer-mris-sphere.md) and [`specs/mris_sphere.md`](../../../specs/mris_sphere.md) alone, and `mris_register`, from
[`specs/freesurfer-mris-register.md`](../../../specs/freesurfer-mris-register.md) and [`specs/mris_register.md`](../../../specs/mris_register.md) alone, each beside FreeSurfer's program as a black box.

- `candidate/`: a small program that runs any of the crate's programs with FreeSurfer's arguments (`fs-surfaces-candidate mris_inflate ...`), the defects' mode from
  `LARMORX_UPSTREAM_DEFECTS`, the threads from `OMP_NUM_THREADS`: for the open tool of the program's spec and for timings, without larmorx's Python package.
- `golden.py`: the golden cases of `crates/larmorx-fs-surfaces/tests/inflate.rs` beside FreeSurfer's program: 8 of 8 the same (every coordinate, face, depth and line).
  `golden.py --told`: the cases of `tests/inflate_told.rs` (`-v`, `-w`) beside a prebuilt program that makes the same calls of FreeSurfer's library: 6 of 6 the same.
  `golden.py --sphere`: the cases of `tests/sphere_literal.rs` beside FreeSurfer's `mris_sphere`: 16 of the 16 with `reproduce` the same: status, lines, every energy, every coordinate. `tests/sphere_told.rs` holds `-v`, `-w`, `-debug` and `-expand`: FreeSurfer's own program is never run with them (`sphere.py diagnostics`, below).
  `golden.py --register`: the same for `tests/register.rs` and `mris_register`: 32 of the 32 with `reproduce`.
  `golden.py --remesh`: the same for `tests/remesh.rs` and `mris_remesh`: 12 of the 12 with `reproduce`.
- `one_log.py`: both streams of a program in one pipe, FreeSurfer's order of lines beside larmorx's (`mris_register`).
- `same_spheres.py`: whether another build of the program gives the spheres of a judged trial, every coordinate and face.
- `sphere_energies.py`: two things FreeSurfer's `mris_sphere` does that no text said, found from the energies it prints (below).
- `kernels/`: the loops tried for the pass over the neighbours, side by side, on data made up (below); `pair_rows`: the same for the pass over a sphere's distances.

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
lines, 39 the same, 2 where FreeSurfer ends at a failed assertion. The snapshots of `-explode` (a surface, a patch, a curvature file) are written from the text alone.

## `mris_sphere` (2026-12-24): as near to FreeSurfer's as its own seeds are to each other

A program-level clean room: its spheres are judged as a whole, against FreeSurfer's own spread over seeds (the specification's §6.3, final before the first line was written). Trials of 36 spheres a call (six
heads, both hemispheres, three seeds each; `sphere.py trial`), averages over the surfaces:

| call | what | larmorx to FreeSurfer | the limit | FreeSurfer to itself |
|---|---|---|---|---|
| full (recon-all's) | the same vertex, mm along the sphere, after the best rotation: mean; 95th percentile | 1.293; 2.652 | 1.654; 3.427 | 1.334; 2.741 |
| | the distances' error less FreeSurfer's (points of a percent) | +0.058 | 0.101 | 0.066 |
| | the areas' error less FreeSurfer's | -0.006 | 0.016 | -0.006 |
| | folded faces less FreeSurfer's | -19.5 | 20.8 | 6.5 |
| quick (`-q -p 6 -a 128`) | the same vertex, mm: mean | 0.456 | 0.545 | 0.413 |
| | the folded faces' overlap (Dice) | 0.883 | 0.862 | 0.882 |

**The judged trial (2026-12-24): passed.** 72 of our spheres, each followed by FreeSurfer's own next programs (after the full call the registration to the average brain and the two parcellations, after the quick one the repair of the
surface's holes): every condition of the rule holds, those on the spheres alone (above) and those on what comes after them:

| call | what, averages over the surfaces | from larmorx's spheres to FreeSurfer's results | the limit | FreeSurfer to itself |
|---|---|---|---|---|
| full | the registered sphere, the same vertex, mm: mean; 95th percentile | 0.599; 1.610 | 0.780; 2.094 | 0.641; 1.707 |
| | the parcellation `aparc`: vertices with the same label; Dice | 98.30 %; 0.9771 | 98.00 %; 0.9733 | 98.25 %; 0.9767 |
| | the parcellation `aparc.a2009s`: vertices with the same label | 95.80 % | 95.26 % | 95.70 % |
| | the correlation with the atlas less FreeSurfer's: depth; curvature | -0.0010; -0.0013 | -0.0042; -0.0046 | 0.0049; 0.0027 |
| quick | the defects found (Dice) | 0.9510 | 0.9401 | 0.9515 |
| | the repaired surface, mm | 0.0084 | 0.0101 | 0.0085 |

No surface lies far off (the farthest 1.89 mm, limit 7.09; quick 0.81, limit 3.45). As the rule says, ds005454-sub-16's right hemisphere is left out of the averages after the registration, where FreeSurfer's own runs end in two places; our
registered spheres there lie within 1.2 to 2.0 mm of one of its runs (limit 5). The program judged is the one delivered: built again from the final code, it gives the trial's 72 spheres vertex for vertex
(`same_spheres.py`).

Its short command lines (`sphere.py cli`, 25): the same status, files and lines, but FS-01's byte 0 by default and what FreeSurfer writes before it crashes.

**The full call was judged twice.** The first trial (2026-12-24) passed; the numbers above are the second's (2026-12-25), after a change in the last stage, where the last folds are taken out. On two surfaces changed by hand the areas of our spheres were a tenth worse than FreeSurfer's (error 0.2821 against 0.2542 on ds005454-sub-16's right
hemisphere, 0.2509 against 0.2375 on ds002422-sub-02's left), though both were level before that stage. FreeSurfer fits the parabola of its line search in single precision there, which makes long steps follow short ones, and that spreads the squeezed faces faster; our stage does the same now (0.2653 and 0.2441, distances to FreeSurfer's spheres
1.65 and 1.09 mm, before 1.85 and 1.13, its own seeds 1.46 and 0.87). The parcels do not notice: on the second surface 97.9 % of the vertices have FreeSurfer's label of `aparc` before the change and 97.8 % after it (its own seeds 98.1 %), 95.7 and 95.5 % of `aparc.a2009s` (96.0 %); on the first one of FreeSurfer's four seeds
ends in another place than the three others (75 to 77 % of the labels agree; 96 to 98 % among the three), and all of ours end where the three do (94 to 97 %). The quick call has no such stage: its 36 spheres are the first trial's, vertex for vertex.

**What decided the distance** (`sphere_energies.py`; before, our full spheres lay 1.6 times as far from FreeSurfer's as its seeds do from each other, each of our own seeds near the others):

1. **The first and the last vertex of a ring are drawn half as often as the others** when the eight distant neighbours of a ring are chosen. In 60 runs on `fsaverage4` the first and the last of ring 4 were drawn 9 and 12
   times, the others 18.5 on average (rings 5 to 7: 12 and 7 of 15.1, 6 and 6 of 13.3, 8 and 2 of 11.5): a number between 0 and n - 1 is rounded, not cut.
2. **The energy of the distances is scaled by the sphere's area less its folded faces**, the pull by the whole sphere. On a surface with 19,699 mm² of folds the program prints 1.0928e7 for the start; computed with the folded area
   left out 1.0928e7, with the whole sphere 8.3064e6. It is what makes the line search refuse steps that fold faces.
3. The pull loses its part along each vertex's own normal, not along the sphere's radius: in folds the two differ.
4. One of ours: many averages computed as a polynomial of few must be nearly exact (1e-7), since the pulls at the end of a run are a few spikes; 2e-4 was too coarse.

A few faces stay folded (in all 117 on the 36 full spheres, at most 57 on one, where FreeSurfer's have 819, at most 281): a pocket of faces behind an edge that two faces share twice cannot be unfolded on a sphere; FreeSurfer leaves such pockets, and more, as well.

### Operation by operation: FreeSurfer's own sphere (2026-12-24)

The program has a second way (`crates/larmorx-fs-surfaces/src/mris_sphere/literal.rs`): the options specification word by word, on the library's exact measures. Every option that recon-all does not give takes it, every call with
`--upstream-defects reproduce` (since 2026-12-24), and any call with FreeSurfer's variable `FREESURFER_logSSE` set, which prints the energy of every surface tried (a full call of recon-all's looks at some 3,300). It gives **FreeSurfer's sphere bit for bit**:

| what | cases | the same |
|---|---|---|
| recon-all's full call on one hemisphere of each of the six recorded heads (79,909 to 172,151 vertices), against the file recon-all kept | 6 | 6: every coordinate |
| recon-all's quick call on one hemisphere of each | 6 | 6: every coordinate |
| the parity suite's chosen lines (every option with a value, every flag, folded, inside-out, ring-shaped and quadrangle surfaces, transforms, failures), most with every energy it prints | 223 | all, but where FreeSurfer crashes or the default corrects a defect |
| surfaces and options drawn by seed | 1,572 | 1,572 |

What the comparison of energies found that no text said, or said otherwise:

1. A draw of the distant neighbours that is taken counts as a try too: it can make the angle smaller for the next one. A neighbour that was taken out of the surface keeps the distance it had.
2. The surface is scaled to 75 mm, and after the inflation, around the middle of its box, not around 0: the last bits of every place.
3. `-d` moves x and y alone, never z.
4. The first removal of folds makes at most 30 steps or as many as `-n` says, whichever is less; the nonlinear area weight is put back after it unless it was the one that removed them.
5. The angles are never measured on the sphere: the term compares the original surface's angles with the **input** surface's, whose signs are turned at each projection where a face is folded.
6. When the parabola has no lowest point (`singular matrix in quadratic form`), standing still is not among the choices: the best of the three steps is taken even when it raises the energy.
7. The smoothing of the last folds counts its fifty steps without progress from the program's first step, so it widens at once when the first step does not help, unless the step's number is a multiple of ten: then the step is made shorter instead.
8. The list `>>> dump of head zeroes` goes to standard error, each line with its count.
9. With a nonlinear and a parallel area weight and no other, the nonlinear one takes the folds out.
10. Steps that adapt (`-adaptive`) are judged by an energy of the old areas with the new places' signs, and go on to the last step whether the energy falls or not. With springs, as with distances, the program crashes.

Its time (first estimates, one thread, a busy machine, load 45): the full call on ds005454-sub-16's right hemisphere 147 s; FreeSurfer's program took 522 to 1,027 s
on one thread in four runs of that call with other seeds, at other hours.

**Speed** (a first estimate: a busy machine, load 50): ds000005's right hemisphere, 123,000 vertices, the whole program, seconds:

| | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| larmorx, full call (since 2026-12-25 some 20 % more: 17 to 22) | 18.0 | 8.3 | 6.5 |
| larmorx, quick call | 4.4 | 3.2 | 2.8 |
| FreeSurfer, quick call (the specification's) | 91 | 56 | 47 |

FreeSurfer's full call took 286 to 1,713 s on one thread on the recorded heads (the specification's figures). Memory: 193 to 218 MiB for the full call, 76 to 89 for the quick one (FreeSurfer 190 to 250 MB). The same sphere, bit for
bit, for every number of threads and every vector width.

Where the time goes on one thread: drawing the neighbours 3 s; some 450 looks at every pair of neighbours (9.5 million), 25 ms each and 40 ms with the pull; the averages (1,024 of them in 60 ms, as a Chebyshev sum of 185).

**Less work on several threads (2026-12-28), every sphere the same, bit for bit** (mris_sphere's two calls and mris_register's on two heads, on 1, 2 or 3, and 8 threads: `same`). The program before and after strictly in turns, five rounds, the median, a busy machine
(load 27 to 29); a hemisphere of 79,909 vertices for `mris_sphere`, one of 119,164 for `mris_register`:

| | wall, before | wall, now | processor time, before | processor time, now |
|---|---|---|---|---|
| `mris_sphere`, 1 thread | 14.7 s | 14.8 s | 14.6 s | 14.6 s |
| `mris_sphere`, 4 threads | 5.8 s | 4.8 s | 17.2 s | 13.8 s |
| `mris_sphere`, 8 threads | 2.9 s | 2.6 s | 17.3 s | 15.1 s |
| `mris_register`, 1 thread | 7.6 s | 8.2 s | 7.5 s | 7.9 s |
| `mris_register`, 4 threads | 3.2 s | 3.4 s | 9.9 s | 7.7 s |
| `mris_register`, 8 threads | 1.8 s | 1.5 s | 9.9 s | 8.1 s |

On one thread no gain is shown (another pair of runs gave 13.9 and 10.1 s for `mris_sphere`: the machine's other jobs decide more than the change does); a quiet machine has to say. What was changed:

- *The look at every pair of neighbours*: all rows of sixteen vertices used to be fetched before the first was worked on, more than the nearest cache holds; now six at a time. And the compiler had split the loop's vectors for the greatest square of a distance; as a whole number, which
  stands in the same order, it stays in one. Alone, on made-up data (`kernels/`, `pair_rows`), the two together bring up to a seventh.
- *The averages on several threads*: `docs/findings/fs-surf-clean-room.md`, "Many averages on several threads"; a few averages go pass after pass over the blocks, in memory used before (one average on eight threads 0.42 to 0.10 ms).
- *Drawing the neighbours*: a vertex's edges are gone through once, not twice.

## `mris_register` (2026-12-25)

recon-all's call (`mris_register -curv -threads n ?h.sphere <atlas> ?h.sphere.reg`), a program-level clean room: its registered spheres are judged as a whole against FreeSurfer's own spread when the last bits of the input sphere change
([`specs/freesurfer-mris-register.md`](../../../specs/freesurfer-mris-register.md) §6.3, final before the first line was written; the condition on one surface worded anew on 2026-12-25 from FreeSurfer's runs alone, by the specification's author, who had not seen ours). A trial is 84 of our runs: six heads, both hemispheres, seven spheres each with a last bit changed that no trial had run on before (`e21` to `e27`); each is
followed by FreeSurfer's own next programs (the two parcellations, the Jacobian) and compared with FreeSurfer's run on the same input (`register.py`). Averages over eleven of the twelve surfaces (the twelfth below):

| what, averages over the surfaces | larmorx to FreeSurfer | the limit | FreeSurfer to itself |
|---|---|---|---|
| the same vertex, mm along the sphere: mean; 95th percentile | 0.260; 0.608 | 0.369; 0.878 | 0.294; 0.688 |
| the parcellation `aparc`: vertices with the same label; Dice | 98.97 %; 0.9858 | 98.73 %; 0.9825 | 98.88 %; 0.9846 |
| the parcellation `aparc.a2009s`: vertices with the same label | 97.19 % | 96.66 % | 96.99 % |
| the Jacobian, mean size of the difference of its logarithm (base 2) | 0.0279 | 0.0356 | 0.0300 |
| the correlation with the atlas less FreeSurfer's: depth; curvature | -0.0003; 0.0003 | -0.0017; -0.0017 | 0.0001; -0.0017 |
| folded faces less FreeSurfer's | -12.8 | 0.6 | -0.0 |
| the distances' error less FreeSurfer's (points of a percent) | -0.013 | 0.053 | 0.009 |
| the areas' error less FreeSurfer's | -0.0003 | 0.0021 | 0.0002 |

**Every condition holds** (the third trial, v2, 2026-12-25; the program and its check sum were fixed before the first run, and the verdict was read once): the same faces in the same order, every vertex at 100 mm, the files' other contents and the kinds of lines as FreeSurfer's, no surface far off (the farthest average 0.62 mm, limit 2.89), and the twelfth surface below.

**Two trials before it failed, both in one condition, by the rule's first version** (r1 and r2, 2026-12-25, on the recorded spheres and six others). The first one's runs led to the mistake told below. In both, two of the seven spheres on the twelfth surface fitted the atlas's depth less well than the worst of FreeSurfer's eleven runs there (0.612 and 0.610 for 0.6136 in the second), a condition that FreeSurfer's own runs
fail in a third of the cases: the specification's author replaced it by an average with a margin (version 2). Those two verdicts stay as they are. The program is the second trial's: on its inputs the new one gives the same 84 spheres, coordinate for coordinate.

**ds005454-sub-16's right hemisphere** is judged by itself, as the rule says: FreeSurfer's runs there end in one of two places 18 to 20 mm apart, by the sphere they start from. All seven of ours end in the place where FreeSurfer's runs from the same spheres end, 0.18 to 0.58 mm from one of them (limit 5). Their correlation with the atlas's depth is
0.619 on average, where the rule asks for 0.6137 (FreeSurfer's twelve runs: 0.626 on average, 0.614 to 0.642).

**What decided the distance:** the features. The last one is the curvature of the smoothed white surface, divided by its deviation over the hemisphere, and a few dozen vertices whose neighbours stand nearly on one line decide that deviation: FreeSurfer's fit in single precision gives them thousands per mm. Our quick curvature worked in double
precision and gave them something reasonable, so ds005454-sub-16's left hemisphere had a deviation of 8.22 where FreeSurfer has 13.84, and its last movement pulled harder. These vertices (13 to 90 of 100 to 170 thousand) go to FreeSurfer's own fit now; the others agree to 3e-5 per mm.

**How it is made** (`crates/larmorx-fs-surfaces/src/mris_register/engine.rs`):

- The first rotation is looked for from every low point of a grid of 7.5 degrees, on an eighth of the vertices, and the best place is taken with all of them. FreeSurfer goes from the coarse grid's best alone. On the twelve recorded hemispheres both find the same angles.
- The movements run on the engine of `mris_sphere` (`larmorx_fs_surf::globe`: sixteen vertices side by side, the averages as a polynomial of a few, energy and pull in one pass), with one ring of neighbours, the areas, the springs, and a term of its own for the maps: sixteen places read from a map at once, an arctangent as a polynomial.
- The blur of a map runs over its columns and rows with the weights of each column made once.

### Operation by operation: FreeSurfer's own registered sphere

Every other option, and every call with `--upstream-defects reproduce` or `FREESURFER_logSSE` in the environment, takes `literal.rs`: the options specification word by word. It gives **FreeSurfer's sphere bit for bit**: the recorded calls (one hemisphere of each of the seven recorded subjects), 157 chosen lines and 156 drawn by seed, every energy it prints among them (30,000 lines a call on 642 vertices).
Options: all of them. `-annot` leaves out the medial wall with every face that touches it; `-L` holds a label where a classifier's places know its region (`held.rs`: its error turns with the search for the first rotation, but not with the older search that several fields take). The older search for one
field is there too, asked for by FreeSurfer's variable `FREESURFER_MRISrigidBodyAlignGlobal_useOld` (its largest angle is a float: whether a row's last angle is looked at hangs on its last bit). `-w` is written from the text alone and compared with nothing. `-multi_scale` above 1 and `-vnum` above 3 draw far neighbours with a seed from the clock, and FreeSurfer writes over its own memory there (FS-1760): what comes before the draw agrees.

**Several fields at once** (`-addframe`, `-overlay`, `-distance`, `-init`; `fields.rs`): FreeSurfer's sphere bit for bit on 40 forms, with ripped vertices, two fields at one place, a template of one subject and every kind of overlay file. FreeSurfer's program ends with an error there unless `-dist 0` is given (FS-1763): by default larmorx keeps the original surface's distances.
What no text said was found by letting three vertices move and one field weigh a million times more, so that the energy shows single roundings: the squares under the root of a sample's angle are floats, their difference a double.

**The vertices a label leaves out** (`-keep-label`). When the last folds are taken out, a vertex that was left out and was once a corner of a folded face keeps its mark to the end, and once the marks are widened by a ring its neighbours are
smoothed at every step after that (`specs/freesurfer-surfio.md` §99.2: ripped vertices keep their marks). Found on a recorded head with dents beside its medial wall (102 of 172,151 vertices up to 1.5 mm off; 0 now, and 0 of 170 seeded spheres with a label).

**One log for both streams.** `one_log.py` runs FreeSurfer's program and the candidate with both streams in one pipe and compares the order of the lines: 33 forms of call, every one in FreeSurfer's order. FreeSurfer flushes standard output after the
settings, before a file's format is looked for by its content, before the warning about a sphere off its centre, and after the registration.

### Speed and memory (first estimates: a busy machine, load 45)

| | one thread | FreeSurfer, one thread |
|---|---|---|
| recon-all's call, the twelve recorded hemispheres | 7 to 46 s in the 84 runs of the trial, half of them within 14 s | 234 to 1,044 s |
| operation by operation | 147 to 207 s | |

77 to 153 MiB; operation by operation 167 where FreeSurfer's program needs 150 (the smallest hemisphere, the depth alone); the same sphere for every number of threads and every vector width.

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

## `mris_anatomical_stats`: the cortex region by region

recon-all runs it twelve times a head. The program reads, adds up and writes; what takes time in FreeSurfer is what it measures of every surface it reads (distances to three rings of neighbours, which
nobody asks for here) and the curvatures. larmorx looks for the two rings the curvatures need, measures faces and vertices once, and fits the curvatures on all threads (`mris_curvature`'s fits).
A hemisphere of 119,000 vertices, whole program, first estimates on a busy machine: 0.38, 0.21 and 0.17 s on one, four and eight threads (FreeSurfer 3.2, 2.6 and 1.8 s); with each vertex's own volume 0.42 s
(FreeSurfer 4.2 s). Memory 61 MiB (167; 398).

**Compared** (the suite `freesurfer-anatomical-stats`): every option and failure on small made subjects, seeded subjects with seeded options, and recon-all's calls on the recorded heads: with
`reproduce` every line and file is FreeSurfer's but the times. What the runs showed beside the text:

- The area of the cortex a label names (`-cortex`) is added up in single precision around each vertex first (a third of each face), then over the vertices: one digit of the sixth place depends on it (40 of 40 made
  subjects; the vertex's own area instead: 39, every third added to the total at once: 29).
- "An average subject" is a surface with `<name>.avg.area.mgh` beside it.
- The table's file is made before the brain's volumes are looked for: when those end the program, its first twenty lines stand there.
- With `-log` and several regions FreeSurfer aborts, crashes or goes on, as its memory falls; larmorx writes a line for each region.

A subject without `stats/brainvol.stats` gets it (`larmorx_fs_surf::brain`): the volumes inside the four surfaces and one pass over the segmentation, the ribbon and the mask, counted as whole numbers.

## `mris_remesh`: a surface's triangles made even

**The four lines about the triangles at the end** (2026-12-28) are FreeSurfer's in the x87's numbers, imitated one operation after the other: 0.46 to 0.68 s for a head on one thread, a sixth of the program (busy machine). `larmorx_fs_surf::summary` works them out in
doubles with a bound on the error of every number, only the angles of nearly 0 or 180 degrees in extended numbers, and gives them when both ends of every bound are printed alike: 0.05 to 0.09 s, 0.016 on eight threads. On three heads the same text; on 522 surfaces made for it (cubes, their
corners moved by nothing to a whole edge) 346 times the same, 176 times in doubt (many equal areas: the spread is then all rounding) and left to the long way, never another text.

recon-all runs it once a hemisphere, some 20 to 35 s each in FreeSurfer. What comes out hangs on the order of everything: edges are numbered as the triangles name them, equal lengths go by those numbers, and a point that was moved is what
the next one sees. So the steps are FreeSurfer's, one after the other, and the surface is FreeSurfer's to the last bit, by default too. What makes it fast:

- the tables are made again only when something changed, and then by numbering the edges anew in one sweep: while edges are split and contracted each triangle keeps knowing its own (looking for every pair of points again is needed at the start alone);
- the queues hold the edges past the limit alone, sorted once, not all of them in a heap (`queue.rs`; its test compares the two orders, equal lengths and edges that come again among them);
- the lists of triangles and neighbours stand in one block of memory, used again and again;
- lengths, normals and qualities are measured on threads; splitting, contracting and moving are not (each looks at what the one before left).

A hemisphere of 79,909 vertices, whole program, first estimates on a busy machine (load 30): 2.3 s on one thread, 1.6 s on eight; FreeSurfer 23.0 s. Two thirds are the 160,000 contractions, some 5 µs each, most of it waiting for memory. 102 MiB.

**Compared** (the suite `freesurfer-remesh`): recon-all's call on every recorded head (54 hemispheres: every coordinate and face), every option and failure on cubes in quarter steps, and seeded rough cubes. What the runs showed beside the text:

- With a count of vertices the quality told at the end is that of the last tables, before the points moved for the last time.
- On an open surface FreeSurfer always crashes at the lines about the triangles (FS-535), and what it had not flushed is lost: `Remeshed surface quality stats` is not seen.
- A point whose triangles' normals cancel out gets no place, its neighbours after it, and the program crashes on the surface it made (FS-2341, new: one seeded cube of 150). By default the point stays where it is.
- Two faces nearly in one plane can count as cutting each other though they lie apart (0.09 mm; one random case of 1,450, on a cube's flat side): the test takes a corner within 1e-6 of the other's plane for one on it. `larmorx_fs_surf::crossing` now looks at a face that lies flat
  with a neighbour as FreeSurfer does, with every face of its voxels; two such faces without a flat neighbour would still be missed. No recorded head has any.
