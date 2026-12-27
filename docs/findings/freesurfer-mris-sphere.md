# FreeSurfer 8.2.0's `mris_sphere`: findings (track D, relays 72 and 73)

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
- **FS-2197** (class c; found by the clean room, energy by energy): the same second `MRIScomputeSSE` comes before `MRIScomputeMetricProperties`, so the
  faces' areas are those of before the step: the energy differs from the first by thousandths or not at all, and the test that keeps, shortens or
  takes back a step decides by chance. Rule A (2026-12-27): by default the metric properties are computed first, in `mris_sphere` and `mris_register`
  alike. With `-q -adaptive -a 64` on a child's left hemisphere (ds000228, 4 threads; `validation/probes/fs-sphere/adaptive.py`): `reproduce` gives FreeSurfer's sphere, every coordinate; the
  default's differs at 115,654 vertices, with 1,088 folded faces where FreeSurfer's has 1,052 (no step is taken back in either): a step is judged by
  what it did, which is not a better sphere by itself. No script of FreeSurfer 8.2.0 gives the option.
- **FS-1535** (class c): `SseTerms_MRIS::NonlinearDistanceSSE()` (`utils/mrisurf_sseTerms.cpp` 363-366) returns
  `SseTerms_Template_for_SurfaceFromMRIS::TangentialSpringEnergy()`, so `mrisComputeNonlinearDistanceSSE` (the
  `ELT` wrapper) gives the tangential spring energy; the template's own `NonlinearDistanceSSE` (215-237) is unused.
  Rule A: the replica's default computes the template's error.
- Inert options: `-R` toggles `randomly_project`, which nothing reads; `-rusage` stores a name nothing writes; `-S`
  sets `parms.scale`, which `mrisIntegrationEpoch`'s sphere branch changes and only the parameters' long log prints; `-P` is not used by `MRISquickSphere`; `-notal` prints the same message as `-talairach`.

## 5. Not ported yet

(Relay 73: `-T` and `-expand` ported, §7 and §8.) The environment's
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

## 7. `-T` and FS-1537 (relay 73)

`main` reads the transform with `LTAread(xform_fname)` and the volume with `MRIread(vol_fname)`; each failure ends with
`ErrorExit(ERROR_NOFILE, "%s: could not load %s", <name>)`: two `%s`, one argument, so the second reads the next
variadic register. Every observed run printed `(null)` (status 255: `ERROR_NOFILE`'s `exit`), the LTA reader's and
`mghRead`'s own messages before it (relay73's exploration, the probe cases `xform_nolta`, `xform_novol`). FS-1537: the
port prints `mris_sphere: could not load <name>` by default, the observed text in `reproduce`. Then
`transform.type = lta->type`, `MRIStransform(mris, mri, &transform, mri)` (fs.gca's `surftransform::mris_transform` with
`Volumes::Same`, track A's relay 45) and `MRISwrite(mris, "xfm")`. A voxel-to-voxel transform (ds000005's `cc_up.lta`)
and a RAS-to-RAS one (`talairach.xfm.lta`) with fsaverage's `orig.mgz` give the official outputs bit for bit.

## 8. `-expand` and FS-1536 (relay 73)

