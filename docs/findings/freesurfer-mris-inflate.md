# FreeSurfer 8.2.0's `mris_inflate`: findings (track D, relays 69 to 71)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_inflate.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs

`mris_inflate/mris_inflate.cpp`'s `main`: `MRISread`, the `vg.xsize < 0.8` iteration scaling, `MRISaddCommandLine`,
`MRIStalairachTransform(mris, mris)` (`-T`), `MRISaverageRadius`, `MRISsetNeighborhoodSizeAndDist(nbrs)`,
`MRISsaveVertexPositions(WHITE_VERTICES)`, `MRIScomputeNormals`, `MRISsaveNormals(WHITE_VERTICES)`,
`MRISstoreMetricProperties`, `MRISaverageVertexPositions(navgs)`, `MRISscaleBrainArea`, then
`MRISinflateBrain` (`utils/mrisurf_integrate.cpp` 2727-2955) unless `l_sphere` is nonzero without `-explode`
(`MRISinflateToSphere`, 2961-3092, §10). Then `MRIScenter`, `MRISscaleBrainArea` (unless `-scale 0`), `MRISwrite`,
`MRISzeroMeanCurvature` (unless `-mm`: `mrisComputeSulcInMM` is commented out, so `-mm` only skips the zero mean),
`MRISwriteCurvature(<path>/<hemi>.<sulc>)`, `PrintRUsage`, `WriteRUsage`, the timer line.

