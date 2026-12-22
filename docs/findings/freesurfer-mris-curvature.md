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

`MRISPread`, `MRISfromParameterization` and `MRISnormalizeFromParameterization` (`utils/mrisp.cpp`) are not ported
yet; `mrisp_paint` (queue item 3.5-16) brings `MRISPread`. Until then the port stops with a message (status 1).

## 4. Speed (relay 1)

Recon-all's second call is dominated by `MRISsampleAtEachDistance` (fs.surf's `sampdist.rs`, track D's): the stage
example `crates-freesurfer/larmorx-freesurfer-cortex/examples/fs_curvature_stages.rs` gives 45 of 48 s there on
ds000005's `lh.inflated` at one thread (machine load about 110 from the other agents). A stack sampler (gdb; `perf`
is not allowed to this account) puts about two thirds of the samples in the random draws' angle test
(`vector3_angle` with its Matrix reads and the correctly rounded `acos`). Back to back on the same file and load:
FreeSurfer 42.0 s, the port 48.5 s (one thread). FreeSurfer does not thread this step. The proposal (a bit-exact
shortcut of the angle test) is in track D's NOTES; the file is track D's.

## 5. Validation (relay 1, 2026-12-22)

- Replays: the 72 recorded calls (18 runs, both hemispheres, both calls) REPRODUCED in `reproduce`.
- Golden: 35 cases identical to the official program with `reproduce` (`prog.py --golden --compare`); the default adds
  four cases (FS-1605, FS-1606, FS-1609, and the sampled distances without a seed, FS-04).
- Extra (Linux): a suffix through a file with `-diff` (FS-1607) and `-w`; `-H` names of 1,023 and 2,000 bytes
  (FS-1610).