`mris_sphere` calls `MRISexpandSurface(mris, target_radius/2, &inflation_parms, 0, 1)` (`utils/mrisurf_timeStep.cpp`
2056-2402) after `MRISsaveVertexPositions(CANONICAL_VERTICES)`, then `l_expand = parms.l_expand = 0` (the inflation's
`l_expand` stays), `MRIScenter`, `MRISinflateToSphere`, and because `inflation_parms.l_expand > 0` a second
`MRISinflateToSphere` with `l_expand` 0 and `niterations += inflate_iterations * .1`. In the expansion:
`inflation_parms` is a fresh `INTEGRATION_PARMS` (its constructor sets `l_location` 0, `min_averages` 0) with
`n_averages = inflate_avgs` (0 unless `-iavgs`). So `nrounds = log2(0) - log2(1) + 2` is minus infinity, converted to
`int` (x86-64: `0x80000000`); `niter = nint(2 * fabs(distance) / (l_location * nrounds * nsurfaces * dt * MAX_EXP_MM))`
divides by ±0 (`fabs` of a `float` is the `float` overload; the first three factors multiply in `float`), and `nint`
of ±infinity or NaN is −2147483648. The averages loop runs once (`avgs` 0): `l_spring = l_spring_orig *
sqrt((float)0 / (float)0)` is NaN (sign bit set: `-nan` printed, observed with `stdbuf -o0`), the step loop `for (n =
start_t; n < start_t + niter; n++)` runs no step, `start_t += niter` makes it −2147483648. The inflation then adds
`mrisComputeSpringTerm(mris, NaN)` (`FZERO(NaN)` is false) to every gradient; the momentum step moves the vertices to NaN
and the next `MRIScomputeMetricProperties` crashes in `fastApproxAtan2f` (its table index from a NaN is
−2147483648, a read 8 GiB before the table: SIGSEGV; gdb on the symbolled build: `fastApproxAtan2f` ←
`MRISMP_computeTriangleProperties._omp_fn.24` ← `MRIScomputeMetricProperties` ← `MRISinflateToSphere`). With `-iavgs N`
(N ≥ 1) the factor is `sqrt(0/N) = 0` (no NaN), but the first round leaves `start_t` −2147483648 and the next round's
loop runs from there to `start_t + niter` (wrapped to 0): 2^31 steps, observed running for 10 minutes before it was
stopped. Rule A (FS-1536): the port takes `niter` 0 when the quotient is not finite and a factor 1 for `sqrt(0/0)`;
`reproduce` keeps FreeSurfer's numbers, returns status 139 just before the inflation's first metric properties when the
spring weight is NaN (no output lies between), and stops with an error where the 2^31-step round would begin. Its
other paths (the integration steps, thickness, several surfaces, the diagnostic files, the vertex smoothing) are not
reachable from `mris_sphere` and end with `... is not ported yet`.

## 9. Speed (relay 73)

Profiles (gdb sampling of the port and of FreeSurfer's program built with symbols from the tag,
`validation/probes/fs-speed/build_symbols.sh mris_sphere/mris_sphere.cpp`) of the quick call at one thread: the port
lost in the projection's orientation (`mrisOrientEllipsoid`'s face loop, about twice FreeSurfer's samples: its
corners read from the 464-byte vertex records), the gradients' averaging (three times: FreeSurfer lays its data out as
`datas`/`controls`/`neighbors` and, above 150 passes, sorts each block of 2^14 vertices by neighbour count:
`MRISaverageGradients_index_le`), the normalized spring and convexity terms (each vertex's 1-hop list one allocation
of its own) and the distance error (lists looked up per neighbour); it won in the metric properties (FreeSurfer's
`MRISMP_load`/`unload` and `makeDist2` reallocations: 3.35 million page faults, 7 s of system time against the port's
50 thousand and 0.1 s). FreeSurfer's two orientation loops are OpenMP (`shown_reproducible`), its averaging passes too
(`assume_reproducible`, 16 chunks at most). Changes, every bit kept (replays, probe, goldens; the averaging stage's
digests equal FreeSurfer's at 1, 2, 3 and 8 threads, `read_bench avg` against `fs_read_timing ... avg`): the metric
properties' copy kept through the unfolding and the overlap removal; the orientation from the projection's position
column, on threads; the averaging in FreeSurfer's layout with the order of its optimisation, one NaN test per vertex,
on threads that live for all the passes and meet at a spinning barrier (a thread start per pass cost 0.1 s per 1,024
passes at 8 threads); the 1-hop lists in one array while the inflation or the integration changes none; one set of
position columns per inflation step for the convexity and normalized spring terms; the convexity term and the
distance error in plain arithmetic with the NaN recompute; the surface library's loops on a kept pool of threads (a
read started some 600 threads). The averaging of 1,024 passes on ds000005's `lh.smoothwm.nofix`: FreeSurfer 0.54 /
0.17 / 0.125 s, the port 2.16 / 0.22 / 0.37 s before, 0.58-0.63 / 0.22-0.25 / 0.13 s after (1 / 4 / 8 threads).

