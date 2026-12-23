# The clean rooms of FreeSurfer's surface programs, compared with FreeSurfer 8.2.0

`larmorx-fs-surfaces` ([`crates/larmorx-fs-surfaces/`](../../../crates/larmorx-fs-surfaces/PROVENANCE.md)): `mris_inflate`, written from
[`specs/freesurfer-mris-inflate.md`](../../../specs/freesurfer-mris-inflate.md) and [`specs/mris_inflate.md`](../../../specs/mris_inflate.md) alone, beside FreeSurfer's
program as a black box.

- `candidate/`: a small program that runs any of the crate's programs with FreeSurfer's arguments (`fs-surfaces-candidate mris_inflate ...`), the defects' mode from
  `LARMORX_UPSTREAM_DEFECTS`, the threads from `OMP_NUM_THREADS`: for the open tool of the program's spec and for timings, without larmorx's Python package.
- `golden.py`: the golden cases of `crates/larmorx-fs-surfaces/tests/inflate.rs` beside FreeSurfer's program: 8 of 8 the same (every coordinate, face, depth and line).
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

## Speed (a first estimate: a busy machine, load 30 to 45, other jobs on every core)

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