`MRISinflateBrain`'s momentum path, per step: `mrisTearStressedRegions` (without `explode_flag`: `MRISsaveVertexPositions
(TMP_VERTICES)`, `oripflag = ripflag`, a stress loop with no effect, `MRISremoveRipped`), `MRISclearGradient`,
`mrisComputeDistanceTerm`, `mrisComputeSphereTerm` / `mrisComputeExpansionTerm` (weights 0 unless `-sphere` with
`-explode`), `MRISaverageGradients(n_averages)`, the normal, nonlinear, tangential, nonlinear tangential, quadratic
curvature, spring, Laplacian and normalized spring terms (each returns at once for a zero weight; `mris_inflate` has no
option for `l_nlspring`, `l_nltspring`, `l_lap`, `l_expand`, `l_nldist`), `MRISmomentumTimeStep(momentum, dt, tol, 0)`,
`mrisTrackTotalDistanceNew` (the sulcal depth in `curv`), `MRIScomputeMetricProperties`, `MRIScomputeSSE` (its value
discarded), `MRISrmsTPHeight`. The port: fs.deform's `parms.rs`, `dxyz.rs`, `sse.rs`, `inflate.rs`, and since relay
71 `curv.rs` and `linemin.rs` (§10); every path an option reaches is ported.

## 2. The momentum step's length is `sqrtf` (a fix of relay 66's port)

`MRISmomentumTimeStep` writes `double mag = sqrt(v->odx * v->odx + v->ody * v->ody + v->odz * v->odz)` with `float`
fields: in C++ `sqrt(float)` is the `float` overload, and the official build's object code has `sqrtss` followed by
`cvtss2sd` (`mrisurf_timeStep.cpp.o`, the unit oracle's build). fs.deform's `timestep.rs` (relay 66, for `mris_smooth
-g`) took the root of the widened sum in double. The two agree unless a step is longer than 1 mm (`MAX_MOMENTUM_MM`),
where `1 / mag` then scales it: recon-all's surfaces never reach it (all 48 recorded calls reproduced before the
fix); fsaverage5's `lh.white` (about 4 mm between vertices) does from the first step (10,127 of 10,242 vertices off by
up to 6.3e-5 mm before the fix; found by the stage trace, `INFLATE_TRACE`, §8). `mris_smooth`'s probe never had a
`-g` step past 1 mm; its spec is corrected.

## 3. FS-1303: the zero-distance dump reads the wrong index

`mrisComputeDistanceError` (`utils/mrisurf_sseTerms.cpp` 1555-1745) counts original distances that are `DZERO` and,
past `acceptableNumberOfZeros` (`nvertices * avg_nbrs * 0.001`, 0.01 for a sphere), reports each; after more than
`max_errs` (100) reports it dumps zeros (`>>> dump of head zeroes `) and `ErrorExit(ERROR_BADLOOP, ...)`. The dump's
inner loop runs `dump_n` over each vertex's `vtotal` but reads `dump_vt->v[n]` and `dump_v->dist_orig[n]` with the
outer loop's `n` (the failing neighbour's index): every vertex is tested at one fixed position, and a vertex whose
`vtotal` is not above `n` is read past its list (memory past the list's end: class a). Rule A: larmorx lists each
vertex's own zero distances; `reproduce` uses `n` and takes a position past a vertex's list as no zero distance (the
memory there is not reproduced). The loop is serial in the official build (`if_ROMP(fast)` is below
`romp_level = assume_reproducible`), so the counts and order are deterministic.

## 4. FS-1305: an option's value missing

`get_option` checks `argc < 2` before reading a value, but `argc` is at least 2 whenever an option is read, so a
value-taking option given last reads `argv[2] == NULL`: `strcpy`, `atof`, `atoi`, `atol` and `sscanf` of `NULL` crash
(signal 11), losing standard output's buffer. `-rusage` only stores the pointer: no crash; its `nargs = 1` then leaves
too few arguments and the help ends the run (status 1). The `print_usage()` under `argc < 2` (which never exits) is
dead code. Rule A for the crash: the option named and the help (status 1); `reproduce`: status 139.

## 5. Dead and inert options

- `-scale <x>` is caught by the earlier `scale_brain || scale` branch (`scale_brain = atoi`); the later `scale` branch
  (`parms.scale`, `desired_rms_height = -1`) is unreachable, so `parms.scale` stays 0 and `MRISinflateBrain`'s
  rescaling inside the loop never runs in `mris_inflate` (ported for other callers).
- The second `area` branch (`l_parea`) is unreachable: `-area` sets `l_area` (the negative-area SSE weight only).
- `-B` (`base_dt`), `-E` (`epsilon`), `-tol`, `-error_ratio`, `-dt_inc`, `-dt_dec`, `-hvariable` change settings the
  momentum path never reads (`tol` is passed to `MRISmomentumTimeStep`, which ignores it).
- `-threads n` is `omp_set_num_threads(n)` with `n` from `sscanf` (uninitialized when no number: the port keeps the
  run's count). `-seed` sets the generator nothing here uses.
- `-angle`, `-area` only weigh the SSE, whose value is unused: observable only through its `sse not finite`
  exit and `FREESURFER_logSSE`.
- `-V n` sets `Gdiag_no`, `-W n` sets `DIAG_WRITE`: never on the official program (the licence check prints the
  licence file from a diagnostic level of 1); ported from the source and run on the port only.

## 6. Threads

`mrisComputeDistanceTerm`'s loop is `#pragma omp parallel for if_ROMP(assume_reproducible) schedule(static, 1)`:
parallel in the official build, with per-thread vectors and no reduction; each vertex reads positions, normals and
its own distance lists and writes only its own gradient, so the result is the one-thread result. The port runs it on
the run's threads (`par::map_store`: values computed on the threads, stored in vertex order; the diagnostic lines then
come in vertex order, where FreeSurfer's threads print in any order). `mrisComputeNormalizedSpringTerm`
(`if_ROMP(experimental)`, below the level: serial), `MRIScomputeSSE`'s face loop and `mrisComputeDistanceError`
(`if_ROMP(fast)`: serial), `MRISrmsTPHeight`, `mrisComputeTangentPlanes` and `MRISmomentumTimeStep` (no OpenMP) are
serial in FreeSurfer. Correction (relay 70): `MRISaverageGradients`' passes do run on OpenMP's threads
(`mrisurf_metricProperties.cpp` 9730-9768: `#pragma omp parallel for if_ROMP(assume_reproducible)` over at most 16
chunks of the compacted vertex list, balanced by neighbour counts; each entry reads only the previous pass, so the
result is the one-thread result); relay 69 had it serial. The metric properties run on threads as fs.surf's (relays
64-68; relay 70 below). Replays at one thread reproduce the recordings made at four.

