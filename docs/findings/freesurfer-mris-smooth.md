# FreeSurfer's `mris_smooth`: findings of the replica (track D, relay 66)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mris_smooth/mris_smooth.cpp`, `utils/mrisurf_deform.cpp`, `utils/mrisurf_timeStep.cpp`;
`docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_smooth/` (queue item 3.4-15),
with `larmorx-freesurfer-deform`'s `terms` (`MRISmarkedSpringTerm`) and `timestep`
(`MRISmomentumTimeStep`) for its `-g` path. recon-all runs it four times per subject:
`mris_smooth -nw -seed 1234 ../surf/lh.orig.nofix ../surf/lh.smoothwm.nofix` and `mris_smooth -n 3
-nw -seed 1234 ../surf/lh.white.preaparc ../surf/lh.smoothwm`, and the same for `rh`.

## 1. How it runs

- `getAllInfo` (the command line for the surface's tag) comes before `handleVersionOption`, whose
  count is taken from `argc`. The options while the next argument starts with `-`, compared without
  case (`stricmp`) and not uppercased: `--help`/`--usage` (the help on standard output, status 1),
  `--version` (reached only by a spelling `handleVersionOption` does not take; `getVersion()` on
  standard error, status 1), `nbrs`, `normalize`, `nw`, `gt`, `seed`, `area` (sets a flag nothing
  reads); then the first letter: `M`, `G` (two values), `D`, `V` (`Gdiag_no`), `W` (`DIAG_WRITE` and
  the snapshot period), `?`/`H`/`U` (help, status 1), `R`, `B`, `C`, `N`, `P`, `A`; anything else
  `unknown option <arg>` on standard error, status 1 (`-` alone included).
- Fewer than two arguments left: the help, status 1. The output's folder (`FileNamePath`) only names
  the folder in the "writing smoothed ..." lines; the curvature and area files are
  `<hemi>.<name>` handed to `MRISwriteCurvature`/`MRISwriteArea`, which put them beside the input
  surface (`<hemi>` is `lh` for a left surface, `rh` for anything else: a surface whose name holds
  neither hemisphere writes `rh.curv`).
- The `-gt` path (`gaussian_thresh > 0`) writes the surface and ends (status 0) without the curvature
  files. Otherwise `gaussian_thresh` is set to 1.5 and never read again.
- The `-g` path: passes of `niterations` iterations; the averages halve after each pass until they
  equal 2, then six passes with the start's averages (FS-1137 for starts whose halving skips 2).
  `-w n` snapshots: `<out>%04d`, `<out>_K%04d`, `<out>_marked%04d` (`DIAG_WRITE` is always set by
  `-w`, so the curvature and marks are always written with the surface).
- `print_version` and `--help` end with status 1 (`--version` through `handleVersionOption` with
  nothing else ends with 0).
- Standard output is a buffer that FreeSurfer's own crashes lose (a missing value's `atoi(NULL)`,
  the checked copies' abort); a failed assertion of the library (`-nbrs` outside 1..3: line 4276 of
  `mrisurf_metricProperties.cpp`) flushes it first (`assertFailed`'s `fflush(stdout)`): the port keeps
  the output in that case and drops what was not written out (all but full 4,096-byte buffers) in the
  others.

## 2. Defects (register rows in track D's HANDOFF-r66.toml)

- **FS-1136** (class c): `MRIShistoThresholdGaussianCurvatureToMarked` computes a vertex's bin as
  `(int)((float)(|K| - min) / (float)bin_size)`; a vertex 2^31 bins or more above the smallest gets
  `INT_MIN` (x86-64's `cvttss2si`) and is never marked. Rule A: marked by default, noted;
  `reproduce` unmarked. Only on the `-g` path; not measured on the official program (it needs a
  curvature 2^31 histogram bins above the range's start: a needle-like vertex).
- **FS-1137** (class a, a loop without end): `-g <norm> <steps>` halves `gaussian_avgs` after each
  pass and starts the final passes only when it equals 2: a start of 3, 5, 6, 7, ..., 0, 1 or a
  negative count never ends (measured on the port only: the official program was not run on it).
  Rule A: a count below 2 is taken as the last stage (the passes with the start's averages); with
  `reproduce` an error (`ERROR_BADPARM`, status 252) where FreeSurfer loops forever (golden test
  `fs1137_steps_that_never_reach_two`).
- **FS-1138** (class a, crash): an option that takes a value given as the last argument (`-n`, `-g
  20`, ...): `atoi`/`atof` of the `NULL` after the arguments, a segmentation fault (status 139,
  standard output lost). Measured (`check.py` cases `missing`, `missing2`, `missing3`; golden case 9).
  larmorx: the option's name and the help, status 1; `reproduce` 139.
- **FS-1139** (class a, abort): `-c`/`-b` copy their value into a 1,024-byte static buffer with a
  checked `strcpy` (the official build is fortified): 1,024 bytes or more abort it (`*** buffer
  overflow detected ***: terminated`, status 134, standard output lost); the `-g` snapshots'
  `sprintf` into `fname[STRLEN]` likewise. Measured for `-c` and `-b` (`check.py` cases `longc`,
  `longb`). larmorx takes the name whole by default; `reproduce` the abort.
- FS-134 (existing): `FileNamePath(out_fname, path)` into `char path[STRLEN]`: the whole name in both
  modes, noted.
- The 1,021- to 1,023-byte names of `-c`/`-b` make `snprintf` cut `<hemi>.<name>` and print `main:
  Truncation on line 348` (358 for the area) on standard error: FreeSurfer's behaviour, kept
  (`check.py` case `trunc`).

## 3. Validation (relay 66)

- The 48 recorded steps (12 runs) replayed with the replay tool: 48 of 48 REPRODUCED with
  `reproduce` and 48 of 48 with the default (`oracles/logs/freesurfer-d66-smooth-validate3.log`, the
  final build).
- `validation/probes/fs-smooth/check.py`: 36 cases on fsaverage5's `lh.white` against the official
  program, the exit status, both streams and every file the same (`CHECK-PASS`); `-g 20 3` on the
  port only (FS-1137).
- Golden cases (`tests/mris_smooth_golden.rs`, 14 cases on a 218-vertex closed surface made with
  integer arithmetic): `reproduce` gives the official program's value (`efc5bbb6...`,
  `check.py --golden`).
- Memory (`tests/parity/test_memory_peak.py`, recon-all's two calls on ds000005): 207.7 and 208.5
  MiB against FreeSurfer's 184.0 and 184.1 (the allowance 210.4). The difference is the surface's
  structures (a vertex record of 496 bytes against 464, a vertex topology of 112 bytes against 48,
  24-byte list headers against 8-byte pointers); the relay made the metric properties' copy build its
  distance buffers' array only when a buffer is parked (3 MB less at the peak: 210.8 MiB before).

## 4. Speed (relay 66; `validation/probes/fs-speed/time_steps.py`, both sides alternating)

At the start of the relay the port took 1.36x, 1.42x and 1.43x FreeSurfer's time at 1, 4 and 8
threads (`oracles/logs/freesurfer-d66-smooth-time.log`: ds000005 and ds000228, the four steps
each, 3 rounds; tracks C and E running). The library's slow parts, measured with the stage bench
(`read_bench.cpp` and the example `fs_read_timing`, stage `sff`, ds000005's `lh.white`):

| FreeSurfer call | FreeSurfer | port before | port after | change |
|---|---|---|---|---|
| `MRIScomputeSecondFundamentalForm` | 0.43-0.50 s | 0.76 s | 0.45 s | the condition number and the inverse from one decomposition (FreeSurfer decomposes the same 3 x 3 matrix in each) |
| `MRISaverageCurvatures(10)` | 0.05-0.07 s | 0.26 s | 0.04-0.05 s | the averaging on columns (values, `tdx`, exclusions), no vertex record per neighbour per step, no copy of each neighbour list |
| `MRISaverageVertexPositions(10)` | 0.05-0.07 s | 0.23 s | 0.06 s | a rip-flag column, the lists read once per vertex, plain-first sums |

After them: 1.09x, 1.09x and 1.11x on ds000005 (`oracles/logs/freesurfer-d66-smooth-time2.log`);
the final numbers in section 5. What is left is
the surface read (`MRISread`, about 1.12-1.19x) and the metric properties: the surface's structures
(section 3) and the matrix library's allocations in the fundamental form.

## 5. Final timing (relay 66)

The final build, ds000005 and ds000228 classic, the four steps each, 3 rounds, both sides
alternating, beside tracks C and E (load 5 to 6 on 32 threads; `oracles/logs/
freesurfer-d66-smooth-time3.log`): FreeSurfer 12.2 / 11.2 / 10.8 s, the port 13.5 / 12.0 / 11.8 s at
1 / 4 / 8 threads (1.11x, 1.07x, 1.09x). Still slower: the next relay's first item (the surface
read, the metric properties, the fundamental form's matrix allocations).

## 6. FreeSurfer's speed reached (relay 67)

Three changes in the surface library, each keeping every output bit (the stage bench's digests, the 48 + 48
replays, both probes, the golden cases):

- **The second fundamental form** (`props6.rs`): FreeSurfer keeps the per-vertex fit's small matrices in stack
  buffers (`MatrixAlloc2` with a `MatrixBuffer`); the port allocated about twelve matrices per vertex, and
  `MatrixMultiply`'s sum over a row longer than 16 (a vertex's `vtotal` at 2 hops is about 18) built two vectors
  per element. Now `m_U` is kept as its three columns and `v_z` as a column (cleared at each vertex, as the fresh
  matrices are), `Uᵀ U` and `Uᵀ z` are summed from the columns with fs.core's `dot_float` (the sum
  `MatrixMultiply` makes of the transpose's row and the other column, so the same bits), and the 3 x 3 matrices of
  the condition number and the inverse are made once per call (each is wholly written before it is read; `mw`'s
  off-diagonal is never written). The neighbours' positions and rip flags are read from a column, the offsets in
  plain arithmetic first (SSE's rules again for a neighbour where a NaN arises). In larmorx-core's float SVD (VNL's
  `ssvdc`, track C's file) the cycle check of ITK-116 compared a new vector per pass: it now compares in place.
  Stage bench (ds000005's `lh.white`, 1 thread, load 15): 0.31 s against FreeSurfer's 0.50 s (relay 66: 0.45 s
  against 0.43).
- **The averaging of positions** (`metric.rs`, `MRISaverageVertexPositions` and `MRISsmoothSurface`): the rounds
  run on a compact copy made once in the first round's vertex order (each vertex's unripped 1-hop neighbours in
  list order, the positions interleaved, one cache line per neighbour): the same sums in the same order. 0.028 s
  against FreeSurfer's 0.13 s (relay 66: 1.2-1.3x FreeSurfer's).
- What is left slower than FreeSurfer: the surface read (1.1-1.2x) and the metric properties (1.3x), both from the
  surface's larger records (section 7).

**Timing** (`validation/probes/fs-speed/time_steps.py`, the eight recorded calls of ds000005 and ds000228, 3
rounds, both sides alternating in one memory box; beside them track A's 1-thread `mri_ca_register` timing, the
clean room's candidate runs and several `mri_ca_label` runs: load 18 to 22 on 32 threads; `oracles/logs/
freesurfer-d67-smooth-time.log`): the sums of the calls' medians, FreeSurfer 16.3 / 14.9 / 16.2 s, the port 12.9 /
11.6 / 13.1 s at 1 / 4 / 8 threads (0.79x, 0.78x, 0.81x). Every call is faster at 1 and 4 threads; at 8 threads one
call's median is 1.16x (its runs 1.79-2.29 s against 1.70-1.94 s, the load's spread: the same call took 1.41-2.54 s
in another).

## 7. Where the memory goes (relay 67)

The stage benches' `mem` stage (`read_bench.cpp` and fs.surf's example `fs_read_timing`, `<surface> 1 1 mem`:
mris_smooth's sequence on ds000005's `lh.orig.nofix`, 119,308 vertices, the surface read once, the resident and
anonymous memory after each step): the peak is reached inside the metric properties (their copy of the surface),
188.2 MB in FreeSurfer, 210.5 MB in the port (+22.3 MB; the program's peaks 207.2-208.2 MiB against 184.0-184.1,
the allowance 210.4). Of the difference, after the read +16.4 MB of the program's data: 11.45 MB are the record
sizes (fs.surf's vertex record 496 bytes against FreeSurfer's 464: the two distance lists' 24-byte headers against
8-byte pointers; the vertex topology 112 bytes against 48: four 24-byte list headers against 8-byte pointers), the
per-vertex lists themselves the same bytes as FreeSurfer's arrays (capacities exact: faces 2.9 MB, corners 0.7 MB,
neighbours 19.8 MB, distances 19.8 MB), about 5 MB not yet attributed; and the metric properties' copy at its peak
5 to 7 MB more than FreeSurfer's. A plan for smaller records (thin lists, the distance lists' headers) is with track
A, which owns the record's design; the next surface programs inherit the margin until then.

Relay 68 of track D made the records compact (`docs/findings/freesurfer-surfio.md` §45): the topology record 48
bytes and the vertex record 464, FreeSurfer's sizes; the `mem` stage's peak 210.4 MB before, 195.4 MB after
(FreeSurfer 188.5); the program's peaks 192.8-193.9 MiB (FreeSurfer 184.0-184.1); with the copy's triangle loop
writing in place (7b807a7b, the same section) 188.0 MB and 185.0-186.4 MiB. The program's time at 1, 4 and
8 threads on the eight recorded calls (`time_steps.py --base`, the builds before and after in the same rounds,
load about 16): FreeSurfer 17.37 / 16.91 / 16.08 s, before 14.10 / 13.17 / 13.21 s, after 13.44 / 12.73 /
12.33 s (0.77x / 0.75x / 0.77x FreeSurfer's).
