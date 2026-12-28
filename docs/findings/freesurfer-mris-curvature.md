# FreeSurfer 8.2.0 `mris_curvature`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mris_curvature.md`).

The program is `mris_curvature/mris_curvature.cpp` (726 lines: `main`, `get_option`, `MRIScomputeNeighbors`); the
replica is `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_curvature/` on fs.surf's curvature functions.

## 1. The defects' mechanisms

- **FS-1604** (`MRIScomputeNeighbors`, 637-726): `int vlist[MAX_NBHD_SIZE]` (5,000) on the stack; when `nbrs` reaches
  5,000 the inner `for (m ...)` loop breaks, but the outer `for (n = 0; n < nbrs; n++)` goes on and the next
  qualifying neighbour is written at `vlist[5000]` and beyond (other locals of the frame). Both modes stop the list at
  5,000 (the defined part), noted.
- **FS-1605** (`main`, 108-110): `ErrorExit(ERROR_BADPARM, "%s: could not scan hemisphere from '%s'", Progname,
  fname)` names `fname`, the local `char fname[STRLEN]` never set at that point (measured: `'\x107'`, two bytes of the
  stack). Default: the input's name (rule A); `reproduce`: an empty name (memory contents never reproduced).
- **FS-1606** (`main`, 111-112): `strncpy(hemi, cp - 2, 2)` with the dot at `name[0]` or `name[1]` reads one or two
  bytes before `name` (another local). Used only with `-p` (`<path>/<hemi>.orig`); measured with `.patch`: the bytes
  were zeros, so FreeSurfer read `./.orig`. Both modes take the part before the dot (here empty: the same file).
- **FS-1607** (`main`): only the mean curvature's write is checked (`err = MRISwriteCurvature(...); if (err)
  exit(1)`); the `.K` writes and the other kinds' are not. Rule A, as FS-1396 and FS-1518.
- **FS-1608** (`get_option`): `atoi(argv[2])`, `atof(argv[2])`, `atol(argv[2])`, `strchr(argv[2], '#')`,
  `MRISread(argv[2])`, `sscanf(argv[3], ...)` on `argv[argc]` (`NULL`): signal 11 (measured: `-a`, `-distances 3`,
  `-curvs lh.ball`, status 139). The string options (`-suffix`, `-param`) only print `(null)` (glibc) and the option
  then consumes the last argument, so the program ends with the help: kept, no defect.
- **FS-1609** (`-curvs` branch): `int err, nbrhdsize; sscanf(argv[3], "%d", &nbrhdsize);` leaves `nbrhdsize` unset
  when the argument does not read.
- **FS-1610** (`-curvs` branch): `char tmpstr[2000]; sprintf(tmpstr, "%s.H.mgz", argv[4])` is `__sprintf_chk` in the
  official build (measured: a 2,000-byte name aborts, status 134; 1,023 bytes works). Names of 1,024 to 1,999 bytes
  reach the volume writer's own limits first (fs.io's FS-221, FS-249).

- **FS-2260** (`main`, `-stretch`): the answer of `MRISreadOriginalProperties` is not looked at; without the `smoothwm` surface the distances have been freed, and
  `MRISuseCurvatureStretch` reads `v->dist[n]` through `NULL`. Until 2026-12-27 the replica ended with a Rust panic there (status 101); now 139 with `reproduce`, 1 by default.
- **FS-2261** (`main`, `-distance`): `MRISreadCanonicalCoordinates` answers `Gerror`, which the surface reader leaves at 0 for a file that is not there: the error goes unseen, every canonical
  place is 0, and the metric properties move each vertex a little for want of a normal: the neighbours are drawn. The message and status 255 by default
  (`vpos::canonical_coordinates_from` tells the two apart). Both beside FreeSurfer's program: `validation/probes/fs-place-surface/defaults.py`.

## 2. Behaviour kept (rule C)

- `-nparam`'s branch sets `param_no` and `normalize_param` and writes a `'\0'` at the `#` of `argv[2]` but returns
  `nargs = 0`: the cut argument is taken next (as an option or the surface). `normalize_param` matters only with
  `-param`.