Relay 70 (speed, the user's rule "at least FreeSurfer's speed at 1, 4 and 8 threads"): the port also runs on its
threads the loops FreeSurfer runs on one where their values do not depend on the order: the averaging's set-up and
write-back, the normalized spring term (its per-vertex terms on the threads; the dot products' double sum then added
in vertex order on one thread, as FreeSurfer's loop adds them; the `Gdiag_no` line printed after the loop, where
nothing else prints), the tangent planes (without verbose diagnostics), the RMS height (blocks of 1,024 vertices'
terms computed on the threads and added on one in FreeSurfer's order: `par::map_blocks_ordered`, at most two finished
blocks waiting per thread) and the momentum step (with the distances freed and no diagnostic vertex in the surface;
otherwise the serial loop). Every value is computed by the same operations in the same order; only the threads
differ. Replays at 8 threads reproduce the recordings.

## 7. Memory

`tests/parity/test_memory_peak.py` (`MRIS_INFLATE_CASES`, ds000005's left surfaces, one thread): larmorx 186.1 / 187.5
MiB (`-no-save-sulc` call, reproduce / fix) and 185.9 / 186.6 MiB (final call) against FreeSurfer's 184.5 and 185.0
MiB (relay 69, 2026-12-20).

## 8. Speed

Stage bench (relay 69): `validation/probes/fs-speed/read_bench.cpp`'s `inflate` stage times FreeSurfer's calls of
`main`'s preparation and `MRISinflateBrain`'s momentum loop (the unit oracle's library, the official build's flags)
and `crates-freesurfer/larmorx-freesurfer-deform/examples/fs_inflate_timing.rs` the port's, stage by stage, with the
same FNV-1a digest after (equal: `2af9498a34dcf446` on ds000005's `lh.smoothwm.nofix`); `INFLATE_TRACE=k` prints the
digests (positions, normals, areas, distances; and gradient, step, curvature) after every call of the first `k` steps
on both sides, which located §2. One thread, 60 steps, ds000005's `lh.smoothwm.nofix` (134k vertices), load 25-28
from other agents, one round each:

| stage | FreeSurfer s | port s (before the columns) | port s (columns, flat list) |
|---|---|---|---|
| tear (positions saved, rip copy, `MRISremoveRipped`) | 1.95 / 2.24 | 0.45 | 0.49 |
| clear gradient | 0.17 / 0.17 | 0.14 | 0.16 |
| distance term | 4.78 / 4.57 | 4.42 | 4.42 |
| gradient averaging | 1.32 / 1.68 | 2.64 | 2.03 |
| normalized spring | 1.66 / 1.90 | 2.65 | 2.22 |
| momentum step | 0.54 / 0.68 | 0.80 | 0.98 |
| curvature tracking | 0.25 / 0.27 | 0.29 | 0.36 |
| metric properties | 5.51 / 6.28 | 7.49 | 9.07 |
| SSE | 1.42 / 1.52 | 1.36 | 1.72 |
| RMS height | 2.62 / 3.07 | 3.20 | 3.43 |
| total | 20.55 / 22.95 | 23.89 | 25.54 |

(FreeSurfer's two figures are the two rounds beside the port's two builds; the load moved between rounds.) The port's
column changes (`cols.rs`'s `PosRip`, the averaging's flat list) cut the per-neighbour record reads; what remains is
mostly the metric properties (the copy's load and unload, the distances at two hops: §8's open item) and the record
sweeps (each 464-byte record per vertex per sweep).

Relay 70 (the speed rule met). Causes found with `crates-freesurfer/larmorx-freesurfer-surf/examples/fs_mp_timing.rs`
(the metric properties' parts timed: the free, the copy's load, its computation, its unload, its release, with a
digest after) and gdb sampling (`validation/probes/fs-speed/gsample.sh` with `DEPTH=`, `marks.py`):
(1) the copy (`MRIS_MP`, about 28 MB on ds000005's `lh.smoothwm.nofix`) was made and freed at every call; glibc gave
its arrays fresh pages each time (445,000 minor page faults a run against FreeSurfer's 81,000; with
`MALLOC_MMAP_THRESHOLD_` and `MALLOC_TRIM_THRESHOLD_` raised, 46,000): the load took 15-19 ms a call against
FreeSurfer's 4.4 ms; (2) the values computed on the threads were stored on one (the distances, the normals, the
vertex areas: at 8 threads the computation still took 1.4 s of 60 calls); (3) the steps FreeSurfer runs on one thread
were slower per thread (each operation's NaN check). The changes, every value the same: the copy kept between the
inflation's calls (`SurfGlobals::mp_keep`) and lean (the columns the computation never reads or writes left out:
the white, pial and white-normal inputs, the canonical coordinates, curvatures and face numbers; the surface keeps
its own); the load, the unload, the distances, normals and vertex areas in parts on the threads; the averaging, the
normalized spring term, the tangent planes, the RMS height and the momentum step on the threads (sums whose order
changes their bits taken in FreeSurfer's order on one thread); plain arithmetic first where a NaN reaches the result
(the operation computed again with SSE's NaN rules only then). Page faults a run: 140,000. Memory 185.6-186.4 MiB
(FreeSurfer 183.2-184.1); `mris_smooth`'s calls 178.8-179.9 MiB (its read's lean copy; FreeSurfer 184.0-184.1).

`time_steps.py` (record `docs/validation/freesurfer-mris-inflate.md`, build of 1c720a6a): ds000005's two calls, 5
alternating rounds, load 12-50 from other agents' runs (mri_ca_register replays among them), sums of the medians:
FreeSurfer 28.45 / 16.76 / 15.66 s, larmorx 24.25 / 10.20 / 9.45 s at 1 / 4 / 8 threads (0.85x / 0.61x / 0.60x).
The stage bench at 8 threads (one round, load 13-20): FreeSurfer 7.51 s, the port 4.53 s; FreeSurfer's stages that
stay ahead at one thread are the metric properties (3.3 against 3.7-3.9 s), the averaging (0.9 against 1.2-1.4 s),
the normalized spring term (0.9 against 1.2-1.3 s) and the RMS height (1.3 against 1.4 s); the port's tear (0.3
against 1.1 s) and distance term (1.8-2.2 against 2.5-2.9 s) make up for them.

Relay 82 of track D (2026-12-24): the metric properties without the copy and the distance term 8 neighbours at a time
(`freesurfer-surfio.md` §46, `far.rs`): ds000005's first call 19.9 s before and 13.2 after at one thread, 12.5 and 10.6 at four (two rounds
in turns, load about 50).

## 9. Not ported

Nothing an option reaches. The integration types `INTEGRATE_LM_SEARCH` (`mrisLineMinimizeSearch`) and
`INTEGRATE_ADAPTIVE` (`mrisAdaptiveTimeStep`), and the weights `l_nlspring`, `l_nltspring`, `l_lap`, `l_nldist`,
`l_repulse_ratio`, `l_convex` (and the topology- and area-preserving `IPFLAG_*` steps of `mrisLineMinimize`), are never
set by `mris_inflate` (its options set only `INTEGRATE_MOMENTUM` and `INTEGRATE_LINE_MINIMIZE`); the port refuses them
by name. The thickness weights' vector-field snapshot is not reached either.

## 10. The four last paths (relay 71)

**`-curv`** (`mrisComputeQuadraticCurvatureTerm`, `utils/mrisurf_compute_dxyz.cpp` 1634-1741, and
`SseTerms_MRIS::QuadraticCurvatureSSE`, `utils/mrisurf_sseTerms.cpp` 385-520, both `// BEVIN mris_make_surfaces`): per
vertex a `vtotal` x 5 float `MATRIX` and `MatrixPseudoInverse` (fs.core's `matrix_pseudo_inverse`, track A's: bit-exact
through `MatrixTranspose`, `MatrixMultiply`, `MatrixInverse`/`MatrixSVDInverse`), `MatrixMultiply(m_X_inv, v_Y, v_P)`
into a per-thread reused `v_P`, `e = VECTOR_ELT(v_P, 5)`, `e *= l_curv` (double product, float store), `v->dx += e *
v->nx` (float). The term's loop is `if_ROMP(assume_reproducible)` (OpenMP in the official build); the SSE's is a
`ROMP_for` with `BEVIN_MRISCOMPUTEQUADRATICCURVATURESSE_REPRODUCIBLE` (also on threads). The port runs both fits in
`par::parts` with a clone of `Globals` per part (fresh notices) and buffers for the two streams; a part that printed,
noted or set `Gerror` makes the whole loop run again on one thread with the real state, so messages come in vertex
order (`curv.rs`, `fits`). **FS-1306:** `QuadraticCurvatureSSE` sums `e * e` into `sse` and then `return (NO_ERROR)`:
the SSE's `sse_curv` is always `l_curv * CURV_SCALE * 0`. Only the line minimization reads the SSE, so it matters for
`-lm -curv` here, and for every caller that accepts or rejects steps by the SSE with a curvature weight
(`mris_make_surfaces`, `mris_place_surface`'s `MRISpositionSurface`): rule D (measure when those are ported), kept in
both modes. **FS-1309:** the `Gdiag_no` vertex `fopen("qcurv.dat", "w")`s and `fprintf`s without a `NULL` check.

**`-lm`** (`mrisLineMinimize`, `utils/mrisurf_integrate.cpp` 1689-1965): every trial goes through
`MRIScomputeSSE_asThoughGradientApplied` (`utils/mrisurf_deform.cpp` 995-1042), whose `MRIS_MP` form is switched off
(`useNewBehaviour = false;` unconditionally): `MRISapplyGradient` (`MRISstoreCurrentPositions` + `MRIStranslate_
along_vertex_dxdydz`, the vertex loop `assume_reproducible` but per vertex), `mrisProjectSurface`,
`MRIScomputeMetricProperties`, `MRIScomputeSSE`, `MRISrestoreOldPositions` (positions only: the metric properties stay
the moved surface's until the step's own `MRIScomputeMetricProperties`; `mrisTrackTotalDistanceNew` in between reads
the stale normals, with `odx` = 0 since no momentum step runs: the sulcal depth stays 0). `RVECTOR_ELT(mP, i)` reads
`rptr[1][i]` of a 3 x 1 matrix, i.e. its `i`-th element (contiguous). On fsaverage5 with the default weights every
trial raises the SSE (the spring terms that drive the inflation have no SSE counterpart; `l_spring_norm`'s term is
not in `SSE_TERMS`), so `dt = 0` wins at every step: the official `-lm` run never moves the surface (RMS 0.291 at every
step, `explore1.log` of relay 71); with `-spring` and `-tspring` it does (`lmsprings`). Not registered as a defect:
the line search works as written; the inflation's gradient simply has no SSE to lower (rule C, documented).

**`-sphere`** (`MRISinflateToSphere`): `mrisComputeSphereTerm` (`mrisurf_compute_dxyz.cpp` 3826-3907) has no OpenMP
pragma; `SphereError` (`mrisurf_sseTerms.cpp` 2090-2147) is `if_ROMP(experimental)` (one thread in the official
build). The port computes the sphere term's pulls on the threads and stores them in vertex order (`par::map_store`),
and the sphere error's squares in blocks of 1,024 on the threads, summed in vertex order on one
(`par::map_blocks_ordered`). The sphere path uses `mrisTrackTotalDistance` (the gradient `dx`), not the `New` form
(the momentum `odx`); its passes divide the averages by 4 and set `parms->dt = (sqrt((float)n_averages) + 1) *
base_dt` (the `float` overload of `sqrt`); its log is `<lh|rh>.<base_name>.out` opened only when `parms->fp` is NULL.
The default `tol` (1e-4) is never reached (`100 * rms / 128` stays near 50): all four passes run.

**`-explode`**: `main` sets `mris->patch = 1`, `MRIScomputeMetricProperties`, `MRIScomputeSecondFundamentalForm`,
`MRISuseMeanCurvature`, `MRISaverageCurvatures(mris, 10)`, `MRIScurvToD` (for `mrisWriteSnapshot`'s patch branch).
`mrisTearStressedRegions` (`utils/mrisurf_deform.cpp` 2340-2425, `static int ncalls`, `EXPLODE_ITER` 1): the stress is
the mean distance from `tx` to the unripped-at-start 1-hop neighbours' `tx` (double); a stressed vertex runs `for (m =
0 ; m < vt->vnum ; m++) mrisRemoveLink(mris, vno, vt->v[m]);` while `mrisRemoveEdge` decrements `vnum` and `memmove`s
the list: **FS-1308**, every other link (positions 0, 2, 4, ... of the original list). Then `MRISinflateBrain`'s
`MRISsetOrigArea(mris); MRISrenumberRemovingRippedFacesAndVertices(mris);` whose first line is
`cheapAssert(!mris->dist_alloced_flags)` (`utils/mrisurf_topology.cpp` 2859): the distances are always allocated
there (`mrisComputeOriginalVertexDistances` before the loop, the step's metric properties), so **FS-1307**: every
`-explode` run with a step ends at step 1 (status 139 after `assertFailed`'s lines; the official run flushes standard
output first, so nothing is lost). The comment "used to happen inside MRISrenumberRemovingRippedFacesAndVertices"
shows the renumbering was rewritten after the exploding form was last used. No exploding result exists to
reproduce, so the port stops at the same place (FS-03's status 1 by default) rather than inventing one. The sphere
term's `explode_flag` form (`r = 1`) is after the renumbering: never reached.

Speed (relay 71; `validation/probes/fs-speed/time_pair.py` on ds000005-sub-01-classic's `lh.smoothwm`, FreeSurfer
(`-threads n`) and the port alternating in one 20 GiB box, medians of 3, track C's relay and the clean room's
`mri_ca_register` timing beside, load 5-13): `-curv 0.5` FreeSurfer 52.17 / 19.50 / 16.02 s, port 38.32 / 13.19 /
9.63 s at 1 / 4 / 8 threads (first build, through fs.core's matrices: 86.39 / 26.88 / 16.94 s against 51.78 / 21.47 /
16.86 s, so the fit's arithmetic is now done on plain arrays with the same `float` sums, `dot_float`, and
`vnl_qr<float>`'s inverse, the matrices kept for any vertex the arrays cannot take: `curv.rs` `fit_fast`, checked bit
for bit against the matrices by `tests/mris_inflate_curv_fit.rs`); `-sphere 0.5 -n 3` 3.40 / 2.13 / 1.54 s against
3.10 / 1.63 / 1.21 s; `-lm -spring 0.3 -n 2` 13.37 / 8.00 / 7.07 s against 12.52 / 5.78 / 5.07 s.

**FS-1310 and the long names** (relay 69's open edges, decided in relay 71 from runs of the official program):
`strcpy(parms.base_name, argv[2])` is `__strcpy_chk` against the member's 1,024 bytes (`-D_FORTIFY_SOURCE=2`, object
size mode 1): a `-name` of 1,024 bytes or more aborts at the option (134), 1,023 runs. The base name taken from the
output's name (`FileNameOnly(out_fname, fname)`, then `strcpy(parms.base_name, cp + 1)`) does not abort for an output
name of 1,100 bytes (the copies there are not checked: FS-134's family); the run aborts later in `MRISwrite` (FS-126).
An abort loses `stdout`'s unwritten buffer: `main`'s `fflush(stdout)` after `Reading` and `MRISinflateBrain`'s after
each `\rstep` line (not `MRISinflateToSphere`'s lines) decide what is kept; the port's `run` keeps what its `flush()`
calls (at the same two places) and the full 4,096-byte buffers since kept (`Stdout` in `main.rs`), for every abort (status
134) and the program's own crashes. The `-v` distance log written where it cannot be created (relay 69's third edge)
is a diagnostic path the official program cannot be run on (`-v` sets the diagnostic level): `mrisComputeDistanceTerm`
(`mrisurf_compute_dxyz.cpp` 2694-2702) `fopen`s and `fprintf`s without a `NULL` check, as for `qcurv.dat`: FS-1309
covers both (`dxyz.rs` `write_distance_log`, `curv.rs` `write_qcurv`).

Validation (relay 71): the probe's 20 new compared cases all SAME (`check.py`, 71 compared in all); the golden cases
`-curv`, `-sphere`, `-lm`, `-explode 1` (139), `-explode 2 -n 0` and a 1,024-byte `-name` (134) equal the official
program's hash (`478b8339...`); ds000005-sub-01-classic's `lh.smoothwm` with `-curv 0.5`, `-sphere 0.5 -n 3` and `-lm -spring 0.3 -n
2`: the same files with the port at 8 threads (`validation/probes/fs-inflate/realhead.py`).
