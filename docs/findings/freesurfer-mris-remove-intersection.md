# FreeSurfer's `mris_remove_intersection`: findings of the replica (track C, relay 69)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer 8.2.0's source,
`mris_fix_topology/mris_remove_intersection.cpp`, `utils/mrisurf_deform.cpp` and
`utils/mrisurf_metricProperties.cpp`; `docs/freesurfer/README.md`).

The replica: `crates-freesurfer/larmorx-freesurfer-topology/src/mris_remove_intersection/` (queue item 3.4-33:
`main.rs` the program, `notches.rs` `GetNotches`) on fs.surf's `props10.rs` (`mrisMarkIntersections`,
`MRISmarkEdge`), fs.deform's `intersect.rs` (`MRISremoveIntersections`, track D's relay 44) and the new
`hinges.rs` (`MRISremoveHighAngleHinges`, this relay). recon-all runs it twice per subject, after
`mris_fix_topology`: `mris_remove_intersection ../surf/lh.orig ../surf/lh.orig` (in place) and the same with
`rh.`.

## 1. How it runs

- `main`: `getAllInfo` (the command line kept for `MRISaddCommandLine`), `handleVersionOption` (its count taken
  from `argc`; only version options: `exit(0)`; it takes `-version` too, so `-version` never reaches
  `get_option`'s `V`), `Gdiag = DIAG_SHOW` (it replaces any earlier bit; `DiagInit` then ors the environment's
  `diag`/`DIAG` in), `then.reset()`, `ErrorInit`, `DiagInit`; the option loop while `*argv[1] == '-'`; `argc < 3`
  gives `usage_exit()` (the help, `exit(1)`). `MRISread` (none: `ErrorExit(ERROR_NOFILE, "%s: could not read
  surface file %s")`), `MRISaddCommandLine`, `mrisMarkIntersections(mris, FillHoles)` and a count of the
  **vertices** marked (`Found %d intersections`), `MRISremoveIntersections(mris, FillHoles)` (which marks again
  and prints **faces**), `writing corrected surface to %s`, `MRISwrite` (its answer ignored), then on standard
  error `intersection removal took %2.2f hours` with `(float)msec/(1000.0f*60.0f*60.0f)` (`msec` the timer's
  milliseconds as an `int`), `exit(0)`.
- `get_option(argc, argv)`: `option = argv[1] + 1`; `stricmp` against `-help`, `-usage` (`print_help`: the help
  and `exit(1)`), `-version` (`print_version`: `getVersion()` on standard error, `exit(1)`), `fill-holes`,
  `no-fill-holes`, `map`, `notches`, `remove-hah`; then `toupper(*option)`: `V` (`Gdiag_no = atoi(argv[2])`,
  `nargs = 1`), `?`/`H`/`U` (`print_usage`, `exit(1)`), else `unknown option %s` on standard error and `exit(1)`.
  The stand-alone branches read `argv[2...]` with the loop's current `argc` (the options before them already
  taken off), and end the program themselves.
- `-map`: `MRISread(argv[2])` (NULL: `exit(1)`); with `argc > 4` `sscanf(argv[4], "%lf")` into a `projdistmm`
  initialised to 0, `Projecting surface %g mm`, `v->x += projdistmm*v->nx` (a `double` expression stored to the
  `float`); `mrisMarkIntersections(surf, FillHoles)`, `Found %d intersections`, `MRIcopyMRIS(NULL, surf, 0,
  "marked")`, `exit(MRIwrite(mri, argv[3]))`.
- `-notches` (`2=insurf 3=projdist 4=k1thresh 5=label 6=nmin 7=nmax 8=stdthresh 9=pointset 10=ocn 11=pial`):
  `projdistmm`, `k1thresh`, `stdthresh` and `nmin` are uninitialised locals (`int nmin, nmax = -1;`), read by
  `sscanf`; `LabelRead(NULL, argv[5])` (NULL: `exit(1)`); `argc > 11` reads the pial surface; `GetNotches(...,
  argv[9], argv[10], csurf)`; the freeview lines print `argv[2]`, `argv[10]`, `argv[11]`, `argv[9]` with `%s`
  (glibc prints `(null)` for a NULL).