- `stricmp(option, "H")` and `"K"` come before the `switch (toupper(*option))`, so `-h` and `-k` run the `-curvs`
  branch, not the help.
- In `MRIScomputeNeighbors` the vertex itself is not marked, so it is reached through its neighbours (distance 0) and
  appended to its own list.
- The output names are `snprintf`'d into `fname[STRLEN]` with the truncation message (`std::cerr << __FUNCTION__ <<
  ": Truncation on line " << __LINE__`: lines 125, 197, 230, 246, 262, 281, 325, 342, 360, 377, 401).

## 3. `-param`

`MRISPread`, `MRISfromParameterization` and `MRISnormalizeFromParameterization` are fs.surf's `mrisp.rs` (with `mrisp_paint`,
queue item 3.5-16; `docs/findings/freesurfer-mrisp-paint.md`). `-param`'s file name goes whole to `MRISPread`: `ImageRead`
reads a `#<n>` as the first page wanted. **FS-1622**: its `NULL` answer is used.

## 4. Speed (relay 1)

Recon-all's second call is dominated by `MRISsampleAtEachDistance` (fs.surf's `sampdist.rs`): the stage example
`crates-freesurfer/larmorx-freesurfer-cortex/examples/fs_curvature_stages.rs` gave 45 of 48 s there on ds000005's
`lh.inflated` at one thread, FreeSurfer 42.0 s for the whole call (machine load about 110). A stack sampler (gdb; `perf` is not
allowed to this account) put about two thirds of the samples in the random draws' angle test: `Vector3Angle` with its Matrix
reads and the correctly rounded `acos`. The test only asks whether the angle is below the smallest one allowed; the arccosine
falls at least as fast as its argument rises, so a cosine more than 1e-5 above or below the smallest angle's cosine decides it
(`MinAngle`), and the arccosine is taken only in between. Same answers: two unit tests against
`Vector3Angle` (angles from the smallest one itself to 2e-5 away, the clamps at 1 and -1, short, infinite and NaN vectors),
1,008 random samplings against the official build (`validation/probes/fs-curvature/sampling.py`: 1,006 the same, 2 of a defect
whose cases are not compared), the 72 recorded steps in both modes, the golden cases of `mris_sphere`, `mris_inflate` and this
program. FreeSurfer does not thread this step. The timings: `docs/validation/freesurfer-mris-curvature.md`.

Relay 82 of track D (2026-12-24): `MRISsampleDistances` rewritten for ordinary surfaces (fs.surf's `sampfast.rs`; `freesurfer-surfio.md` §46):
the sampling of ds000005's `lh.inflated` 31.3 s before, 7.4 / 3.7 / 3.8 s after at 1 / 4 / 8 threads (load about 50); the recorded call replayed at 4 threads in
7.1 s against FreeSurfer's recorded 32.1.

**Memory** (relay 86 of track D, 2026-12-27): FreeSurfer's peak on that call is 323 MiB at any number of threads. The port's grew by about 4 MiB a thread, the walks waiting for the
draws and each walking thread's columns: 343 MiB at 1 thread, 355 at 4, 372 at 8, 458 at 32. The step now runs on 4 threads at most (the draws follow each other, so more never made it
faster: 5.8 s at 4, 6.1 at 8 and 32), half as many vertices wait, and the edges' lengths are computed where they are read: 339, 342, 346 and 345 MiB, the same files.
On `fsaverage6` (40,962 vertices, FreeSurfer 111 MiB): 120 to 124 where it was 122 to 221. `tests/parity/test_memory_peak.py` runs the call on every processor too.

## 5. Validation (relay 1, 2026-12-22)

- Replays: the 72 recorded calls (18 runs, both hemispheres, both calls) REPRODUCED in `reproduce`.
- Golden: 41 cases identical to the official program with `reproduce` (`prog.py --golden --compare`); the default adds
  four cases (FS-1605, FS-1606, FS-1609, and the sampled distances without a seed, FS-04).
- Extra (Linux): a suffix through a file with `-diff` (FS-1607) and `-w`; `-H` names of 1,023 and 2,000 bytes
  (FS-1610).
