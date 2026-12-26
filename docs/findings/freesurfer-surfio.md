# FreeSurfer 8.2.0's surface structure (`fs.surfio`): findings

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's files, functions and lines;
the behaviour is `specs/freesurfer-surfio.md`). Queue items 3.1-45 and 3.1-46's structure, replica in
`crates-freesurfer/larmorx-freesurfer-surf` (track D, relay 5, 2026-11-13); §7 the rest of 3.1-46
without a volume, §8 queue item 3.1-49's coordinate operations (relay 6), §9 its parts b and c (relay
7), §10 queue item 3.1-50's part a (relay 8), §11 queue item 3.1-47's part a (relay 9).

## 1. The generated views are storage maps

`include/mrisurf_SurfaceFrom{MRIS,MRIS_MP,MRISPV}_generated_suffix.h` (made by
`utils_generator/Generator.cpp`) define, for each representation and each of 13 access levels
(`Existence`, `Topology`, `XYZPosition`, `XYZPositionConsequences`, `Distort`, `Analysis` and their
`M` variants, `AllM`), the member functions of the `Face`, `Vertex` and `Surface` views:
2,778 bodies for `MRIS`, 817 for `MRIS_MP`, 2,736 for `MRISPV`
(`validation/investigations/freesurfer-surfio/accessors.py <tag> summary`). Every body is one read
(`return repr->...`), one write (`... = to`), or a write after `cheapAssert(repr == to.repr)` (the
setters taking a `Face` or `Vertex`), but `which_coords`; and each member function reads and writes
**the same storage at every level** where it exists (406, 120 and 400 distinct functions; no body
differs between levels). The levels are compile-time permissions only.

Storage worth knowing:

- `MRIS_MP`'s `Surface::status()`, `set_status`, `patch()`, `set_patch` and `noscale()` read and
  write `repr->underlyingMRIS->...`, not the `MRIS_MP`'s own `status`, `patch`, `noscale` fields
  (`status` is still copied into the `MRIS_MP` by `MRISMP_load`; `patch` and `noscale` are never
  set there). The probe's `view` command shows it: a write through the `MRIS_MP` view changes the
  `MRIS`'s `status`; the `MRIS_MP`'s own field keeps its value.
- `MRIS_MP`'s `Vertex::dist_orig(i)` reads `v_dist_orig[vno][i]`, which `MRISMP_load` points at the
  `MRIS`'s own `dist_orig` arrays ("these keep pointing to the original ones in the MRIS",
  `include/mrisurf_MRIS_MP.h` line 68). The replica's view reads the `MRIS`'s array.
- `MRIS_MP` declares arrays that FreeSurfer never fills (`MRISMP_ctr` zeroes the struct;
  `MRISMP_load` fills only the `MRIS_MP__LIST_*` fields): `f_v`, `v_origx..z`, `v_dx..z`,
  `vertices`, `faces`, `faceNormCacheEntries`, `faceNormDeferredEntries`, and `orig_area` (outputs
  list `neg_area`, `neg_orig_area`, not `orig_area`). Their views read a null pointer (or a
  zero); no templated caller reads them (`grep` of `utils/`). The replica keeps them as `None`
  arrays, which panic when read, as FreeSurfer would fault.
