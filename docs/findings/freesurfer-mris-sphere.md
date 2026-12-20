# FreeSurfer 8.2.0's `mris_sphere`: findings (track D, relay 72)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_sphere.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs

`mris_sphere/mris_sphere.cpp`'s `main`: `MRISread`, `MRISaddCommandLine`, `mrisDisturbVertices` (`-D`),
`MRISreadOriginalProperties(orig_name)` (without `-q`), the `-avgs` smoothing of the original positions,
`MRISrotate` + `MRISwrite("rot")`, `MRIStalairachTransform` + `MRISwrite("tal")`, `MRIStransform` (`-T`, not ported),
the left-right reversal (`MRISmatrixMultiply`, `MRISreverseFaceOrder`), `MRISscaleBrain` when the largest extent is
above 75 mm (`abs` is C++'s `float` overload: `<math.h>` in C++ brings `std::abs(float)`; `MAX` is
`include/macros.h`'s `a >= b ? a : b`), `-RA`'s radius; with `-I` or `-q` (not `-L`): `MRIScenter`,
`MRISsaveVertexPositions(CANONICAL_VERTICES)`, `MRISexpandSurface` (`-expand`, not ported), `MRIScenter`, the origin,
`MRISinflateToSphere` on a fresh `INTEGRATION_PARMS` (every field 0 but those set), `MRISscaleBrain(R / 200)`,
`MRISresetNeighborhoodSize(nbrs)`; `fs::debug()` (prints only with `DIAG_VERBOSE`), `MRISprojectOntoSphere(R)`,
`MRISsetNeighborhoodSize(nbrs)`, the eversion check (`MRIScountNegativeFaces > nint(.8 nfaces)` →
`MRISevertSurface`); `-q`: `MRISprintTessellationStats(stderr)`, `MRISquickSphere(parms, max_passes)`; else
`MRISunfold(parms, max_passes)`; `remove_negative`: `MRISremoveOverlapWithSmoothing` (1,000 steps); `MRISwrite`.

The port: the topology crate's `src/mris_sphere/main.rs`; fs.deform's new `areaterms.rs` (`mrisComputeAngleAreaTerms`,
`mrisComputeNonlinearAreaTerm`, `mrisComputeConvexityTerm`, `NonlinearAreaSSE`), `integrate.rs` (`MRISintegrate`,
`mrisIntegrationEpoch`, `MRISquickSphere`, `MRISunfold`, `mrisRemoveNegativeArea`, `mrisLogStatus`, `mrisComputeError`)
and `timestep.rs`'s `MRISremoveOverlapWithSmoothing` and `mrisSmoothingTimeStep`; `inflate.rs`'s
`MRISinflateToSphere` gained the convexity term (`mris_sphere`'s inflation weighs it with 1). `sse.rs`'s
`compute_sse` takes fs.surf's `SurfGlobals` for `NEG_AREA_K` (`MRISquickSphere` scales the process global by 4 per
epoch; the nonlinear area term and error read it).

## 2. Arithmetic worth knowing

- `mrisComputeNonlinearAreaTerm` works in double (`area_scale`, `area`, `ratio`, `scale`, `delta` are `double`),
  `mrisComputeAngleAreaTerms` in `float` (`area_scale`, `area`, `delta` are `float`); the `VECTOR`s are `float`
  matrices, so `V3_SCALAR_MUL(v, delta, w)` rounds each `float × double` product to `float`. `SCALE_NONLINEAR_AREA`
  is not defined: the ratio is the scaled area itself, not divided by the original area. `nlscale` is set to 1
  (the first value is dead).
- `NonlinearAreaSSE` clamps with `std::min(std::max(-MAX_NEG_RATIO, x), MAX_NEG_RATIO)`: a NaN area gives
  `-MAX_NEG_RATIO` (`std::max` returns its first argument when the comparison fails). Its `area_scale` is the
  `SseTerms_DistortedSurfaces` member (1 for a patch, else `orig_area / total_area` in `float`), not the gradient's
  (which is 1 unless the surface is a sphere).
- `DEGREES(x)` is `(360 x) / (2 M_PI)`, `RADIANS(d)` `(2 M_PI d) / 360` (`include/macros.h`), not `x 180 / M_PI`.
- `mrisRemoveNegativeArea` restores every weight it zeroes but `l_nlarea`: after it, the nonlinear area weight is 1
  when it was the removing weight, else 0. `MRISunfold` sets it to 1 before the final removal anyway.
- `MRISremoveOverlapWithSmoothing` ends with `parms->t += parms->start_t; parms->start_t = parms->t`: the step count
  is added to itself (it started at `start_t`); nothing after it reads the count in `mris_sphere`.
- `mrisLogIntegrationParms`' `static int first` is the process's: `mris_sphere` logs the inflation's parameters
  (with a diagnostic bit) before the unfolding's, so the port copies the inflation's "first done" into the
  unfolding's parameters.

## 3. Threads

FreeSurfer's loops that `mris_sphere` reaches on OpenMP: the metric properties' parts, `MRISaverageGradients`' passes,
the distance term and error (`assume_reproducible`); the nonlinear area error is a ROMP sum at the `fast` level (serial
at the default level, the same 128-range sum either way); the area terms, the convexity term (`experimental`) and the
smoothing step are serial. The recorded runs used 4 threads (`OMP_NUM_THREADS=4`, and `-threads 4` on the second
call); the port reproduces them at 1 thread (24 of 24 quick calls, both modes): FreeSurfer's own thread count does not
change its outputs here. The port computes the area and convexity terms' per-face (per-vertex) values on the run's
threads and adds them in FreeSurfer's order on one (`par::map_store`), and the nonlinear area error's ranges on the
threads.

## 4. Defects

- **FS-1531** (crash): an option whose value is missing reads `argv[argc]` (NULL) through `atof`/`atoi`/`sscanf`/`strcpy`
  and crashes; `-rusage`, `-T`, `-O` only store the pointer, so the argument count then ends at the help.
- **FS-1532** (class a): `-vnum a b` stores `atof(argv[2])` in the `int` fields `nbhd_size`, `max_nbrs` (`cvttsd2si`:
  out of range or NaN gives `INT_MIN`).
- **FS-1533** (crash): `strcpy(parms.base_name, argv[2])` into `char base_name[STRLEN]`; the official build's
  `__strcpy_chk` aborts at 1,024 bytes or more.
- **FS-1534** (crash): `mrisAdaptiveTimeStep` calls `MRIScomputeSSE` after `MRISmomentumTimeStep`, which freed the
  current distances (`MRISfreeDistsButNotOrig` before `MRISsetXYZ`); `mrisComputeDistanceError`'s
  `copeWithLogicProblem("FREESURFER_fix_mrisComputeDistanceError", ...)` does nothing without the variable and the
  loop reads `v->dist[n]` through NULL: `mris_sphere -adaptive` without `-q` (distance weight 1) always crashes at its
  first step (observed: status 139 after the parameters' log). `NonlinearDistanceSSE` would read them too.
- **FS-1535** (class c): `SseTerms_MRIS::NonlinearDistanceSSE()` (`utils/mrisurf_sseTerms.cpp` 363-366) returns
  `SseTerms_Template_for_SurfaceFromMRIS::TangentialSpringEnergy()`, so `mrisComputeNonlinearDistanceSSE` (the
  `ELT` wrapper) gives the tangential spring energy; the template's own `NonlinearDistanceSSE` (215-237) is unused.
  Rule A: the replica's default computes the template's error.
- Inert options: `-R` toggles `randomly_project`, which nothing reads; `-rusage` stores a name nothing writes; `-S`
  sets `parms.scale`, which `mrisIntegrationEpoch`'s sphere branch changes and only the parameters' long log prints; `-P` is not used by `MRISquickSphere`; `-notal` prints the same message as `-talairach`.

## 5. Not ported yet

`-T` (`MRIStransform` with an `LTA` and a volume), `-expand` (`MRISexpandSurface`), and the environment's
`FS_DISTURB_DISTANCES` (`MRISdisturbOriginalDistances`), `FS_SPHERE` / `FS_PLANE` (`MRISstoreAnalyticDistances`): each
ends with an error naming it. `-lm` (`mrisLineMinimizeSearch`), `-adaptive` (`mrisAdaptiveTimeStep`) and `-NLDIST`
(`mrisComputeNonlinearDistanceTerm`, `NonlinearDistanceSSE`) are ported (relay 72). In
`mrisComputeNonlinearDistanceTerm` (C++), `exp(-1 * ratio)` and `sqrt` of a `float` resolve to the `float` overloads
(`expf`, `sqrtf`); its scale has no sphere branch (unlike `mrisComputeDistanceTerm`'s).

## 6. FS-120 (rule D, for `mris_sphere`)

FS-120 (the default metric properties leave the faces' angles unwritten) waited for `mris_sphere`'s port. In
`mris_sphere` the angles are read only by the angle term (`l_angle`: 0 in both recorded calls; `MRISunfold` sets
`l_angle = ANGLE_AREA_SCALE × l_area` with `ANGLE_AREA_SCALE` 0.0, so only `-q -angle w` weighs it), by the SSE's angle
sum (`relevant_angle`, which `SSE_TERMS` never adds) and by `mrisComputeError` (the `-debug` status lines). So the
recorded calls and every default path give the same bits whatever FS-120's switch: no measurable effect here; the
measurement remains `mris_register`'s.