- `GetNotches` (a local `FillHoles = 1` shadows the global): `MRISsetNeighborhoodSizeAndDist(surf, 2)`,
  `MRIScomputeSecondFundamentalFormDiscrete(surf, 0)`, the positions saved (`TMP_VERTICES`), the projection,
  `mrisMarkIntersections(surf, 1)`, the positions restored, `MRISlabel2Mask(surf, lb, NULL)`, the unmarking by mask
  and `-v->k1 < k1thresh` (the `float` negated, compared as `double`), `sclustMapSurfClusters(surf, 0.5, -1, 1, 0,
  ...)` on `val`, the per-cluster `double` sums (normals; positions from `csurf->vertices[vtxno]` when a pial
  surface is given), the unit normal sum, the centroids into the summaries' `float` `cx, cy, cz`, the dot products'
  `sum2stddev` (members > 2, else the `calloc`'s 0) into the `float` `maxval`, `pval_clusterwise = 1.0/(dotstd +
  FLT_EPSILON)`, `SortSurfClusterSum`, the kept clusters' lines and points (`fsPointSet`, `vox2ras = "tkreg"`), `ps.save`
  (an `ofstream`: a failed open writes nothing, silently; the answer is always true), the `MRI_INT` cluster volume
  with `CTABalloc(k+1)` and `CTABunique(ct, k+1)` (random colours: `randomNumber`, seeded from `FREESURFER_SEED` or
  the clock), `MRIwrite` (answer ignored). `dotavg` is computed and never read.
- `-remove-hah` (`2=insurf 3=anglethresh 4=ndil 5=nsmooth 6=outsurf 7=outmask`): `AngleThresh`, `ndil`, `nsmooth`
  uninitialised and read by `sscanf`; `MRISmarkEdge(surf, NULL, 2, AngleThresh, 1)` (negative: `exit(1)`),
  `MRIcopyMRIS`, `MRIwrite(marked, argv[7])` (answer ignored), `MRISremoveHighAngleHinges(surf, AngleThresh, 1,
  ndil, nsmooth, NULL)` (`fflush(stdout)` at each step), `MRISwrite(surf, argv[6])` (non-zero: `exit(err)`), the
  freeview lines, `exit(0)`. Both stand-alone options fill holes whatever `-fill-holes` says (`-map` follows it).
- `MRISremoveHighAngleHinges`: the step number `n` printed as `%03d` is never incremented (always `000`); the
  message says `hing vertices`; `no_progress_max = 5` with `> 5` (six stalls in a row end it), `kmax = 100` with
  `k > 100`.
- Threads: no OpenMP of the program's own; the read's metric properties (the normals) run on OpenMP threads with
  one answer (fs.surf). The port's settings' threads reach only the read.

## 2. Defects (register rows in track C's HANDOFF, relay 69)

- **FS-1509** (class e): `MRISwrite`'s answer is ignored on the default path: an output that cannot be written
  (a missing folder) prints the writer's messages and ends with status 0. Rule A: by default status 1 (after the
  time line); `reproduce` 0. The same as `mris_extract_main_component`'s FS-1396; the STL writer's answer 1 on
  success is not a failure.
- **FS-1510** (class a, reads past `argv`): `get_option` dereferences `argv[k]` for the stand-alone options and `V`
  without checking `argc`. `argv[argc]` is NULL: `atoi(NULL)`, `MRISread(NULL)`, `sscanf(NULL, ...)`,
  `LabelRead(NULL, NULL)`, `MRIwrite(mri, NULL)` and `MRISwrite(surf, NULL)` crash (status 139, the buffered
  standard output lost); `argv[argc + 1]` onwards are the process's `envp` strings: `-notches` with seven values
  takes `envp[0]` as the cluster volume's name (and NULL as the point set's), `-remove-hah` with four values writes
  its mask to a file named by `envp[0]` before it crashes on `MRISwrite(surf, NULL)`. Rule B: by default a clear
  error before anything runs (status 1); `reproduce` the crash at FreeSurfer's first NULL use, a value past the end
  taken as NULL (noted: FreeSurfer's depends on the environment's order, which the port's `Environment` does not
  keep).
- **FS-1511** (class a, memory: never written): a `-notches` or `-remove-hah` number that `sscanf` cannot read
  leaves an uninitialised local (`projdistmm`, `k1thresh`, `nmin`, `stdthresh`; `AngleThresh`, `ndil`,
  `nsmooth`). Rule B: by default `option <opt>: <value> is not a number`, status 1; `reproduce` 0 (noted).
- **FS-1512** (class e): `-notches`' point set (an `ofstream`, silent) and cluster volume, `-remove-hah`'s mask: an
  output that cannot be written leaves status 0. Rule A: by default status 1 after the same lines; `reproduce` 0.
- **FS-1513** (class c): `-notches` with a label vertex `>= nvertices`: `MRISlabel2Mask` prints its error and
  returns NULL, and `GetNotches`' `labelmask && ...` then keeps every vertex (the label silently dropped).
  Rule B: by default a clear error (status 1); `reproduce` FreeSurfer's.
- **FS-1514** (class a, out of bounds): `-notches` with a pial surface of fewer vertices than the white: the
  centroids read `csurf->vertices[vtxno]` past its array. Rule B: by default a clear error (status 1);
  `reproduce` 0 for those coordinates (noted).
- **FS-1515** (class e): `-remove-hah` to an STL name: `MRISwrite` answers 1 when the STL writer succeeds, and
  `if(err) exit(err)` ends with status 1 before the freeview lines. Rule A: by default success (status 0, the
  lines); `reproduce` 1.
- Kept (rule C): `Found <n> intersections` counts vertices while the removal counts faces; the hinges' `000`; the
  stand-alone options' own hole filling; `-map`'s 0 for an unreadable projection; `--help` status 1; the `(null)`
  names of `-notches` without an `ocn` (glibc's behaviour, harmless).

## 3. Validation

- **Replays** (`python -m larmorx_validation freesurfer-replay run <run> <step> --command <wrapper>`, the port at one
  thread): the 36 recorded steps of the 18 recordings (six heads, classic and v8, the classic ones also at one
  thread), both modes: 72 of 72 REPRODUCED (the surfaces identical but for the creation stamp and the command-line
  records; ds004173's left hemisphere: 156 intersecting faces, 16 steps without progress, the best positions
  restored, 20.1 s recorded, 19.2 s replayed at one thread).
- **Golden** (`validation/probes/fs-remove-intersection/prog.py --golden`, the official program through the
  oracle-output cache, one thread, `FREESURFER_SEED=1234`): 38 cases on a 6 x 6 x 6 cube's surface, the cube with
  a dent through its bottom, two overlapping cubes, two labels: official `b127ca64...` == the port's `reproduce`
  (debug and release); `--compare` 38 of 38 the same case by case. The default `0b0be889...` adds the five
  default-only cases (FS-1510 past the end, FS-1511 twice, FS-1514, FS-1510 for `-remove-hah`).
- A first golden run named its inputs `*.tri`: `MRISread` takes `.tri` as an icosahedron file, and both the official
  program and the port failed the same assertion in the read's neighbourhood (`mris->dist_nsize == 0`) after
  FS-362's out-of-bounds count: the inputs are now named without an extension (`lh.cube`, ...).

## 4. Speed and memory

- **Speed** (`validation/probes/fs-speed/time_steps.py`, the recorded steps of ds000005, ds004173, ds000228
  (classic) and ds005454 (v8), both hemispheres, 3 rounds alternating at equal thread counts, medians summed; the
  default mode; 2026-12-20 08:01-08:13 beside the clean room's relay 34 and track D's relay 71, load 2.4 to 6.5):
  FreeSurfer 40.57 / 39.45 / 39.15 s, port 35.69 / 35.27 / 34.41 s at 1 / 4 / 8 threads, the port faster in every
  step at every count. The calls without intersections (about 2.6 s in FreeSurfer, 2.1 to 2.4 s in the port) are
  the surface read and write; ds004173's left hemisphere (19.1 to 19.8 s against 18.2 to 18.7 s) is 17 rounds of
  the face table, the intersection test and 100 soap-bubble passes, serial in both: the margin there is about 5 %.
- **Memory** (`tests/parity/test_memory_peak.py`, ds000005's and ds004173's left hemispheres, one thread): 160.8 to
  163.9 MiB against FreeSurfer's 301.5 and 307.8 MiB (both modes).