- `MRIS`'s pole accessors (`v_temporal_pole()` and the two others) return `Vertex(repr, ptr -
  repr->vertices)`: on a null pole the index is the pointer difference of `NULL` and `vertices`
  (undefined; never called: the structure's own comment says the poles "don't appear to be used").
  The replica keeps the pole as `Option<usize>`.

## 2. `MRISPV` is never built

No FreeSurfer 8.2.0 code creates an `MRISPV`: no constructor, allocation or loader exists in the
tree (`grep -rn MRISPV` over every `.c`, `.cpp`, `.h`). The functions taking one are
`MRISfreeDistsButNotOrig(MRISPV*)` (`utils/mrisurf_base.cpp` line 416: `cheapAssert(!"... NYI")`)
and `mrishash.cpp`'s `CONSTRUCTORS(SurfaceFromMRISPV::XYZPositionConsequences::Surface, ...)`
instances (line 2338), which no caller reaches with one. The static reach of queue item 3.1-45
(2,019 lines of `MRISPV` accessors) is therefore unreachable at run time; the replica has no
`MRISPV`.

## 3. `which_coords`

Only `utils/mrishash.cpp` (lines 854, 860, 869) calls `which_coords`, on the views of its template
instances: `MRIS` (whose `which_coords` is `MRISvertexCoord2XYZ_float(&repr->vertices[idx], ...)`,
`utils/mrisurf_metricProperties.cpp` lines 3721-3750) and `MRISPV` (never built). The `MRIS_MP`
views' own `which_coords` (a switch per level: `CURRENT`, `ORIGINAL`, `CANONICAL` from
`XYZPosition` on, `VERTEX_NORMALS` from `XYZPositionConsequences`, `WHITE_NORMALS`, `PIAL`,
`WHITE` from `Distort`; the default sets the outputs to 0 and calls `ErrorExit(ERROR_UNSUPPORTED,
"which_coords: unsupported which %d")`) is never called; its cases are kept in
`views::which_coords_mp_cases` for reference. `MRISvertexCoord2XYZ_float`'s default does not set
the outputs before its `ErrorExit` (unlike the generated switches); `ORIGINAL_VERTICES`' case reads
`origx`, while the `MRIS_MP` views' `ORIGINAL_VERTICES` would read the never-filled `v_origx`.

## 4. `memcmp` of 12 bytes returns the byte difference

`cmpAnglesPerTriangle` (`include/mrisurf_aaa.h` line 119) returns `memcmp(&dst, &src, 12)`. On the
reference machine (glibc 2.35 on an AVX-512 CPU, the `memcmp` variant its ifunc picks there) the result is the
difference of the first differing bytes as unsigned values (128 for `-0` against `+0` in the first
angle), not -1/1: 30,000 probe cases, 2,000 of them `angles`, all identical. The value matters only
where it is printed (`MRISMP_unload`'s `comparison(fno, cmpAnglesPerTriangle(...), 0)`,
`utils/mrisurf_metricProperties_fast.h` line 419, prints it with `%f` when `check` is on); every other caller compares it with 0. Other x86-64 `memcmp` variants
(SSE2, AVX2) may return other magnitudes with the same sign: the replica follows the reference
machine.

## 5. The header helpers and their NaN operand order

`include/mrisurf_base.h`'s `mrisNormalize`, `closeEnough`, `project_point_onto_sphere`, `sign` and
`include/mrisurf_sphere_interp.h`'s `Vec3` operators are `static` or `inline`: each caller in
`utils/` gets its own compiled copy, whose operand order where two NaNs meet is GCC's choice at that
site. The probe (`validation/probes/fs-surfio/`) compiles them into `fssurfio` with the official
flags: its first 30,000-case run differed in one `vec3` line, `t = s * v` with `v[0]` and `s` both
NaN, where GCC put the scalar first (the C++ text `vect * scalar` would give `v[0]`'s NaN). That
is the probe's own compilation; the callers' (`mrisurf_sphere_interp.cpp`'s
`SphericalInterpolator::testRayIntersection`, fs.surf) are checked with their port. The case
generator now keeps the scale finite.

Also measured: a probe that reads its tokens as a constructor's arguments (`Vec3 u(getd(), getd(),
getd())`) gets them right to left (C++ leaves the order unspecified; GCC 8 evaluates the last
first). The probe reads them into locals first.

## 6. Smaller observations

- `include/mrisurf_base.h` line 119: `min3(lhs, mid, rhs)` is written `min(min(lhs,min),rhs)` (the
  function template `min` passed as an argument): it can never be instantiated, so no program uses
  it (the static reach counts it through the name; the callers use the `MIN3` macro or their own
  code). No behaviour, no defect.
- `modVnum`'s count is a `short` and its `static short maxVnumSeen` keeps the largest seen
  (`utils/mrisurf_topology.cpp` lines 360-372); a count past 32767 wraps as GCC converts back to
  `short` (implementation-defined in C, wrapping on x86-64); real surfaces stay below
  `MAX_NBHD_VERTICES` (20,000) and `MAX_NEIGHBORS` (1,024). Both modes wrap.
- `vertexNeighbor` (`include/mrisurf_topology.h` line 74) checks neither `vno1` nor a null list;
  `mrisVertexNeighborIndex` (`include/mrisurf.h` line 2516) checks both. Reached through
  `mrisurf_topology.cpp` (2 programs) with vertices of the surface only.
- `INTEGRATION_PARMS`'s constructor (`include/mrisurf.h` line 498, zero for every member, `fp` the
  given file) and `ClosestVertex` (line 2618: `ReadLTA`, `WriteVertexDist`, `InitHash`) are not in
  this crate yet: their members are fs.deform's, fs.volume's (`LTA`) and fs.surf's (`MHT`); they come
  with their modules.
- The `MRIS` fields waiting for other items: `lta` (`LTA *`, fs.volume 3.1-40), `ct`
  (`COLOR_TABLE *`) and `vg` (`VOL_GEOM`) (fs.mri 3.1-55), `mri_sras2vox` (`MRI *`, fs.mri). The
  surface readers (3.1-47) need `vg` and `ct`.

## 7. The rest of 3.1-46 (relay 6): `mrisurf.cpp` and `mrisurf_base.cpp` without a volume

- **`mrisVertexHash`** (`utils/mrisurf.cpp` 113-201, 270-273) hashes `LIST_OF_VERTEX_TOPOLOGY_ELTS`'
  `ELTT` members (`vnum`, `v2num`, `v3num`, `vtotal`, `nsizeMax`, `nsizeCur`, `num`; `nsizeMaxClock`
  is `ELTX`, the pointers `ELTP`), then `v` (`mrisVertexVSize` ints), `f` and `n` (`num` each),
  `dist` and `dist_orig` (`mrisVertexVSize` floats). The second `ELTT` macro (lines 138-152, the
  `VERTEX` members) is defined and undefined **without** `LIST_OF_VERTEX_ELTS` between: no vertex
  scalar enters the hash. `showHashCalc` (a `static size_t` raised only by `mris_print_hash`'s
  `showHash`, which needs `++showHashCount == showHashLimit` with the limit 0) is 0 in every run, so
  the hash writes nothing. Its only reached caller is `utils/mrisurf_defect.cpp` (lines 289, 371:
  the topology fixer's vertex-state save, every `limit`-th one as `count` passes it, and the
  `cheapAssert(hash.hash == vs->hash.hash)` at restore). `fnv_init`/`fnv_add` are
  `include/fnv_hash.h`'s (queue item 3.1-18 puts them in larmorx-core; until then the crate has its
  own 8 lines).
- **Unreached hashing.** `mris_hash_init`, `mris_hash_add`, `mris_hash_print`, `mris_print_hash`,
  `mris_print_diff` (lines 229-317): every caller in `utils/` is behind `debugNonDeterminism`
  (`include/mrisurf_base.h` line 27: `static const int debugNonDeterminism = 0`), `if (0)`
  (`mrisurf_integrate.cpp` 2888, 2890) or in `utils/test/topology_test.c`. `mris_print_hash` would
  also print a pointer (`%p` of `avg_vertex_dist`'s bits), not reproducible. Not translated.
- **FS-111.** `MRISsetInflatedFileName` (`utils/mrisurf_base.cpp` 133-143) does `sprintf(fname,
  "%s.H", inflated_name)` into `char fname[STRLEN]` (`STRLEN` = `STR_LEN` = 1,024,
  `include/const.h` 51-52). The official build compiles it to `__sprintf_chk(fname, 1, 0x400, ...)`
  (`objdump` of the unit oracle's `mrisurf_base.cpp.o`: `mov $0x400,%edx; mov $0x1,%esi`):
  `_FORTIFY_SOURCE` level 2, so 1,022 bytes or more abort in `__chk_fail` (glibc 2.35 writes `***
  buffer overflow detected ***: terminated` to standard error, then `abort`); the probe shows 1,021
  bytes set the names and 1,022 abort (signal 6). `mrisurf_surface_names[0]` is already set when it
  aborts (the store precedes the call) but the process ends. Reached from `mris_register -inflated
  <name>` (`mris_register.cpp` 913, 503); recon-all does not pass `-inflated`.
- **FS-112.** `MRISaddCommandLine` (`utils/mrisurf.cpp` 98-108): `fs::error()` only prints (its
  destructor writes and logs, `include/log.h` 56-61; no exit), then `int i = mris->ncmds++;
  mris->cmdlines[i] = calloc(...)`. `MRIS_cmdlines_t` is `FixedSizeArray<char *, MAX_CMDS>`
  (`include/mrisurf_aaa.h` 55; `include/base.h` 144-156: no bounds check), and `ncmds` is the next
  member (`include/mrisurf_FACE_VERTEX_MRIS_generated.h` 252-254): at 1,000 the new pointer's 8 bytes
  overwrite `ncmds` and `group_avg_surface_area`. The probe prints only the message for such cases.
  Callers: every program that writes a surface; `gifti.cpp` 702 (one per `NUM_TAG_CMDLINE` line of a
  GIFTI file); the surface readers have their own `ncmds > MAX_CMDS` checks (`mrisurf_io.cpp` 4049:
  off by one, 3.1-48's).
- **Unreached, translated anyway** (small, in the item): `MRIS_acquireTemp`, `MRIS_checkAcquiredTemp`,
  `MRIS_releaseTemp`, `MRISmakeFloatPerVertex`, `MRISfreeFloatPerVertex` (no caller in 8.2.0);
  `MRISdiffSimple` (`mris_diff` only). `MRISsetSulcFileName` is reached from `mris_register`'s,
  `mris_left_right_register`'s and `mris_congeal`'s options, `MRISsetOriginalFileName` from
  `mris_register` on every run (`mris_register.cpp` 500).
- **`MRISdiffSimple`'s NaN.** `rmssum/nhits` with no vertex compared is `0.0/0.0`, SSE's default NaN
  with the sign set: `%g` prints `-nan` (AArch64's default NaN would print `nan`: the replica uses
  fs.core's `sse` helpers for every operation that can make or pass a NaN).
- **Waiting for fs.mri:** `MRISripMidline` (358-807), `MRIcomputeLabelNormal` (809-878),
  `MRIScopyCoords` (888-922, it copies `vg`); the realm-tree list (`mrisurf_base.cpp` 159-195) with
  fs.surf's `RealmTree`.

## 8. Queue item 3.1-49, part a: the coordinate operations and the distances' storage (relay 6)

- **GCC 8.4's operand orders.** Where two NaNs meet, x86's SSE returns the first source operand's
  (the destination register). GCC treats `+` and `*` as commutative and the official build's code
  differs from the C text in many places; read from the unit oracle's `mrisurf_metricProperties.cpp.o`
  (`objdump -d -C`, the same compiler and flags as the official binaries) and confirmed by the
  probe (seed 11: 34 of 4,000 `surf` cases differed before, 0 after):
  - `MRIStranslate`: the box and centre are two `addps` of four lanes with the shifts as the
    destination (`[dy dz dx dy] + [ylo zlo xhi yhi]`, `[dx dy dz dx] + [xctr yctr zctr xlo]`), `zhi`
    a scalar `zhi + dz`; the vertices `x + dx`.
  - `MRISscale`: `zhi` is `scale * zhi` (`mulsd %xmm1,%xmm0` with the scale in `xmm0`), the other
    eight `mulpd` with the fields first; the `if (scale < 0)` block (FS-113) is compiled away (it
    stores each low end back over itself).
  - `MRISscaleThenTranslate`: `ylo`, `zlo` are `d + s*e` (`mulpd %xmm0,%xmm1` with `[sy sz]` in
    `xmm1`, then `addpd %xmm1,%xmm4` with `[dy dz]` in `xmm4`), the rest `e*s + d`; its three
    `if (s < 0)` swaps are compiled away too.
  - `MRISanisotropicScale`: the high ends are `x0 + sx*(xhi - x0)`, the low ends `(xlo - x0)*sx +
    x0`; `0.5f * (float)((double)xlo + (double)xhi)` is computed as `(xhi' + xlo') * 0.5f` in
    float (exact: the double sum of two floats rounds to the float sum).
  - `MRISrotate` (template, `._omp_fn.0`): the twelve products as `cacb = ca*cb, cacg = ca*cg,
    cacgsb = cacg*sb, sasg = sg*sa, cgsa = cg*sa, casbsg = (sb*ca)*sg, cbsa = cb*sa, cgsasb =
    sb*cgsa, casg = ca*sg, sasbsg = (sa*sb)*sg, cbcg = cg*cb, cbsg = sg*cb`; the per-vertex `xp =
    (K1*z + cacb*x) + K2*y`, `yp = (K3*z - x*cbsa) + K4*y` (the source's `-x * cbsa + ...` becomes a
    subtraction, which changes a NaN's sign), `zp = (z*cbcg + x*sb) + y*cbsg`; the sines and
    cosines are three `sincosf` calls (libstdc++'s `std::sin(float)` is `__builtin_sinf`, which
    `-fno-builtin` does not stop, and GCC pairs it with `cosf`), made before
    `MRISfreeDistsButNotOrig`.
  - `MRISblendXYZandTXYZ`: `x*a + tx*b`; `MRISblendXYZandNXYZ`: `nx*a + x`;
    `MRIStranslate_along_vertex_dxdydz` (`._omp_fn.3`): `dx*dt + x` in double.
  - `MRISavgVetexRadius`: `zz + (xx + yy)` in float with `sqrtss` (the `float` overload of `sqrt`),
    `(sum2/N - avg*avg) * N / (N - 1)`; `MRISsphericalCoords`: `d2 = xx + yy`, `r = sqrt(zz + d2)`.
  - `MRIScenterCOG2` negates after rounding to float (`cvtsd2ss` then `xorps`): the same bits as
    rounding the negated double.
- **glibc's `atan2` with NaNs** returns `x + y` (1,331 probe cases of NaN, signalling-NaN, infinite
  and zero coordinates; the replica adds them in that order). Its last bit differs from CORE-MATH's
  on about 0.09 % of random arguments (`docs/findings/freesurfer-libm.md` §3), but 300,000 random
  spherical coordinates rounded to float were identical.
- **The distances' storage model.** FreeSurfer keeps `mris->dist_storage[vno]` and points
  `v->dist` at it (or `NULL`); the replica holds the buffer in `v.dist` while valid and in
  `dist_storage[vno]` while not, never both (`crates-freesurfer/larmorx-freesurfer-surf/src/dist.rs`).
  The probe sets FreeSurfer's two pointers equal wherever a case's distances are valid, as
  `changeDistOrDistOrig` and `mrisSetDist` leave them. `realloc`'s new memory is undefined:
  `growDistOrDistOrig` zeroes from `vtotal` (`dist`) or the old capacity (`dist_orig`) to the new
  capacity, so a buffer shorter than `vtotal`, or none at all, leaves undefined values below
  `vtotal` (the probe printed heap contents for such cases, e.g. `e861ace0 00007086`); the replica
  gives 0 there and the probe's generator avoids those states (FreeSurfer's callers grow the
  distances of vertices whose buffer covers `vtotal`). `MRISmakeFloatPerVertex`'s `malloc` is the
  same matter (no caller).
- **`MRISsetOriginalXYZfromXYZ`** tells the active realm trees about vertex `nvertices` (the loop
  variable after the loop), one past the end; harmless with no realm tree (this module's callers),
  to be looked at with fs.surf's realm trees.
- **FS-113.** `MRISscale` (`mrisurf_metricProperties.cpp` 408-412) and `MRISscaleThenTranslate`
  (499-501) mean to swap a negatively scaled axis's ends but write the low end back over itself:
  `float xlo = mris->xlo; mris->xlo = mris->xhi; mris->xlo = xlo;`. The box stays upside down until
  the next `mrisComputeSurfaceDimensions`. Callers: `mris_convert`'s scale option (the user's
  factor, `mris_convert.cpp` 441); `mri_watershed` (recon-all's skull strip, `mri_watershed.cpp`
  6503) and `mri_brain_volume` (2473) scale the icosahedron by radii `MIN(xmax - xCOG, xCOG -
  xmin)`, negative only when the centre of gravity lies outside the brain's box. Rule A: larmorx
  swaps; `reproduce` keeps the original's.
- **Unreached:** the `MRIS_MP` overloads of `MRISrotate` and `MRIStranslate_along_vertex_dxdydz`
  fail `MRISfreeDistsButNotOrig(MRIS_MP*)`'s assertion; the only `MRIS_MP` caller
  (`mrisurf_deform.cpp` 1023, `MRIScomputeSSE_asThoughGradientApplied`) is behind `useNewBehaviour`,
  set to `false` unconditionally (line 1006).
- **Waiting:** `MRIStalairachTransform` (needs `MRISclone` and the `LTA`), `MRISrotate(src, NULL,
  ...)` and `MRISprojectOntoTranslatedSphere` (`MRISclone`, 3.1-51's lines; the latter also
  `MRISupdateEllipsoidSurface`), `mrisDisturbVertices` (`MRIScomputeMetricProperties`).

## 9. Queue item 3.1-49, parts b and c: averaging, the sphere's centre, distances, areas, curvatures (relay 7)

- **The stub for `MRIScomputeMetricProperties`.** `MRISsmoothSurface` ends with
  `MRIScomputeMetricProperties(mris)` (queue items 3.1-51 and 3.1-52, not ported yet). The call in
  `mrisurf_metricProperties.cpp.o` is an `R_X86_64_PLT32` relocation against the global symbol, so
  the probe's second build, `fssurfio-mpstub` (`-DPROBE_MP_STUB`, linked with
  `-Wl,--allow-multiple-definition`, the probe's object first), resolves the library's own call to
  the probe's stub (it writes `MP` and computes nothing): the averaging is compared alone. The same
  binary runs nothing else differently (no other command reaches the function); `check.py` sends
  only `metric`'s cases to it.
- **GCC 8.4's operand orders** (`objdump -dr -C` of the unit oracle's object; probe: seed 13, 31 of
  2,000 NaN-heavy cases differed before, 0 after):
  - `MRIScenterSphere_old` (inlined into `MRIScenterSphere`): each inlined `estimateNRG` sums
    `(dy² + dx²) + dz²` (the `y` square first), each `estimateSquaredRadius` and `computeGradient`
    `(dx² + dy²) + dz²`; the gradient's terms are `dx*e`, `dy*e` and `e*dz`; the trial centre
    `x + epsilon*dx` is `dx*epsilon + x` (and the accepted centre the same values); `epsilon /= 2.0`
    is `epsilon * 0.5`; the final move `cx + scale*(x - x0)` is `(x - x0)*scale + cx`; the two
    rescalings onto radius 100 sum `(y² + x²) + z²` in float. `(xlo + xhi) / 2.0f` is `* 0.5`.
  - The smoothing step of `MRISaverageVertexPositionsWkr_part1` (inlined into `MRISsmoothSurface`):
    `p + scale*(x - p)` is `(x - p)*scale + p`.
  - **The averaging's undivided store** (inlined into `MRISaverageVertexPositions`, `scale == 1`,
    `includeCenter` true): for a ripped vertex or one with `vnum <= 0` GCC stores the vertex's own
    position without the division by the count 1 (it knows the count), so a signalling NaN stays
    signalling there; with neighbours (even all ripped) it divides, which quiets it.
  - `mrisComputeVertexDistancesWkr`'s plane formula (`._omp_fn.5`): the storing path sums
    `zd² + (yd² + xd²)`, the checking path `zd² + (xd² + yd²)`; the square root is `sqrtss`
    (`std::sqrt(float)`), with `sqrtf`'s call only on the negative-argument branch (errno). The
    sphere's formula (`._omp_fn.7`): `fabs(angle) * radius`.
  - `XYZApproxAngle_knownLength` (`matrix.cpp.o`): the dot product's third product is `z2*n.z`
    (`mulsd %xmm1,%xmm2`, the neighbour's coordinate in the destination), the first two `n.x*x2`,
    `n.y*y2`. fs.core's `xyz_approx_angle_known_length` takes `n.z*z2`: one probe case (seed 17: a
    NaN unit vector, from an infinite position, against a signalling NaN neighbour) differed.
    `larmorx-freesurfer-surf`'s `metric.rs` kept its own copy with the official order until fs.core
    took it (track A's 99562005, merged in relay 11): both callers (`metric.rs`, `mp.rs`) now use
    fs.core's.
  - `MRISpercentDistanceError`: `dist_scale = sqrt(orig_area / total_area)` is computed in float
    (`sqrtss`, then widened: a different number from the double square root of the widened
    quotient: seed 13's one numeric difference, `40a2a871fbf4fb4f` against `40a2a871fde6e735`);
    `mean_error += fabs(...)` is `fabs(...) + mean_error` (the call's result in `xmm0`, the
    destination); the `pct += fabs(dist - odist) / odist` of the loop is dead code (`pct` is
    overwritten after the loop) and is not compiled; `FZERO` calls the library's `fabs`
    (`-fno-builtin`).
  - `mrisComputeArea`: `d1 = -v1[1]*v0[2] + v0[1]*v1[2]` is `v0[1]*v1[2] - v1[1]*v0[2]` (no negation:
    a NaN's sign differs from the C expression's), likewise `d3`; `d2`'s products are swapped
    (`v0[2]*v1[0] - v1[2]*v0[0]`); the dot product is `x*d1 + d2*y + d3*z`; `sqrtss`; `-sqrt` by
    `xorps`.
  - `MRISscaleCurvatures` tracks the old range with `minsd`/`maxsd` (the same as the C comparisons:
    a NaN curvature leaves the end); `MRISsmoothCurvatures` computes `vertex->H * 0.4f` and the norm
    `(vnum*0.25f + 0.4f) + (v2num - vnum)*0.05f` (equal to the C order: no NaN can enter);
    `MRISscaleDistances` is vectorised (`mulps`, the distances first).
  - With no unripped vertex, `MRISzeroMeanCurvature`, `MRISnormalizeCurvature` and
    `MRISnormalizeCurvatureVariance` compute the mean as `0.0 / 0.0` directly (`divsd %xmm2,%xmm2`):
    the default NaN, as the C gives.
- **FS-114** (rule B). `MRIScenterSphere_old` on a surface with no vertex: `estimateNRG` returns
  0, `estimateSquaredRadius` and `computeGradient` divide by 0 (`0 / 0`: NaN). The outer loop
  starts (`0 < 0 + 1`), the step search `while (NRG >= last_NRG)` keeps `NRG = 0 >= 0` true, and its
  exit test `epsilon * d < 1e-11` is false for ever (`d` is NaN). The official build spins until
  the probe's 5-second alarm (`CRASH 14`, seed 7: 3 cases). Only an empty surface does it: with any
  vertex, a NaN gradient makes the energy NaN, which ends the search. Callers:
  `MRIScorrectTopology` (`mrisurf_defect.cpp` 7873: `mris_fix_topology`, recon-all's topology
  fix, on the canonical sphere), `MRISrecenter` (`mrisurf_metricProperties.cpp` 1504; called by
  `mri_transform` only) and `mris_topo_fixer` (324); no recon-all step centres an empty surface.
  larmorx refuses it in both modes (`MRIScenterSphere: the surface has no vertex, so it has no
  centre`, code -4); a never-ending loop is never reproduced (D13).
- **`mrisComputeOriginalVertexDistancesIfNecessaryWkr`** computes the original distances and then,
  unless `FREESURFER_fix_missing_dist_orig` is set, zeroes them (the comment: "the old code did not
  compute this distance ... the default is to zero the values after computing them"). Kept (rule
  C: the default the pipelines ran with).
- **Probe-only notes.** `MRIS_Status` is an enum whose storage is an `unsigned int` (GCC's
  underlying type without negative enumerators): a case's -1 prints as 4294967295 from the probe;
  the port's side prints the field's bits the same way. `cheapAssert`'s text is the stringified
  test, whose internal blank runs the preprocessor folds to one blank (`mris->orig_area > 0.0`,
  where the source has two blanks).
- **Not ported yet** (each with its reason): `MRIScomputeMetricProperties` (the fast and slow
  headers, 3.1-51/52) and so `MRISsmoothSurface`'s last step, `MRISrecenter` (also the saved vertex
  positions, 3.1-50's `MRISsaveVertexPositions`/`MRISrestoreVertexPositions`) and
  `MRISscaleBrainArea` (also `MRISscaleBrain`, 3.1-51's lines); `MRIScomputeOrigArea`,
  `MRISsetOrigArea`, `MRISstoreMetricProperties`, `MRISrestoreMetricProperties` (the face-normal
  cache's `getFaceNorm`, `setFaceOrigArea`, `getFaceOrigArea`, 3.1-50's lines 7740-7800, whose
  deferred entries compute `computeDefectFaceNormal_calculate`); `MRISrestoreOldPositions`,
  `MRISstoreCurrentPositions` (the saved positions); `MRISltaMultiply`, `MRIStransform` (an `LTA`, a
  `TRANSFORM`: fs.volume); `MRISnonmaxSuppress` (`MRIStoParameterization`, `MRISPblur`: fs.surf);
  `mrisurf_io_stl.cpp` and `mrisurf_io.cpp` 6314-6921 (the readers' `MRISalloc` and file I/O, 3.1-47).
  `MRIScenterSphere_new` is a failed assertion, never called. Brought forward from 3.1-50:
  `mrisComputeCurvatureMinMax` (9113-9136); from `mrisurf_vals.cpp`: `MRISextractCurvatureVector`
  (677-685).

## 10. Queue item 3.1-50, part a: saved positions and normals, canonical angles, the face-normal cache (relay 8)

- **GCC 8.4's code keeps the C order everywhere here** (`objdump -dr -C` of the unit oracle's
  `mrisurf_metricProperties.cpp.o`): `computeDefectFaceNormal_calculate_template<SurfaceFromMRIS::
  XYZPositionM::Surface>` is one out-of-line function that `getFaceNorm`, `computeDefectFaceNormal`
  and `recomputeOrUndeferFaceNorms`' OpenMP body all call (no per-site inlining); its differences,
  `F_CROSS`' products and differences and the squared length are in the macro's order; `len / 2.0f`
  is `len * 0.5f`; the second try's `100.0 * (v3 - v2)` (a double product) is compiled as the
  float product `(v3 - v2) * 100.0f` (the same value: the exact product of a float and 100 fits in
  a double, so both round once); `sqrt` of the float sum is `sqrtss` with `sqrtf`'s call only on the
  negative branch. `MRISaverageCanonicalRadius`: the bounding box's `if (x > xhi) xhi = x` is
  `maxsd` with the coordinate as the destination (`(x > xhi) ? x : xhi`, so a NaN never enters and
  `-0` against `+0` keeps the old end, as in C), `(lo + hi) / 2.0f` is `* 0.5`, the radius sum
  `radius + sqrt(...)` with `radius` the destination, the count `n` incremented per vertex (so the
  division is by `nvertices`, and `0.0 / 0.0` without vertices: `pxor` both, the default NaN).
  `MRIScomputeCanonicalCoordinates`: `r * r` once before the loop; `theta + 2π` with `theta` the
  destination; `r*r - z*z` in float; `atan2f` called through the PLT (glibc's). `MRIScomputeFolding`:
  `((area * d) * d)` added to the sum, `d = k1 - k2` in double. `MRIScomputeOrigArea`: `orig_area +
  fNorm->orig_area`.
- **FS-115** (`MRISrestoreVertexPositions`, lines 3299-3343): the second `switch`, for spherical
  patches, has no `TARGET_VERTICES` and no `LAYERIV_VERTICES` case, so they fall to `default:` =
  `TMP_VERTICES` (`cx = tx`), while the first `switch` restored `x = targx` (or `l4x`). The only
  callers that restore the target set are `mris_make_surfaces`, `mris_place_surface`,
  `mrisurf_mri.cpp` (8816, 9559) and `mrisurf_timeStep.cpp` (2307), on white and pial surfaces,
  never spherical patches; no caller restores the layer-IV set. Rule A: the restored set (as every
  other named set); notice when a vertex's canonical triple changes by it. The first `switch`'s
  `default:` beside `case TMP_VERTICES:` (any unnamed kind restores the temporary set) is kept
  (rule C): `MRIScomputeSurfaceNormals` (6474) saves the current positions in the temporary set and
  then restores its argument's kind, so with `CURRENT_VERTICES` that `default:` gives back the
  current positions; pipelines may rely on it. (`mrisurf_io.cpp` 4290, which restores its
  argument's kind before writing a surface, would write the temporary set for `CURRENT_VERTICES`:
  its callers pass named sets.)
- **FS-116** (`getFaceOrigArea`, line 7747): `fprintf(stderr, "%s:%d NYI\n", __FILE__, __LINE__)`
  then `*(int*)(-1) = 0`, when the deferral byte has bit 2. The bit is set only by
  `mrisurf_deferSetFaceNorms` (called from `mrisurf_defect.cpp` 1874, for the topology fixer's
  defect surfaces, which `mrisurf_undeferSetFaceNorms` (3242) or `getFaceNorm` clear later); the
  callers of `getFaceOrigArea` (`MRISrestoreMetricProperties`, `mrisurf_io.cpp` 163's
  `MRISreadTriangleProperties`) do not meet a deferred face on the recorded paths. Rule A: the area
  computed as `getFaceNorm` would (`computeDefectFaceNormal_calculate`'s fourth output), stored
  with `setFaceOrigArea` (bit 2 cleared, bit 1 kept: computing the normal early could change it if
  the original coordinates move before its first read).
- **Kept and documented (rule C):** `MRISrestoreNormals(WHITE_VERTICES)` is an error though
  `MRISsaveNormals(WHITE_VERTICES)` works (the restore's `case WHITE_VERTICES:` is grouped with the
  unsupported ones), and both functions' message says `MRISsaveNormals` (a copied line; messages
  are kept). `MRISsaveVertexPositions`' `cheapAssert(false)` and the normals' `ErrorExit` are inside
  the vertex loop, so a surface without vertices accepts any kind.
- **`mrisurf_deferSetFaceNorms`' two paths** (`static` `use_parallel` from
  `FREESURFER_deferSetFaceNorms_parallel`, read once per process): the `memset(..., 3, nfaces)` and
  the OpenMP loop store the same bytes; `CHECK_DEFERED_NORMS` is not defined in the build, so its
  checks are not compiled. The port keeps one loop.
- **`MRISrestoreMetricProperties`** writes `v->dist[n] = v->dist_orig[n]` for `n < vsize` with no
  test of either pointer: a vertex in use whose distances were freed after
  `MRISstoreMetricProperties` (for example by `MRISsetXYZ`'s callers that free them) crashes. The
  port panics there (an invalid access), the probe's `G` keeps the cases inside the buffers.
- **The probe** (`posn`, `validation/probes/fs-surfio/`): seed 13, 10,000 cases identical with
  `reproduce` (602 FS-116 crashes, 206 assertions of `MRISsaveVertexPositions`, 766 fatal errors,
  878 `G`); with the default, 347 cases differ only in `theta`/`phi` (correctly rounded `atan2f`:
  on the grid of k/4 for k in [-400, 400], glibc 2.35's `atan2f` differs from the correctly rounded
  value in 101,400 of 641,601 argument pairs, 15.8 %), every other difference with a notice.

## 11. Queue item 3.1-47, part a: the surface's life, rip flags, arrays, column printing, edges (relay 9)

- **glibc's `realloc` to 0 bytes (FS-117).** glibc 2.35's `__libc_realloc` frees a non-NULL block
  given 0 bytes and returns NULL (`REALLOC_ZERO_BYTES_FREES`, 1 by default), while `realloc(NULL,
  0)` is `malloc(0)`, a valid pointer. `MRISctr`'s `bzero` leaves every array NULL, so a surface
  made with 0 vertices or 0 faces holds `malloc(0)` arrays; the next `MRISreallocFaces(mris, 0, *)`
  frees `faces` and fails `cheapAssert(mris->faces)` (line 584: observed, `CRASH 11`, also for
  `MRISreallocVerticesAndFaces(mris, n, 0)` on a surface made with no face). `MRISreallocVertices`
  keeps `max_vertices` at least the old room, so room 0 only follows room 0: the first call frees
  `vertices`, returns false (the counts untouched; `MRISoverAllocVerticesAndFaces` ignores the
  result); the second `malloc(0)`s it and frees `vertices_topology`, `dist_storage` and
  `dist_orig_storage` (no NULL check on those three); and so on (observed). Rule A: empty arrays
  kept; `reproduce` = `alloc::c_realloc`'s glibc model. Callers: `mrisutils.cpp` 3675/3783 (upsampled
  surfaces), `mris_topology.cpp` 534/735/1132 (the topology fixer's copies), `mrisurf_io.cpp` 2998
  (VTK, after `nfaces <= 0` is refused): every recon-all surface has faces, so no impact known.
- **`MRISreallocVertices`' zeroing** starts at the old `nvertices`, not the old `max_vertices`: a
  vertex dropped by `MRIStruncateNVertices` loses its fields at the next reallocation. The vertices'
  `dist`/`dist_orig` pointers are `dist_storage[vno]`'s buffers; `bzero` NULLs the pointers and the
  storage keeps the buffers (`alloc::zero_vertex` moves the valid buffer back to the storage, the
  model of §8). A negative `nvertices` (only through `MRISgrowNVertices`/`MRIStruncateNVertices`
  with a negative count, which no caller passes) makes `bzero` write before the array: out of range
  (a panic; the probe guards it). `notifyActiveRealmTreesChangedNFacesNVertices` loops over the
  active realm trees (fs.surf, not yet ported): no tree is ever registered, the port asserts it.
- **`MRISctr`'s `bzero` of `MRIS` zeroes its `VOL_GEOM`** (a C++ struct with member initialisers:
  `xsize = 1`, `x_r = -1`, ...): `MRISoverAlloc` uses `malloc`, so no constructor runs and a new
  surface's geometry is all zeros (`mris::zeroed_vol_geom`; observed through `meta`).
  `MRIScopyMetadata` uses `VOL_GEOM`'s `operator=` (fs.mri's `VolGeom::assign`, FS-59's case), copies
  `lta` with `LTAcopy(src, NULL)` and the matrices with `MatrixCopy(src, NULL)` (the target's old
  ones leaked), never `free_transform`.
- **`MRIS::lta` is a placeholder** (`src/lta.rs`, the orchestrator's decision of 2026-11-13): the
  surface code only copies (`LTAcopy`: `LTAalloc(num_xforms, NULL)`, then `type`, `fscale`,
  `subject`, each `LTcopy` of `xforms` and `inv_xforms`) and frees it (`LTAfree`, in `MRISdtr` only
  when `free_transform`); the probe's `meta` checks `num_xforms` and `type` after the copy. Track
  A's `LTA` (fs.volume's 3.1-40, brought into `larmorx-freesurfer-mri`, ba29424f) replaced it in
  relay 11: `src/lta.rs` re-exports fs.mri's `Lta`, `LTAcopy` and `LTAfree` (FS-195..198 are
  track A's); the probe's `meta` side builds the arrays with `LTAalloc` as the official probe does;
  the seed-1 hash unchanged. `Mris` lost its Rust `Clone` (the real `LTA`, like C's structure, has
  no copy but `LTAcopy`; nothing cloned a surface).
- **`MRISdtr`** frees nothing observable: `CTABfree` only when `ct` is set (no message), the vertex
  and face destructors (`VERTEX_TOPOLOGYdtr`, `VERTEXdtr`, `FACEdtr`, `MRIS_EDGEdtr` (not `gradU`),
  `MRIS_CORNERdtr`) for the in-use places, `lta`/`SRASToTalSRAS_`/`TalSRASToSRAS_` only with
  `free_transform`, `cmdlines[i]` for `i < ncmds` (FS-112's 1,000 kept in both modes, so the
  overflowed count never reaches it), `dist_storage[vno]` for `vno < max_vertices`. Its only callers
  are `MRISfree` and `utils/test/topology_test.c`.
- **`cprints`' 16,384-byte static buffer (FS-119)**: `sprintf(pch_right, " [ %s ]\n", right)` is
  `__sprintf_chk(pch_right, 1, 16384, ...)` in the unit oracle's `mrisurf_base.cpp.o` (the
  official programs import `__sprintf_chk` too): 16,377 bytes print, 16,378 abort with `*** buffer
  overflow detected ***: terminated` before the left column (observed). Callers:
  `mris_curvature_stats.cpp` 449-671, 2422-2431 (surface, label and texture names: user input) and
  `mris_calc.cpp`; recon-all's names are short: no impact known. `cprintd`/`cprintf` cannot overflow.
- **`MRIS_vertexProgress_print` (FS-118)**: `fivePerc = 0.05 * totalVertices` (int) and `avertex %
  fivePerc` is an `idiv` (unit oracle object): SIGFPE for 1 to 19 vertices at the first call, after
  the message and ` [` (observed, `CRASH 8`). Callers: `mrisurf_metricProperties.cpp` 6279, 6330,
  6424 (`MRIScomputeSecondFundamentalFormDiscrete`'s helpers: mris_curvature_stats' discrete
  curvatures) and `mrisurf_topology.cpp` 3188 (`MRIS_facesAtVertices_reorder`); recon-all's
  surfaces have more than 100,000 vertices: no impact known.
- **`MRISallocExtraGradients`** with a negative count: the three `calloc((size_t)n, 4)` overflow and
  fail with `errno` ENOMEM, so `ErrorExit` prints `Cannot allocate memory` first (observed; the port
  sets `g.errno`).
- **`VECTOR_elementIndex_findNotEqual`** returns the 0-based `i` while its comment promises the
  1-based index; no caller in 8.2.0 (nor of `VECTOR_elementIndex_find`, `signum_eval`,
  `MRIScheckForNans`, `MRISget*Array`): kept as written (rule C: nothing can rely on a correction).
- **`edgesIntersect`**: `include/mrisurf_base.h` 268 defines `SPHERE_INTERSECTION` 1, so the
  sphere version and `edgesIntersectStable` are compiled (the "original version" with
  `mrisComputeCanonicalEdgeBasis` is not). In the stable version `(v1->cx + v2->cx) / 2.0` adds the
  two floats in float before widening, and `v2->cx - v1->cx` subtracts in float; the rest is
  double. Only comparisons leave the functions, so the NaN operand order is irrelevant; the probe's
  `edges` (quarter grids for the aligned branch, 1e-5 steps for the stable one) is identical.
- **Not ported here**: `vlst_alloc`, `vlst_free`, `vlst_enough_data`, `vlst_add_to_list`
  (`VOXEL_LIST`, `utils/voxlist.cpp`: fs.volume); `mrisDirectionTriangleIntersection` and
  `mrisAllNormalDirectionCurrentTriangleIntersections` (`MHTacqBucket`: fs.surf's surface hash;
  `triangle_ray_intersect`: `utils/tritri.cpp`); `slprints` (no caller in 8.2.0; the clock and
  `gethostname`, and a NULL `strtok` result for an empty or all-dots host name).
- **The probe's artefact** (not FreeSurfer's): an empty `std::vector`'s `data()` is NULL, which
  `MRISsetRegistrationSigmas` reads as "reset to the defaults"; the probe allocates one more place.

## 12. Queue items 3.1-51 and 3.1-52: the metric properties' three computations (relay 10)

`MRIScomputeMetricProperties(MRIS*)` (`mrisurf_metricProperties.cpp` 1844-1881) reads three
environment variables at every call (no script of 8.2.0 sets any): `FS_FASTER_MP` sends the call to
`MRIScomputeMetricPropertiesFaster` (`mrisurf_metricProperties_faster.cpp`) and returns before the
call counter; otherwise `useOld = FREESURFER_OLD_...` and `useNew = FREESURFER_NEW_... || !useOld`.
The default (`useNew` alone) frees the distances (`MRISfreeDistsButNotOrig`), loads an `MRIS_MP`
(`MRISMP_load(&mp, mris)`, no outputs), computes on it (`MRIScomputeMetricProperties(MRIS_MP*)`,
`_fast.h` 1154) and unloads (`MRISMP_unload(mris, &mp, false)`). `useOld` alone runs
`MRIScomputeMetricPropertiesWkr` (`_slow.h` 711) on the surface; both set: both run and the unload
only compares (`check` true). `MRISMP_copy` and `MRISMP_load`'s `loadOutputs`/`dx` arguments have
one caller, `MRIScomputeSSE_asThoughGradientApplied` (`mrisurf_deform.cpp` 993-1031), which sets
`useNewBehaviour = false;` unconditionally: never reached in 8.2.0 (ported, not probed).

- **The unload never writes the faces' angles back (FS-120).** `MRISMP_unload`'s face loop handles
  `orig_area`, `orig_angle` and the normal as special cases (`ELTX`) and copies `MRIS_MP__LIST_F_OUT`
  by `ELT` only: of that list only `area` is an `ELT` (`normSet`, `norm`, `angle` are `ELTX`), so
  `face->angle` keeps its old value (observed: the probe's dump after `mp` shows the case's angles;
  `MRISMP_copy` does copy `f_angle`, "not so special"; the check mode compares no angle either).
  Readers of `face->angle` after a default computation: `mrisComputeAngleAreaTerms`-type SSE terms
  (`mrisurf_sseTerms.cpp` 2457, the templated 2890), `mrisurf_compute_dxyz.cpp` 572-587,
  `MRISwriteTriangleProperties` (`mrisurf_io.cpp` 266), `geodesics.cpp` 76, `mris_errors`. With every
  computation leaving the angles stale, `MRISstoreMetricProperties` copies them into `orig_angle`, so
  `deltaAngle(angle, orig_angle)` is 0 unless something else (the old or faster computation,
  `MRIScomputeTriangleProperties` called directly, a triangle file) set them: the angle terms of
  `mris_sphere` and `mris_register` see no change. First classed rule A (FreeSurfer's two other
  computations set the angles; the omission is a slip of the generated lists); **changed to rule D
  (the orchestrator, 2026-11-13)**: the stale angles change recon-all's `mris_sphere` and
  `mris_register` results, unmeasured and possibly relied on, so the default keeps FreeSurfer's
  behaviour (`fixed_by_default` false, as FS-35/FS-36) until those ports measure it; the correction is
  `SurfGlobals::fs120_write_face_angles` with `fix` (the angles copied, a notice when one changes);
  `reproduce` leaves them. The hash test's `fs120_the_face_angles_are_written_back_only_on_request`:
  seed 1's 120 `mprop` cases (of the 30-command set since relay 11), no FS-120 notice by default, 33
  noted with the request, 30 of them printing other angles (in the other 3 a later step recomputes
  them; with relay 10's 29-command set: 24 and 21).
- **What the copy never writes (FS-121).** `MRISMP_load` `malloc`s the `V_OUT` and `F_OUT` arrays
  and fills them only with `loadOutputs`. (1) `v_nx/ny/nz` are written by `MRISMP_computeNormals` only
  when a vertex's normal is found (`!count || mrisNormalize(snorm) > 0`); a vertex still pending
  after the fifth trial (NaN or infinite coordinates; or degenerate faces with coordinates so large
  that 0.001 moves round away) keeps the malloc's contents, which the unload copies into
  `v->nx..nz` (and `mrismp_OrientPlane` reads `v_nz`). The old computation leaves such a vertex's
  normal unchanged. (2) `mrismp_OrientPlane` sums `f_area` over all of a vertex's faces, ripped ones
  too, but `MRISMP_computeTriangleProperties` never writes a ripped face's `f_area`: memory contents
  in a plane's vertex area (observed: the official output changes from run to run, e.g. `4453a748`
  then `c1f5912d` for one area; in the check mode it prints `no:3  v->area  30.661219 !=
  25927592685962668213346764849152.000000`). The port starts the copy's normals and face areas as the
  surface's (what the old computation reads), in both modes, with the notice; the probe counts these
  cases, never compares them.
- **The comparison lines (FS-122).** `comparisonWkr` compares with `lhs == rhs`; the unload always
  runs `comparison(-1, 1, mris->N==mp->N)` for `MRIS_MP__LIST_MRIS_IN` and `comparison(vno, v->N,
  mp->v_N[vno])` for `MRIS_MP__LIST_V_IN` (`ripflag`, `whitex..z`, `pialx..z`, `wnx..z`), even when not
  checking: a NaN there prints `no:<vno>  v->whitex  nan != nan  during
  count_MRIScomputeMetricProperties_calls:<n>` (up to 11 per part, the part's counter reset for the
  vertices and the faces) and, once per process, `b <...>/utils/mrisurf_metricProperties_fast.h:335
  needed`; a NaN radius prints `no:-1  1  1.000000 != 0.000000`. The expression text is the macro
  argument as written (`#LHS`), so `cmpAnglesPerTriangle(f->orig_angle,mp->f_orig_angle[fno])`,
  `fNorm->orig_area`, `mris_dist[n]`. Rule A: equal bit patterns are equal; `reproduce` prints.
- **The faster calculator (FS-123, FS-124, FS-125).** `new float[n]` leaves `face_areas`,
  `face_normals`, `face_angles` of ripped faces as memory contents (the face loop `continue`s), and
  the vertex loop sums every face of the vertex (no ripflag test), as `orientPlane`'s vertex loop
  does: memory contents in the vertex areas and normals next to a ripped face; `computeDimensions`
  reads `vertices[0..2]` of a surface with no vertex (`new float[0]`). The port fills 0 (the same
  sums as skipping) and gives an empty surface the default box, in both modes, with FS-123's notice.
  A vertex whose normal has no length is marked by `vertex_areas[vno] = -1`; after the fifth trial
  the loop ends without recomputing, so `transfer` writes area -1 and, for `origarea < 0`,
  `abs(-1)` (the `<cmath>` float `abs`: `andps` in the object) = 1, and the normal of no length
  (rule C, FS-124: an opt-in route; no value is right for a normal that cannot be computed).
  `reduction(+:total_area)` is OpenMP's own reduction (not ROMP's): the per-thread partial sums are
  combined in completion order, so the total's last bits depend on the threads (FS-125, never
  reproduced; the port gives the one-thread sum, faces in order). A vertex whose own face list lacks
  it reads `angles[3]` (the next face's first angle; past the array for the last face) with
  `FS_WEIGHTS_NORMS_BY_ANGLE`: the probe never generates such a list with the weights.
- **Reproducible sums.** The ROMP loops (`romp_for_begin.h`, `ROMP_Distributor_begin/end`,
  `romp_support.cpp` 459-501) sum each of at most 128 ranges from 0 and add the ranges' sums in order
  to the variable's start (`sum = sum + partial`, the accumulator first, as the object shows):
  `MRIScomputeTriangleProperties`' total area (both instances), `MRIScomputeAvgInterVertexDist`'s
  three sums (both, and the faster calculator's), the ellipsoid's and the faster plane's three area
  sums. The other parallel loops are independent per face or vertex (the retry list is sorted with
  `qsort`/`int_compare` of distinct vertex numbers: ascending), so one thread's results are every
  thread count's.
- **Operand orders read from the unit oracle's objects** (`mrisurf_metricProperties.cpp.o`,
  `mrisurf_metricProperties_faster.cpp.o`; `objdump -dr -C`):
  - `x *= -1.0f` is a sign flip (`xorps`) everywhere (face area, normal, angles, a plane's `nz`): a
    NaN's sign flips and it stays signalling. `neg_area += -area` is `neg_area - area` (`subss`); the
    faster `neg_area -= area` likewise.
  - The term comes first (`term + partial`) in the ROMP sums of the total area (triangle
    properties, both orientations, both instances, the faster face loop's OpenMP sum), the negative
    area and its original area (ellipsoid, faster plane and ellipsoid); `Sum2 += d*d` is `d*d +
    Sum2`, `Sum += d` and `N += 1` keep the accumulator first. The float sums of the plane
    orientation: `total = area + total`, `neg = neg - area`, `neg_orig = neg_orig + orig`; a
    vertex's area and normal sums keep the accumulator first, but the faster weighted sum is
    `fn*angle + acc` (the third product `angle*fn`).
  - `mrisFaceAreaNormal`/`mrismp_setFaceAreaNormal`/`mrisNormalFace`/`mrisTriangleArea`'s
    `-v12[1]*v20[2] + v20[1]*v12[2]` is `v20[1]*v12[2] - v12[1]*v20[2]` (no negation; likewise the
    third component), the second component as written.
  - `MRIScomputeTriangleProperties_extracted.h`: `V3_CROSS_PRODUCT`'s first product is `b.z*a.y`;
    `V3_LEN` of the area `sqrt(z² + (x² + y²))`, of `V3_NORMALIZE` `sqrt((y² + x²) + z²)`; the
    normalize's third product `n.z*s` in `MRIScomputeTriangleProperties` and `s*n.z` in
    `MRISMP_computeTriangleProperties` (the only difference of the two instances); `V3_DOT(a, b)`
    `a.z*b.z + (a.x*b.x + a.y*b.y)`; `VectorTripleProduct` out of line (fs.core's order).
  - `MRISMP_computeVertexDistancesWkr`'s plane formula stores `sqrt(zd² + (yd² + xd²))`, as the
    `MRIS` worker (relay 7); the sphere's formula calls `XYZApproxAngle_knownLength` out of line.
  - The faster calculator: the face normal `a x b` with the second component's second product `b2*a0`
    (also in the angles' `b x a`), its length `(x² + y²) + z²`; the corner's `vec_dot(c, fnorm)`
    `c2n2 + (c1n1 + c0n0)` and `vec_dot(a, b)` `(b1a1 + a0b0) + b2a2`; a vertex normal's length and the
    straight-line distance `z² + (x² + y²)`; `moveVertexRandomly`'s hash `f*(2r) - r` (the same
    value as `(HI-LO)*f + LO`) added as `random + pos`; `area /= 2.0` is `area * 0.5`.
- **Callers ported with the computation**: `MRISsmoothSurface`'s last step, `mrisDisturbVertices`,
  `MRISrecenter`, `MRISscaleBrainArea`, `MRISscaleVertexCoordinates`, `MRISscaleBrain` (its
  `cheapAssert(mris_src == mris_dst)`: one surface in the port).
- **Not ported here**: `mrisSampleMinimizationEnergy`, `mrisSampleNormalEnergy`,
  `mrisSampleSpringEnergy`, `mrisSampleParallelEnergy(AtVertex)` and `MRISsampleFaceCoordsCanonical`
  (`_slow.h` 734-1008: the surface hash `MHT` and `MRISsampleFaceCoords`, fs.surf); the rest of
  3.1-51's lines (`mrisurf_metricProperties.cpp` 9465-13617: gradients' averaging, second
  fundamental forms, curvature uses, radii, `MRISbinarizeVolume`, orientation marks, the surface
  checks, smoothing kernels, `MRISclone`, the statistics prints): later relays.

## 13. Queue item 3.1-47, part b: the small file readers and writers (relay 11)

`utils/mrisurf_io.cpp` 64-89 (`mris_readval_frame`, `MRISsetReadFrame`, `MRISgetReadFrame`),
99-211 (`MRISreadTriangleProperties`), 213-275 (`MRISwriteTriangleProperties`), 343-401
(`MRISwriteDists`), 535-584 (`MRISwriteAreaError`), 625-666 (`MRISwriteAngleError`), 668-719
(`MRISwriteCurvatureToWFile`), 2042-2077 (`MRISreadValuesBak`), 2079-2111 (`MRISreadImagValues`),
2113-2146 (`MRIScopyMarksToAnnotation`, `MRISmaxMarked`), 2625-2686 (`MRISwriteAscii`,
`MRISwriteNormalsAscii`), 2794-2853 (`MRISwriteVTK`, `MRISwriteCurvVTK`); `utils/fio.cpp`'s
`fread4`/`fwrite4` (the counts), `utils/utils.cpp` 788-808 (`FileNamePath`), `include/macros.h` 70
(`DEGREES`). Port: `larmorx-freesurfer-surf`'s `src/sfile.rs`; probe command `sfile`.

- **The counts of the triangle-property files (FS-127).** `MRISwriteTriangleProperties` writes
  `fwrite4(mris->nvertices, fp)` (`int fwrite4(int v, FILE *fp)`: the integer's bytes, swapped),
  `MRISreadTriangleProperties` reads `fread4(&f, fp); vnum = (int)f;` (`int fread4(float *v, FILE
  *fp)`: a float): the integer 10's bytes are the denormal 1.4e-44, `cvttss2si` gives 0, so the
  vertex check fails for every written file of a surface with vertices (observed: the probe's `wt`
  then `rt` of one case, `incompatible vertex number in file d/lh.triangle_area`). The only caller
  of the reader is under `#if AVERAGE_AREAS` in `mrisurf_integrate.cpp` 453-456 (0 in 8.2.0), and
  the writer has no caller: neither is reached by recon-all. Rule A (read the writer's integers);
  the conversions are `cvttss2si` (the object code: `cvttss2si 0x3c(%rsp),%r14d` and `%r15d` after
  each `fread4`), so `reproduce` converts through x86-64's `(int)` of the float (NaN and out of range
  -2147483648).
- **The face count is never checked (FS-133).** The reader loops `fno < fnum` over
  `mris->faces[fno]` and `setFaceOrigArea(mris, fno, f)` (the cache entry `fno`), past `nfaces` and
  past `max_faces`. Rule B (refuse a count other than the surface's); `reproduce` keeps writing the
  spare places (the arrays hold `max_faces`, zeroed above `nfaces` by `MRISreallocFaces`) and
  refuses beyond them (writing past them is heap corruption: never reproduced). The probe's
  generator keeps the float counts within the places (a guard would have to parse the file).
- **The angle loop's stale counter (FS-128).** The writer's second loop is `for (vno = 0; vno <
  mris->nfaces; vno++) { face = &mris->faces[fno]; ...}` with `fno == nfaces` from the first loop:
  `nfaces` copies of `faces[nfaces]`'s angles (observed: a spare place's 0.1/0.2/0.3 in the probe's
  first hand case; with `nfaces == max_faces` the bytes after the array, 0.577 three times in that
  build, memory). Rule A. The probe skips (`G`) the writer when `nf == maxf` (memory).
- **The hemisphere before the name (FS-129).** `cp = strrchr(name, '.'); strncpy(hemi, cp - 2,
  2)`: a dot at index 0 or 1 reads one or two bytes before the string. The probe passes every name
  with two NUL bytes before it (`name_tok`), which makes FreeSurfer's hemisphere empty, as
  `reproduce` takes it (observed: `./.triangle_area`). Rule B.
- **Names (FS-126, FS-134).** Measured on the probe (`fssurfio`, linked with the unit oracle's
  libutils, Ubuntu's gcc-8 with its default `_FORTIFY_SOURCE`): `MRISwriteAreaError`'s `strcpy(fname,
  name)` and `MRISwriteDists`'s `strcpy` branch abort at 1,024 bytes (`__strcpy_chk`: `*** buffer
  overflow detected ***: terminated`, signal 6), 1,023 pass; the `snprintf` branches print
  `<__FUNCTION__>: Truncation on line <__LINE__>` (`std::cerr`, the lines of the `cerr` statements:
  126, 174, 236, 254, 361, 369, 377, 384) and open the cut name; `FileNamePath(mris_fname, fpref)`
  (`utils.cpp` 792 `strcpy(pathName, fname)`, unchecked: the destination's size is unknown there)
  overruns `fpref[STRLEN]` for names of 1,024 bytes or more: at 1,100 bytes the function went on
  (the cut message, `could not open <first 1,023 bytes>`), at 2,100 bytes `*** stack smashing
  detected ***` at its return. `MRISwriteDists`' `FileNamePath(mris->fname, path)` cannot overrun:
  `MRIS::fname` is a `FixedSizeArray<char, STRLEN>`.
- **The angle error (FS-130, FS-131).** `error /= (float)(v->num * ANGLES_PER_TRIANGLE)` is inside
  the face loop (`divss` at 0xff, in the loop body); `i = DEGREES(error) * 100.0;` is `cvttsd2si`
  (0x127), after `mulsd` 360, `divsd` 2π, `mulsd` 100 (the error in the destination each time).
  Callers: `mris_errors`, `mris_flatten` (not recon-all).
- **The largest mark (FS-132).** `max_marked = mris->vertices[0].marked;` before the loop from 1
  (which skips ripped vertices); for `nvertices == 0` the array is `realloc(NULL, max_vertices *
  sizeof(VERTEX))`: with `max_vertices` 0 a 0-byte block (observed: 12336, memory), else a zeroed
  place (0). Caller: `mris_make_face_parcellation` (not recon-all).
- **The official build's operand orders** (`objdump -dr -C` of the unit oracle's
  `mrisurf_io.cpp.o`; `<scratch>/D/relay11/io.asm` in the session): the reader's `orig_area += f`
  is `movss orig_area,%xmm0; addss f,%xmm0` (the sum on the left); `v->origarea +=
  getFaceOrigArea(...)` is `addss 0x194(%r15),%xmm0` with the returned area in `%xmm0` (the face's
  area on the left); `MRISwriteAreaError`'s two sums keep the sum on the left (`addss 0xc(%rax),%xmm1`,
  `addss 0xc(%rbx),%xmm0`), then `subss`, `mulss` 100.0f, `cvtsi2ss` of `num`, `divss`, `nint(double)`;
  `MRISwriteCurvatureToWFile`'s `sum += f` keeps the sum on the left (`addsd %xmm0,%xmm5`) but `sum2
  += f * f` is `mulss %xmm1,%xmm1; cvtss2sd; addsd 0x10(%rsp),%xmm1` (the square on the left: seed
  7's one NaN-sign difference before the fix, `stdev = nan` against `-nan`); its `sqrt` is a call
  to the C library's (`R_X86_64_PLT32 sqrt`), made whether or not `DIAG_SHOW` prints the result:
  glibc 2.35's wrapper sets `EDOM` for a negative argument, and a later `ErrorPrintf` of the process
  prints it. The extremes are `minsd`/`maxsd` with the value in the destination: a NaN keeps the
  extreme, as the C comparisons.
- **Not ported here (wait for `mri_identify`, fs.io):** `MRISwriteValues` (its first step is
  `mri_identify(sname)`, which probes the file's contents for every format when the extension does
  not decide) and `MRISwriteAreaErrorToValFile` (its only output goes through `MRISwriteValues`).
  Found while reading it: its loop reads `getFaceNorm(mris, fno)` with `fno` the vertex's face
  **index**, not the face number (`vt->f[fno]`): the original areas of faces 0..num-1 of the
  surface, not the vertex's (for the register when it is ported).
- **Measured (relay 11).** Seed 7, `sfile` alone: 1,000 cases, every comparable one identical with
  `reproduce` (49 counted, not compared: FS-167's memory digits in the readers, FS-06's table
  arctangent in the writer's triangle properties); the default differs in 412, every one with a
  notice. The whole probe, seed 7 (60,000 cases of 30 commands): 59,497 identical with `reproduce`,
  503 counted, not compared (404 `mprop`, 99 `sfile`), the default different only with notices or the
  correctly rounded maths (5 `surf`, 77 `posn`), the port's lines identical under AArch64's NaN
  emulation in both modes (70,295 and 70,313 flips). Seed 1 (900 cases of 30 commands): 894
  identical, 6 `SKIP`; hash `d927ce4b...` passing in debug and release and under `NAN_TRAP_ARM=1`
  with `NAN_TRAP_DIR` set (1,925 and 13,214 NaNs flipped).

## 14. Queue item 3.1-48, part a: per-vertex value files and other formats (relay 12)

What `utils/mrisurf_io.cpp` lines 2861-6287 hold, what was ported (`src/curvio.rs`, `src/formats.rs`,
`src/scanf.rs`; spec part 9, §56-65) and what waits.

- **The probe reaches the file-local functions** (`static` in `mrisurf_io.cpp`: `__mrisreadcurvoldformat`
  has no symbol at all, inlined into its callers; `MRISreadCurvatureIntoArray`,
  `MRISreadNewCurvatureIntoArray`, `__MRISapplyFSGIIread`/`write` are local `t` symbols) through
  `validation/probes/fs-surfio/io_statics.cpp`, which includes `mrisurf_io.cpp` and is compiled with
  that file's own command from the unit oracle's `compile_commands.json` (track A's model,
  `fs-io/gifti_statics.cpp`); the probe then takes every `mrisurf_io.cpp` function from that object.
  Checked: the seed-1 hash of relay 11 (`d927ce4b...`, 900 cases, `sfile`'s 30 included) is unchanged
  with it.
- **FS-136** (`mrisReadAsciiCurvatureFile` line 788): `ErrorReturn(..., "%s could not open file %s.\n",
  mrisReadAsciiCurvatureFile, fname)` passes the function itself to `%s`: `printf` prints the bytes of
  its machine code up to the first 0 (`endbr64`, the six pushes, `mov %rdi,%rbx`, `mov %rsi,%rdi`, `sub
  $0x438,%rsp` up to its `00`), the same in the unit oracle's `mrisurf_io.cpp.o` (`objdump -d`) and in
  the probe's copy. Rule A: the name.
- **FS-138** (`MRISreadNewCurvatureIntoArray` line 5920): `ErrorReturn(ERROR_BADFILE, (ERROR_BADFILE,
  "MRISreadNewCurvatureIntoArray(%s): fopen failed"))`: the `%s` has no argument; `ErrorPrintf` prints
  the `errno` line, then `vsnprintf` reads a pointer from the register of the absent argument: a
  segmentation fault in the probe, every time (what it holds depends on the caller). Reached directly
  by `MRISreadNewCurvatureVector` with a missing file (`MRISreadCurvatureIntoArray` reopens a file it
  has just opened). Rule A; `reproduce` crashes after the `errno` line.
- **FS-137** (`mrisReadAsciiCurvatureFile`): `if (!cp) break;` (the source's own comment: `???should
  check if the vno match???`). Rule B.
- **FS-139, FS-140** (`MRISreadDecimation`): `int k, d, ndec;` — `d` is not initialised, `fscanf(fptr,
  "%d", &d)` leaves it when it fails (FS-140: the count; a stack slot of the frame), each later failed
  `fscanf` leaves the last value (the count for the first vertex); the binary branch's `char c =
  fgetc(fptr)` turns `EOF` into -1, not `'\0'`, so every missing byte is "decimated". Both errors
  return 0 through `ErrorReturn(0, ...)` with an extra argument `d` the format never prints (kept:
  rule C, an error FreeSurfer reports, 0 decimated).
- **FS-141, FS-142** (`MRISwriteGeo`, `MRISwriteICO`): Geo's `int vnos[300000]` is a stack array
  written only for unripped vertices and read for every unripped face's vertices (an unripped face
  of a ripped vertex reads a value never written; more than 300,000 vertices write past it); ICO
  numbers vertices with `actual_vno` but writes `face->v[n] + 1`. The probe skips Geo's case (`G`);
  ICO's is defined and compared.
- **FS-143, FS-144** (`MRISreadVTK` lines 2958-2966): `float x,y,z; fscanf(fp, "%f %f %f", &x, &y,
  &z);` inside the loop, the return value unchecked: the three are stack slots that keep the last
  values assigned (observed: every comparable case with a short vertex identical with the model
  "keep the number read before"); the first vertex's are memory contents (FS-144, skipped).
- **FS-145** (`MRISreadVTK` lines 3061-3076): `cp = fgetl(...)` after `POINT_DATA` and per field, then
  `sscanf(cp, ...)` without a test: `sscanf(NULL, ...)` faults (`CRASH 11` in the probe). **FS-146**:
  `if (fscanf(fp, "%f", &f))` is true for `EOF` (-1), so `f` stays `0.0`. **FS-147**:
  `mris->vertices_topology[vno].num++` on a `uchar` (and the same in the other readers of the
  surface, `mrisReadTriangleFile`, the quadrangle reader, `mrisReadAsciiFile`, `mrisReadGeoFile`:
  their ports will note FS-147 too; `MRISreadOverAlloc_new` then allocates `num` faces per vertex and
  writes one per face: a wrapped count writes past the allocation).
- **FS-148, FS-149** (`MRISbuildFileName_read` lines 5660-5708): `*(dot - 1)`, `*(dot - 2)` before the
  name; `sprintf(fname, "%s/%s%s", ...)` and `strcpy(fname, sname)` into the caller's `char *`
  (unchecked: `_FORTIFY_SOURCE` checks only buffers whose size the compiler sees). The same in
  `__MRISapplyFSGIIwrite`'s `sprintf(file_to_write, ...)`; its and `__MRISapplyFSGIIread`'s local
  `char gii[1024]` is checked (FS-126's abort). The names of `MRISreadCurvatureVector`,
  `MRISreadFloatFile`, `MRISreadNewCurvatureVector`, `MRISreadBinaryAreas` are FS-126's (`snprintf` with
  the `Truncation` line; `strcpy` into a local `char[STRLEN]`: checked, abort) and FS-134's
  (`FileNamePath` into a local `fpref[STRLEN]`, unchecked).
- **`scanf`'s `errno`** (`src/scanf.rs`, `validation/investigations/glibc-scanf-probe/scanf_errno.c`, open): the
  readers' error messages print `errno`, and glibc's `scanf` changes it at the end of the input in
  ways fs.core's `cscan::Call` did not model: a later read of the same call restores the `errno` of
  the first end (so `1e99`'s `ERANGE` is undone by a following directive), the white space before a
  conversion is skipped with `errno` 0, and `inf` looks one character on while `nan` and `infinity`
  do not. Found by the probe: a `nan` ending a curvature line left `errno` 0 in FreeSurfer's
  message; the first model (any conversion that ends the input counts) printed the earlier
  `ENOENT`. The model is the measured behaviour, no glibc code; fs.core's `Call` could take it (for
  track A).
- **The official build's operand orders** (`objdump -dr -C` of the unit oracle's `mrisurf_io.cpp.o`
  and `mrisurf_metricProperties.cpp.o`): `MatlabPlotFace`'s centre `cx += v1->x` is `cvtss2sd
  0x18(%r15),%xmm0; addsd 0x10(%rsp),%xmm0` (the corner on the left), `/ 3` is `divsd` with the sum on
  the left; the normal's end `cx + NormLen * snorm[k]` is `mulsd %xmm4,%xmm5` (`snorm` on the left)
  then `addsd %xmm7,%xmm5` (the product on the left); `MatlabPlotVertex` likewise (`nx * NormLen`, then
  `+ x`). The out-of-line `mrisNormalFace` (the one `MatlabPlotFace` calls; its copies inlined into
  `MRIScomputeNormals` are relay 10's) computes the cross product's second component as `v0[2] *
  v1[0] - v1[2] * v0[0]` (`mulss %xmm3,%xmm2; mulss %xmm1,%xmm4; subss %xmm4,%xmm2`), each product's
  operands the other way round from the source's `v1[0]*v0[2] - v0[0]*v1[2]`; its final normalisation
  sums the squares as `n2² + (n1² + n0²)` (the same value; a NaN sum never divides). Before these,
  13 of 6,000 NaN-heavy `cfile` cases differed (all in the plots); after, none.
- **Taken early from fs.surf** (queue items 3.4-02 and 3.4-03, the same crate): `MRISvalidVertices`
  (`mrisurf_topology.cpp` 306-316) and `mrisValidFaces` (1836-1846), the writers' counts
  (`topology::valid_vertices`, `valid_faces`).
- **What waits, and on which item** (3.1-48's other functions and 3.1-49's `mrisurf_io.cpp` part):
  - fs.io's format identification `mri_identify` (3.1-27: `IDextensionFromName`, `mri_identify`):
    `MRISfileNameType` and so `MRISread`, `MRISreadOverAlloc`, `MRISfastRead`, `MRISwrite`,
    `MRISwrite_new`, `MRISwriteVertexLocations`, `MRISreadVerticesOnly`, `MRISwritePatchAscii`;
    `MRISreadCurvatureFile_getfilename` and so `MRISreadCurvatureFile`, `MRISreadBinaryCurvature`,
    `MRISreadNewCurvatureFile`, `MRISreadMarked`; `MRISwriteValues` (and so `MRISwriteCropped`,
    `MRISwriteAreaErrorToValFile`); `MRISwriteCurvature_getfilename`/`MRISwriteCurvature` (and so
    `MRISwriteMarked`, `MRISwriteArea`); the annotation file names.
  - transform.cpp's `readVolGeom`, `writeVolGeom`, `vg_i_to_r`, `TkrVox2RASfromVolGeom` (3.1-39, track
    A; small: the text block of a surface file's volume geometry) and a stream `rewind`/`fseek` in
    fs.io's `CFile` (track A): `mrisReadTriangleFile`, `__MRISreadQuadrangleFile` (`rewind` for the
    oldest format), `MRISwriteTriangularSurface`, `__MRISwriteQuadrangleFile`,
    `__MRISwriteTriangularSurfaceTags`: the main surface reader and writers. `LTAreadEx` and
    `MRIreadHeader`, `getVolGeom` (3.1-39/3.1-28): `mrisReadTransform`.
  - fs.surf (wave 3.4, this crate): `mrisCompleteTopology` (3.4-03), `mrisCheckVertexFaceTopology`,
    `MRISsetNeighborhoodSizeAndDist`/`MRISresetNeighborhoodSize` (3.1-50's lines: mine), `ICOreadOverAlloc`
    (icosahedron.cpp, 3.4-01), `MRIScopyMRI`/`MRIcopyMRIS` (mrisurf_mri.cpp), `MRISPread` and
    `MRISfromParameterizationBarycentric` (mrisp.cpp), `SetSurfHopList` (`MatlabPlotVertexNbhd`):
    `MRISread`'s completion and `MRISreadParameterizationToSurface`, `MRISwriteField`.
  - fs.io's volume I/O (3.1-28: `MRIread`, `MRIwrite`): `__mrisreadcurvmri`, `MRISwriteField`, the group
    average area of `MRISread`. gifti.cpp (3.1-26: `mrisReadGIFTIfile`, `MRISwriteGIFTI`): the GIFTI
    branches. STL (`mrisurf_io_stl.cpp`, 3.1-49, mine): next.
- **Measured (relay 12).** `cfile` alone, seeds 7, 13 and 17: 2,000 cases each, every comparable one
  identical with `reproduce` (83, 89 and 81 counted, not compared). The whole probe, seed 7 (62,000
  cases of 31 commands): 61,334 identical with `reproduce`, 666 counted, not compared (455 `mprop`, 125
  `sfile`, 81 `cfile`, 5 `metric`), the default different only with notices or the correctly rounded
  maths (71 `posn`, 4 `surf`), the port's lines identical under AArch64's NaN emulation in both modes
  (67,516 and 67,552 flips). Seed 1 (930 cases): 919 identical, 11 `SKIP`; hash `17da0559...` passing
  in debug and release and under `NAN_TRAP_ARM=1` with `NAN_TRAP_DIR` set (2,897 and 12,690 flips).

## 15. Queue items 3.1-48 part b and 3.1-49's STL: the raw surface readers, STL (relay 13)

What was ported (`src/surfread.rs`, `src/stl.rs`; spec part 10, §66-72), the defects found and how
they were decided, from `utils/mrisurf_io.cpp` 3342-3518, 4341-4410, 5387-5492 and
`utils/mrisurf_io_stl.cpp`.

- **The probe reaches the file-local readers** through `io_statics.cpp`'s wrappers (relay 12's
  model): `mrisReadAsciiFile`, `mrisReadGeoFile`, `mrisReadGeoFilePositions`,
  `mrisReadTriangleFileVertexPositionsOnly`, `mrisReadTriangleFilePositions`, `quadCombine`.
  `mrisReadSTL` and `mrisWriteSTL` are external symbols of libutils, declared only in
  `mrisurf_io.cpp`; the probe declares them itself.
- **Unchecked `scanf` calls (FS-151, FS-152).** `mrisReadAsciiFile`: `sscanf(cp, "%d %d\n",
  &nvertices, &nfaces)` unchecked (uninitialised locals: FS-151); per vertex `float x,y,z;
  fscanf(fp, "%f  %f  %f  %d\n", &x, &y, &z, &rip)` unchecked, `rip` a function-scope `int` shared
  with the faces' `fscanf(fp, "%d\n", &rip)`; the face vertices `fscanf(fp, "%d ", &face->v[n])`
  straight into the face (0 from `MRISalloc`'s `bzero`). `mrisReadGeoFile` and
  `mrisReadGeoFilePositions`: `float x,y,z; fscanf(fp, "%e %e %e", ...)` unchecked. The loop
  variables are address-taken stack slots that keep their last values (observed, as `MRISreadVTK`'s,
  FS-143): `vertex 4 x 6` after `vertex 1 2 3` gives `4 2 3`. The first vertex's unread values are
  memory contents (FS-151; counted, not compared). `mrisReadAsciiSTL`: the `v` and `f` cases'
  `float x, y, z` share one set of slots in the official build (`objdump -dr -C` of the unit
  oracle's `mrisurf_io_stl.cpp.o`: both `sscanf` calls pass `0x98(%rsp)`, `0x9c(%rsp)`,
  `0xa0(%rsp)`; observed: `facet normal` with no numbers after `vertex 4 2 3` gets the normal
  `4 2 3`). Decided by rule B (a file whose numbers stop or hold something else makes no sense; the
  readers report success with made-up values): a clear error by default.
- **FS-150**: `cp = fgetl(...)` then `sscanf(cp, ...)` with `cp` `NULL` for a file with no line that
  is not blank or a comment (`sscanf(NULL, ...)`: `strlen(NULL)`, signal 11; observed `CRASH 11`).
  Rule B.
- **FS-153**: `vertices_per_face = nedges / nfaces;` (`int`): `nfaces` 0 (or -1 with `INT_MIN`
  edges) raises SIGFPE (observed `CRASH 8`). Rule B.
- **FS-154**: `mrisReadGeoFile`'s face loop `face->v[n]--; mris->vertices_topology[face->v[n]].num++`
  with no range check: 0 in the file (or a number that cannot be read, or a last vertex without its
  `-`: `fscanf(fp, "-%d\n", ...)` fails at the digit) gives -1, an index above the count writes past
  the array (the probe's small cases did not crash; what the write changes depends on the heap's
  layout). Rule B; counted, not compared.
- **FS-155**: `mrisReadGeoFilePositions` reads `mris->nvertices` coordinates whatever the file's
  counts (it reads them only for the edges-per-face test). `mrisReadTriangleFilePositions` compares
  both counts; rule B, as that reader does.
- **FS-156**: `mriss->vertices = calloc(nvertices, sizeof(SMALL_VERTEX)); if (!mriss->nvertices)`
  tests the count, not the pointer: a negative count's `calloc` fails (`ENOMEM`, observed in the
  next message's `errno` line) and the function returns the surface with `NULL` vertices and the
  negative count; a count of 0 gets the allocation message. Rule B: the message the test meant.
- **FS-147** (relay 12's) holds for `mrisReadAsciiFile` and `mrisReadGeoFile` too (`uchar num`);
  for the STL reader the wrapped count is also the size of the face lists `buildSurface` allocates
  (`calloc(vt->num, ...)`) and then fills with every face: **FS-157**, a heap overflow; rule B,
  counted, not compared.
- **FS-158** (`pointHash`): `int hx = 1000.0f * logf(abs(x) + 1.0f)` is the float `abs` (`andps`),
  `addss`, glibc's `logf` (PLT), `mulss` by 1000, `cvttss2si` (NaN and infinity give `INT_MIN`);
  `imul` by 2017, 1029, 1159 (wrapping), `xor`, then C's `%` by 2^20 (`cltd; shr $0xc; add; and
  $0xfffff; sub`: the remainder keeps the dividend's sign). Finite coordinates give at most
  `1000 * logf(FLT_MAX) = 88722`, products below 2^28: never negative. One or three `INT_MIN`
  terms make the hash negative, and the remainder negative unless its low 20 bits are 0:
  `hashTable[negative]` reads (and, for a new key, writes) the bytes before the vector's buffer.
  The chain never changes which vertex a point is (equality is tested on the coordinates), so the
  port uses a map and computes the index (glibc's `logf`, `larmorx_core::math::logf_glibc`) only for
  the notice. Rule A (the lookup corrected; the result where FreeSurfer is defined unchanged).
- **FS-159**: `buildSurface` reads `vertices[3*faceNo + k]` for every facet; a facet of fewer than
  three corners leaves fewer than `3 * nfaces` entries and the vector's value-initialised `nullptr`
  is dereferenced (`keyPtr->vertexNo`, observed `CRASH 11` with no output). Rule B.
- **FS-160**: `unsigned int fileSizeIfBinary = 84 + ntriangles * 50;` wraps; a file whose size
  matches a wrapped product is read as binary and `readFloat`'s `stream.read` fails past the end,
  leaving the uninitialised `float value` (memory). Rule B. Not generated by the probe (the counts
  involved, about 86 million triangles, would need gigabytes).
- **`mrisReadSTL`'s size test for short files** (no defect): `stlfile.read(header, 80)` and the
  count's `read` on a file of fewer than 84 bytes set `failbit`; `seekg(0, end)` then fails and
  `tellg` returns -1, so `fileSize` is 2^32 - 1, odd, never `84 + 50 n` (even): such files are
  always text, whatever the uninitialised `ntriangles` holds.
- **Not defects, noted**: `mrisReadAsciiSTL` never closes its `FILE` (and its `fopen` is unchecked:
  `mrisReadSTL` opened the file just before); `buildSurface`'s third `ErrorExit` passes `vt->n` (a
  pointer) to `%d`, reachable only when `calloc` of a byte count below 256 fails; the ASCII STL
  reader decides a line by its first character only (`vertices 1 2 3` is a vertex line whose
  numbers cannot be read: FS-152).
- **`mrisReadTriangleFile*`'s `fscanf(fp, "\n")`** after the creator's line also eats count bytes
  that are white space (a vertex count whose first big-endian byte is 9 to 13 or 32: 150,994,944 or
  more vertices); the port does the same through its `scanf` model. Not reachable with real surfaces.
- **Measured.** `sread`: seed 7, 1,000 cases (one ended by the official probe's 5-second alarm under
  the machine's load, identical when rerun alone) and seed 13, 2,000: every comparable case
  identical with `reproduce` (92 and 156 counted, not compared), the default different only with
  notices. `stl`: seed 7, 1,000 cases identical with `reproduce` (105 counted, not compared), the
  default different only with notices. Seed 1 (990 cases of 33 commands): 980 identical, 10 `SKIP`,
  hash `2543d270...` (`tests/fs_surfio_official.rs`), passing under `NAN_TRAP_ARM=1` with
  `NAN_TRAP_DIR` set in debug (7,746 flips) and release (17,227).
  The whole probe, seed 7 (66,000 cases of 33 commands): 65,018 identical with `reproduce`, 982
  counted, not compared (435 `mprop`, 198 `stl`, 151 `sread`, 115 `sfile`, 81 `cfile`, 2 `metric`),
  the default different only with notices or the correctly rounded maths (65 `posn`, 7 `surf`), the
  port's lines identical under AArch64's NaN emulation in both modes (74,230 and 74,272 flips).
- **What still waits** (as §14): `mri_identify` (track A's 3.1-27) for `MRISread`/`MRISwrite` and the
  `*_getfilename` functions (3.1-49's `mrisurf_io.cpp` 6690-6921); `readVolGeom` and friends (track
  C's 3.1-39) and `CFile`'s `rewind`/`fseek` (track A) for `mrisReadTriangleFile`,
  `__MRISreadQuadrangleFile`, `__MRISwriteQuadrangleFile`, `MRISwriteTriangularSurface`,
  `__MRISwriteTriangularSurfaceTags` (3.1-49's `mrisurf_io.cpp` 6314-6689).

## 16. Queue item 3.1-48: the binary triangle and quadrangle files (relay 14)

What was ported (`src/trifile.rs`; spec part 11, §73-77), the defects found and how they were
decided, from `utils/mrisurf_io.cpp` 5319-5385 (`MRISwriteTriangularSurface`), 5494-5636
(`mrisReadTriangleFile`), 6314-6489 (`__MRISreadQuadrangleFile`), 6491-6590
(`__MRISwriteQuadrangleFile`) and 6592-6686 (`__MRISwriteTriangularSurfaceTags`), on track C's
`readVolGeom`/`writeVolGeom` (merged at e6f8c154, with track A's CFile `rewind`).

- **The probe reaches them** through `io_statics.cpp`'s new wrappers (`mrisReadTriangleFile`,
  `__MRISreadQuadrangleFile`, `__MRISwriteQuadrangleFile`: file-local by their forward
  declarations at lines 41, 49-50); `MRISwriteTriangularSurface` is external. Command `tri`
  (fssurfio.cpp; tests/fs_surfio/tri.rs): the environment variables set per case (the creation
  time's replacement always, so the creator line is deterministic; `USER`/`LOGNAME` from the case,
  the probe's own environment has neither: `UNKNOWN`).
- **`SURF_TAG_DEBUG` is 0** (line 37): the space tags' debugging branches are compiled out; the
  readers skip tags 22-24 (`TAGskip`) and print nothing.
- **fs.io's `TAGreadStart` notes FS-49 at every end of file** (`tags::tag_read_start` calls
  `fio::fread_int`, whose short read notes FS-49 although `TAGreadStart` then returns 0 without
  using the number): every surface read would have been counted, not compared. `trifile.rs` has a
  local `tag_start` (4 bytes by `read_bytes`, 0 when the end-of-file flag is set) with the same
  results. Reported to track A (HANDOFF): the note should go where the number is used.
- **FS-346** (`len` -1): `calloc(0, 1)` gives a 24-byte usable block; the triangle reader writes
  `p[-1] = 0` (the chunk header's top size byte, 0 already) then `fread(p, 1, SIZE_MAX)`; the
  quadrangle reader reads first. More than 24 bytes left overflow the block: observed `free():
  corrupted unsorted chunks` and `malloc(): invalid next size (unsorted)` aborts (signal 6) at a
  later allocation. Rule B by default (an error); `reproduce` reads the rest (SKIP).
- **FS-347**: `if (mris->ncmds > MAX_CMDS)` tests after 1,000 lines stored, so the 1,001st goes to
  `cmdlines[1000]`, which is `ncmds` (4 bytes) and `group_avg_surface_area` (4 bytes) in the
  generated field list (`mrisurf_FACE_VERTEX_MRIS_generated.h` 522-524): `ncmds` becomes the
  pointer's low half (+1), the area its high half. Address-dependent (ASLR): both modes end with
  the message; not generated by the probe (1,001 tags).
- **FS-348**: the quadrangle reader's `calloc` result is not checked; `fread(NULL, ...)` faults when
  bytes are left, and `NULL[len] = 0` always: observed signal 11 in every such case.
- **FS-349**: `faces[fno]` is written before `cheapAssert(fno <= mris->max_faces)` (6443); with
  `nVFMultiplier` below 1 the faces past `max_faces` go past the array (observed: the assertion's
  message, no crash first, in the probe's few cases). The port stores none past the room.
- **FS-351, FS-352**: the quadrangle's vertex numbers are 3-byte (never negative) and not checked;
  `vertices_topology[v].num++` for `v` up to `max_vertices - 1` is in the array (defined: counted
  in `reproduce`), beyond it outside (observed crashes; SKIP).
- **FS-353**: the split loop `for (n = 0; n < 2; n++) { if (degenerate(va)) continue; ...; va = vb;
  }` skips the shift with `continue`. The writer's degenerate quadrangle `v0 v1 v1 v2` splits even
  into `v0 v1 v2` / `v1 v2 v1` (kept) and odd into `v0 v1 v1` / `v0 v1 v2` (lost). Rule A: the
  input is FreeSurfer's own; observed in the probe on every odd split of such a quadrangle (61 of
  1,000 cases at seed 13 noted it).
- **FS-354**: `fgets(line, 200, fp)` reads 199 bytes; the writer's line is `created by <USER> on
  <date>\n\n`, so a user name of about 165 bytes or more (or a long replacement time string) leaves
  the line's rest for `freadInt`: text bytes as counts (observed 1,970,632,053 vertices from `uuuu`),
  allocations the machine decides (the probe's box killed them: signal 9). Rule A (the default reads
  to the newline); applied also to `mrisReadTriangleFileVertexPositionsOnly` and
  `mrisReadTriangleFilePositions` (`surfread::triangle_counts`), which read the line whatever
  `TRIANGULARSURFACE_NOEXTRA_READ` says. The probe's seed-1 set makes no such line.
- **Allocations the machine decides** (as fs.io's FS-178): `calloc(len + 1)` of a command line and
  `TAGskip`'s `calloc(len)` fail on this machine above its memory, the port only beyond the largest
  object; the generator keeps odd tag lengths to the last tag (a length read from inside another
  tag's data is text), so every length is either small or beyond the largest object.
- **The space tags**: `vg_i_to_r` and `TkrVox2RASfromVolGeom` of a geometry with a zero voxel size
  are singular; `MatrixInverse` returns `NULL`, `MatrixMultiply(T, NULL)` prints its message and
  returns `NULL`, and the writer exits 1 after `[ERROR] ... couldn't obtain MatrixData` (observed
  identical, 40 cases at seed 17).

## 17. Queue item 3.1-48: the file names and the writer by name (relay 15)

What was ported (`src/names.rs`, `src/readwrite.rs`; spec part 12, §79-83), from
`utils/mrisurf_io.cpp` 2551-2616 (`MRISfileNameType`), 3276-3340 (`MRISwritePatchAscii`), 4279-4340
and 4414-4451 (`MRISwriteVertexLocations`, `MRISwrite`, `MRISwrite_new`), 5226-5317
(`MRISreadVerticesOnly`) and 6690-7000 (the four `_getfilename` functions), on track A's
`mri_identify` and `IDextensionFromName` (merged at cf5c23ba) and `TAGreadStart` without its FS-49
note at the end of a file (c117b9ea: `trifile.rs`'s local `tag_start` of §16 removed).

- **`MRISfileNameType`'s `@`** (lines 2570-2574): `FileNameOnly` already cut the name at its last `@`
  (`utils/utils.cpp` 428-431), so `strrchr(str, '@')` finds one only in a part that held two
  (`a@b@vtk` gives `b`); the comment's "forces the type of the file" never happens, and `*dot = 0`
  changes only the local copy. Rule C (kept, no ID): the readers open the name with its `@`, and no
  program of recon-all or fMRIPrep passes one.
- **`MRISreadCurvatureFile_getfilename`'s `strncmp(cp - 2, ...)`** (line 6801) reads two bytes
  before the name when its first dot is its first byte, one when it is its second (and always the
  first of them: unlike `MRISbuildFileName_read`'s test, `strncmp` starts at `cp - 2`): FS-148's
  text extended. The probe's names have two zero bytes before them (`name_tok`), so the official
  answer is "no hemisphere", as larmorx's in both modes.
- **The curvature writer's and reader's hemisphere tests differ** (lines 6715 and 6801): the writer
  takes a name as naming the hemisphere only when its first dot is its third byte (`lh.x`), the
  reader whenever the two bytes before the first dot are `lh` or `rh` (`xlh.curv`, `white.lh` not:
  first dot). Rule C (kept, no ID): only names with letters before `lh.` differ, which no program
  writes.
- **FS-355** (`MRISreadAnnotation_getfilename`, line 6934): `stricmp(fname_no_path, "lh")` compares
  the whole name, where the writer (line 6856) uses `strncmp(..., 2)`. A name such as
  `lh.aparc.annot` without a folder becomes `<folder>/../label/lh.lh.aparc.annot`, not found; the
  fallbacks then try `<that>.mgz` and the name in the program's folder, and otherwise the reader
  fails on `lh.lh.aparc.annot.annot`. Rule A: the default uses the writer's test (the first two
  letters, case matters); `reproduce` FreeSurfer's (with fs.core's `stricmp`, FS-11 for long names).
  A name of exactly `LH` (or `Lh`) is the one case where the default adds a hemisphere FreeSurfer
  does not.
- **FS-356**: `FileNameOnly` and `FileNamePath` copy into the callers' `char[STRLEN]` with an
  unchecked `strcpy` (`utils/utils.cpp` 416-418, 792; the destination is a pointer there, so
  `_FORTIFY_SOURCE` cannot check it): a part of 1,024 bytes or more writes past the buffer on the
  caller's stack. Observed: crashes (counted, not compared). larmorx takes the part whole in both
  modes (as FS-134 for the triangle-property files).
- **FS-126's checked copies**: `strcpy(fname, sname)` into a local `char[STRLEN]` (lines 6819,
  6896, 6953) and `strcat(fname, ".annot")` (lines 6908, 6978) are checked by the official build
  (`__strcpy_chk`, `__strcat_chk`): `*** buffer overflow detected ***: terminated`, signal 6, as
  FS-126's other copies; the `.mgz` fallback's `strcpy(fname, tmpstr)` (line 6964) likewise. The
  snprintf truncation messages carry the lines of the `std::cerr` statements (6720 ... 6969).
- **`MRISwrite`'s old behaviour** (`MRISwrite_old`, lines 4453-4573) sits behind `useOldBehaviour =
  false` with no way to set it: not reachable, not ported (likewise `MRISreadOverAlloc_old`).
  `chklc()` is the licence check (fs.core's `chklc`: no key needed); the probe sets
  `SURFER_SIDEDOOR` so the official build skips it.
- **GIFTI**: `MRISwrite_new`'s type 7 calls `MRISwriteGIFTI` (gifti.cpp, the surface part of queue
  item 3.1-26, this track's next piece); until it is ported the branch panics with a message. A
  binary surface name with `FS_GII=.gii` reaches it too (the name gains `.gii`), so the probe's
  `swr` command sets no `FS_GII` and writes no `.gii` name.
- **`MRISreadVerticesOnly`** never closes a quadrangle file (lines 5263-5314: no `fclose` on that
  path): a descriptor leak only; larmorx closes it. Its test `if (!mriss->nvertices)` (line 5285)
  checks the count, not the allocation: 0 vertices gives `could not allocate surface`. The old format
  (no magic number) is read as floats, as `__MRISreadQuadrangleFile` reads it (§16).

## 18. Queue item 3.1-48: `MRISread` (relay 16)

What was ported (`src/readwrite.rs`, `src/nbhd.rs`, `src/ico.rs`, `metric::average_radius`,
`coords::scanner2tkr` and `tkr2scanner`; spec part 13, §85-91): `utils/mrisurf_io.cpp`
3519-3791 (`MRISreadOverAlloc`, `MRISreadOverAlloc_new`), 4214-4277 (`MRISfastRead`, `MRISread`),
4617-4750 (`mrisReadTransform`, `MRISreadTransform`, up to its file test); fs.surf's pieces taken
early (decided 2026-11-13): `utils/mrisurf_topology.cpp` 33-176 (`shouldReportWkr`,
`mrisCheckVertexVertexTopologyWkr`), 360-410 (`mrisAddEdgeWkr`, `mrisAddEdge`), 818-875
(`MRIS_setNsizeCur`, `resizeVertexV`), 953-992 (`MRISresetNeighborhoodSize`), 1088-1488
(`MRISfindNeighborsAtVertex` with `_new`, `_newWkr` and `_old`), 1850-1883
(`mrisCountAttachedFaces`, `mrisCanAttachFaceToVertices`), 2093-2157 (`mrisAddFaceToVertex`,
`mrisAttachFaceWkr`, `setFaceAttachmentDeferred`, `mrisAttachFaceToEdges`,
`mrisAttachFaceToVertices`), 2522-2662 (`mrisCompleteTopology` with `_new` and `_old`);
`utils/mrisurf_metricProperties.cpp` 4249-4347 (`MRISsetNeighborhoodSize`,
`MRISsetNeighborhoodSizeAndDist` and their worker), 11485-11535 (`MRISaverageRadius`);
`utils/icosahedron.cpp` 1715-1845, 1866-1938 (`ICOtoMRIS`, `ICOtoScaledMRIS`, `ICOreadOverAlloc`,
`ICOread`, `read_icosahedron`); `utils/mrisutils.cpp` 2375-2418 (`MRIStkr2Scanner`,
`MRISscanner2Tkr`). `mrisCheckVertexFaceTopology` is `returnTrue()` (`include/mrisurf.h` 2199).

Waiting outside the track (placeholders that stop with a message): `LTAreadEx` and `MRIreadHeader`
(track C, fs.volume's 3.1-39 and 3.1-28) for `mrisReadTransform` when
`<surface folder>/../mri/transforms/talairach.xfm` exists; `MRIread` and `MRIScopyMRI` (track A)
when `<surface>.avg.area.mgh` is readable; `mrisReadGIFTIfile` on an existing file (this track's
gifti.cpp 213-2857). A GIFTI name that cannot be opened is ported (gifticlib's `** failed to open
GIFTI XML file '<file>'` and `mrisReadGIFTIdanum: ERROR reading gifti <file>`, both on standard
error): `MRISread` of any missing binary surface name reaches it (`__MRISapplyFSGIIread` makes the
name `<name>.gii`).

- **The old reader** (`MRISreadOverAlloc_old`, lines 3793-4212) sits behind `useOldBehaviour =
  false` (as `MRISwrite_old`, §17): not reachable, not ported.
- **An icosahedron name returns early** (lines 3559-3567): the surface `ICOreadOverAlloc` made is
  returned before the name, hemisphere, face-list rebuild, `mrisCompleteTopology`, box, distances,
  normals, Talairach transform, radius and stored positions: such a surface has an empty name,
  FreeSurfer's default hemisphere and no stored positions. Rule C (kept, no ID): FreeSurfer's
  programs read their `ic<n>.tri` files with `ICOread`, which does the same.
- **FS-359, the old format** (version 0, no magic number): `__MRISreadQuadrangleFile` keeps each
  vertex's face list from the file and adds the faces it reads to the same one-byte count (lines
  6376-6386 and 6437), and `MRISreadOverAlloc_new` rebuilds the lists only for `version < 0` (line
  3686): the place loop and `mrisCompleteTopology_old` then read `f[]` past its end (the old reader
  did the same). Rule A: by default the lists are rebuilt from the faces as for every other
  format; `reproduce` keeps the file's lists, the entries past them zeros (deterministic stand-in;
  counted, not compared).
- **FS-360**: after a reader whose one-byte face count wrapped (FS-147 reproduced), the rebuild's
  `calloc(num)` is too small and `f[num++] = fno` writes past it (lines 3686-3716). Modelled as a
  growing list (counted, not compared). By default FS-147 refuses such files first.
- **FS-351 then a segmentation fault**: a quadrangle face vertex at or above the vertex count
  (within the room) has no face list (`f` stays `NULL` past `nvertices`), so the rebuild faults;
  observed as `CRASH 11`. `reproduce` ends with exit status 139 (FS-351 noted); the default refuses
  the file in the quadrangle reader.
- **A surface without edges fails an assertion**: with no faces (or no vertex with a neighbour),
  `mrisComputeVertexDistances` makes no distance array, `dist_alloced_flags` stays 0 while
  `dist_nsize` becomes 3, and `MRISsetNeighborhoodSizeAndOptionallyDist`'s check (line 4260,
  `mris->dist_nsize == 0`) fails: observed for ASCII, quadrangle, triangle, STL and movie.byu files
  without faces. FS-03's rule (status 1 by default, the fault with `reproduce`); no new ID.
- **Ripped vertices** (the ASCII format's fourth number): the 3-hop search asserts `!v->ripflag`
  (line 1246) at the first ripped vertex in vertex order. Before it, FS-357: a vertex with a ripped
  vertex among its cached neighbours sets `nsize = ringLinks` but keeps `vnums[ring]` at the cached
  count (lines 1286-1296, 1314-1345), so the next ring scans `vlist` entries this call never wrote
  (the caller's stack array: the previous vertex's list in practice), and the cache keeps `vnum`
  while `v[]` is reallocated shorter. Rule A: by default the ring ends where it was filled;
  `reproduce` reads the caller's list as the previous vertex left it (zeros at first) and list
  entries past a reallocation as 0 (counted, not compared).
- **`mrisCompleteTopology_new`** (set by the environment variable of that name, read once): it
  attaches every face again with `mrisAttachFaceToVertices`, whose
  `cheapAssert(mrisCanAttachFaceToVertices(...))` (line 2111) fails as soon as an edge already has
  two faces: every closed surface fails; observed. A face with a repeated vertex fails line 1873
  first. Ported as written.
- **`MRISfindNeighborsAtVertex_old`** (set by the environment variable): prints `<file>:1426
  checking marks initially clear` once, checks every vertex's mark on every call (quadratic), and
  for `nlinks` beyond `mris->nsize` returns the rings without filling the cache, so
  `MRISresetNeighborhoodSize(mris, 3)` then fails `MRIS_setNsizeCur`'s assertion (line 821) on the
  first unripped vertex; observed. Its `nlinks == 3` case within the size sets `vt->vtotal` and
  returns 0 (line 1449: `vt->vtotal = vt->v3num` where `vtotal = ...` was meant), leaving marks
  set; FS-358 for its unchecked writes past the caller's 1,024 entries (not reached by the probe).
  With both variables set the two are compared (`Testing MRISfindNeighborsAtVertex`).
- **More than 1,024 vertices within 3 hops** (the probe's tree of 1,321 vertices): the new search
  prints `MRISfindNeighborsAtVertex: vno:0 has 1320 neighbours, but listCapacity is 1024`, searches
  again printing every vertex found, runs `mrisCheckVertexVertexTopologyWkr(..., true)` and fails
  `cheapAssert(false)` (line 1409); observed identical. The search's set (`tempForEachThread[0]`,
  a static per thread) is cleared only for the listed entries, so vertices found past the capacity
  stay marked into the second search: modelled (`SurfGlobals::find_nbrs_status`).
- **`MRISaverageRadius`'s operand order** (the unit oracle's object code): the box with
  `minsd`/`maxsd` (the same answers as the C comparisons, NaNs included), the centre
  `(lo + hi) * 0.5` (GCC's multiplication for `/ 2.0f`), each distance `sqrt((x·x + y·y) + z·z)`
  with `x·x` the destination, `radius += d`, then `radius / n`; 0 / 0 (the default NaN) without
  vertices.
- **The icosahedron reader** (`read_icosahedron`): FS-362 for its numbers: a vertex count or face
  count `sscanf` cannot read (the variable stays uninitialised; at the end of the file `line` still
  holds the line read before, so the face count may be a vertex line's first number), a vertex or
  face number outside the count (written outside `calloc`'s array), an unread or zero face vertex
  (`f->v[n] = -1`: `vertices_topology[-1]`). Rule B: refused by default
  (`read_icosahedron(<file>): ...`, then `ICOreadOverAlloc`'s `could not open file`); `reproduce`
  skips the write, or ends as a segmentation fault (status 139) for a face vertex beyond the room
  (counted, not compared). A negative count fails `calloc` (`read_ico: could not allocate vertex
  list`, with `errno` ENOMEM: `error: Cannot allocate memory` first; the face count's message is the
  same text). FS-361 for `ICOtoScaledMRIS`: the neighbour list is sized `vnum / 2` with `vnum`
  counted 2 per face, so a vertex with more neighbours than faces (any surface that is not closed,
  or one with a repeated face vertex) writes past it (line 1788); the one-byte `num` wraps past
  255 faces (line 1756). Rule A for the lists (they grow, in both modes, noted); a vertex of more
  than 255 faces is refused by default (`ICOread: vertex <v> is in more than 255 faces`).
- **`mrisReadTransform`**: `FileNamePath(mris_fname, fpref)` into `char fpref[300]` (line 4620):
  an unchecked `strcpy` of the whole name (`utils/utils.cpp` 792), so a surface name of 300 bytes
  or more writes past it: FS-356 extended (the name is taken whole in both modes; observed
  crashes counted, not compared). `FileExists` opens the file (a folder of that name counts).
- **`MRISread`'s statics** (`mrisCompleteTopology`'s `use_new`, `MRISfindNeighborsAtVertex`'s
  `use_new`/`use_old` and call count, `_old`'s first-call line, the search's set, `modVnum`'s and
  `mrisAddEdgeWkr`'s largest counts, the vertex-vertex check's two variables) live in
  `SurfGlobals`, so two reads in one process behave as FreeSurfer's (the probe's cases with two
  reads). `MRISsetNeighborhoodSizeAndOptionallyDist`'s `static int count, limit` never prints
  (`limit` is 0), `MRISfindNeighborsAtVertex`'s `interestingLaterTime` likewise.
- **Timeouts**: with `TRIANGULARSURFACE_NOEXTRA_READ` set, a triangle file that has its creator's
  line gives counts of billions read from its text; the official probe then runs past its 5-second
  alarm (FS-354's family, as `tri` found): `srd` does not set that variable.

## 19. Queue item 3.1-48's transform and 3.1-50 part b's first group (relay 17)

**`mrisReadTransform` (mrisurf_io.cpp 4618-4745) on track C's `LTAreadEx`.** recon-all's subjects
reach neither `MRIreadHeader` call: their `talairach.xfm`'s second line is `% avi2talxfm` (no volume
named: `mincGetVolInfo` gives two invalid geometries) and their surfaces carry a valid geometry (the
source centre is taken from it). The `fprintf` of the warning promotes the `float` centres (`%f`);
`FZERO` compares the `float` difference's absolute value (`andps`) with glibc's `FLT_EPSILON` as a
`float` (`comiss` with the object's constant 0x34000000, 2^-23: macros.h's 1e-5 is not used). `USE_AVERAGE305`'s centre literals are `double` constants stored into
`float`s. Found by `srd` seed 13: `mrisReadSTL`'s `std::ifstream` that cannot open leaves `errno`
(`ENOENT`), which a later `ErrorPrintf` prints (`No such file or directory`) first.

**3.1-50 part b, first group (`props.rs`).** Compiled operand orders (objdump of the unit oracle's
`mrisurf_metricProperties.cpp.o`; they decide which NaN's payload a result carries):
- Every `sqrt(SQR(a.x - b.x) + SQR(a.y - b.y) + SQR(a.z - b.z))` of this group (the vertex-spacing
  statistics' five cases, `MRIScomputeTotalVertexSpacingStats`, `MRISfindClosest*Vertex`,
  `FACES_commonEdgeLength_find`'s `V3_LEN`, `MRISprintTessellationStats`) is `dz² + (dx² + dy²)`,
  `sqrtss` (no call: the sum is never negative).
- `mrisCalculateFaceCentroid`: `(v1 + v2) * 0.5f`, then `(m + v0) * 0.5f` (the division by 2.0f
  folded into a product, the same value; `m` the destination of the second sum).
- `mrisComputeTangentPlanes`: `e1 = n x v` with the first product of x as `v.z n.y` (as fs.mp's
  triangle properties); `e2 = n x e1` with x as `e1.z n.y - e1.y n.z`; `V3_NORMALIZE` as
  `sqrt((y² + x²) + z²)`, then `x s`, `y s`, `s z`; `V3_LEN_IS_ZERO` as `(x² + y²) + z²` widened;
  `VectorLen` out of line (`(0 + x²) + y² + z²`); the `V3_LEN(v_e1) < 0.5` test as `z² + (x² + y²)`
  (only a `DiagBreak`).
- `MRIScomputeFaceAreaStats`: `area = (double)f->area * area_scale`; min and max as `minsd`/`maxsd`
  (the same as the comparisons, NaN keeping the old value); the vertex-spacing statistics'
  `dist *= dist_scale` with `dist_scale = 1.0f` folded away; their `min_dist` as `minsd`.
- The two variances' `sqrt` is glibc's call: a negative value (rounding) sets `errno` to `EDOM`,
  printed by a later error (`Numerical argument out of domain`, found by `mpb` seed 7).

**Defects.** FS-363: `mrisComputeOptimalPlane` (no caller in FreeSurfer 8.2.0) sums the unripped
positions into `xc`, `yc`, `zc`, then its second loop's initialiser sets them back to 0 and fills the
scatter matrix from every listed vertex, ripped ones too, and returns `xc = yc = zc = 0`.
FS-364: `MRIShistoThresholdCurvature` (mris_curvature's `-thresh`, which recon-all uses: `mris_curvature
-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 ?h.inflated`): `curv_scale = 999 / (max - min)`
is infinite when every unripped curvature is equal (or the range starts at 1000/-1000 with all
curvatures equal to the start), `curv_scale * 0` a NaN, `nint(NaN)` `INT_MIN` (FS-12): `counts[bin]++`
writes 8 GiB before the array (a segmentation fault, `CRASH 11` in the probe); likewise a NaN or
infinite curvature. Not a defect: `VERTICES_commonInFaces_find` with three common vertices writes
element 3 of its 3-vector (within it).

**Probe.** `mpb` (fssurfio.cpp `mpb_case`, tests/fs_surfio/mpb.rs): a surface read by `MRISread`;
`MRISread` leaves `orig_area` 0, so the face-area statistics' scale is 0 and every area 0 unless the
case sets it (half the cases do; the long-edge lines of `MRISprintTessellationStats` need it and the
meshes scaled by 12, one case in five).

## 20. Queue item 3.1-50 part b's second and third groups (relay 18)

Ported: `src/props2.rs`, `src/props3.rs`, `src/props4.rs` (PROVENANCE rows `props2` to `props4`);
behaviour in `specs/freesurfer-surfio.md` §96-98. Operand orders read from the unit oracle's
`mrisurf_metricProperties.cpp.o` and `tritri.cpp.o` (objdump; `<scratch>/D/relay18/fn.sh` and `ar.sh`
print one function), where a NaN's payload can reach an output:

- `project_point_to_plane` (tritri.cpp): `SCALAR_MUL(e1, 1.0 / norm, e1)` expands to `v[0]*1.0 /
  norm` (the macro's argument is not parenthesised): a division, GCC folding the `* 1.0`; `tmp =
  e1 * d1` with the third element as `d1 * e1[2]`; `d2 = DOT(e2, point)` as `(p1 e2_1 + p0 e2_0) +
  p2 e2_2`; `proj = (e2 d2 + e1 d1) + V0`.
- `face_barycentric_coords`: `x1` as `e1.z V0.z + (e1.y V0.y + e1.x V0.x)`, `x2` as written with
  `e1` first in each product, `x3` as `(e1.y V2.y + e1.x V2.x) + e1.z V2.z`, `y1` as `(e2.y V0.y +
  e2.x V0.x) + e2.z V0.z`, `y2` as `V1.z e2.z + (e2.x V1.x + V1.y e2.y)`, `y3` with the corner first;
  `l1`'s numerator as `(x3 - x2)(y - y3) + (y2 - y3)(x - x3)`.
- `MRISsampleFaceCoords`: `(double)xv * l + (double)px` per axis; `MRISsampleFace`: `val + val_k
  l_k`; `MRISsampleFaceNormal`: the distance as `sqrt(dz² + (dx² + dy²))`, `dtotal` as `d + dtotal`,
  `2 d` as `d + d`, the sums as `nx w + px`, `ny w + py`, `w nz + pz`.
- `MRISrmsTPHeight`: `dot` as `x nx + y ny + z nz` (the offset first), the sum as `dot²/d + sum`.
- The analytic distances: the straight distance as `sqrt(zd² + (xd² + yd²))`; the circumference
  from `sqrt(z² + (x² + y²))`; `circumference * angle` as `angle circumference`.
- `MRIScomputeHausdorffDistance`: `-a + b` compiled as `b - a` (the zero's fraction), the second
  product test as `v.val2 vn.val2`, the val2 crossing's term as `|v.val| dist + |vn.val| (1 - dist)`.
- `MinDistToTriangleBF`: `l1 + l2` as `l2 + l1`; `r` for x and y as `(p1 l1 + p2 l2) + p3 l3` with
  the corner first, for z as `l3 p3.z + (l1 p1.z + l2 p2.z)`; `d` starts as `pr0² + 0.0`.
- The three face normals of a set (out-of-line `.isra` clones): `v0 = P(n) - P(n0)`, `v1 = P(n1) -
  P(n)`, unit by `(x² + y²) + z²`, the cross product as `v0.y v1.z - v1.y v0.z`, `v0.z v1.x - v1.z
  v0.x`, `v0.x v1.y - v1.x v0.y` (the source writes `-v1[1] v0[2] + v0[1] v1[2]`: GCC turns `-a + b`
  into `b - a`). The vertex normals of a set inline `mrisNormalize` as `sqrt(z² + (x² + y²))`;
  `MRIScomputeNormal`'s copy keeps `(x² + y²) + z²`.
- `MRISmeasureCorticalThickness`: the starting distance as `sqrt(dz² + (dx² + dy²))` in both passes,
  the final mean as `(min_dist + curv) * 0.5`.
- `mrisTrackTotalDistance(New)`: `nc + curv`; the total variations and the curvature error:
  `delta² area` (the area last), `var + term`.

**Defects.** FS-366: `face_barycentric_coords`' degenerate branch writes `*pl1 = *pl2 = *pl3 = 1 /
3` (integer division: 0) where the other degenerate branch writes `1.0 / 3`; `MRISsampleFace` uses
the coordinates whatever the answer (0 for such a face), `MRISsampleFaceCoords` replaces them by a
third. FS-367: `MinDistToTriangleBF`'s loops advance by `dL` with no check: 0, a negative step, or
one below half an ulp of the loop variable never ends (the probe's 5-s alarm, `CRASH 14`); its only
caller passes 0.2. FS-368: `MRIScomputeSurfaceNormals` calls `MRISsaveVertexPositions(mris,
TMP_VERTICES)` first and `MRISrestoreVertexPositions(mris, which)` last (not `TMP_VERTICES`):
the surface's current positions are left at the set `which`. Its callers (mris_deform, and
`MRISminimizeThicknessFunctional`, which calls it for the white then the pial set and so continues
from the pial positions) may rely on it: rule D, kept by default, the correction on request.
FS-369: its `nx`, `ny`, `nz` are declared once outside the vertex loop; `MRIScomputeNormal` returns
`ERROR_BADPARM` without writing them for a vertex whose faces are all ripped, so that vertex gets
the previous unripped vertex's normal (0 for the first). FS-370: `vlist[100000]` and
`nbr_count[100]` on the stack in the three searches: a size of 100 prints `nbr_count[100]` (a
stack word: `7 vertices at 100 distance` observed); a ring of 100 or more writes it. FS-371:
`vertices[1000]` in `containsAnotherVertexOnSphere`.

**Not ported yet (waiting on other items):** `computeVertexPseudoNormal` (mris_fix_topology's
defect code; with fs.surf's topology items), the discrete curvatures (`FACES_Hcurvature_determineSign`
to `MRIScomputeSecondFundamentalFormDiscrete`, 5945-6473: they need fs.surf's
`MRIS_facesAtVertices_reorder`, `FACE_vertexIndexAtMask_find`, `MRISdilateMarked`), the MHT users
(`MRISmeasureDistanceBetweenSurfaces`, `MRISdistanceBetweenSurfacesExact`, `ClosestVertex`), the
LABEL user `MRIScomputeAllDistances` (`MRISdistanceTransform`), the ashburner energies
(`INTEGRATION_PARMS`), the HISTOGRAM distributions and the MRI samplers (8419-8837).

**Probe.** `mpc` (fssurfio.cpp `mpc_case`, tests/fs_surfio/mpc.rs): `MRISmakeDistOrig` for every
vertex first (zeroed, so no uninitialised original distance is read); `FREESURFER_SEED` always set
(the disturbance's `randomNumber`); a vertex without neighbours keeps a null distance array (the
port's `None`, read as empty).

## 21. The discrete curvatures, the pseudo-normal and the transform's volumes (relay 19)

Ported: `src/discrete.rs` (PROVENANCE row `discrete`); behaviour in `specs/freesurfer-surfio.md`
§99-101. Operand orders read from the unit oracle's `mrisurf_metricProperties.cpp.o` (`objdump -dr
-C`, relocations included: `<scratch>/D/relay19/fr.sh` and `fx.sh` print one function's arithmetic
and calls with their targets):

- **`acosf`, not `acos`.** `computeVertexPseudoNormal`, `VERTEX_faceAngles_determine` and
  `FACES_angleNormal_find` call `acos` (or `acosf`) of a `float`; the object code calls `acosf` in all
  three (C++'s `acos(float)` overload). glibc's `acosf` differs from the correctly rounded one on
  0.25 % of floats (`docs/findings/freesurfer-libm.md` §3): `reproduce` takes
  `larmorx_core::math::acosf_glibc`, the default the correctly rounded `larmorx_core::math::acosf`
  (CORE-MATH's `cr_acosf`, through `Libm::acosf`, since relay 21; until then `acosf_cr`: CORE-MATH's
  `acos` in double rounded to float except at the two midpoints `validation/investigations/acosf-
  double-rounding/` found, equal to `cr_acosf` on every float in [-1, 1]). The probe's default differs from the official build only there (with
  glibc's `acosf` put into the default by hand: 0 of 1,000 seed-7 `mpd` cases differ).
- **`MAX`/`MIN` in the pseudo-normal.** `MAX(0.0, MIN(1.0, F_DOT(v1, v2) / NORM3(v1) / NORM3(v2)))`
  takes `macros.h`'s `MAX(a, b) ((a) >= (b) ? (a) : (b))` (included before `mrisurf_base.h`, whose
  own `MAX` is `#ifndef`'d away): the code tests `0 >= r` (`comiss` with `jb`, taken for an unordered
  pair), so a NaN `r` stays a NaN (`mrisurf_base.h`'s `MAX` would give 0). The macro expansion
  evaluates the ratio up to three times; GCC keeps the values but repeats the `sqrtf` errno calls
  (never reached: the squares' sums are not negative). Ratio: `(dot / |v1|) / |v2|`; `dot` in C order;
  `|v| = sqrt(z² + (x² + y²))`; the sum `norm += alpha n` as `n alpha + norm`.
- **`VERTEX_faceAngles_determine`**: `|apex| = sqrt(z² + (x² + y²))`, `|face| = sqrt((x² + y²) + z²)`,
  their product `|face| |apex|`, the dot `(fy ay + fx ax) + fz az`; the limits `r > 1 → 1` and
  `maxss(-1, r)` (`-1 > r ? -1 : r`, a NaN kept). `errno = 0` before each face: the probe found it (a
  later `ErrorExit` prints no `strerror` after this function has run, though `MRISread` left `errno`
  at ENOENT); the port sets `Globals::errno` there.
- **`FACES_angleNormal_find`**: `|i| = sqrt(z² + (x² + y²))`, `|j| = sqrt((x² + y²) + z²)`, the
  product `|j| |i|`, the dot in C order, the sign multiplied as `acosf(r) * (float)sign`. Its
  `DebugEnterFunction` is compiled in (`xDbg_PushStack` and friends): no output (`xDbg_gbOutput` is
  false).
- **`FACES_Hcurvature_determineSign`**: `V3_SCALAR_MUL(.., sign, ..)` folded: `* 1` gone, `* -1` a
  sign flip (`xorps`); the lengths `sqrt(z² + (x² + y²))`; the result `dA > dN` (`seta`), so a NaN
  gives -1. Only ±1 leaves the function, so NaN payloads never matter here.
- **`MRIS_discreteKH_compute`**: `3 / f_faceAreaSum` in `float` (the 3 an `int`), then `(double)q *
  (2π - D)`; `0.75 / A` in `double`, then `S * q`; the area, deficit and normal sums as `A + area`,
  `D + angle`, `θ e + S`; `Ktotal = (K area) + Ktotal` in `double`; the extremes compared in `double`
  and stored as the `float` K and H.
- **`MRIS_discretek1k2_compute`**: all `float`: `H H - K`, `sqrtf`, `H ± s`; `k1` by `cmpless`
  masks, `k2` by `comiss` + `jb`: the C semantics (a NaN gives `B` for both).
- **FS-372**: `FACES_aroundVertex_reorder`'s loop reads `I = order[i + 1]` from a vector whose
  unwritten entries hold -1, so after a step that places nothing it indexes `pFaceIndex[-1]` (the
  `int` before `vt->f`: with glibc's `malloc`, the high half of the chunk's size word, usually 0, so
  in practice the surface's face 0) and may write `order[i + 2]` past the vector (`rptr[nfaces + 1]`,
  the word after the row pointers): undefined. Every walk that fails does so (a failing step is always
  followed by another while `packedCount < nfaces`); a closed manifold's walks never fail.
- **FS-373**: `FACE_vertexIndexAtMask_find` returns -1 for a face whose three vertices are all among
  the shared two (a face naming a vertex twice), and the caller reads `vertices[-1]`.
- `MRIS_Hcurvature_determineSign` is not declared in FreeSurfer's headers: the probe declares it
  (outside its anonymous namespace, so the name links to the library's).
- **The transform's volumes** (`mrisReadTransform` → `LTAreadEx` → `mincGetVolumeInfo` and
  `mri/orig`): `MRIreadHeader` names a volume by its extension; `mri_identify` has no content test
  for MGH (`is_mgh` compares the whole name, FS-223), so a regular `mri/orig` without an extension is
  read only when another recognized format's content test accepts it; MGH, NumPy and the formats
  fs.io has not ported then give "not ported yet" in the port, a known gap that recon-all never meets
  (`mri/orig` is a folder there). The probe writes MGH bytes or random bytes there: always `could not
  determine type`. `mghRead`'s `Could not find the direction cosine information ... please provide the
  information in <absolute path>` names the work folder: both probes write it `<w>` (`fssurfio.cpp`'s
  parent replaces its `workdir`; the port's `Ctx::work`).

## 22. Queue item 3.1-51's rest: curvature choices, the second fundamental form, the gradients' averaging, the surface bookkeeping (relay 20)

Ported: `src/props5.rs` to `src/props8.rs` (PROVENANCE rows `props5` to `props8`); behaviour in
`specs/freesurfer-surfio.md` §102-107. Operand orders read from the unit oracle's
`mrisurf_metricProperties.cpp.o` (`<scratch>/D/relay20/fr.sh`, `fx.sh`; the OpenMP-outlined loops
`MRISaverageGradients(MRIS*, int) [clone ._omp_fn.29]` and `mrisAverageSignedGradients ... ._omp_fn.34`):

- **`MRIScomputeMeanCurvature`**: `u = (e1x yx + e1y yy) + e1z yz` with `e1`'s element the
  destination (`mulss` into the matrix value), likewise `v`; `rsq = u u + v v`; `z = vz nz + (vy ny +
  vx nx)` (the offset's element the destination, the sum from the end); `H += q`; `0.5f H / N` as
  `H * 0.5`, then `/ (float)N`; the extremes by `minss`/`maxss` with C's semantics. `FZERO(rsq)`
  compiled as `eps > rsq` (the `fabs` dropped: a sum of squares).
- **The curvature indices**: `ici = K area + ici`, `fi = (area |k1|) (|k1| - |k2|) + fi` (glibc's
  `fabs` called, -fno-builtin), then `/ (4 pi)` folded.
- **`MRISmaxRadius`**: `(lo + hi) * 0.5` (the `/ 2.0f` folded), squares `(x² + y²) + z²`, libm's
  `sqrt`; the bounding box by `minsd`/`maxsd`.
- **`MRIScomputeAverageCurvature`**: `total_sq + d²`, `total + d`; glibc's `sqrt` (a negative
  variance: `EDOM`, the default NaN).
- **`MRISuseAreaErrors`** divides by `n`, never incremented: `(float)0` (FS-374, rule A: by the face
  count). `MRISuseK1Curvature`, `MRISuseK2Curvature`, `MRISusePrincipalCurvatureFunction` start the
  extremes at `vertices[0].curv` (FS-375, rule A; with no vertices a read past the array, FS-376).
- **`MRIScomputeSecondFundamentalFormThresholded`**: per neighbour the row is written at `n + 1`
  before the validity test, so the last rejected neighbour after the last accepted one stays in the
  fit (the full `vtotal` x 3 matrix, zeros elsewhere: ported as is). `u = (e1x yx + e1y yy) + e1z yz`,
  `v = (yy e2y + yx e2x) + yz e2z` (the offset the destination), `z = (nx yx + ny yy) + nz yz`;
  `2 u v` as `(u + u) v`; `rsq = (float)(v v + u u)`; `rsq_thresh *= 0.25` as `0.25 * thresh`;
  `MIN(vmean * .25, 1.0)` as `vmean * 0.25 < 1 ? .. : 1` (a NaN gives 1). The Hessian's `2 c` as `c +
  c`; `K = k1 k2`, `H = (k1 + k2) * 0.5` in every branch; `Ktotal = (k1 k2) area + Ktotal` (`double`);
  the tangent planes `e1x = e2x a21 + e1x a11`, `e1y = e1y a11 + e2y a21`, `e1z = a21 e2z + a11 e1z`,
  `e2x = e1x a12 + e2x a22`, `e2y = e1y a12 + e2y a22`, `e2z = a12 e1z + a22 e2z`. The outlier
  removal: bins `nint((k - min) scale)`, counts `1 + count`, the bins' values `bin / scale + min`
  (vectorised `divpd`/`addpd`, the same numbers), the totals `total + count`, `thresh = total *
  pct`; the clamps compare against the `float` bin values. A bin outside the histogram writes far
  outside it (FS-377: a segmentation fault, reproduced as `CRASH 11` by the probe's runner); with no
  unripped vertex the peak is -1 and the loops read one place before (FS-378; no vertex to clip).
  `MatrixConditionNumber` on a matrix with NaN or infinite entries can hang in LINPACK's `ssvdc`
  (FS-48, track A's: `vnl_svd_f32_full(..).never_returns()`); the probe's alarm ends the official
  build there, and the runner marks those cases `FS-48h` (counted, not compared).
- **`MRIScomputeSecondFundamentalFormAtVertex`** (no caller): its own compiled orders differ:
  `Ktotal = (k2 k1) area + Ktotal`, `e1z = a11 e1z + e2z a21`, `e2z = a12 e1z + e2z a22`; its
  matrices are function statics: a singular fit leaves the eigenvectors of the last successful call
  (zeros before the first), modelled by `SurfGlobals::sff_at_vertex_eigen`.
- **`MRISaverageGradients`**: under `HAVE_OPENMP` the fast path is never taken (`UFSS = "0"`). The
  indexed algorithm: `dx + nb.dx` in the neighbours' order, `inv = 1.0f / (k + 1)`, `dx * inv` (a
  multiplication by the reciprocal, not a division: its rounding differs from
  `MRISaverageGradientsFast`'s `sum / n`). The optimisation for more than 150 passes only permutes
  the work (the same numbers) and reads `FREESURFER_MRISaverageGradients_optimize_suppress` once per
  program (message when set). The vertex table counts every unripped neighbour but lists only those
  with an index, so an asymmetric neighbour list reads other vertices' entries and, for the last,
  past the list (FS-379, both modes average with the left-out neighbour's unchanged gradient). The
  `Gdiag_no` lines: before `(dx nx + dy ny) + dz nz`, after `(nx dx + ny dy) + nz dz`.
- **`mrisAverageSignedGradients`**: `dot = (v.dx vn.dx + v.dy vn.dy) + v.dz vn.dz` (`float`, the
  vertex's own value the destination), the sums in `double` (`dx + vn.dx`), `/ (double)(float)num`.
- **`MRISrescaleMetricProperties`**: `scale²` once; `area * s²`, `dist * scale`, `total_area * s²` in
  `double`; `avg_vertex_dist = scale * avg`, `avg_vertex_area = s² * avg`, `std = std * scale`.
- **`MRISextendedNeighbors`**: `(int) val2bak` by `cvttss2si` (x86: `INT_MIN` out of range);
  `DotProd = (cy ty + tx cx) + tz cz`, `fabs` in `double`; the squared distance from `float`
  differences.
- **`MRISprintVertexStats`**: `d = sqrtf(dz² + (dx² + dy²))`, `mn = d + mn`. **`MRISprintVertexInfo`**
  loops over `num` (faces) but indexes the neighbour list: a vertex with more faces than room in its
  list reads past it (FS-380); the edges are printed with `printf` whatever `fp` is.
- **`MRISclone`** shares the transform pointer (`free_transform = 0`); the port copies the LTA
  (`LTAcopy`, silent). Fields not copied (`origx`, `val`, `k1`, ...) are the new surface's zeros.
- **Not ported** (waiting): `mrisFindMiddleOfGray` (needs `mrisurf_vals.cpp`'s `MRISaverageCurvatures`,
  fs.surf), `mrisMarkIntersections` (MHT), `MRISprintSurfQualityStats`,
  `MRISprettyPrintSurfQualityStats` (the edge and corner statistics), the MRI users
  (`MRISbinarizeVolume`, `MRISarN`, `MRISsmoothKernel`, `MRISar1`, `MRIScrsLUT`, `MRISmarkEdge`,
  `MRIcomputeLaminarVolumeFractions`, `MRISmaxEdgeStatToOverlay`, `mriSurfaceRASToVoxel`), the label
  users (`MRISmaskLabel`, `MRISmaskNotLabel`) and `MRISaverageGradientsFastCheck` (a self-test on
  `fsaverage`'s `lh.white` with `drand48`; no program calls it).
- **Probe**: the 41st command `mpe` (tests/fs_surfio/mpe.rs; fssurfio.cpp `mpe_case`), the files
  `DIAG_WRITE` writes (`curv.dat`, `k1.plt`, `k2.plt`) compared by length and FNV-1a hash.

## 23. The GIFTI surface reader (gifti.cpp 338-1222 and 2857-3006; relay 21)

Ported: `src/gifti.rs` (PROVENANCE row `gifti`); behaviour in `specs/freesurfer-surfio.md` §107-108.
`readLabelTable` (2857-3006) lies past the range the orchestrator gave (213-2857) but its callers are
this reader and `MRISreadGiftiAsMRI` (both in this file), so it is ported here; `gifti_set_DA_value_2D` (213-336) is the
writers' and comes with them. `include/gifti.h` declares `mrisReadGIFTIdanum` with four parameters
(no `ctab`), the definition has five; every caller goes through `mrisReadGIFTIfile`, so nothing
depends on it. The mechanisms behind the defects:

- **FS-395**: line 436 `if (!strcmp(image->version, "1"))`: gifticlib leaves `version` `NULL` when the
  `GIFTI` element has no `Version` attribute; the crash is in `strcmp` (`__strcmp_evex`, gdb on the
  probe's case: `<scratch>/D/relay21/one.txt`). FreeSurfer's own gifticlib change (the version
  compared as a float, `packages/gifti/gifti_io.c` 4238-4247) accepts such a file, so by default the
  file is read on.
- **FS-382**: lines 686-687 `while (toskip) gifti_get_meta_value(&coords->meta, "TAG_CMDLINE");`:
  `toskip` never changes (and the name has no `#<k>`), an endless loop for `NUM_TAG_CMDLINE` above
  `MAX_CMDS`. Both modes read `TAG_CMDLINE#<toskip>` to `#<n - 1>`, the message's "last 1000".
- **FS-381**: line 640 `memcpy(mris->vg.fname, stmp, sizeof(mris->vg.fname))` copies 1,024 bytes from
  gifticlib's `strdup`ed value: past a shorter value it reads the heap; those bytes stay in the
  name's buffer after its NUL and the surface writers write the buffer whole (fs.core's `CName`).
- **FS-383**: lines 723-727: `mris->vertices_topology[vertex_index].num++` with the file's number
  unchecked. **FS-147** applies too (`num` is a `uchar`).
- **FS-384**: the sparse loops (the shape, label and statistics branches) index `mris->vertices[vno]` with the node index's
  number unchecked.
- **FS-385**: line 981 `unsigned int *label_data = (unsigned int *)darray->data;` whatever
  `darray->datatype` is.
- **FS-386**: lines 1018-1025 index `mris->ct->entries[table_key]` by the key (not the label's place):
  right for `readLabelTable`'s table (places by key), outside or `NULL` for a caller's `ctab` or a
  table `makeColorTable` made from a colour array earlier in the file (places 0 to n - 1).
- **FS-387**: lines 730-733 `strcmp(coords->coordsys[idx]->dataspace, ...)` and `xformspace`, `NULL`
  when the file has no `DataSpace` / `TransformedSpace` element.
- **FS-388**: lines 798-804: `daNum` is not checked against `image->numDA` before
  `image->darray[numDA]`.
- **FS-389**: line 2943 `ct->entries[labelkey]` with a negative key reads the allocator's chunk
  header before the array as an entry pointer.
- **FS-390**: line 873 compares every non-index array's rows with `mris->nvertices`, so the sparse
  storage the comments describe (arrays of `num_index_nodes` rows) is refused unless the index lists
  every vertex. Rule C: no program larmorx serves writes sparse GIFTI files, and the refusal is a
  clear message.
- **FS-391**: line 952 `OverlayInfoStruct overlayInfo;` on the stack, `__shapedatatype` written only
  by `strcpy` when the metadata exists (stack contents otherwise; an overflow past 256 bytes for a
  longer value).
- **FS-392**: line 943 `memcpy(shapename, metashapename, sizeof(shapename))` (1,024 bytes) then
  `basename` (`libgen.h`: POSIX's) and `strrchr` on a buffer with no NUL when the name is 1,024 bytes
  or more.
- **FS-393**: line 1108 stores `new float[3]` per annotation; `makeColorTable` (line 390)
  reads `rgba[3]`. The probe's official runs show heap leftovers there (e.g. `0x00006118`,
  `0x00007268`); the probe prints no alpha for a colour array's table.
- **FS-394**: lines 1140-1186: `statInfo` is pushed only when the intent changes, so the last run is
  never added; each array allocates its own `overlayMRI`, only the run's first is kept in `statInfo`;
  the dense branch passes `nStatIntentFrame` as the slice, the sparse one as the frame, into a
  one-frame volume of depth 1 (outside from the run's third array; and the frame's number is set back
  only after the next run's first array is written, so that one is outside too where the run before had
  two arrays or more). Its only user is `mris_convert --splitgifti`: a file with one kind of statistics
  gives no overlay, `TTEST, TTEST, TTEST, TTEST, ZSCORE` and `NONE, NONE, ZSCORE, NONE` crash (signal
  11), `TTEST, ZSCORE` gives one file without a data array. Rule A (track G's look at the recorded runs
  found no call that reads one; decided 2026-12-24): by default a run is one overlay with a frame for
  each array, as FreeSurfer's own writer writes a volume's frames, and `--splitgifti` writes each with
  its kind (**FS-2145**: `separateGIFTIDataArray` names every one by the whole input's name, and
  `getGIFTIIntent` knows no intent for the reader's generic type).
- **FS-396**: line 981 `label_data` is `darray->data`, `NULL` when gifticlib could not decode the
  values (its `** decode_ascii cannot decode type 768` for ASCII `UINT32`); `*(label_data + da_index)`
  crashes (gdb: the load in `mrisReadGIFTIdanum`, `<scratch>/D/relay21/c1.txt`).
- **Operand order and conversions**: the colour components `floor(c * 256)` are `float` products
  (`floor` of a `float` exact either way); `(int)` conversions of the values are x86-64's `cvttsd2si`
  (FS-17's `INT_MIN`).

Observed (relay 21): `gii` at seed 7, 200 cases: 176 compared, 0 differing in either mode (0 without
notices in the default); see the probe README for the other seeds.

## 24. The GIFTI writers and GIFTI volumes (gifti.cpp 213-336, 1231-2856; relay 22)

Ported: `src/gifti_write.rs` and `src/gifti_vol.rs` (PROVENANCE rows `gifti_write`, `gifti_vol`);
behaviour in `specs/freesurfer-surfio.md` §109-111. `MRISwrite_new`'s GIFTI branch (mrisurf_io.cpp
4439-4441) is wired (`readwrite::write` and `write_vertex_locations` now take the surface library's
globals, which hold gifticlib's state). `MRIread`'s and `MRIwrite`'s GIFTI branches (mriio.cpp 783-784,
1214-1215) belong to fs.io (track A): `larmorx-freesurfer-io` cannot depend on this crate, so they
need a hook or the two functions moved (HANDOFF). **Relay 23:** moved: `larmorx-freesurfer-io`'s
`gifti_vol.rs` (the two functions need no surface type), with the shared pieces of `gifti.cpp`
(`gifti_set_DA_value_2D`, `insertCommonMetaData`, `readLabelTable`, `FsGifti`, the read/check and
check/write/free steps) in its `gifti_common.rs`; gifticlib's state (`G`, `GXD`) became fs.core's
`Globals::gifti`, one per run as in FreeSurfer (the surface crate's `SurfGlobals::gifti` before), and
`readwrite::write`/`write_vertex_locations` no longer take the surface library's globals. The
mechanisms behind the defects:

- **FS-397**: lines 1840-1841 count `NULL != mris->ct->entries[i]` for `labeltable.length`, lines
  1869-1886 fill only entries with `strlen(name) != 0`; the unfilled places keep `calloc`'s zeros
  (key 0, label `NULL`, colours 0), and `gifti_valid_LabelTable` refuses a `NULL` label. (The
  allocations use `sizeof(int *)` and `4 * sizeof(float *)` per label: larger than needed, harmless.)
- **FS-398**: line 1840 `mris->ct->nentries` with `mris->ct == NULL`.
- **FS-399**: lines 2643-2650 and 2720-2729: `gifti_set_DA_value_2D(shape, c, 0, curv)` inside the
  `s`, `r`, `c` loops (the commented-out per-vertex loop below them was the old form).
- **FS-400**: line 2672 allocates one `giiDataArray` before `for (int f = 0; f < mri->nframes; f++)` (2679);
  each frame resets the attributes, replaces `Intent_code` and `calloc`s a new `data` (the previous
  frame's leaked). With no frames the array keeps `gifti_add_empty_darray`'s cleared fields.
- **FS-521**: lines 1270-1326: the do/while (1272-1322) leaves with a non-`NULL` `scalars` only when `++da_num >=
  image->numDA` after a found array, i.e. when the occurrence count reaches `numDA` (every array of
  that intent); otherwise `scalars` is `NULL`, `intent_code_idx` runs to 5 and `frame_count` sums the
  arrays of every intent. `intent_code[5]` is the 4 bytes after the array: in the unit oracle's
  object code the array is at `0x40(%rsp)`..`0x53(%rsp)` and `0x54(%rsp)` (below the stack guard at
  `0x58`) is never written by the function (`<scratch>/D/relay22/readasmri.asm`). The probe's
  official runs (seeds 7, 13, 17: 221 cases) always gave a value no array had, printed as
  `NIFTI_INTENT_NONE` (gifticlib's name for codes not in its table) with every voxel 0; `gifti_find_DA`
  checks the intent with `gifti_intent_is_valid`, which accepts every code (track C's finding), so no
  message. larmorx's `reproduce` uses -1 (the same output); the cases are counted, not compared.
- **FS-522**: lines 1548 and 1575-1578: `scalars->dims[0] = mri->width` and the copy loop over `mri->width`
  with row 0, slice 0.
- **FS-523**: line 2498 takes `(*poverlays)[n].__overlaymri` unchecked; `MRISwriteGIFTIShape`
  dereferences it at line 2647 (after its array's attributes, `gifti_darray_nvals`' messages and
  metadata), `MRISwriteGIFTIStats` at line 2679 (the loop's bound, right after adding the array).
- **FS-524**: line 2501 `MRISurfOverlay::getGIFTIIntent(overlaytype)` (MRISurfOverlay.cpp 225-284)
  maps only the specific types; `mrisReadGIFTIdanum` gives statistics overlays the generic
  `FS_MRISURFOVERLAY_STATS` (gifti.cpp 1180) and keeps the real intent in `__giftiIntent`, which the
  combined writer does not read.
- **The surface writer's `exit(1)`** (lines 2160-2164, `couldn't obtain MatrixData`) is not reached:
  a singular geometry fails earlier, in `MatrixMultiply` with the `NULL` inverse (fs.core's
  `ErrorExit`, status 252), and every other branch either has a matrix or two equal spaces.
- **gifticlib's `find_DA` without arrays**: with `numDA` 0 `gim->darray` is `NULL` and `gifti_find_DA`
  returns `NULL` silently (no "bad inputs" message: that is only for a `NULL` image or a negative
  index).
- **fs.io's FS-214** shows in the probe: `gifti_get_DA_value_2D`'s message for a label array without
  data prints the array's address (`data=%p` with `da`); `check.py` writes it `(nil)` as the port
  does.
- **`UserName`**: `getpwuid(geteuid())->pw_name` (line 1418); larmorx reads `/proc/self/status` and
  `/etc/passwd`, then `USER`/`USERNAME` where they cannot be read (macOS, Windows), none when nothing
  gives one. A name served only by NSS (LDAP) is not found from `/etc/passwd`: the entry is then the
  environment's user or absent. The probe prints the value as `U`.
- **Compressed bytes**: gifticlib's `GZipBase64Binary` uses zlib 1.2.11 `compress2` at level
  `GZ_DEFAULT_COMPRESSION`; the port's (track C's) uses zlib-rs, so the probe compares each payload
  decoded and inflated.
- **Operand order and conversions**: the colour components `(float) r / 255.0` are a `float`
  promoted to `double` and divided in `double`, stored as `float` (one rounding of the exact
  quotient's double); the volume reader's `(float) gifti_get_DA_value_2D(...)` is inlined as direct
  `cvtsi2ss` / `cvtsd2ss` conversions (one rounding either way, the same `float`).

## 25. Queue item 3.1-51's leftovers: the vertex-to-voxel table, the autocorrelations, the kernel smoothing, surface RAS to voxel (relay 23)

Ported: `src/props9.rs` (PROVENANCE row `props9`); behaviour in `specs/freesurfer-surfio.md`
§112-114. `mrisurf_metricProperties.cpp` 11683-11766 (`VoxelFromSRASmatrix`, `mriSurfaceRASToVoxel`,
under `MATRIX_ALLOCATION`, 1 in `mrisurf_base.h` 271), 12508-12604 (`MRISarN`), 12610-12758
(`MRISsmoothKernel`), 12765-12850 (`MRISar1`), 12857-12895 (`MRIScrsLUT`, `MRIScrsLUTFree`);
fs.surf's `mrisurf_vals.cpp` 3134-3220 (`SetSurfHopListAlloc`, `SurfHopListFree`, `SetSurfHopList`)
taken early. Callers: `mri_glmfit` (`MRISar1` 1832, 2033; `MRISarN` 2054; `MRIScrsLUT` 4101),
`mrisurf_mri.cpp` 5322 (`MRIScrsLUT`); `MRISsmoothKernel` and `mriSurfaceRASToVoxel` have none, and
nothing assigns `VoxelFromSRASmatrix`. Neither recon-all nor fMRIPrep reaches them.

- **Serial loops**: `MRISarN`'s and `MRISsmoothKernel`'s loops are `#pragma omp parallel for
  if_ROMP(experimental)`; `ROMP_if_parallel1(ROMP_level_experimental)` is `1 >= romp_level` and
  `romp_level` starts at `ROMP_level_assume_reproducible` (3): always serial, so the hop lists'
  `undefval` writes have no race.
- **Operand orders** (the unit oracle's object code, sections `.text._Z7MRISar1...`,
  `..._Z7MRISarN..._omp_fn.37`, `..._Z16MRISsmoothKernel..._omp_fn.39`, `..._Z20mriSurfaceRASToVoxel...`):
  `sumsqvtx += valvtx * valvtx` (`addsd` into the sum); the neighbour's value loaded first,
  `sumsqnbr += valnbr * valnbr`, `sumsqx += valvtx * valnbr` (`valvtx` the destination); `sqrt(vtxvar
  * nbrvar)` compiled `nbrvar * vtxvar` (`mulsd 0x80(%rsp),%xmm0` with `nbrvar` in `xmm0`); `arsum +=
  term` compiled `term + arsum` (`addsd 0x50(%rsp),%xmm3`); `sqrt` called (glibc's wrapper: no
  `errno`, its argument never below 0); the kernel's `kvsum += vtxval * kern[h]` compiled
  `vtxval * kern + kvsum`, `ksum += fabs(kern[h])` compiled `fabs(kern) + ksum` (`fabs` called);
  `mriSurfaceRASToVoxel`'s new way left to right with each element the destination of its product;
  `closeEnough`'s `maxss` (the second operand when the first is not greater) and its comparisons in
  `double`.
- **FS-525 / FS-534**: `MRIFseq_vox` is `((float *) mri->slices[s + f depth][r])[c]`: the row pointer
  steps by the volume's own voxel size, the column by 4 bytes. A `MRI_UCHAR`, `MRI_SHORT` or `MRI_INT`
  volume read so gives floats made of other voxels' bytes; for a type smaller than a float the later
  columns land past the volume's chunk (FS-534: heap contents read, heap corrupted by the writes; the
  probe's official runs crash in some such cases). The port's reproduce reads the bytes inside the
  chunk and gives 0 outside; the probe counts FS-534's cases.
- **FS-526**: line 12728 `kvsum += (vtxval * kern[nthhop])` and 12730 `ksum += fabs(kern[nthhop])`
  use `kern` (allocated by `calloc` at 12649, filled only from `globkern`) where `vkern` (12705-12706)
  holds the vertex's weights; the object code loads `kern` (`movsd (%rax,%rsi,8),%xmm0` from the
  pointer at `0x40(%rsp)`).
- **FS-527**: line 12751 `MRIFseq_vox(out, 1031, 0, 0, 0)`, a debugging print left in.
- **FS-528**: 12860 allocates `crslut` before the size check at 12863; the early return leaks it.
- **FS-529**: the `// Zero the output` comment at 12642 has no code under it. Kept (rule C): no
  caller passes an output, and a caller that did would see its values where nothing is computed.
- **FS-530**: `SetSurfHopListAlloc` (3134) with `nHops` 0 allocates zero-length arrays and
  `SetSurfHopList` writes `nperhop[0]` and `vtxlist[0][0]` (3181-3182): `vtxlist` is a zeroed
  zero-length allocation, so `vtxlist[0]` is `NULL` and the write faults; a negative count makes
  `calloc` fail and the first write faults. `MRISarN` with `N` 0 first writes frame 0 of a volume of
  no frames (12559).
- **FS-531**: 11754-11757: `if (closeEnough(ox,nx) || ...) { fprintf(stderr, "%s:%d not same
  answer\n", ...); *(int*)-1 = 0; }`: the condition is the negation of the intended one.
- **FS-532**: `VoxelFromSRASmatrix` is defined `NULL` at 11685 and never assigned; with the new way
  tried, `VoxelFromSRASmatrix->type` (11706) faults; with the old way alone, `MatrixMultiply(NULL,
  ...)` prints `MatrixMultiply(): m1 is null` and its break line and `ErrorExit`s (status 252,
  `ERROR_BADPARM`); a refused product returns `NULL` and `V3_X(vv)` (11746) faults.

## 26. Queue item 3.1-51's leftovers, second group: edges, corners, their metrics, the quality statistics (relay 24)

Ported: `src/props10.rs` (PROVENANCE row `props10`); behaviour in `specs/freesurfer-surfio.md`
§115-117. Sources: `mrisurf_topology.cpp` 491-506 (`MRIScountEdges`), 605-726 (`MRISedges`), 736-804
(`MRIScorners`); `surfgrad.cpp` 45-110 (`MRISfaceMetric`, `MRISedgeMetric`, `MRIScornerMetric`,
`if_ROMP(assume_reproducible)`: parallel in FreeSurfer, each iteration writing only its element),
120-213 (`MRISfaceNormalFace`, globals `MRISfaceNormalFace_AddDeltaVertex` = -1 and
`MRISfaceNormalFace_AddDelta[3]` defined in `include/surfgrad.h` 54-57 under `_SURFGRAD_SRC`),
425-473 (`MRISedgeMetricEdge`), 2157-2200 (`SurfGradUnitVector`, `long double` though its
prototype comment says `double`), 2289-2300 (`MRIScornerMetricCorner`), 2347-2387
(`MRIScornerStats`); `mrisutils.cpp` 3515-3541, 3552-3590; `mrisurf_metricProperties.cpp` 5801-5807,
13200-13222, 13544-13650; `mrisurf_vals.cpp` 1953-1987. Callers: `mris_place_surface.cpp` 454, 1574,
1589, 1591 (`MRISprettyPrintSurfQualityStats`: recon-all's `Area`/`Corner`/`Edge`/`Hinge` lines),
623, 1577 (`MRISedgeStats(surf, 0, ...)`); `mris_make_surfaces.cpp` 704; `mrisFindMiddleOfGray`:
`mris_refine_surfaces`, `mris_mef_surfaces`, `mris_exvivo_surfaces` (none in recon-all's default
steps). In the recorded runs the `Corner` mean is 60.00000 (the edges' unit vectors were current).

- **Operand orders** (unit oracle objects `surfgrad.cpp.o`, `mrisurf_metricProperties.cpp.o`,
  `mrisurf_vals.cpp.o`; listings `<scratch>/D/relay24/*.asm`): `MRISfaceNormalFace`: `flds v1.x;
  fld; fsubs v0.x` and `fsubrs v2.x` (v0, v2 memory operands), the cross product and `cx*cx + cy*cy
  + cz*cz` in source order, `fsqrt` with the `sqrtl` call only for a negative argument (same value),
  `fstl` of `cL` into `*pcL` before the matrix, the norm `fdiv` then `fstpl`; `SurfGradUnitVector`:
  `fldl v0; fsubrl v1`, `L = 0 + w0^2` (`fldz`, `fadd`), `fsqrt` (the call only for a NaN result),
  `fucomi` with 0; `MRISedgeMetricEdge`: `comiss` of the two float areas, `DVectorDot`, `fabs` called,
  `acos` called, `mulsd .LC85` (180) then `divsd .LC86` (`M_PI`); `MRIScornerMetricCorner`: x and y
  `(u1 d0) * (u2 d1)` with the e1 term the destination, z `(d1 u2) * (d0 u1)` (e2's term first),
  each `addsd` with the product as destination, the first sum `+ .LC1` (0.0); `mrisFindMiddleOfGray`:
  `0.5f * curv` (`mulss curv, 0.5`), `t * nx`, `ny * t`, `nz * t`, each `+ orig` with the product as
  destination, `MRISsetXYZwkr(..., 13221 = 0x33a5, &laterTime)`; `MRISaverageCurvatures`: `curv +
  vn->curv`, `num + 1.0f`, `curv / num`.
- **glibc's double `acos`** (GLIBC-07): FreeSurfer's hinge angles differed in the last bit on 3 to 5
  of 888 `mpg` cases per seed; checked on three of them with glibc 2.35 (`acos_t.c`: glibc's
  `acos(0x3fef6a924fd0fa48) * 180 / M_PI` = `0x4025ebaa034949ab`, the official value; the correctly
  rounded `acos` gives `...ac`). The port keeps the correctly rounded `acos` in both modes (the user's
  decision of 2026-11-04 for glibc's `tan`, `asin`, `acos`, `atan`); the check counts such lines apart.
  An argument beyond 1 gives glibc's `(x - x) / (x - x)`-style default NaN (sign set), which the
  port reproduces (CORE-MATH's returns a positive NaN).
- **FS-535**: `MRISedges` returns 1 before `vt->e` is allocated; `MRIScorners` ignores it and reads
  `v->e[k]` (NULL) at the first corner whose vertex has the neighbour: SIGSEGV. Every open surface
  (a boundary edge has one face) and every non-manifold edge reaches it; the probe's grids and
  meshes do. Rule B for the corners (no edge numbers: no corner table, an error); the zero edges the
  stopped table leaves are kept in both modes (rule C: `MRISedges` printed its error; the edge
  statistics and the overlay count them as FreeSurfer does).
- **FS-536**: `DListStats` returns NULL for an empty list; the printers index `astats[1]` etc.
  without a check: the crash comes at the first NULL group's `fprintf`, after the earlier groups'
  text (the probe's partial lines show them). Rule B.
- **FS-537**: `MRIScornerStats` never calls `MRISedgeMetric`; `MRIScornerMetricCorner` reads
  `e->u`. On a fresh edge table (calloc) `u` is 0, so `dot` = 0 and every angle 90; after the
  vertices move the angles are the old surface's. Rule A (the probe's fix runs note it on 320 of
  888 seed-7 cases).
- **FS-538**: `MRISedgeStats` and `MRISprintSurfQualityStats` never call `MRISfaceMetric`;
  `MRISedgeMetricEdge` reads `f->norm`: stale normals give the old surface's hinges; a NULL normal
  gives `DVectorDot`'s error and -10e10, then the third `printf` dereferences the NULL norm:
  SIGSEGV. `MRISprettyPrintSurfQualityStats`, `MRISmaxEdgeStatToOverlay` and `MRISmarkEdge` call the
  face metric first. Rule A.
- **Not ported yet** (3.1-51's rest): ported by relay 33 (§27) except `mrisMarkIntersections` and
  `MRISmarkEdge`'s hole filling (fs.surf's MHT and surface clusters).

## 27. Queue item 3.1-51's rest: the signed distance volume, the label masks, the edge marks, the laminar fractions, the outside distance map (relay 33 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). Ported into
`crates-freesurfer/larmorx-freesurfer-surf/src/binarize.rs` (`MRISbinarizeVolume`
mrisurf_metricProperties.cpp 11773, `MRISmaskLabel` 12395, `MRISmaskNotLabel` 12407,
`MRIcomputeLaminarVolumeFractions` 13131; `mriFindLabel` and `MRISextractOutsideDistanceMap`,
mris_fastmarching.cpp; `findOtherEdgeFace`, mrisurf_topology.cpp 1970), `props10.rs`
(`MRISmarkEdge` 13077) and the filter crate's `fastmarch.rs` (`FastMarching<+1>::InitForOutsideMatch`,
include/fastmarching.h 493).

- **Reach.** No compiled program calls `MRISbinarizeVolume`, `MRISextractOutsideDistanceMap` or
  `MRIcomputeLaminarVolumeFractions` (the call graph and a grep of the tree: only their definitions
  and the header); `MRISmaskNotLabel` is called only by programs in `attic/`; `MRISmarkEdge` by
  `mris_remove_intersection` (metric 2, its hole filling on) and `dngtester`. They are ported for the
  module's completeness.
- **The object code** (the unit oracle's `mrisurf_metricProperties.cpp.o`, `objdump -dr`):
  `MRISbinarizeVolume` is single precision with inline `sqrtss` (`sqrtf` called only for a NaN
  result, for `errno`); `MIN`/`MAX` are `macros.h`'s (`minss` for `MIN3`; `cmpless`/`cmpnless` masks
  for `MAX3`); `iVOL` adds 0.5 in double after a single-precision product (`cvtss2sd`, `addsd`,
  `cvttsd2si`); `imin - delta` is a `sub` whose sign flag picks 0 or the result (`cmovns`), so the
  wrapping arithmetic; `(vec0 + vec1 + vec2) / 3.0` is a `divss` by 3 (GCC's exact narrowing of the
  double division of a float); `SIGN(sign) * MIN(...)` multiplies by a double plus or minus 1, exact.
  The `ROMP_PF` loop only computes `computeDefectFaceNormal` per face (independent). WHICH_OUTPUT is
  `stderr` (mrisurf_base.h 289).
- **`InitForOutsideMatch`** reads `MRIvox(_mri, (int)xv, (int)yv, (int)zv)` without a bounds check
  (FS-609 within the volume's chunk, FS-614 beyond its row pointers: the probe's official runs crash
  with signal 11 there, 11 to 20 cases of 200 per seed) and on volumes of any type (bytes). The
  comment above `MRISextractOutsideDistanceMap` says the source is "a float distance map with zero
  values inside"; the code reads it as bytes with `MRIvox` and compares with `label` (FS-609).
- **`_UpdateValue`** (fastmarching.h) computes `sol = (-b + ::sqrt(delta)) / a` before `if (delta >=
  0 && ...)`: glibc's `__sqrtf` wrapper sets `errno = EDOM` for a negative `delta` (gdb's watch on
  `__errno_location()` in a bvl case: `__kernel_standard(x=-57.5, type=126)` from
  `InitForOutsideMatch`'s inlined trial points). The filter crate's march now sets `errno` there
  (fs.filter's MRIextractDistanceMap too; its probe's hash and `edm`/`dtr` cases unchanged: no case
  prints `errno` after a distance map).
- **FS-610**: `ErrorExit(1, "No labels %d could be found in the volume\n", nlabels)` passes the
  count (always 0 there), not `label`.
- **FS-611**: the masks index `mris->vertices[area->lv[i].vno]` with no check; `LabelAlloc` fills
  `vno = -1`, and volume labels keep it.
- **FS-612**: `MRISmaskNotLabel` uses `marked` as its scratch flag without saving it.
- **FS-613**: `static MRI *mri_interior_wm = NULL;` (13135) set once by `MRIcopy(mri_layers, NULL)`
  and never freed or reset; later calls `MRIcopy(mri_interior_wm, mri_layers)`. A later call with
  another resolution gives a layer volume of another extent: `MRIcopy` writes the first's voxels into
  it (FS-163's case: the official probe crashed, signal 11, in the 1 seed-17 case before the
  generator kept one resolution per case).
- **`MRISmarkEdge`'s `FillHoles`** calls `MRISfillHoles` (mrisurf_vals.cpp 313), which needs
  `MRIcopyMRIS`, `sclustMapSurfClusters` (surfcluster.cpp: the cluster summary, its `qsort`) and
  `MRIScopyMRI`: queue items 3.4-03/3.4-04. `mrisMarkIntersections` (13027) needs the surface hash
  (`MHTcreateFaceTable`, `MHTdoesFaceIntersect`, mrishash.cpp: 3.4-01) and the same clusters: both
  wait for those items. `MRISaverageGradients_write` (9465) is an empty debugging stub (its body
  prints a line and declares a variable; nothing calls it).

## 28. Curvature files by name: `MRISwriteCurvature`, `MRISreadCurvatureFile` (relay 35 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). Ported into
`crates-freesurfer/larmorx-freesurfer-surf/src/curvfile.rs` (`MRISwriteCurvature` mrisurf_io.cpp
281, `MRISreadCurvatureFile` 4849, `__mrisreadcurvmri` 4874).

- **`MRIread`**: `__mrisreadcurvmri`'s MGH/NIfTI branch calls `MRIread(fname)` (mriio.cpp 1002:
  `FileNameFromWildcard(fname, buf)` into a `char[STRLEN]`, `mri_read(buf,
  MRI_VOLUME_TYPE_UNKNOWN, TRUE, -1, -1)`, `MRIremoveNaNs(mri, mri)`). Relay 35 carried a private
  translation (`mri_read_whole`, its once-per-process flag in `SurfGlobals`); relay 36 replaced it by
  fs.io's `mriio::mri_read_volume` (track A's relay 36; the flag is fs.core's
  `Globals::remove_nans_shown`, one per process as FreeSurfer's static). `MRIremoveNaNs` (12086): its
  loop over `x` is `#pragma omp parallel for if_ROMP(shown_reproducible)`, with a `static int first`
  shared by the threads (the first `NaN found at voxel` line is a race when it runs in parallel;
  the probe runs one thread); `nans` a reduction; `FS_LEAVE_NANS` read with `getenv` per voxel; the
  `ErrorPrintf` names `mri_src->fname`, `mri_read`'s name.
- **`MRIalloc` in `MRISwriteCurvature`** is a C++ constructor (`new MRI(shape, type, alloc)`): the
  `if (TempMRI == NULL) return ERROR_NOMEMORY` branch is dead. The MGH/NIfTI volume's version is set
  to `((MGZ_INTENT_SHAPE & 0xffff) << 8) | MGH_VERSION` before `MRIwrite(TempMRI, curv_to_write)`
  (the default intent `MGZ_INTENT_UNKNOWN`, so `mghWrite` keeps that version).
- **The GIFTI writers' NaN bits** (found by `crv`: 3 of 400 seed-7 cases before the fix; the probe's
  `gwr` never generated a signalling NaN): `gifti.cpp`'s `static void gifti_set_DA_value_2D(da, row,
  col, double value)` is inlined by GCC 8.4 at -O3 into `MRISwriteGIFTIShape` (both overloads),
  `MRISwriteGIFTIStats` (both) and `mriWriteGifti`, where `(float)(double)x` folds to `x`
  (`-fno-signaling-nans`): a signalling NaN keeps its bits in the FLOAT32 array. It stays out of
  line (and a `.constprop` clone) in `MRISwriteGIFTISurface` and `MRISwriteGIFTIRGBAVector`, whose
  calls pass `cvtss2sd` of the coordinates (a signalling NaN quieted, `0x00400000` set). Observed in
  the unit oracle's `gifti.cpp.o` (`objdump -dr`: the relocations to
  `.text._ZL21gifti_set_DA_value_2DP12giiDataArrayiid` and its `.constprop.91` appear only in those
  two functions; the only `cvtss2sd` in `mriWriteGifti` is `TimeStep`'s `sprintf`). The port took
  every value through `f64` at run time (the setter a function of another crate): fs.io's
  `gifti_set_da_value_2d_f32` stores a `float`'s bits for the inlined sites, and
  `MRISwriteGIFTISurface`'s coordinates are quieted explicitly (the same bits in debug and release
  builds and on every platform). `gwr`'s values now include signalling NaNs (seeds 7 and 13, 400
  cases each: 0 different; both the kept and the quieted payloads occur).
- **A failed read's `errno`** (found by `crv`, 3 cases of 2,000: an empty name with `FS_POSIX` is
  `./`, the old-format reader opens the folder, `fread3` fails with `EISDIR`, and the next message
  prints `Is a directory`): fs.io's `fio` readers do not carry `CFile::read_errno` into `errno` (their
  callers do), so `curvio.rs`'s binary readers (`__mrisreadcurvoldformat`, the curvature arrays,
  `MRISreadFloatFile`, `MRISreadBinaryAreas`) now set it after their reads.
- **fs.mri's `MRIalloc` with a frame count from a random MGH header** (found while building `crv`'s
  generator, not a port of this relay's): `MRIallocSequence` with 449,657,401 frames fails in the
  official build (`calloc(nframes, sizeof(MRI_FRAME))` beyond what the machine gives: `error: Cannot
  allocate memory`, `MRIalloc: could not allocate 449657401 frame`, exit 254), while the port's
  `Mri::new` allocates each frame's 4 x 4 matrix one by one until the memory box kills it (100 GB
  in an unboxed run). The machine's memory decides FreeSurfer's answer (FS-354's family); the
  port should refuse such a count before it allocates (for fs.mri's owner). `crv`'s generator makes
  no random volume headers.
- **Unreachable:** `MRISreadBinaryCurvature` (4759) and `MRISreadNewCurvatureFile` (5781) have no
  caller in FreeSurfer 8.2.0's tree (a grep: only their definitions, a comment, the header).


## 29. Patches, values, normals, positions, annotations (relay 36 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). Ported into
`crates-freesurfer/larmorx-freesurfer-surf/src/valfile.rs` (`MRISwritePatch` mrisurf_io.cpp 1255,
`MRISwriteIntoVolume` 412, `MRISreadValues` 1844, `MRISreadValuesIntoArray` 1872 (declared `static`
at line 47: the probe reaches it through `io_statics.cpp`'s `fssurfio_read_values_into_array`),
`MRISwriteNormals` 2690, `MRISreadNormals` 2711, `MRISwriteWhiteNormals` 2734,
`MRISwritePrincipalDirection` 2758), `vpos.rs` (`MRISreadVertexPositions` 2369,
`MRISreadWhiteCoordinates` 897, `MRISreadPialCoordinates` 914, `MRISreadCanonicalCoordinates` 940,
`MRISreadOriginalProperties` 2512), `ico.rs` (`ICOreadVertexPositions`, icosahedron.cpp 1940),
`annot.rs` (`MRISreadAnnotation` 1387, `__mrisreadannot` 1425, `__mrisreadseg2annot` 1497,
`MRISwriteAnnotation` 1756, `__mriswriteannot` 1805; mrisurf_vals.cpp 386 `MRISclearAnnotations`;
mrisutils.cpp 1287 `MRISseg2annot`; annotation.cpp 914 `MRISannot2seg`) and `surfmri.rs`
(`MRIScopyMRI`, mrisurf_mri.cpp 4898).

- **FS-619** (`MRISwriteIntoVolume(mris, NULL, which)`): `mri = MRIalloc(1, 1, mris->nvertices,
  MRI_FLOAT)` (width 1, height 1, depth = vertices), then per unripped vertex `if (mri->width ==
  mris->nvertices) ... else if (mri->nframes == mris->nvertices) ... else ErrorReturn(NULL, ...)`:
  for two vertices or more neither holds, the volume leaks and NULL comes back. Its only callers
  (mrisurf_integrate.cpp 569-575, 608-614, under `Gdiag & DIAG_WRITE && write_iterations > 0 &&
  DIAG_VERBOSE_ON`) then `MRIwrite(NULL, ...)` and `MRISwriteIntoVolume(mris, NULL, ...)` again.
- **FS-620** (`MRISreadValuesIntoArray`, 1897-1906): `MRIfree(&TempMRI); ErrorReturn(ERROR_BADFILE,
  (..., TempMRI->nframes))`: `MRIfree` sets the pointer to NULL, the argument's load faults (signal
  11) before `ErrorPrintf` prints.
- **FS-621** (1999-2013): `if (k >= in_array_size || k < 0) { printf(... k, f); continue; }`
  before `f = freadFloat(fp)`: the entry's 4 value bytes are then read as the next vertex number
  (3 bytes) and so on; `f` is the previous entry's value (initialised 0). `MRISreadValuesBak` and
  `MRISreadImagValues` (sfile.rs) read the float before the test.
- **FS-622**: `strncpy(fname, sname, sizeof(fname)-1)` into an uninitialised `char fname[STRLEN]`.
  **FS-623**: `nv = width * height * depth` (int) compared with `in_array_size`, then the loop over
  the volume's true extent writes `array[vno]` for every voxel.
- The `calloc` failure messages of `MRISreadValuesIntoArray` (`"Couldn't allocate array of size
  %s\n", ..., nv)`: an `int` for `%s`) are unreachable: `calloc` of `in_array_size` floats never
  fails on the machines (overcommit); not reproduced.
- `MRISreadVertexPositions`: the triangle branch calls `mrisReadTriangleFilePositions(mris, fname)`
  with the completed name, not `surf_to_read`; the STL, VTK and volume types skip
  `__MRISapplyFSGIIread` and fall through to the binary reader; the old format (`version == 0`)
  reads its coordinates with `freadFloat`, like the new one. `MRISreadCanonicalCoordinates` and the
  white/pial readers return `Gerror` (0 when the GIFTI branch returned 1 without `ErrorPrintf`) and
  stop: the port's first version computed the canonical coordinates after such a failure (found by
  `vps`, fixed before the commit).
- **FS-624**: `MRISseg2annot` calls `set_atable_from_ctable(mris->ct)`, which returns at once when
  `num_entries > 0` (annotation.cpp): the process-wide `atable` of the first table stays.
- **FS-625**: `__mrisreadseg2annot` sets `surfseg->ct = (COLOR_TABLE *)ctab` (the caller's) and every
  later path calls `MRIfree(&surfseg)`, which frees `surfseg->ct`; the official probe crashed
  (signal 11) on the second read with the same table (seed 17). `__mrisreadannot` with a table given
  sets `mris->ct = (COLOR_TABLE *)ctab` (an alias, never freed there) and returns without `fclose`.
- **Windows** (found on the Windows laptop, the seed-1 record): `gwr`'s output names in a folder
  that does not exist (`nodir/o1.gii`) make the combined GIFTI writer read
  `nodir/../mri/transforms/talairach.xfm`, which Windows resolves by the name (`nodir\..` is the work
  folder) and Linux does not: seed 1 takes no such name (cases.rs's `Gen` flag, as `crv` does).
- **The probe's alarm** (`vps` before the fix of its generator): with
  `TRIANGULARSURFACE_NOEXTRA_READ` set, a triangle file with its creator's line gives counts from
  the line's text (`crea`, `ted ` = 1,668,441,441 vertices): FreeSurfer's `MRISalloc` then ran past
  the probe's 5-second alarm inside the 16 GiB box; the port refuses the allocation (FS-03's
  assertion on the faces). The generator now writes that file without the line under that variable
  (`srd`'s cases keep the other form).

## 30. The Talairach move, the vertex-to-voxel conversions, two distributions, Ashburner's energy (relay 37 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). Ported into
`crates-freesurfer/larmorx-freesurfer-surf/src/props11.rs` from `utils/mrisurf_metricProperties.cpp`:
`MRIStalairachTransform` 607 (with the file's `SURFACE_DIMENSION_CALC_*` macros, 102-125),
`MRISvertexToVoxel` 8478 and its six siblings to 8576, `mrisComputeNormalDotDistribution` 8617,
`mrisComputePrincipalCurvatureDistributions` 8719, `get_face_axes` 8838, `ashburnerTriangleEnergy`
8952 and `mrisSampleAshburnerTriangleEnergy` 9081 (the two file-local functions are inlined into the
last; the probe calls it with a `calloc`ed `INTEGRATION_PARMS` whose `l_ashburner_lambda`, a `float` at
offset 0x2c, is the only field read). Operand orders from the unit oracle's
`mrisurf_metricProperties.cpp.o` (`<scratch>/D/relay37/mp.asm`, objdump of that object):

- `MRIStalairachTransform`: the loop runs over `mris_src->nvertices` and reads and writes
  `mris->vertices[vno]` (FS-629's smaller destination); `TransformWithMatrix(NULL, ...)` faults (no
  check of `SRASToTalSRAS_`). The bounding box compares the transformed doubles with the box's floats
  widened (`comisd`), the centre is `addss` + `mulss 0.5` (GCC folded `(float)((double)lo +
  (double)hi)` into a float add, the same value); with no vertex the centres are stored as 0 directly.
- `mrisComputeNormalDotDistribution`: `dot = dx * nx + dy * ny * dz * nz` (FS-627) compiles to
  `((dy*ny)*dz)*nz + dx*nx` (`addss` with the product chain first); min and max are `minss`/`maxss`
  with the dot as destination (the C comparisons' results, NaN never taken). `bin = MIN(nbins,
  MAX(0, bin))` lets `bin == nbins` (FS-626); the counts' normalisation is vectorised (`cmpneqps`,
  `divps`) with the same per-lane result; `h_dot->bins[0]` is read even for 0 bins.
- `mrisComputePrincipalCurvatureDistributions`: the `for (x < 100) for (y < 100)` loops are
  hard-coded (FS-628; `MRIFvox` through `slices[0][y]`), the clamps `MAX(-3, min)`, `MIN(3, max)`
  as `cmpnless`/`comiss`; `MIN(nbins - 1, MAX(0, bin))` gives -1 for 0 bins (FS-626: `counts[-1]`, the
  heap chunk's size field). FZERO is `fabs(f) < FLT_EPSILON` (macros.h 80), not 1e-7.
- `get_face_axes`: `SCALAR_MUL(e1, 1.0 / norm, e1)` expands (tritri.h 64, unparenthesised) to
  `e1[k] * 1.0 / norm`, a division; `SCALAR_MUL(tmp, dot, e1)`'s z product is compiled `dot * e1z`.
- `ashburnerTriangleEnergy`: the tangent-plane rows' orders as spec §126.5 states them (read
  instruction by instruction from `mrisSampleAshburnerTriangleEnergy`'s body, 0x350-0x66d); the
  thread's static matrices are fully rewritten each call (`m_evectors` reused only as
  `MatrixEigenSystem`'s output), so a call depends on nothing before it; `log(SMALL) *
  log(SMALL)` calls glibc's `log` twice (no folding under `-fno-builtin`); `log(s11)` of a `float`
  is `logf`; `(1 + det)` is computed `det + 1.0f`, `lambda * (1 + det) * (s11 + s22)` as `(s22 + s11)
  * ((det + 1) * lambda)`, and `sse_total += sse` as `sse + sse_total`.
- The recorded heads (real.py --mpx): FreeSurfer 10.3 s, the port 15.3 s for the six hemispheres.

## 31. A label's vertices on a surface: label.cpp's surface-label functions (relay 37 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). Ported into
`crates-freesurfer/larmorx-freesurfer-surf/src/labelsurf.rs` from `utils/label.cpp` (`LabelArea`
1373, `LabelMark` 1480, `LabelMark2` 1498, `LabelUnmark` 1604, `LabelMarkSurface` 1781,
`LabelFillMarked` 943, `update_vertex_indices` 3938 (file-local), `LabelErode` 2195, `LabelDilate`
2259, `MRISlabelInvert` 2850) and `utils/mrisurf_mri.cpp` 5955 (`MRISlabel2Mask`, default arguments
`frame = 0`, `statflag = 0` in mrisurf.h). `LabelRemoveHolesSurf` 4138 and `LabelRemoveIslandsSurf`
4167 wait for surfcluster.cpp's `sclustMapSurfClusters` (with `SurfClusterSummary`,
`SortSurfClusterSum`, `sclustReMap`, `sclustGrowSurfCluster`'s recursion) and `DumpSurfClusterSum`.

- **FS-630:** `LabelMark`/`LabelMark2` test `vno < 0 || vno >= nvertices` only for `DiagBreak()` and
  then write `mris->vertices[vno].marked`; `LabelUnmark` skips only `vno < 0`; `LabelArea` reads
  `v->ripflag` before testing `lv->deleted`; `LabelFillMarked` indexes `vertices_topology[lv->vno]`
  unchecked; `update_vertex_indices` writes `vertex_label_ind[lv->vno]` unchecked over
  `mris->nvertices` entries of a table `LabelCopy` allocates with the source's `max_points`.
- **FS-631:** `LabelRealloc(area, nint(area->max_points * 1.5))` returns unchanged for `max_points`
  0 (`if (max_points <= lb->max_points) return`), then `lv[n_points++]` is written past the
  `calloc(0)`; reachable because `MRISclearMarks` (`MRISsetMarks`, mrisurf_vals.cpp 116) skips
  ripped vertices, so a ripped vertex's mark makes its neighbours dilate into an empty label (found by
  `lbl` seed 7 when the probe compared such a case: FreeSurfer's label ended with 15 points and 0
  places, the port's with 16 and 18: the heap writes changed what followed).
- **FS-632:** `MRISlabelInvert` calls `MRIgetVoxVal(tmpmri, ...)` on the NULL mask.
- `LabelDilate` uses `area->mris` (cast) for `MRISsurfaceRASToVoxel` and `update_vertex_indices`
  uses `area->mris->nvertices`, not the `mris` argument: the port takes them to be the same (every
  caller's labels get the handle from `LabelInit(area, tpl, mris, ...)` or `LabelFillUnassignedVertices`
  with the same surface).
- `LabelArea`'s sum compiles to `addsd` with the running total first (label.cpp.o).
- The recorded heads (real.py --lbl, 24 labels): FreeSurfer 11.1 s, the port 18.7 s.

## 32. The values written: MRIcopyMRIS, MRISwriteValues, MRISwriteAreaErrorToValFile (relay 37 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `MRIcopyMRIS` (`utils/mrisurf_mri.cpp`
5084) into `surfmri.rs` beside `MRIScopyMRI`; `MRISwriteValues` (`utils/mrisurf_io.cpp` 721; its
w-file branch compiled as `MRISwriteValues [clone .part.10]`) and `MRISwriteAreaErrorToValFile`
(586) into `valfile.rs` (sfile.rs's note that they waited for fs.io's `mri_identify` is resolved).

- `MRIcopyMRIS`: its frame message says `MRIScopyMRI` (copied text); the `strcmp` chain lists
  `marked`, `marked2`, `marked3` and `d` twice (the first match wins, the same field).
- `MRISwriteValues`: `strcpy(fname, sname)` and `strcat(fname, ".w")` are fortified
  (`__strcpy_chk`, `__strcat_chk` with 1,024): FS-126's abort. `sum2 += f * f` compiles to `mulss`
  then `addsd` with the square as the destination (the square's NaN kept); `sum += f` keeps the sum
  first; `max`/`min` are `maxsd`/`minsd` with the value as the destination (the C comparisons'
  results). The volume branch leaks its volume; `MRIwrite(TempMRI, sname)` takes the default
  vector (NULL) and intent (-1).
- **FS-633:** `getFaceNorm(mris, fno)` inside `for (fno = 0; fno < vt->num; fno++)` takes the loop's
  counter where `vt->f[fno]` (used for `face->area` on the line before) is meant. Its only caller
  (mrisurf_integrate.cpp, under `Gdiag & DIAG_WRITE`) writes diagnostic files.
- **FS-634:** `getFaceNorm(mris, fno)` for `fno` up to `vt->num - 1` reads past the cache when a
  vertex lists more faces than the surface has (srd's random meshes list a face twice for a vertex
  whose face repeats it): the official probe crashed (signal 11) on seed 17's case 766; the port's
  first version indexed past its cache too (found by `wvl`, fixed before the commit).

## 33. A surface's clusters: surfcluster.cpp, LabelRemoveIslandsSurf / HolesSurf (relay 38 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/surfcluster.cpp` whole into
`crates-freesurfer/larmorx-freesurfer-surf/src/sclust.rs` (every function of the file, the
header-less `sclustReMap0` included); `utils/label.cpp`'s `LabelRemoveHolesSurf` 4138,
`LabelRemoveIslandsSurf` 4167 and `LabelRemoveHolesAndIslandsSurf` 4216 into `labelsurf.rs`.
`clustValueInRange` is fs.filter's `volcluster.rs` (`clust_value_in_range`), reused. Object code:
the unit oracle's `surfcluster.cpp.o` (`<scratch>/D/relay38/sclust.asm`) and `label.cpp.o`.

- **The two recursions** (`sclustGrowSurfCluster` 118, `sclustGrowByDist` 863) run on an explicit
  stack of (vertex, next neighbour) frames; the official recursion's order is kept exactly: the
  neighbour's `undefval`, `|val| < thmin` and `clustValueInRange` tests happen when the loop reaches
  that neighbour (after the earlier neighbours' whole subtrees), and `sclustGrowByDist` visits every
  neighbour (its tests are at the callee's entry, so a vertex beyond the distance is visited, not
  marked, as many times as it is reached). The frames: `sclustGrowSurfCluster` pushes six registers
  and takes 0x18 bytes (80 bytes a level with the return address); `sclustGrowByDist` 0x28 (96).
  `vnum` is re-read after each recursive call (`movzwl 0x20`): the topology does not change during a
  growth.
- **FS-901:** with 8 MiB the official recursion holds 104,857 nested 80-byte `sclustGrowSurfCluster`
  frames less what the rest of the program takes: measured (`validation/probes/fs-surfio/stack.py`,
  `<scratch>/D/relay38/stack.log`), the official probe completes a growth 103,500 levels deep (2 x
  51,750 strips, 100 x 1,000 and 200 x 500 grids at 100,000) and crashes at 104,000 (2 x 52,000) and
  beyond (3 x 40,000, 300 x 600, 400 x 400); the port's depth for each. One cluster of a whole
  recorded hemisphere (the six white surfaces of `real.py`'s heads, 119,164 to 148,828 vertices) goes
  71,053 to 87,414 deep (58 to 60 % of its vertices): no crash; a hemisphere of more than about
  175,000 vertices (high-resolution surfaces) would. `real.py --scl`'s labels (cortex and three
  Brodmann labels on six hemispheres): 24 of 24 identical in both modes, no FS-901. The callers on recon-all's default paths
  (`mrisMarkIntersections(…, FillHoles)` and `MRISfillHoles`, which cluster the inverse of the
  intersections: the whole surface) are reached only with `--fill-holes` (`mris_remove_intersection`
  defaults to `FillHoles = 0`, `mris_make_surfaces`/`mris_place_surface` pass 0); `mri_label2label
  --annot-fill-holes` (`AnnotFillHoles` → `LabelRemoveHolesSurf` of each parcel, whose inversion is
  most of the hemisphere), `mri_surfcluster` and `mri_glmfit`'s simulations reach it with large
  clusters. Measured by `validation/probes/fs-surfio/stack.py` (see §133 of the spec for the
  numbers).
- **FS-902:** `scs[nMax].nmembers` with `scs == NULL` (`NClusters == 0`) after `DumpSurfClusterSum`
  printed nothing; the dashes and `n = 0 0` are printed before the crash.
- **FS-903:** `SurfClusterSummary` indexes `scs[clusterno - 1]` for any `undefval` not 0;
  `sclustSetSurfaceValToCWP` `scs[vtx_clusterno - 1]`; `sclustReMap` `Orig2Sorted[cOld - 1]` and
  `Orig2Sorted[undefval - 1]`; `sclustPruneByCWPval` `ClusterList[n - 1]`; `sclustAnnot` passes a
  negative number to `CTABannotationAtIndex` (`index %d was OOB`) and stores its uninitialised `annot`
  (the previous vertex's in practice: a stack slot); the growths index `vertices[SeedVtx]` unchecked.
- **FS-904:** `int map[10000]` on the stack of `sclustPruneByCWPval`.
- **FS-905:** the first loop keeps `pval <= thresh`, the second removes `pval > thresh`: a NaN is in
  neither, and its vertices get `map[n - 1] + 1` with `map[n - 1]` never written.
- **FS-906:** `fopen(fname, "w")` unchecked, then `fprintf(fp, ...)` on `NULL` (glibc crashes in
  `__fprintf_chk`'s stream lock even when the list is empty: `info` is always written).
- **FS-907:** `static VERTEX *v1` keeps a pointer into the surface of the first call; the
  `ncalls == 0 && vtxno >= 0` check does not work after the first call (FreeSurfer's own comment).
- Operand orders (the NaNs): `SurfClusterSummary`'s `weightvtx[n] += vtxval` and `weightarea[n] +=
  vtxval * vtxarea` compile to `cvtss2sd val; addsd weight` and `mulss val, area; cvtss2sd; addsd
  weight` (the new term the destination: `add64(term, sum)`, the product `area * val`); the FWHM
  sum likewise (`fwhm + sum`); `area +=`, the centroid sums, `sclustSurfaceArea` and `sclustWeight`
  keep the running value first. `fwhm == 0 → 1.0` folds to `q = fwhmmean2` (no division).
  `sclustSetSurfaceValToCWP`'s `val * SIGN(maxval)` compiles to a select: `val` itself for `maxval >
  0`, else `-(double)val` narrowed (exact; a NaN keeps its quieted payload). `sclustGrowByDist`'s
  flat distance is `sqrtss` (`sqrtf` called only for a negative sum: never), the spherical one
  `cvtss2sd` of the `float` dot product (`(x1 x2 + y1 y2) + z1 z2`), `divsd r2`, `acos`, `mulsd r`;
  `r2 = (y² + x²) + z²` in `float`. glibc's `acos` sets EDOM outside [-1, 1] (a vertex farther from
  the origin than the seed: found by `scl`'s `errno`).
- `sclustSurfaceCentroid`, `sclustMaxClusterWeightVtx` (`minss`/`maxss` with the new value first:
  the C comparisons' results, a NaN never taken) as their C.
- `LabelRemoveHolesSurf`'s `stat` table is `double` (`cvtss2sd` at the store, `cvtsd2ss` at the
  load: a signalling NaN comes back quiet).
- `sclustSaveAsPointSet`'s `%g` takes the vertex's `float` coordinates promoted.

## 34. The copies between vertex fields; MRISwriteD / Marked / Area, MRISreadMarked (relay 38 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_vals.cpp` 400-411,
496-509, 712-771, 857-1384 (every two-operand copy, the cropped copies, the curvature copies,
`MRISclearFaceMarks`) into `valcopy.rs`; `utils/mrisurf_io.cpp` 810-823 (`MRISwriteD`), 5984-6017
(`MRISwriteMarked`, `MRISreadMarked`), 6023-6036 (`MRISwriteArea`) into `curvfile.rs`.

- `MRIScopyToCropped`'s unsupported-target message names `MRIScopyFromCropped` (copied text);
  `MRISreadMarked`'s allocation message names `MRISwriteMarked` (never reached: `calloc` of a
  vertex count); `MRISreadMarked` returns `Gerror` without restoring the curvatures or freeing its
  copy when the read fails.
- `MRIScopyValuesToVal2Bak` is defined but not declared in any header (the probe declares it).
- `MRISaddToValues` compiles to `movss val; addss x; movss` (the vertex's value the destination).
- **FS-908:** the imports index `curvs[vno]`, `vals[vno]`, `*MATRIX_RELT(m, vno + 1, col)` for every
  vertex, unchecked (`MATRIX_RELT` of column 0 reads the matrix's own padding).
- `mris_place_surface --area-map` (recon-all's `?h.area`, `?h.area.pial`) is `MRISread`,
  `MRIScomputeMetricProperties`, `MRISwriteArea`; MRISwriteCurvature places a name without a folder
  beside the surface with its hemisphere first (the probe's first `flr war` run wrote six files
  `?h.w.area` into the recorded heads' folders that way: moved to
  `<workspace>/archive/2026-11-16-relay38-stray-area-files/`).

## 35. The surface hash table, mrisMarkIntersections, MRISfillHoles (relay 39 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrishash.cpp`'s face table and
its tests (88-1499 less the closest-vertex and closest-face searches, 2304-2416) into
`crates-freesurfer/larmorx-freesurfer-surf/src/mht.rs`; `utils/tritri.cpp` 1-497 into `tritri.rs`;
`utils/mrisurf_vals.cpp` 299-361 (`MRISfillHoles`) into `vals.rs`;
`utils/mrisurf_metricProperties.cpp` 13027-13064 (`mrisMarkIntersections`) and `MRISmarkEdge`'s
`FillHoles` step into `props10.rs`.

- **The table's storage.** FreeSurfer's `MRIS_HASH_TABLE_NoSurface` holds `MHBT
  **buckets[2000][2000]` (32 MB, zeroed by `bzero` in the constructor; a column of 2000 bucket
  pointers `calloc`ed at its first bucket, each bucket `calloc`ed with 4 bins, doubled by
  `reallocBins`); the port keeps a map from the voxel to its list (only looked up by voxel: the
  diagnostics' whole-table walk in `captureFaceData`, behind `Gdiag & DIAG_SHOW`, prints nothing:
  its `fprintf` is inside `if (0)`). The OpenMP locks (`lockBucket`, `checkThread0`) change nothing
  in a serial caller. `existsBuckets2` gates on the column; a lookup without a bucket is the same as
  one without a column.
- **`MAX`** is `macros.h`'s `((a) >= (b) ? (a) : (b))` (`matrix.h` includes `macros.h` before
  `hips.h`'s guarded one; `mrisurf_base.h`'s is not included in `mrishash.cpp`).
- **`W2VOX`** is `(int)((x / ares) + TABLE_CENTER)` with `ares` the `float` resolution promoted and
  `x` `double`; the vertex table's `WORLD_TO_VOXEL(float)` overload computes in `float`. The
  `float` overload of `mhtAddFaceOrVertexAtCoords` is only reached by `captureVertexData`.
- **`mhtFaceToMHT`'s `Gx >= 0` block** computes three distances and calls `DiagBreak()` (nothing
  seen).
- **The capacities.** `VOXEL_LISTgw` (10,000 voxels, 120 KB on the stack) prints
  `fprintf(stderr, "%s(%d, %d, %d): complete list too big!\n", __func__, ...)` and `ErrorPrintf`s
  the same text for each voxel left out (FS-911); `mhtDoesTriangleVoxelListIntersect`'s `int
  facelist[10000]` `ErrorPrintf`s `%s: MHT_MAX_FACES exceeded!` and calls `exit(1)` (FS-912);
  `MHTexpandToTouchingFaces`'s 10,000 (`"%s:%d exceeded fnoListCapacity"`, `__FILE__` the official
  build's `<build>/utils/mrishash.cpp`, lines 1337 and 1354) is never reached: `VERTEX_TOPOLOGY::num`
  is an `unsigned char`, so a face touches at most 3 x 255 faces.
- **FS-910:** `mhtAddFaceOrVertexAtVoxIx` clamps (`Coerces (xv,yv,zv) to be sane`), but
  `acqBucket(int, int, int)` returns `NULL` for any index outside `[0, TABLE_SIZE)`.
- **FS-909, FS-913:** `ceil` and the voxel arithmetic are converted with `cvttsd2si`: `INT_MIN` for
  NaN and out-of-range values; `mainsteps_reqd`/`rungsteps_reqd` then become 1, a voxel `INT_MIN`.
  A NaN corner `a` with finite `b`, `c` makes the main walk's points NaN from step 1: the path from
  the finite voxel to `INT_MIN` on the NaN axis spans 2^31 voxels, each beyond the list's 10,000
  printing two messages after a 10,000-entry search: hours (the official probe's 5-second alarm
  ends it). A NaN `b` or `c`: `MAX` takes the other length when the first is NaN. The port's first
  limit (2^32 steps) let one such path of 2.1 x 10^9 voxels run in a unit test with `reproduce`,
  each dropped voxel's two messages into the test's buffer, until its 16 GiB memory box ended it
  (relay 39, `tests/mht_defaults.rs`'s FS-913 case): the limits are now 2^28 steps, 2^22 voxels and
  a million dropped voxels.
- **The official build's speed.** `mhtVoxelList_Add`'s duplicate search is linear, so a face of `n`
  voxels costs about `n^2 / 2` comparisons: a 1,000 mm sliver (a vertex moved far from a far
  surface) passed the probe's 5-second alarm in FreeSurfer and took 0.45 s in the port (whose list
  keeps a set beside it past 256 voxels); the probe's moves are relative and its large triangles at
  1 or 2 mm since.
- **FS-914:** `mrisMarkIntersections` prints `  Found %d holes` with `nClusters`;
  `MRISfillHoles` prints `MRISfillHoes(): found %d holes` (sic) and its summary with `nClusters - 1`,
  and frees the cluster list only when `nClusters > 1` (a leak, nothing seen).
- **FS-915:** the binarized map is `val > thresh`, the inverted one `val < thresh`.
- **FS-916:** `MRISclearMarks` skips ripped vertices; the hole filling's `val = !marked` covers every
  vertex, and the clusters grow through ripped vertices (`sclustGrowSurfCluster` ignores rip flags).
- **FS-901 on recorded heads:** `mrisMarkIntersections(…, 1)` on a recorded `?h.orig.nofix`
  (`real.py --mki`) crashes the official build (signal 11) in the hole filling's cluster growth: the
  one unmarked cluster of the whole surface goes deeper than its stack (`mris_remove_intersection
  --fill-holes` on such a surface would crash too); the port grows it in full. On `orig`, `white`,
  `pial` and `inflated` the growth completes.

## 36. mrisurf_vals.cpp's marks, settings, rips, filters and the long-range sampling (relay 40 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_vals.cpp` 57-299,
366-460, 512-700, 774-856, 1404-1545, 1686-1790, 1857-2200 (but 2200-2284, `#if 0`), 2286-2537,
2693-2900, 2977-3108, 3224-3272, 3435-4110 into `crates-freesurfer/larmorx-freesurfer-surf/src/`
`valmarks.rs` (marks, settings, rips, face tests, `detectContrast`), `valfilter.rs` (averages,
medians, the Gaussian, mode and soap-bubble filters) and `sampdist.rs` (`MRISsampleAtEachDistance`,
`MRISsampleDistances`, `MRISsampleDistances_new`). Left for their programs' items (reached by one
program or none on the default paths): `MRISlogOdds` (`MRISdistanceTransform`), `MRISripZeros`,
`MRISripUnknown`, `MRISdilateRipped`, `MRISerodeRipped` (`MRISsetRipInFacesWithRippedVertices`),
`MRISdilateConfined`, `MRISmarkRandomVertices`, the `VALS_VP` setters (1790-1855), the three
`MRISaccumulate*` (their `SQR(dof)` overflows `int` past 46,340), `MRIScomputeAverageCircularPhaseGradient`,
`MRISmodeFilterAnnotations`, `MRISannotation_to_label`, `MRISgetHistogram`, `MRISclearWhichAndVal2`,
`MRISdilateVertexToSum`.

- **The object code decides the bits** (the unit oracle's `mrisurf_vals.cpp.o`, `objdump -d`):
  `MRISnegateValues`' `v->val *= -1.0` is `xorps` (the sign bit flipped, a NaN's too);
  `MRISabsVals`, `MRISabsCurvature` `andps`; `MRISscaleVals`, `MRISmulVal` `mulss` with `val` the
  destination. Every averaging loop (`MRISaverageVals`' OpenMP body `._omp_fn.0` too, and
  `MRISaverageCurvatures`) tests `vnum <= 0` and then stores the value without the `divss` by 1: a
  signalling NaN at a vertex without neighbours stays signalling (the port did divide in
  `props10::mris_average_curvatures` before this relay; it now shares `valfilter`'s loop). The sum is
  `addss <neighbour>, <val>` (the running value the destination); `num` counts from 0 in `float`.
  The medians' even middle is `addss a[n/2], a[n/2 - 1]` then `mulss 0.5`: the lower element is the
  first operand (the C writes `a[n/2] + a[n/2 - 1]`). `MRISgaussianFilterD`: `nbr_wt = 1 - wt` once,
  each product `cvtss2sd d` times the weight (`d` first), the sum and norm `addsd` in place, the
  quotient `cvtsd2ss`. The soap bubbles: `mean` from 0.0 (`addsd mean, cvtss2sd(val)`), `divsd` by
  the count, `cvtsd2ss`. `MRISminFilterCurvatures` uses `minss` with the neighbour as the destination:
  the C `<`'s result.
- **`MAX_NEIGHBORS`** (1024) is the medians' stack array (`sub $0x1000,%rsp`): more than 1,023 values
  overrun it into the stack protector (FS-971).
- **The mode filters' table** is `calloc(max_val + 1, sizeof(int))` and `memset` at every vertex,
  then a scan of `max_val + 1` entries: `O(nvertices x max_val)` time; the port counts only the values
  met (the same answer, `mode_of`). `max_val` is raised by `v->val > max_val` (`cvtsi2ss`, `comiss`)
  and set by `cvttss2si` (`INT_MIN` for NaN and beyond); glibc's `calloc` returns `NULL` with `errno`
  `ENOMEM` when `nmemb * size` overflows `size_t` (a negative `max_val + 1`), so `ErrorExit` prints
  `Cannot allocate memory` first. `calloc(0, 4)` (a `max_val` of -1) gives a valid block of no
  entries: `histo[0]` is then read outside it, but the scan `1..=max_val` is empty and `max_index`
  stays 0, so the answer (0) does not depend on what is read. FS-972's write past the table is one
  `int` increment past a `calloc`ed block; in 2,000 probe cases the official build never crashed on it.
- **FS-973's hang** prints `iter <k>: ...` with `printf` on an unbuffered standard output for as long
  as the program runs: the probe keeps NaN out of the cases that may call `MRISmodeFilterZeroVals`
  (a 5-second alarm would fill its output file with millions of lines).
- **`MRISsampleDistances`' trace** (`static int traceCount; ... (++traceCount > 0) ? NULL :
  "./MRISsampleDistances_new.txt"`) is never opened: the counter is above 0 at its first test, so
  `mrisDumpShape` and the `IMMEDIATE EXIT` are dead code. `mrisCheckVertexFaceTopology` is
  `returnTrue()` (its checks are switched off). `MULTI_DIST_SCALING` is undefined (0): the
  `distance_scale` paths and the `c[]`, `nc[]` report are not compiled; `c[]`/`nc[]` accumulate but
  are never read. `vnb[]` is only read by the warning. `vt->v` is `realloc`ed to `vCapacity`; with a
  negative sum of counts `vCapacity` can fall below `vtotal` (later reads beyond the block) or below
  0 (`realloc` of a huge size gives `NULL`, then `vnt->v[n2]` faults); `vt->vtotal` is a `short`, so
  more than 32,767 stored neighbours wrap it negative and `cheapAssert(vt->vtotal < vCapacity)` passes (FS-976);
  counts whose sum passes 32,767 are harmless while the rings hold fewer (relay 83: the port refused them until then).
- **FS-974** is `vno % (mris->nvertices / 10)` evaluated before the rip test, at vertex 0: `idiv` by
  0, signal 8 (observed in the probe on grids of fewer than 10 vertices).
- **FS-977:** the `v<n>.log` loop reads `v->dist_orig[i]` of `Gdiag_no` without a rip test; a ripped
  vertex never had its original distances grown, and a surface read by `MRISread` has none: the
  official build faults (signal 11) after creating the empty file (observed); a `Gdiag_no` beyond
  the vertices reads `vertices_topology[Gdiag_no]` outside the array (not generated).
- **The repeated neighbours.** `MRISread` leaves every vertex's `nsizeMax` at 3, so the sampling
  starts from `vtotal = v3num` and appends the asked rings again (the source's comment: "IT IS
  PUTTING REPEATS OF THE 1..v->nsize rings ONTO THE END OF THE LIST"); the symmetric averaging uses
  the first place of the vertex in each neighbour's list.

## 37. mrisurf_vals.cpp's one-program rest (relay 41 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_vals.cpp` 1485-1527,
1547-1785 (but `mrisMarkBadEdgeVertices`, relay 40's), 1790-1855, 2539-2596, 2901-2975, 3274-3306,
4113-4204 and `utils/mrisurf_topology.cpp` 2665-2690 into `crates-freesurfer/larmorx-freesurfer-surf/src/valrest.rs`.
With relay 40's `valmarks.rs`, `valfilter.rs`, `sampdist.rs` and relay 38's `valcopy.rs`, every
function of the file is ported but `MRISlogOdds` (it waits for `MRISdistanceTransform`),
`MRISgetHistogram` and `MRIScomputeAverageCircularPhaseGradient` (no caller in FreeSurfer 8.2.0; the
second writes `VECTOR_ELT(vdf, n + 1)` for every 1-hop neighbour while `vdf` holds only the unripped
ones, past it when one is ripped).

- **`MRISmodeFilterAnnotations`' order** (FS-978, FS-979): the `max_index` loop calls
  `annotation_to_index`, which reads `$FREESURFER_HOME/Simple_surface_labels2009.txt` when
  `num_entries <= 0`; only then `if (mris->ct) set_atable_from_ctable(mris->ct)`, which returns at
  once when `num_entries > 0`. The comment ("reset the annotation table using the surface's own
  colortable when it's available") says what was meant. `mris_ca_label` calls
  `set_atable_from_ctable(gcsa->ct)` at line 160 with `mris->ct = gcsa->ct`, so its tables agree
  (the recorded heads' filter: identical in both modes). The object code (`mrisurf_vals.cpp.o`):
  `max_index + 1` is `add $1, %r13d; movslq` (32-bit, then sign-extended: an index of `INT_MAX`
  asks `calloc` for `0xffffffff80000000` entries and fails; `ErrorExit` prints `-2147483648`); each
  vertex `memset`s both tables (`(max_index + 1) * 4` bytes) and the candidate scan runs `i = 1 ..
  max_index` only when `max_index` is not 0. With FS-979's tables of one entry (`calloc(1, 4)`: a
  32-byte chunk), `histo[1..5]` land in the chunk's padding and `histo[6..]` in the next chunk
  (`annotations`', `histo[8 + j]` aliasing `annotations[j]`); in 2,000 probe cases (63 to 105 of them
  FS-979's) the official build never crashed and always gave the defined part's result.
- **`MRISdilateVertexToSum`** (FS-982, FS-983): `nvertices` is declared before the `while` and only
  incremented. The object code adds a measure value as `cvtss2sd; addsd (%rsp), %xmm0` (the value
  the first operand) and an area as `addsd %xmm0, %xmm1` (the sum first). The loop test is `comisd`
  then `jbe`: a NaN sum or target ends it. With no pass run the compiler calls `SetSurfHopList(vno,
  surf, 0)` and returns the mask at once (the mask loop removed): `SetSurfHopListAlloc` `calloc`s
  arrays of 0 hops and `vtxlist[0][0]` writes through a zeroed pointer (signal 11, FS-530). The hop
  lists of the error paths and the final one are leaked. On the recorded heads' white surfaces
  (119,000 to 122,000 vertices), the running count passes the vertex count at pass 45 or 46 for a
  disk of 50 mm (the passes' own counts 11,000 to 12,600 at the end): FreeSurfer's `--dilate-vertex`
  works up to a radius of about 40 mm on a hemisphere.
- **The `VALS_VP` setters** dereference `v->vp` for every unripped vertex: NULL faults (FS-981); the
  arrays are `calloc`ed (`orig_vals`) and `malloc`ed (`vals`, not cleared) with `nvals =
  parms->nfields` in `MRISvectorRegistration`, so `MRISsetValuesToCurvatures` before a store reads
  uninitialised memory there (the caller's matter; the port's arrays are what the caller gives).
  The port hangs a `ValsVp` behind a mutex on the vertex's `vp` (`Opaque`), shared by copies as C
  shares the pointer.
- **`MRISripUnknown`, `MRISdilateConfined`** keep `annotid` in a stack slot never initialised
  (`0x4(%rsp)` in `MRISripUnknown`): with `ct == NULL` `CTABfindAnnotation` returns before writing it
  (FS-984). `MRISdilateConfined`'s inner `continue` after a set neighbour only continues the
  neighbour loop (setting the voxel again), which changes nothing; its `new_annot` is unwritten when
  `CTABannotationAtIndex` fails (FS-985), as is `MRISannotation_to_label`'s `annot` (which then
  `LabelAlloc`s with `mris->ct->entries[annot_index]->name`: a crash for no table or an empty place).
- **Arithmetic** from the object code: `MRISripZeros` calls `fabs` (`-fno-builtin`) and tests
  `1e-5 > |v|` with `comisd` (NaN never rips); `MRISdilateRipped` and `MRISerodeRipped` store the flag
  in `tx` by `cvtsi2ss` and back by `cvttss2si` (exact for a byte); the accumulations compute
  `(float)t * x` and `(float)d * val` with the count the destination, `addss`, `divss` by `(float)(t +
  d)`, and `SQR(dof)` by 32-bit `imul` (wrapping past 46,340); `MRISmarkRandomVertices` narrows the
  draw with `cvtsd2ss` and marks when `p > r` (`comiss`).

## 38. mrisurf_topology.cpp's rest (relay 42 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_topology.cpp` 320-356,
407-488, 509-603, 836-849, 878-904, 921-950, 995-1028, 1688-1834, 1957-1967, 2160-2215, 2698-2715,
2726-2872, 2874-3085, 3143-3159, 3355-3416 into `crates-freesurfer/larmorx-freesurfer-surf/src/toprest.rs`.
With relays 12-41's `topology.rs`, `nbhd.rs`, `coords.rs`, `props8.rs`, `props10.rs`, `discrete.rs`,
`binarize.rs` and `valrest.rs`, every function of the file is ported but `mrisDivideEdgeTopologically`,
`mrisDivideFace` and `mrisInitializeNeighborhood` (2258-2519: `mris_fix_topology`'s retessellation
through `mrisurf_defect.cpp`'s `mrisDivideEdge`, with fs.defect's item; they use stack arrays of 100
and 5,000 entries against `uchar` counts) and `MRISfromVerticesAndFaces` (2217-2255, called only by
`python/fsbindings/bindings_surface.cpp`), and the testing helpers `MRIS_VertexNeighbourInfo_*`.

- **`MRISremoveRipped`'s dead growth** (FS-986): the loop at 2926-2942 walks the list from its head
  to `endOfList` and begins (line 2932) with `if (affectedVnosPlus2[vno]) continue;` — every listed vertex's
  entry is at least 1 (the end of the list), so every walked vertex is skipped and no neighbour is
  ever added; `headAffectedVnosPlus2 == startOfRippedTail` after it, so the recompute loop at
  2954-3012 never runs and `MRISfindNeighborsAtVertex_new` is never called. The comment on the
  inner test ("already noted, includes ripped") was copied onto the outer one. The intended path,
  run by the default, has two problems of its own the port avoids: after the search re-allocates
  `vt->v` to the new rings' size (`resizeVertexV`, smaller), the loop at 2995-2998 reads and writes
  the sampled entries past that size (the port saves them first and grows the list), and it reads
  `v->dist[i]` for `i < vtotal` though an added edge (`mrisAddEdge` reallocates the list, not the
  distances) can leave the distances shorter (the port reads what the vertex has). On the recorded
  heads every removal of the vertices outside `cortex.label` meets FS-986 (24 of 24).
- **`removeRippedFaces`** (FS-987): 2760-2772 compact `v->f` (`v->f[v->num++] = out_faces[...]`) but
  never `v->n`. The second test `mris->faces[fno].ripflag == 1` reads the new index's face, always an
  unripped one after the compaction: never true.
- **`removeRippedVertices`** (FS-988, FS-995): 2803 `memcpy(mris->vertices+out_vno, mris->vertices+vno,
  sizeof(VERTEX))` ("GROSS HACK") moves the `VERTEX` only; `vertices_topology` is not moved, and the
  loop at 2808-2843 runs `vno < nvertices` (the new count) over the old topologies, testing
  `mris->vertices[vno2].ripflag == 1` on the compacted array; `out_vnos` is -1 for every ripped
  vertex, so a neighbour that test keeps maps to -1, and so does a kept face's ripped vertex
  (2845-2850). In 2,000 probe cases (`top` seeds 7, 13, 17) almost every renumbering of a surface with
  a ripped vertex before an unripped one wrote -1 (182 of them in `reproduce`). The struct copies
  share `FACE::norm`/`gradNorm` (`DMATRIX *`) and `VERTEX::vp` between two places (FS-994):
  `MRISfree` releases both. Only `MRISinflateBrain` with `explode_flag` (`mris_inflate`'s explosion)
  calls the renumbering (`mrisurf_integrate.cpp` 2848), after `MRISsetOrigArea`.
- **`mrisRemoveEdge` / `mrisRemoveVertexLink`** (FS-989, FS-992): both carry `// BUG doesn't adjust
  v2num etc.`. `mrisRemoveEdge` moves `(vnum - i)` entries after decrementing `vnum` and never touches
  `vtotal`. `mrisRemoveVertexLink` moves `(v->vtotal - (n + 1)) * sizeof(int)` bytes: an `int` times a
  `size_t`, so a negative count becomes about 2^64; glibc 2.35's `__memmove_avx_unaligned_erms`, for a
  length past its large-copy threshold with the destination before the source, copies the first and
  last vectors of the range (the last ones computed from the wrapped end: memory just before the
  list) before a loop that runs no time: the probe saw other vertices' lists hold numbers such as
  1050841300 afterwards, no crash. `MRISremoveTriangleLinks` is called only `if
  (IS_QUADRANGULAR(mris))` by the integrators (`mrisurf_integrate.cpp` 813, 1276, 2295, 2606, 2732,
  2970), `mrisurf_mri.cpp` (119, 479, 902, 1091), `mris_smooth` and `retinotopy.cpp`; recon-all's
  surfaces are triangle files (type 3).
- **`mrisRemoveLink`** (FS-990): 2177-2185 set `face->ripflag = 1` for a face holding `vno2`, then test
  `if (face->ripflag >= 2)` before calling `mrisRemoveFace`: only a face already ripped with a flag
  of 2 or more is removed (and that face may not hold `vno2`). `mrisRemoveFace` (2698-2715) counts with
  `mrisCountValidLinks(vno1, vno2)`, which counts `vno1 -> vno2` in face order only. Callers:
  `mrisTearStressedRegions` (`mrisurf_deform.cpp` 2389, 2411, `explode_flag`), `mrisurf_deform.cpp`
  81, and an `#if 0` block of `MRISinflateBrain`.
- **`MRISisSurfaceValid`** (FS-991): 1763-1764 `vnop = vn->v[0]; mris->vertices[vnop].marked = 1;`
  with no test of `vnum`; `MRISread`'s lists of a vertex without neighbours come from
  `mrisCompleteTopology`. The final `if (patch && (nffm || nvc)) return 0; else if (nvf || nffs ||
  nffm || nvc) return 0;` makes a patch with border vertices or single-face edges return 0 too.
- **`MRISgetSpatOrderedNeighbors`** (FS-993): 3361 `face = &surf->faces[vt->f[0]]` with no test of
  `num`; the corner loop `for(k=0; k < 3; k++) if(face->v[k]==centervno) break;` leaves `k` 3 when
  the face does not hold the centre, then `k++` gives 4 and `face->v[4]` reads `FACE`'s next fields.
- The probe's `top` needed `mrisRemoveFace`, `mrisRemoveVertexLink`, `mrisStoreVtotalInV3num` and
  `MRISgetNeighborsBeginEnd` declared by hand (no header, or `utils/mrisurf_deform.h` only).

## 39. mrisurf_deform.cpp's soap bubbles (relay 42 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_deform.cpp` 2502-2592
(`MRISsoapBubbleVertexPositions`), 2600-2692 (`MRISweightedSoapBubbleVertexPositions`), 2700-2782
(`MRISsoapBubbleOrigVertexPositions`), 2784-2870 (`MRISsoapBubbleTargetVertexPositions`) into
`crates-freesurfer/larmorx-freesurfer-surf/src/soap.rs`.

- **The diagnostic vertex** (FS-996): 2510 and 2608 test `Gdiag_no >= 0 && (mris->vertices[Gdiag_no].marked
  == 0)` with no upper bound; the weighted bubble also calls `MRISprintVertexStats(mris, Gdiag_no, ...)`
  under `DIAG_VERBOSE_ON` (2688), which reads the vertex too.
- **The plain bubble's count** starts at 1 (`num++` for the centre, the `if (v->marked == 2)` test
  commented out at 2531), so `num > 0` always holds and every unripped vertex not fixed is computed
  and marked 3 in the first pass, whatever its neighbours; the original and target bubbles use only
  neighbours of mark 1 or 2 (`vn->marked > 2` skipped), so a free region is filled from its border
  inwards, one ring per pass.
- **The weighted bubble's sums**: `float x` with `x += norm * vn->x` (`norm` a `double`): the sum is
  rounded back to `float` at every term (SSE2, no excess precision); `v->tdx = x / total_norm` divides
  in `double`. Its `if (total_norm > 0)` always holds.
- The plain bubble's moving message prints `tdx` (the new position) after "from" and `x` (the old)
  after "-->": its words are the wrong way round; kept (a message only, no ID: the values are right).
- `mris_fix_topology` runs `MRISsoapBubbleVertexPositions(mris_corrected, nsmooth)` on the
  retessellated vertices (`mrisurf_defect.cpp` 8866, recon-all's default path); `mris_make_surfaces`
  1617, 1763, 4869, 5130; `mrisurf_mri.cpp` 706; `mris_smooth` 163 (its marked-vertex option);
  `mrisurf_deform.cpp` 4003-4004, 4064, 4135, 5382.

## 40. mrishash.cpp's closest searches (relay 43 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrishash.cpp` 999-1029
(`BruteForceClosestFace`), 1497-1634 (the two bucket scans), 1636-1877 (`findClosestVertexGeneric`),
1922-2162 (`findClosestFaceNoGeneric`), 2165-2300 (`findClosestSetVertexNo`, `findClosestVertexNoXYZ`,
`findVnoOfClosestVertexInTable`, `mhtBruteForceClosestVertex`), 2423-2562 (the public functions) into
`crates-freesurfer/larmorx-freesurfer-surf/src/mhtfind.rs`.

- **The dead fallback** (FS-997): `findClosestVertexNoXYZ` (2197-2223) tests `if (-1 == rslt)` where
  `rslt` is `findClosestVertexGeneric`'s return, which is `NO_ERROR` on every path (its only `return`,
  1876); the brute-force search after it ("brf - should always find one that is closest") never runs.
  The callers test the vertex for -1: `mri_surf2volseg.cpp` 738-780 (`if(lhwvtx < 0) dlhw = 1e10`),
  `mri_aparc2aseg.cpp` 665-673, `mri2.cpp` 4774-5190, `label.cpp` 3656 and 3736 (`min_vno >= 0`),
  `mrisutils.cpp` 2603 (`dminsurf < l2s->dmax`): the "far" answer is the design they rely on. Rule C.
- **Unchecked kinds** (FS-998, FS-576): `MHTfindClosestVertexGeneric` (2423), `MHTfindClosestVertexNo2`
  (2493), `MHTfindClosestVertexSet2` (2520), `MHTfindClosestVertexInTable` (2536) and
  `MHTfindClosestFaceGeneric` (2546, its check commented out: "seen to fail when VerticesAndSurface")
  call the table's methods with no `checkConstructed*`. The bucket scans read `surface.vertices(bin->fno)`
  or `f[fno]` and `surface.faces(fno)` with no bound. Every caller of the generic vertex search in
  8.2.0 builds a vertex table (`mrisurf_compute_dxyz.cpp` 4878, `mrisurf_sseTerms.cpp` 1394,
  `mrisurf_deform.cpp` 1693, `mris_compVolFrac.cpp` 81, at 10 mm), every face-search caller a face
  table (`mrisurf_integrate.cpp` 2179, `mrisurf_deform.cpp` 4276, ...), so the defaults change no
  recorded run.
- **The probe beyond the table** (FS-999): `acqBucket` (671-689) returns NULL outside 0..1999 while
  `mhtAddFaceOrVertexAtVoxIx` coerces stores onto the edge. The searches' `probex_vox + xv` are plain
  `int` sums (signed overflow far outside the table: the object code adds and wraps; nothing is found
  either way).
- **The object code** (`mrishash.cpp.o` of the unit oracle, `SurfaceFromMRIS::XYZPosition`'s
  instantiation, the one `MHTcreate*` of an `MRIS *` builds): the squared distances are
  `((tx - px)^2 + (ty - py)^2) + (tz - pz)^2` with the left operand the destination everywhere
  (`subsd mem`, `mulsd x,x`, `addsd`); `comisd` then `jae` skips (a NaN distance is taken, and replaces
  any best); `minsd` lowers the distance limit (`max_distance_mm > tempdbl`: NaN kept); the probe's
  `vol = p / vres + 1000` (`divsd`, `addsd`), `cvttsd2si`; `near8offset = (mod <= 0.5) ? -1 : 0`
  through `comisd` and `setae` (a NaN place gives 0). `BruteForceClosestFace` sums the centroid from
  `0.0f`, divides by `3.0f`, and its `sqrt(min_dsq)` is an inline `sqrtss` (the `sqrtf` call only for
  `errno` on a negative input). The centroid of the face search is read through the non-inlined
  `mhtFaceCentroid2xyz_float` before the barycentric test (`face_barycentric_coords_template`, its
  corners through `which_coords`, then `mrisurf_metricProperties.cpp`'s array form: `props2`'s).
- **Speed**: FreeSurfer's shells run to the caller's limit when nothing within 1,000 mm can be taken
  (`MinDistSq` starts at 1e6): `MHTfindClosestFaceGeneric(..., 1000, -1, ...)` at 1 mm on a table with
  no face near walks 1,000 shells (8 x 10^9 voxels), `mris_register_label_map`'s 8000 mm 4 x 10^12. The
  port stops at the table's farthest bucket (its box of buckets kept as they are made), the same
  answer; it knows an empty column from one bit (FreeSurfer's 2000 x 2000 column pointers, 32 MB,
  as 0.5 MB of bits), and with `reproduce` passes over the shells of a probe beyond the table that
  reach no voxel of it (a NaN probe's voxel is `INT_MIN`: FreeSurfer walks every shell of nothing
  up to the caller's limit, 8 x 10^9 voxels at 1,000 mm and 1 mm; the probe's `prj` cases met it
  after `MRISprojectOntoSphere` with a NaN radius).
- `MHTfindReportCounts` (469) and its three counters have no caller in 8.2.0: not ported.

## 41. label.cpp's LabelToFlat and the label rips (relay 43 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/label.cpp` 500-530
(`LabelToFlat`), 629-656 (`LabelRipRestOfSurface`), 662-683 (`LabelRip`), 690-714
(`LabelRipRestOfSurfaceWithThreshold`) into `labelsurf.rs`.

- `LabelToFlat` builds `MHTcreateVertexTable(mris, CURRENT_VERTICES)` (1 mm) on every call and
  searches with `MHTfindVnoOfClosestVertexInTable(..., 0)`: one voxel, no global search (§40's
  searches), so a point farther than 1 mm from every vertex keeps its vertex -1 and its position. The
  rips ignore `deleted`. `LabelRip`'s `v->ripflag = Outside` stores an `int` in a `char` (truncated).
- No defect: the four functions read only points within the surface; a label with fewer places than
  `n_points` would read past its points in FreeSurfer as in every label function (the port's labels
  hold their places).

## 42. mrisurf_project.cpp (relay 43 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_project.cpp` whole into
`crates-freesurfer/larmorx-freesurfer-surf/src/project.rs`; the object code (`mrisurf_project.cpp.o` of
the unit oracle) decides the types:

- `mrisSphericalProjectXYZ`'s `sqrt(SQR(xs) + ...)` takes libstdc++'s `float` overload (`sqrtss`, a
  `sqrtf` call only for `errno` on a negative input), so `dist` is a `float` root widened; `lambda =
  DEFAULT_RADIUS / dist` and `xs * lambda` are `double`. `MRISradialProjectOntoEllipsoid`'s `denom` is a
  `float` root too, though the file declares `extern double sqrt(double)` (after the first functions;
  the overload still wins). `MRISprojectOntoCylinder`'s `-1.0 + (float)radius / sqrt(x2 + z2)` is
  compiled as `radius / sqrtf(x2 + z2) - 1.0f` (`subss`: exact, the sum of two floats rounded once
  either way). `MRISprojectOntoEllipsoid` takes `(float)sqrt((double)(g * g - 4 * f * h))`: glibc's
  `sqrt`, which sets `errno` to `EDOM` for a negative argument, and the `ErrorPrintf` that follows then
  prints `Numerical argument out of domain` first (seen in the probe, reproduced).
- Operand orders (NaN bits): `dx = x * d`, `dy = y * d`, `dz = d * z` in the sphere's and the
  ellipsoid's moves, the cylinder's `v->x = dx + x`, `v->z = dz + z`; the radial sum `(y-term + x-term)
  + z-term`; the ellipsoid's `4 * f * h` as `h * (4 f)`, `-g + root` as `root - g`, `2 * f` as `f + f`,
  its DIAG sum `dz² + (dx² + dy²)`; the sphere's DIAG sum `(dy² + dx²) + dz²` then `sqrt + total`.
- `DEFAULT_A`, `DEFAULT_B`, `DEFAULT_C` are all 122.0 (one `.LC17`). `FZERO(a)` and the status tests
  compare in `float`; the sphere's `FZERO(r)` and `FZERO(dist)` in `double` (`fabs` calls).
- `MRISprojectOntoEllipsoid`'s failure returns `MRISradialProjectOntoEllipsoid(mris_src, mris_dst, ...)`
  from inside its loop: with `(mris, mris)` the vertices before the failing one stay projected
  orthographically and are then projected radially from there; no `avgdist` line, the ellipsoid's
  `MRISupdateEllipsoidSurface` once (the radial one's).
- `mrisAssignFaces` (an OpenMP loop under `if_ROMP(experimental)`, each vertex alone) moves each
  vertex onto the sphere first (`project_point_onto_sphere` inlined: `dx = x * d`, ..., `dz = d * z`;
  the results equal `base`'s order, as the subtraction takes the coordinate's NaN first) and ignores
  `which_vertices`.
- No defect of their own: the cylinder and the ellipsoid print their errors and go on with what they
  computed; the crashes the probe meets after them (a cylinder of a surface with vertices on its axis,
  then `MRISupdateSurface`) are the metric properties' known ones (FS-06, FS-121).

## 43. mrisurf_deform.cpp's projection, flattening and intersection removal; MRIScomputeDistanceToSurface (relay 44 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_deform.cpp` 142-386
(`mris_project_point_into_face`, `mrisProjectOntoSurface`, `mrisSurfaceProjector<MRIS>` and
`<MRIS_MP>`, `mrisProjectSurface` both forms, `mrisProjectSurface_CanDo`), 2172-2335
(`MRISflattenPatch`), 4010-4083 (`MRISremoveIntersections`) and `utils/mrisurf_deform.h` 48-61
(`transform`, a `static` in the header) into the new `crates-freesurfer/larmorx-freesurfer-deform`
(`project.rs`, `intersect.rs`: fs.deform's crate, queue item 3.4-06 taken early); `utils/mrisurf_mri.cpp`
7172-7194 (`MRIScomputeDistanceToSurface`) into fs.surf's `surfmri.rs`. The object code
(`mrisurf_deform.cpp.o` of the unit oracle) decides:

- `MRISflattenPatch` works in `float` throughout: `sqrt(nx * nx + ...)` takes libstdc++'s `float`
  overload (`sqrtss`; a `sqrtf` call only for a negative argument, which sums of squares never are), so
  `d`, `d1` and `d2` are `float` roots; `fabs(d1 - d2) > 0.0001` is an `andps` of the `float`
  difference, widened, against `double` 0.0001. `transform` is inlined twice with different operand
  orders: the position's `x'` is `((y * c2) + (x * c1)) - (z * d)` (products with the coordinate in
  the destination register), the normal's `((c1 * x) + (c2 * y)) - (z * d)`; `y'` is `((-ny / d) * x) +
  ((nx / d) * y)` in both (the negation a sign flip, `xorps`); `d2`'s sum is `z'² + (x'² + y'²)`. The
  diagnostic `transformed n` reuses `nx² + ny²` (`nz² + s2`), forms `y'` as `((nx / d) * ny) + ((-ny / d)
  * nx)` and `x'` as `(((nx nz) / d) * nx + ny * ((ny nz) / d)) - nz * d`. `nz /= d` is only computed
  on the rotation's branch (its value is the same). The mean is `sum / (float) an`, so a patch with
  every vertex ripped gives 0/0 (and, as its normal sum is 0 too, the NaN rotation of nothing).
- `mrisProjectSurface(MRIS *)` is a jump table on the status (`ja` past 9: nothing); the pial case
  inlines `mrisProjectOntoSurface` and `mris_project_point_into_face`. The fallback's `SCALAR_MUL(lambda,
  1.0 / norm, lambda)` expands to `lambda[i] * 1.0 / norm`: a division (the `* 1.0` folded);
  `lambda[2] / norm` is never computed (overwritten); `lambda[2] = 1 - (lambda[0] + lambda[1])` is
  compiled `1 - (lambda[1] + lambda[0])`; the weighted sum's products are `xv * lambda`, `yv * lambda`,
  `lambda * zv`. The face pointer is `NULL` exactly when `fno < 0` (`MHTfindClosestFaceGeneric` sets it
  from the number), so a second search finding nothing reads `faces[-1]` in `face_barycentric_coords`
  (memory before the array) and then crashes on `face->v[n]` (FS-1001), as does a surface whose `mht`
  is `NULL`. The fallback normalises the clamped barycentric coordinates by their Euclidean length, not
  their sum; the point lands on the face (its border), not at the face's closest point. Kept, no ID:
  nothing in FreeSurfer 8.2.0 sets `MRIS_PIAL_SURFACE` (grep: only this switch names it), so no program
  reaches the pial case; it is ported for completeness and checked by the probe alone.
- `mrisSurfaceProjector<MRIS_MP>::project` calls `MRISprojectOntoSphere(MRIS_MP *, radius)` for a sphere
  (itself `cheapAssert(false)`, `mrisurf_project.cpp` 158) and then its own `cheapAssert(false)` (line
  328, `0x148`): it never returns. Its one caller, `MRIScomputeSSE_asThoughGradientApplied`, sets
  `useNewBehaviour = false` unconditionally after reading its two environment variables, so the
  `MRIS_MP` path is dead in 8.2.0; `canDo` is still called there (a `constprop` clone with the function's
  `static int shown` and an `fs::debug()` stream; `1 << status` is a `shl %cl`, the count modulo 32).
- `MRISremoveIntersections`: `nbrs` is never changed (its growth is commented out), so `no_progress >=
  nbrs` always holds, the `MAX_INT_REMOVAL_NEIGHBORS` branch never runs, `MRISdilateMarked(mris, 0)` is
  a no-op and the else-branch's `no_progress++` is unreachable; `writeit = 0` makes the per-step
  `MRISwrite` dead. The final recount after a restore uses `FillHoles = 0` whatever the caller passed
  (it only changes the message's count and the marks left); kept, as the code says.
- `mrisSmoothBoundaryNormals` (`mrisurf_deform.cpp` 2446) is an empty body (`#if 0`): `MRISreadPatchNoRemove`'s
  only fs.deform callee does nothing, so the patch readers are READY in fs.surfio (the 3.1 inventory,
  relay 44's NOTES).
- `MRIScomputeDistanceToSurface`: `nint(PAD / mri_mask->xsize)` divides the `int` 10 by the `float` voxel
  size in `float`; with a caller's volume the interior goes into `MRIclone(mri_dist)` and the mask is
  `MRIcopy` of it (no padding), without one `MRIextractRegionAndPad(mri_tmp, NULL, NULL, 10)` (its
  `(box.dx, ...)` and `(region->dx, ...)` lines on standard output).
- Defects (texts in `larmorx_core::defects`): FS-1001 (the pial projection's null reads: refused by
  default, status 139 with `reproduce`), FS-1002 (the flattening's report of a diagnostic vertex beyond
  the surface: memory outside it, no report in either mode), FS-1003 (the report's neighbour lines print
  `v->origarea` instead of `vn->origarea`: corrected by default), FS-1004 (a normal sum of exactly zero:
  `nx / d0` is 0/0 and every unripped position NaN; by default the patch is left unrotated, as
  FreeSurfer's own `FZERO(d)` branch does), FS-1005 (the report's `v->dist[n]` with `dist` `NULL`: a
  crash; by default the report stops).

## 44. The patch readers, the sampled energies, the ray and the overlapping faces (relay 45 of track D)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (source-derived). `utils/mrisurf_io.cpp` 959-1236
(`MRISreadPatchNoRemove`, `MRISreadPatch`) into fs.surf's `patchread.rs`;
`utils/mrisurf_metricProperties_slow.h` 734-1008 (`mrisSampleMinimizationEnergy`,
`mrisSampleNormalEnergy`, `mrisSampleSpringEnergy`, `mrisSampleParallelEnergyAtVertex`,
`mrisSampleParallelEnergy`, `MRISsampleFaceCoordsCanonical`; compiled in
`mrisurf_metricProperties.cpp.o`) into `sampled.rs`; `utils/mrisurf_base.cpp` 1433-1488
(`mrisDirectionTriangleIntersection`), `utils/mrisurf_metricProperties.cpp` 4899-5012
(`mrisFindAllOverlappingFaces`) and 5112-5129 (`MRISdistanceToSurface`, reached by no default-path
program, ported beside its callee) into `overlap.rs`; `utils/mrishash.cpp` 655-669 and 712-715
(`MHTacqBucket` of `float` coordinates) as `Mht::acq_bucket`. `mrisSampleAshburnerTriangleEnergy`, listed
READY by relay 44's inventory, was already ported in relay 37 (`props11.rs`, `real.py --mpx`): the
inventory's row was wrong. The object code decides:

- `MRISreadPatchNoRemove`'s GIFTI branch assigns `MRISread`'s result to its own parameter `mris`: the
  caller's pointer is unchanged, so the caller's surface keeps its vertices (its distances freed before
  the branch), and the rest of the function (`fclose` of a `NULL` stream skipped, the rip loop,
  `MRISremoveRipped`, the dimensions, `patch`, `status`, `MRISupdateSurface`) runs on the new surface,
  which leaks. A `NULL` read dereferences `mris->nvertices` (FS-1006). `MRISwritePatch` has no GIFTI
  branch: a `.gii` name gets the binary patch, which the reader then sends to `MRISread` (GIFTI's XML
  parser fails, `NULL`, the crash).
- The ASCII branch: `fgetl` returns `NULL` at the end of the file, and `sscanf(NULL, ...)` faults in
  glibc (FS-1007). `npts`, `i`, `rx`, `ry`, `rz` are uninitialised locals; a failed `sscanf` leaves
  them (FS-1008 after the first point, FS-1010 before). The message for an unreadable point line passes
  `ERROR_BADPARM` to `ErrorReturn` and `ERROR_BAD_PARM` to `ErrorPrintf` (the same value, -4). Neither
  error path closes the stream. `k = -i - 1` for `INT_MIN` is signed overflow; GCC's code gives
  `INT_MAX` (wrapping), which the port reproduces.
- The binary branch's `fread2(&ix, fp)` widens a `short` with its sign; `ix / 100.0` is a `double`
  division rounded to `float` by `MRISsetXYZ`'s parameter. At the end of the file `freadInt` returns its
  local's stale bytes (fs.io's FS-49), which share a stack slot with `fread2`'s frames: memory contents.
- The label branch prints its messages with `printf` and ends with `exit(1)` (not `ErrorExit`); `LabelRead`'s
  `perror(NULL)` on a standard error nothing has written to yet (a file, opened write-only, as the probe's
  children have it) makes glibc try `fdopen(dup(2), "w+")`, which fails with `EINVAL`: `LabelRead`'s
  next message prints `Invalid argument`, not the open's `No such file or directory`. fs.io's `label_read`
  prints the open's own `errno` (the probe marks these cases `PE`, counted, not compared; for track A:
  fs.io would need the stream's orientation, as larmorx-io's DICOM condition stack keeps it).
- `mrisComputeBoundaryNormals` (`mrisurf_metricProperties.cpp` 10338) returns at once; `mrisSmoothBoundaryNormals`
  is `#if 0`. `MRISreadPatchNoRemove` calls `MRISremoveRipped` despite its name; `MRISreadPatch` removes
  them again and only then rips the vertices left without faces (so a second removal is needed for
  those: FreeSurfer's order, kept).
- The minimization and normal energies inline `project_point_onto_sphere` with the sum `z² + (x² + y²)`;
  the spring and parallel energies and `MRISsampleFaceCoordsCanonical` with `(x² + y²) + z²` (the latter
  reusing its own `norm` for the projection). All `sqrt` calls of `float` arguments take libstdc++'s
  `float` overload (`sqrtss`; `sqrtf` only for a negative argument, never met). `devFinite` is called on
  the energies' `float` result and only reaches `DiagBreak`.
- The normal energy's products: `wnx * dx` (the normal in the destination register), then `dx * pnx`,
  `dy * pny` summed `dy pny + dx pnx`, and `pnz * dz` added first: `pnz dz + (dy pny + dx pnx)`. Its two
  roots are `float`, summed in `double` (`sse` is a `double`) and returned rounded.
- The parallel energy at a vertex: the dead `#if 0` branches and the totals `dxn_total` are eliminated;
  `sse += sqrt(len * len)` is `root + sse` (`addsd` with the memory operand second). The sampled parallel
  energy saves and restores `x`, `y` as one 8-byte move and `z`, `fno` separately; with an empty neighbour
  list it returns `mrisSampleParallelEnergyAtVertex`'s `float` directly (the division by 1 skipped).
- The spring energy reads `vn->fno` and the second search's `fno` without checking: `-1` indexes
  `faces[-1]` (FS-1012). Its mean divides by `(float) num`.
- `MRISsampleFaceCoordsCanonical`: when the first search fails, the second search's face is used with a
  third each even if `face_barycentric_coords` would succeed on it; `face` is `NULL` exactly when the
  second fails (`MHTfindClosestFaceGeneric` sets it from `fno`): the crash at `face->v[0]` (FS-1011).
- `mrisDirectionTriangleIntersection`: `x = x0 + nx * dist` is `(double) nx * dist + (double) x0`
  rounded; `dot` is a `double` declared but computed in `float` (`mulss`), then compared with 0 (`jb`:
  a NaN dot is not taken); `dist < min_dist` is `comisd` (a NaN distance is not taken). `static MHBT
  *prev_bucket` is written and never read. The `fno == 1287 || fno == 5038` test only reaches `DiagBreak`.
- `mrisFindAllOverlappingFaces`: `all_faces[1000000]` lives on the stack (4 MB, probed page by page:
  `orq $0x0,(%rsp)`). The first corner's bounds are compared in `float` (`comiss` against 100000.0f
  and -100000.0f), the others with `minsd`/`cmplesd` (equal values differ only in a zero's sign, which
  the walk does not see). `prev_bucket` is per call. The face's own rip flag is cleared at the end
  whatever it was (its callers skip ripped faces). `all_faces[i] < 0` is never true.
- Defects (texts in `larmorx_core::defects`): FS-1006 (the GIFTI branch: refused by default),
  FS-1007 (an ASCII patch of no line: an error by default, status 139 with `reproduce`), FS-1008 (a
  missing number after the first point: an error by default, the previous point's with `reproduce`),
  FS-1009 (the messages' zero-based vertex number and `>` for an equal one: kept), FS-1010 (a missing
  first number: memory; an error by default, 0 noted as memory with `reproduce`), FS-1011
  (`MRISsampleFaceCoordsCanonical` with no face: an error by default, status 139 with `reproduce`),
  FS-1012 (a face number outside the faces sampled, or a table of vertices walked: an error in both
  modes), FS-1013 (the overlapping faces' walk of a huge or infinite box: refused in both modes).

## 45. The per-vertex records at FreeSurfer's sizes (relay 68 of track D, 2026-12-17)

FreeSurfer 8.2.0's `VERTEX_TOPOLOGY` is 48 bytes on x86-64 (the pointers `f`, `n`, `e`, `v`, 8 bytes each, and
the counts) and `VERTEX` 464 (the pointers `dist`, `dist_orig` among its fields). The port held each list as
`Option<Vec<T>>` (24 bytes: pointer, length, capacity), so its records were 112 and 496 bytes: on ds000005's
`lh.orig.nofix` (119,308 vertices) 11.45 MB more than FreeSurfer's after the read, read and written in every
surface loop (relay 67's measurement, `docs/findings/freesurfer-mris-smooth.md` §7).

- **The change.** The six lists, and the parked distance buffers of `MRIS` (`dist_storage`,
  `dist_orig_storage`) and `MRIS_MP` (`v_dist`, `v_dist_buffer`), are `Option<ThinList<T>>`: larmorx-core's
  list owned through one pointer, its length (a `u32`) in a 4-byte header before the values, the allocation
  exact (growing or shrinking reallocates to the new length, as C's `realloc`), an empty list allocating
  nothing. `VertexTopology` is now 48 bytes and `Vertex` 464 (`mris::tests::record_sizes_at_most_freesurfers`
  keeps them at most there). The lists' contents, their lengths and every place that reads or grows them are
  unchanged; `c_realloc_list` is `c_realloc` for these lists (FS-117 and the lost list on a refused
  allocation as before).
- **Why this form.** `Option<Box<[T]>>` (16 bytes) leaves the topology record at 80 bytes; per-surface pools
  (one array per list kind, the record holding offsets) reach 48 bytes in safe code, but every list read
  would need the surface's pool (every function taking a vertex record changes), a list that grows leaves its
  old place unused or needs a compaction, and a pool's doubling raises the peak. The thin list keeps
  FreeSurfer's model (one allocation per list, freed when it is reallocated) and `Vec`'s reading interface,
  so only the places that make or grow a list changed. Its `unsafe` code is one audited module of
  larmorx-core (`deny(unsafe_code)` there already, with audited modules); every FreeSurfer crate keeps
  `forbid(unsafe_code)`.
- **Memory** (fs.surf's example `fs_read_timing`, stage `mem`, on ds000005's `lh.orig.nofix`; FreeSurfer's
  `read_bench`): after the read FreeSurfer 140.3 MB, the port 155.5 MB before and 142.6 MB after; the peak
  (inside the second metric properties) 188.5, 210.4 and 195.4 MB (-15.0 MB). The memory tests'
  (`tests/parity/test_memory_peak.py`) peaks before and after, FreeSurfer's in brackets: `mris_smooth`
  206.5-207.9 to 192.8-193.9 MiB (184.0-184.1), `mris_defects_pointset` 156.2-158.3 to 143.6-145.7 (140.2-142.2),
  `mris_extract_main_component` 154.1-157.3 to 142.2-143.6 (229.0-231.6), `mri_tessellate` 26.2-27.2 to
  26.0-27.0 (34.0). What was left above FreeSurfer's was in the metric properties' copy: its step added 31.5 MB
  (first call) and 27.8 MB (second) to the port's resident memory against FreeSurfer's 27.3 and 24.4. The
  copy's own columns are 107 bytes a vertex and 57 a face (26.4 MB here), as FreeSurfer's arrays; the rest was
  the triangle properties' face loop, which kept every range's values (32 bytes a face, 7.6 MB for 238,612
  faces) until one thread stored them. Since 7b807a7b each range writes its faces' area, normal and angles
  into its own part of the copy's columns on its thread (`par::map_ranges_with`; the old loop stays for a
  copy whose columns are missing or short, where the store fails as FreeSurfer's does): the copy's peaks
  173.8 and 195.2 MB became 166.5 and 188.0 (FreeSurfer 167.6 and 188.5), and the memory tests' peaks
  `mris_smooth` 185.0-186.4 MiB (184.0-184.1), `mris_defects_pointset` 143.0-145.9 (139.7-141.7),
  `mris_extract_main_component` 140.9-143.3 (229.0-231.6), `mri_tessellate` 26.8-27.2 (34.0). The surface's
  own triangle loop (`mp_slow.rs`, outside the copy) still keeps its ranges' values.
- **Speed** (`validation/probes/fs-speed/read_stages.py` with the builds before and after in the same
  alternating loop, ds000005's `lh.white`, 5 runs of 3 rounds per thread count, the machine loaded about 16
  by other agents' FreeSurfer runs): `MRISread` 1.08x, 1.31x and 1.33x FreeSurfer's time at 1, 4 and 8
  threads before, 1.03x, 1.13x and 1.12x after; `MRISreadOverAlloc` 1.39x, 1.41x, 1.53x before, 1.22x, 1.13x,
  1.33x after; the triangle file's read 1.37x, 1.46x, 1.19x before, 1.07x, 0.81x, 0.71x after. Every digest the
  same on both builds and on FreeSurfer's side.
- **At the relay's end** (7b807a7b against the build at its start, 7 runs, load 10 to 30): `MRISread` 1.11x,
  1.27x, 1.20x before, 1.03x, 1.14x, 1.09x after at 1, 4, 8 threads; `MRISreadOverAlloc` 1.24x, 1.41x, 1.34x
  before, 1.04x, 1.10x, 1.24x after. The programs (`time_steps.py --base`, 3 rounds, both builds and FreeSurfer
  alternating): `mris_smooth`'s eight recorded calls 0.80x, 0.78x, 0.76x FreeSurfer's time before, 0.75x, 0.72x,
  0.71x after; `mris_extract_main_component`'s four 0.67x to 0.72x on both builds (within the load's spread);
  `mris_defects_pointset`'s eight (`prog.py --time`, 5 rounds) 1.05x, 1.12x, 1.17x before (an earlier loop),
  0.95x, 1.01x, 1.03x after: at 4 and 8 threads still a few hundredths over, all of it the read's parallel
  stages (next).
- **Where the rest of the read's time goes.** At 1 thread (gdb sampling of both benches, 12 rounds), inside
  `MRISreadOverAlloc`, FreeSurfer's shares: the metric properties 26 %, the normals 25 %,
  `mrisCompleteTopology_old` 18 %, the triangle file 16 %, the reader itself 8 %, the vertex distances 5 %; the
  port's: the normals 28 %, the complete topology 22 %, the metric properties 20 %, the triangle file 9 %, the
  reader itself with the face lists' rebuild 13 %, the distances 3 %: the normals and the complete topology
  are each about 1.4 to 1.5 times FreeSurfer's (their hot lines read a vertex's face list and each face's
  vertices, as FreeSurfer's do). At 4 and 8 threads the parallel stages scale less than FreeSurfer's OpenMP
  loops (at 8 threads the normals 2.0x, the metric properties 1.6x, the vertex distances 2.8x FreeSurfer's
  time): their values are computed on the threads but stored on one thread in order (`par::map_store`), and
  the face loop's store makes each face's normal matrix; storing each block's disjoint vertices or faces on
  its own thread (from read-only columns of the positions) is the next step.

## 46. The read, the metric properties and the sampled distances without FreeSurfer's passes (relay 82 of track D, 2026-12-24)

Every surface program begins with `MRISread`, most compute `MRIScomputeMetricProperties` at every step, and
`mris_curvature`, `mris_sphere` and `mris_register` sample long distances. All three are now larmorx's own code for ordinary
surfaces, the bits the same; every other surface, and every one of FreeSurfer's switches, takes the translated functions.

- **The read** (`src/readfast.rs`). FreeSurfer makes the records (464 bytes a vertex, 80 a face) and goes over them some twenty
  times; the normals, the distances and the areas are computed twice from the same positions, and the faces' angles computed and dropped
  (FS-120). Here the file's positions and faces stay in two arrays until everything is known, and each record is written once. At a
  face's three corners `mrisNormalFace` takes the same three edges, so each edge is made unit length once; a vertex sums over its
  faces in increasing order, which is the order of a loop over the faces that adds to their vertices.
- **The rings** (`src/rings.rs`): the 1-hop lists in rows of 8 (the mean is 6), padded with the vertex itself, which its neighbours'
  searches have always seen: how many neighbours a vertex has cannot be guessed, how many a row has can.
- **The metric properties** (`src/metricfast.rs`): computed from two columns, without `MRISMP_load` and `MRISMP_unload`; every status but
  a plane's.
- **`MRISsampleDistances`** (`src/sampfast.rs`). A walk to 10 rings meets some 330 vertices. It now runs on the 1-hop lists and the
  edges' lengths, each vertex's edges in one line of memory, its distances kept by the order in which the walk met them; the walks run on the
  threads, ahead of the draws, which must follow each other. `mris_curvature`'s recorded call draws 158,667,262 random numbers
  for 123,004 vertices (a ring hardly larger than the 10 samples asked for is drawn from until its last ones are met): a vertex too close to one
  taken stays so until the smallest angle shrinks, so it is tested once; the numbers are made 4,096 at a time
  (`VnlRandom::fill_drand32_unit`, the subtraction's own borrow instead of two comparisons). The mean of each pair's two distances: only the
  places of one pair depend on each other, so the pairs are done in parts of the vertices, on threads.
- **What shows that nothing changed.** `tests/read_fast.rs`, `tests/metric_fast.rs`, `tests/samp_fast.rs`: whole structures, messages,
  notices, `errno`, the random numbers' state, against the translated functions, on closed, open, torn, joined and crumpled surfaces, on
  every kind of surface that must take those functions, at one and several threads. The example `fs_read_same`: 498 recorded
  surfaces at 1 and 4 threads, whole structures equal. The digests of FreeSurfer's own `read_bench` (positions, normals, areas,
  lists, distances) equal the port's.
- **Speed**, first estimates (load 38 to 62), `read_stages.py`, 3 runs of 5 rounds, FreeSurfer's library and the port in turns, ds000005's
  `lh.white`, at 1 / 4 / 8 threads: `MRISread` 0.84 / 0.75 / 0.75 s against 0.22 / 0.18 / 0.12; `MRIScomputeMetricProperties` 0.21 / 0.11 / 0.12
  against 0.07 / 0.05 / 0.04. The sampling of `mris_curvature`'s call (the example `fs_curvature_stages`, the port before and
  after): 31.3 s at 1 thread before; 7.4 / 3.7 / 3.8 after. Most of what is left of the read is the memory itself: four lists a vertex
  and the records, some 130 MB touched for the first time.