The second call (`-threads 4 -seed 1234 ../surf/lh.inflated ../surf/lh.sphere`) on ds000005 spends about 60 % of its
time at one thread in `MRISremoveOverlapWithSmoothing` (two `MRIScomputeMetricProperties` per step, through
`mrisSmoothingTimeStep` and the loop, at 3 hops on the sphere: `XYZApproxAngle_knownLength` per distance). There the
port's distances took 818 samples against FreeSurfer's 639 (gdb, 0.25 s); the sphere distance and the mean
inter-vertex distance's sums in plain arithmetic (SSE's NaN rules only for a NaN result: the same bits) made the call
8 % faster (relay 73's second change).

## 10. The open edges: `-vnum` of 200 rings or more, long output names (relay 74)

Probed on the official build (relay 74's exploration on fsaverage4's `lh.inflated`, then the probe's cases `vnum250`,
`vnum458`, `vnum2110`, `vnum_dist2117`, `vnum_dist2118`, `vnum_full100`, `vnum_full2112`, `outbase1100`,
`outname1100`: all SAME with the port's `reproduce`).

- **FS-1538.** `MRISquickSphere` and `MRISunfold` (`utils/mrisurf_integrate.cpp` 2598-2613, 2285-2310) fill `int
  nbrs[MAX_NBHD_SIZE]` (200) with `max_nbrs` for every ring from `nsize + 1` to `nbhd_size`, with no bound. In
  `MRISquickSphere`'s frame the array is followed by the `DIAG_WRITE` block's `char fname[STRLEN]` (1,024 bytes) and 8
  bytes, then the stack protector's canary: index 458 is the first that reaches it (200 × 4 + 1,024 + 8 = 1,832 bytes),
  so from 458 rings the function runs to its end and `__stack_chk_fail` aborts on return (`*** stack smashing detected
  ***: terminated`, status 134; the bisection: 457 runs, 458 aborts). Rings 200 to 457 write into `fname` (rewritten by
  the `snprintf` before any use) and padding: the sphere's coordinates equal 199 rings' bit for bit (200 and 250
  compared). Further up the writes reach `main`'s frame: at index 2,110 (`-q` without `-dist`) a value there, used
  during the computation, crashes the program (signal 11) when non-zero: with `max_nbrs` 0, 2,110 crashes (half of an
  8-byte value written: the other half is not zero) but 2,111 to 3,000 abort as at 458 (both halves zero); with counts
  1, 4, 10^6 and -1 every size from 2,110 crashes (3,000 with 1). With `-dist` (2,118) and without `-q` (2,112) the
  crash comes first at those sizes; below them the sampling's own error (`max_nbhd >= 100`, `ErrorExit` before the
  function returns, so no stack check) ends the run with status 248. The thresholds do not move with a 4,000-byte
  extra environment variable (they lie in the frames, not at the stack's top); 100,000 rings crash as well (the stack's
  top). The port models the observed thresholds for a non-zero count (`fs.deform`'s `ring_overrun`).
- **FS-1539.** Without `-name`, `main` sets `parms.base_name` with `strcpy(parms.base_name, cp + 1)`: `parms` is a
  static `INTEGRATION_PARMS`, so the official build's fortified copy knows the 1,024-byte size and aborts for 1,024
  bytes or more (`*** buffer overflow detected ***: terminated`, status 134) right after `available threads` (flushed;
  the rest of standard output lost).
- **FS-1540.** Before that, `FileNameOnly(out_fname, fname)` (`utils/utils.cpp` 407-447) copies the last name part
  with a plain `strcpy` into `main`'s `char fname[STRLEN]`, which the compiler cannot check (a pointer parameter). Up
  to 2,466 bytes (the probe's exploration environment) nothing observed changes: the run continues and the output's
  name then fails in `MRISwrite` (FS-126, abort 134 after the whole computation). From 2,467 bytes the copy reaches its
  own source (the argument string lies above `main`'s frame: the copy then never meets its terminator) and the program
  crashes (signal 11) right after `available threads`; with one more environment variable the length moves (2,466
  crashed too), and at 20,000 bytes it aborts with `*** stack smashing detected ***` instead. Depending on the
  environment and the arguments, the port reproduces the shorter names' outcome and notes the rest.

## 11. The library's fixed job-to-thread mapping at program level (relay 75)

Relay 74 gave every fs.surf parallel loop a fixed job-to-thread mapping (`par::run_all` through rayon's `broadcast`,
as OpenMP's static schedule). Measured on whole programs (relay 75, `validation/probes/fs-speed/time_steps.py --steps
mris_sphere mris_inflate mris_inflate:3 --runs ds000005-sub-01-classic --threads 1 4 8 --rounds 3`, the port built at
5627be22; both sides alternating in one boxed loop; the other tracks' work beside it: load 10 to 60;
`validation/probes/fs-speed/time-sphere-inflate-r75.{log,json}`), medians of 3 rounds, FreeSurfer / port, at 1 / 4 / 8
threads: the quick sphere (step 0035) 91.2 / 79.7, 56.3 / 40.3, 47.3 / 31.7 s; mris_inflate's first call (0033) 13.9 /
12.3, 8.5 / 6.2, 8.0 / 4.4 s; its second call (0054) 13.6 / 11.1, 9.4 / 6.2, 9.2 / 4.9 s. The port is faster at every
count; every exit as recorded. (Absolute times are above relay 73's quiet-machine figures because of the load; the
ratios hold.)

## 12. Speed (relay 82, 2026-12-24)

At a whole head's level `mris_sphere` was the slowest program after `mri_ca_register`: 628 s a head on average over four heads
(FreeSurfer 890), beside other work. A profile of both calls showed the line minimization's trials (`MRIScomputeSSE_asThoughGradientApplied`,
some 700 in the final call) computing every metric property of the moved surface for an error that reads the faces' areas and
the distances only. Track C's compact mesh (`trial.rs`, for `mris_register`) computes just those; it now serves this program too:

- **The sphere's status** (`MRIS_SPHERE`, the parameterized one before): the same projection, orientation, area scale and gradient; only
  `mrisComputeDistanceError`'s scale differs (the negative area left out of the total), as `Mesh::dist_scale` has it. `mris_sphere`'s
  `parms.projection` says ellipsoid; what is projected follows the status, and the longest step is the same for both.
- **The long lists**: the unfolding keeps each vertex's distances to about 77 neighbours (2 hops and the samples of the rings behind them). `far.rs` computes a
  vertex's distances, their error and their pull 8 at a time in the widest vectors the processor has (the arccosine only where the angle
  is not small), the sums one after another as FreeSurfer makes them.
- **`-q`** has no distance term, its original distances are all 0: the mesh leaves them unlooked at (`Mesh::apart`).
- **The mesh kept** from one integration to the next in `mrisRemoveNegativeArea` (35 integrations), as in the epochs.
- The sampled distances and the metric properties themselves: `freesurfer-surfio.md` §46.

ds000005's left hemisphere at 4 threads, the port before (89da79961) and after, one run each, first estimates (loads of 39 to 58): the final call 218 s and
45 (FreeSurfer's recorded run, at 4 threads: 392 s); the quick call 124 s and 59 before the metric properties were done without the
copy. The recorded spheres' bytes in every run. Resident memory at its peak, the final call
at 4 threads: FreeSurfer 245 MiB (its recorded run), the port 302 before this relay, 414 with the mesh as first written, 263 now:

- the mesh reads the long lists where the surface keeps them and leaves its distances in the room the surface keeps for its own (a copy
  of both was 105 MB); it is given back before the surface's own metric properties are computed at an integration's end;
- the sampling gives back every vertex's short lists (the faces' too, which lie between them) before it makes the first long one. Grown one by one, they
  left holes that no long list fits in: 60 MB. The new ones are made on the run's threads and, every third window of vertices, on
  the calling one, so that the allocator's arenas are filled that the reading left with room (at 4 threads 49 MB for the main one alone);
- fewer walks wait for the draws.

The quick call at 1 thread (`test_memory_peak.py`): 192 MiB before this relay, 228 with the first mesh, 202 now, FreeSurfer 189.

FreeSurfer's programs and the port in turn on that head's recorded steps, one round, the same thread count on both sides, beside the
other agents' work (loads of 47 to 80: first estimates, and at 8 threads the machine had none free; the final ones on a quiet machine), exit statuses
as recorded (`validation/probes/fs-speed/time_steps.py`, printed by its `--table`; step 35 is the quick sphere, 60 the final one, 57 the curvature with
`-seed`, 33 the first inflation, 10 and 18 the two normalisations, 113 a label of `fsaverage`):

| step | 1 thread: FreeSurfer, port (s) | 4 threads: FreeSurfer, port (s) | 8 threads: FreeSurfer, port (s) |
|---|---|---|---|
| ds000005-sub-01-classic 0035-mris_sphere | 217.4, 72.6 | 147.6, 32.1 | 208.3, 72.9 |
| ds000005-sub-01-classic 0060-mris_sphere |  | 945.2, 75.5 |  |
| ds000005-sub-01-classic 0057-mris_curvature | 47.7, 14.6 | 44.5, 9.5 | 49.8, 11.8 |
| ds000005-sub-01-classic 0033-mris_inflate | 34.4, 20.1 | 21.1, 15.4 | 26.8, 20.1 |
| ds000005-sub-01-classic 0010-mri_normalize | 116.9, 38.6 | 96.3, 32.7 | 98.3, 30.1 |
| ds000005-sub-01-classic 0018-mri_normalize |  | 148.9, 68.9 |  |
| ds000005-sub-01-classic 0113-mri_label2label | 13.7, 2.8 | 6.6, 1.4 | 8.7, 2.1 |
| ds000005-sub-01-classic 0085-mris_curvature_stats | 3.4, 1.8 | 3.1, 1.5 |  |
| ds000005-sub-01-classic 0102-mris_anatomical_stats | 5.3, 2.1 | 3.6, 1.4 |  |

## 13. The gaps the specification's reader found (relay 83, 2026-12-24)

The spec writer's open tool (`validation/investigations/freesurfer-mris-sphere-compare/sphere.py diagnostics`: 20 calls with `-v`, `-w`,
`-debug` and `-expand` beside a program that makes FreeSurfer's library calls) found 5 of 20 calls different; now 20 of 20 are equal.

- **The status line's RMS angle error** (`-debug`). `mris_sphere` never measures the triangles' angles on the sphere: the line compares those of the
  input surface with the original's. Only their signs move: each projection onto the sphere (`mrisOrientEllipsoid`) negates the three angles of a face
  whose cached normal points inwards at the new positions, and nothing turns them back but the next such projection. The compact mesh of the
  integration (`fs.deform`'s `trial.rs`) leaves the faces' angles alone, so its lines kept the old signs (10.4 for 10.6 degrees). A `SPHERE`'s mesh is
  now left out when `Gdiag` shows the lines; `mris_register`'s (`PARAMETERIZED_SPHERE`) is as it was. No coordinate was ever different.
- **`-expand` with `-w`**: `MRISexpandSurface` writes each vertex's distance to its target (`<base>.target_dist.0.mgz`, beside the surface with its
  hemisphere, as every curvature file) and the surface at its targets (`<base>.targets.0`, in the current folder). Its log lines go to `parms->fp`, which nothing has
  opened yet: no parameters (`mrisLogIntegrationParms` returns on a null file) and, with `-debug` before `-w`, a crash in `mrisLogStatus`: **FS-1882**.
- **FS-976 refused too much**: the sum of the counts asked for may pass 32,767; only that many neighbours *stored* overflow the vertex's `short`. A ring asked
  for more than it holds is taken whole. The room for a vertex's list is now at most the 20,000 vertices the walk can visit.
- **FS-1751**: an output that cannot be written ends with status 1 by default. `mris_inflate` (**FS-1883**) and `mris_smooth` (**FS-1884**) do the same as FreeSurfer's
  `mris_sphere`, seen with the official programs, and are corrected alike.
