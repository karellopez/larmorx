# FreeSurfer 8.2.0's surfaces, as a black box

The probe behind the **(observed)** marks and the open validation plans (§170 to §173) of
[`specs/freesurfer-surfio.md`](../../../specs/freesurfer-surfio.md): a surface read (`MRISread`, `MRISfastRead`), its positions alone,
written (`MRISwrite`), and the type a name gives (§170); what a read computes (neighbours, distances, normals, areas) and the steps the
surface programs repeat (§171); curvatures, values, annotations and GIFTI surfaces (§172); sampled neighbours, the second fundamental form and what is made of it, the
table of faces or vertices and its searches (§173). **Open to the clean-room implementers of that spec**: the files here hold only calls of
FreeSurfer's functions by name, the reading and printing of their arguments, results and the structures' fields, and a
comparison loop; no FreeSurfer code, nothing written from its source. The implementer runs the prebuilt probe and the loop; building
the probe reads the unit oracle's build tree, which is closed to FreeSurfer's clean-room implementers, so they never build it.

| File | What it is |
|---|---|
| `fs_surfio_probe.cpp` | the commands below; the rest of the probe (the batch, the child processes, the encodings of numbers, strings, matrices and geometries) is the fs.volume probe's source, included whole ([`../freesurfer-volume-probe/`](../freesurfer-volume-probe/README.md)): its own commands work here too |
| `build.sh` | builds it with the fs.volume probe's build: `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step) |
| `compare.py` | the comparison loop: the cases of this module; the loop itself is the fs.volume probe's `compare.py`, imported from its folder; `list`, `refs`, `compare` |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe` (its build in that folder's `BUILD_INFO.txt`, for the
orchestrator's check); its guard runs use `guard_malloc.so` beside it. Run it from that path when checking the hashes the spec records.

## Running it

`fs_surfio_probe batch <file>`: the fs.volume probe's batch, prefixes (`@<seconds>`, `+gdiag=<hex>`, `+gdiagno=<n>`, `+env=<NAME>=<value>`) and
lines (`<result> | <standard output> <standard error>`, `EXIT`, `CRASH`, `TIMEOUT`; its README, "Running it"). Each command here runs with
1 GiB of address space. A candidate is a program that takes the same commands.

```sh
C=validation/investigations/freesurfer-surfio-probe/compare.py
P=<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 4 python -P $C refs --probe $P --scratch <scratch>/surfio
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 4 python -P $C compare --probe $P --candidate <the candidate> \
  --scratch <scratch>/surfio --mode reproduce   # then --mode fix
```

One scratch folder per run (the probe writes files into its working folder). A pass takes about ten minutes the first time, most of them `screal` and `streal` (the recorded heads: `--groups` leaves them out). The groups `sreal`, `smreal`, `svreal`, `screal` and `streal` read the
recorded heads' surfaces (`<workspace>/oracles/freesurfer-8.2.0/runs/...-classic-1thread/`), copied into the scratch folder: never written there.

In the two streams the working folder's own absolute path is written `<work>` (some readers' messages hold it): a candidate does the same.

## Encodings

Numbers, strings (`x` and hexadecimal bytes), matrices and geometries (on input) are the fs.volume probe's. Added here:

| Kind | Form |
|---|---|
| FILES | `n`, then n times a path (a string) and its bytes (a string, or `@<path>`: a file of the machine). The folder `s` of the working folder is emptied and entered, each file written at its path, the folders on the way made; a path that ends in `/` makes a folder alone. Names in the command are relative to `s` |
| SURF, a surface to write | the kind (3 triangles, 0 quadrangles), the counts of vertices and faces, the coordinates (one string: little-endian floats x y z per vertex), the faces (one string: 32-bit little-endian integers, three per face), the real-RAS flag, a geometry, the group-average area (float), the count of command lines and each as a string, the Talairach matrix (`null` or a matrix), the hemisphere, the name |
| a surface (printed) | `null`, or: the kind, the counts, the hemisphere (0 left, 1 right, 2 none, 3 both), its name, the real-RAS flag, that flag as the file gave it, the geometry (valid, three extents, three voxel sizes, the nine direction cosines, the centre, the name), the group-average area, the count of command lines and each, the coordinates and the faces as SURF's strings |
| the files (printed) | `\|`, then, sorted by name, the name and bytes of each file of `s` that the call made or changed: a `.gii` file's text with each compressed `<Data>` as its values' bytes (`x` and hexadecimal) and the value of `UserName` as `u`; an `.mgz` or `.gz` file decompressed |
| CURV (printed) | the surface's `min_curv`, `max_curv`, every vertex's `curv`, every vertex's `val` (one string of little-endian floats each) |
| ANNOT (printed) | every vertex's annotation (one string of little-endian 32-bit integers), then the surface's colour table: `null`, or the count of places, its name, its version, and per place 0 (empty) or 1, the name, red, green, blue, alpha as integers, then as floats |
| CT, a colour table given | the fs.volume probe's, or `null` |
| MEASURES (printed) | the kind, the counts of vertices and faces, the hops in use, the largest known, the distances' hops, the distances' mark (bit 1 the current ones, bit 2 the original ones), the mean count of neighbours, the radius (double), four areas (`total_area`, `orig_area`, `neg_area`, `neg_orig_area`), the mean vertex area, the mean distance and its deviation (doubles), the box (`xlo xhi ylo yhi zlo zhi`) and its centre; then one string per list, vertices first: flags (five bytes each: ripped, border, inverted, hops in use, hops known), counts (five 32-bit integers each: faces, neighbours at 1, 2 and 3 hops, in use), neighbours (each vertex's known ones, 32-bit), distances and original distances (each vertex's in use, where it has any), faces (each vertex's, a number and its place in it), positions, normals, areas, original areas, curvatures; then faces: ripped (a byte each), areas, three angles, three original angles, normals, original areas. Little-endian floats but where said |
| `hash` | before a command's arguments: every array and file is printed as `h<bytes>:<FNV-1a, 64 bits>` |

## Commands

The spec's sections in brackets.

| Command | Calls | Prints |
|---|---|---|
| `snt x` | `MRISfileNameType(name)` [§79] | the type |
| `srd FILES x i` | `MRISread(name, dotkrRasConvert)` [§85, §86] | the last error's code (`Gerror`), the surface |
| `srf FILES x` | `MRISfastRead(name)` [§85] | the same |
| `svo FILES x` | `MRISreadVerticesOnly(name)` [§83] | the last error's code, `null` or the count and the positions (one string) |
| `spo FILES x x` | `MRISread` of the first name, then `MRISreadVertexPositions(surface, second name)` [§124.6] | its value, the last error's code, the surface |
| `swr FILES SURF x` | `MRISwrite(surface, name)` [§82, §76, §77] | its value, the last error's code, the files |
| `srw FILES x i x` | `srd`, then `MRISwrite` under the second name | `null`, or its value and the files |
| `srr FILES x i x` | `MRISread(name, convert)`, `MRISwrite` under the second name, `MRISread` of that name [§172] | `null`, or the write's value, `Gerror`, the surface read, its CURV and ANNOT |
| `crd FILES x x i` | `MRISread` of the first name, every curvature set to a quarter of its vertex's number, `MRISsetReadFrame(i)`, `MRISreadCurvatureFile(surface, second name)` [§122] | its value, `Gerror`, CURV |
| `cwr FILES x v x x` | `MRISread`, the curvatures set to `v` (one string of floats), `MRISwriteCurvature(surface, name, curv_name)` (`null`: no `curv_name`) [§122] | its value, `Gerror`, the files |
| `cvv FILES x x`, `cvw FILES x x` | `MRISread`, `MRISreadCurvatureVector` or `MRISreadNewCurvatureVector` [§58] | `Gerror`, `null` or the values |
| `vrd FILES x x i` | `MRISread`, `MRISsetReadFrame(i)`, `MRISreadValues` [§124.4] | its value, `Gerror`, CURV |
| `ard FILES x x i CT` | `MRISread`, every annotation set to 7 times its vertex's number, `MRISreadAnnotation(surface, name, i, table)` [§124.8] | its value, `Gerror`, ANNOT |
| `awr FILES x v CT x i` | `MRISread`, the annotations set to `v` (one string of 32-bit integers) and the colour table, `MRISwriteAnnotation(surface, name, i != 0)` [§124.11] | its value, `Gerror`, the files |
| `smp FILES x i n OPS` | `MRISread(name, dotkrRasConvert)`, then `n` steps in order [§171] | what each step returns or prints (below), then MEASURES |

## OPS, the steps of `smp`

Each step is a word and its arguments. A step that returns a status prints it; the others print nothing but where said. `p` is one
string of little-endian floats x y z per vertex; floats and doubles as everywhere.

| Step | What it does |
|---|---|
| `show` | prints MEASURES |
| `kind i`, `patch i`, `radius d` | sets the surface's kind (`status`), its patch mark, its radius |
| `rip v`, `ripf f` | sets a vertex's or a face's rip flag |
| `pos p` | `MRISfreeDistsButNotOrig`, then `MRISsetXYZ` of every vertex |
| `nsize i`, `reset i` | `MRISsetNeighborhoodSizeAndDist`; `MRISresetNeighborhoodSize` |
| `near v h c` | `MRISfindNeighborsAtVertex(surface, v, h, c, ...)` with lists of `c` places that come unfilled; prints the count, the vertices, their hops |
| `metric`, `normals`, `faces` | `MRIScomputeMetricProperties`; `MRIScomputeNormals`; `MRIScomputeTriangleProperties` |
| `store`, `restore` | `MRISstoreMetricProperties`; `MRISrestoreMetricProperties` |
| `save i`, `back i` | `MRISsaveVertexPositions(surface, i)`; `MRISrestoreVertexPositions(surface, i)` (§3's sets) |
| `setorig`, `odist` | `MRISsetOriginalXYZfromXYZ`; `mrisComputeOriginalVertexDistances` |
| `dscale f`, `perr` | `MRISscaleDistances`; `MRISpercentDistanceError` (printed) |
| `avgpos n` | `MRISaverageVertexPositions` |
| `avgrad p n` | every vertex's step (`dx dy dz`) set to `p`, `MRISaverageGradients(surface, n)`, the steps printed |
| `origin f f f`, `centre`, `centres` | `MRISmoveOrigin`; `MRIScenter`; `MRIScenterSphere` |
| `scale f`, `rescale` | `MRISscaleBrain`; `MRISscaleBrainArea` |
| `rotate f f f` | `MRISrotate` |
| `sphere d` | `MRISprojectOntoSphere(surface, d)` |
| `meanr`, `negf`, `zeroneg` | `MRISaverageRadius` (printed); `MRIScountNegativeTriangles` (printed); `MRISzeroNegativeAreas` |

### OPS: curvatures and sampled neighbours (§173)

| Step | What it does |
|---|---|
| `curvs` | prints CURVATURES: `Kmin Kmax Hmin Hmax` (floats), `Ktotal` (double), `min_curv max_curv`, then one string of little-endian floats each: `K H k1 k2` per vertex, `curv`, the tangents `e1x e1y e1z e2x e2y e2z`, the normals |
| `lists` | prints LISTS: the surface's mark `vtotalsMightBeTooBig`, `avg_nbrs`, then one string each: every vertex's count of neighbours in use, their numbers, their original distances (where it has any) |
| `seed i` | `setRandomSeed` (a run without it draws from the clock: no line does that) |
| `sampled n k` | `MRISsampleAtEachDistance(surface, n, k)` |
| `samplec n c0 .. cn` | `MRISsampleDistances(surface, c, n)`: `c1` to `cn` vertices wanted at each distance (`c0` is not read) |
| `planes` | `mrisComputeTangentPlanes` |
| `fund`, `fundt d`, `fundv v n` | `MRIScomputeSecondFundamentalForm`; `...Thresholded(surface, d)`; `...AtVertex(surface, v, its own list, n)` (at most its neighbours in use) |
| `discrete i` | `MRIScomputeSecondFundamentalFormDiscrete(surface, i)` |
| `hmean`, `snorm n` | `MRIScomputeMeanCurvature`; `MRISsmoothSurfaceNormals(surface, n)` |
| `use w` | the curvature `w` made the vertices': `gauss`, `mean`, `principal`, `k1`, `k2`, `difference`, `max`, `min`, `stretch`, `negative`, `ratio`, `contrast`, `areas` (`MRISuseGaussianCurvature`, ..., `MRISuseAreaErrors`) |
| `indices`, `variation`, `cstat`, `maxr` | `MRIScomputeCurvatureIndices` (its status, two doubles from -1); `MRIStotalVariation` and `MRIStotalVariationDifference`; `MRIScomputeAverageCurvature` (the mean, the deviation); `MRISmaxRadius` |
| `curv p` | every vertex's curvature set (one string of floats) |
| `curvavg n`, `curvmed n`, `curvlow n`, `curvhigh n` | `MRISaverageCurvatures`, `MRISmedianFilterCurvature`, `MRISminFilterCurvatures`, `MRISmaxFilterCurvatures` |
| `curvnorm i`, `curvzero`, `curvhist f`, `curvscale f` | `MRISnormalizeCurvature(surface, i)`; `MRISzeroMeanCurvature`; `MRIShistoThresholdCurvature(surface, f)`; `MRISscaleCurvature(surface, f)` |
| `marks`, `markneg i`, `ripneg` | every vertex's mark (32-bit integers); `MRISmarkNegativeVertices(surface, i)`; `MRISripNegativeVertices` |

### OPS: the table of faces or vertices (§173)

One table at a time; a step that needs one ends the call without it. Points are three floats, or three doubles where said.

| Step | What it does |
|---|---|
| `table i w f` | the earlier table freed; `MHTcreateFaceTable_Resolution(surface, w, f)`, or with `i` 1 `MHTcreateVertexTable_Resolution`; prints 1 or `null` |
| `bucket p` | the numbers listed at a point: `null` (no bucket), or their count and the numbers in order (32-bit) |
| `unlist v`, `list v` | `MHTremoveAllFaces`, `MHTaddAllFaces` of a vertex |
| `nearv P d i` | `MHTfindClosestVertexGeneric` (`P` and the largest distance doubles, `i` shells): its value, the vertex, the distance (double) |
| `nearf P d i j` | `MHTfindClosestFaceNoGeneric(..., d, i, j, ...)`: the face, the distance |
| `near1 p`, `nearset p`, `nearany p i` | `MHTfindClosestVertexNoXYZ` (the vertex, the distance as a float); `MHTfindClosestSetVertexNo`; `MHTfindVnoOfClosestVertexInTable(..., i)` |
| `brute p w` | `MHTBruteForceClosestFace(surface, p, w)`: the face, the distance (no table needed) |
| `hits f`, `hitall` | `MHTdoesFaceIntersect` of a face, of every face (a byte each) |
| `step v p` | `MHTisVectorFilled(table, v, p)` |
| `selfhit f`, `markhits i` | `MHTtestIsMRISselfIntersecting(surface, f)`; `mrisMarkIntersections(surface, i)` (no table needed; the marks: `marks`) |
| `over f` | `mrisFindAllOverlappingFaces(surface, table, f, list)`: the count and the faces (the crossings are tested on the canonical positions: `save 3` first) |
| `tri 18 d` | `tri_tri_intersect` of two triangles, three doubles a corner |

## The licence check

FreeSurfer's licence check prints the licence file's lines at a diagnostic level above 0 once it finds the file. Of the commands here
`ard`, `awr`, `crd`, `cvv`, `cvw`, `cwr`, `smp`, `spo`, `srd`, `srf`, `srr`, `srw`, `swr` and `vrd` can reach it (`licence_reach.py` of the fs.volume probe, after each build; of `smp`'s steps, `sampled`, `samplec` and `zeroneg`): every line passes it
by its own switch (`SURFER_SIDEDOOR`), and the loop refuses a level above 0 on them and any line that sets `FREESURFER_HOME`,
`FS_LICENSE` or `DIAG_NO`. LARMORX has no such check: the switch means nothing to a candidate.

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 44 (2026-12-23), the prebuilt probe from `91660c2a4` (`5c1500d9...`; a second build gave the same bytes): eight groups (1,335 calls,
  43 memory or crash lines, 92 exits) in five passes at seed 7 that agree on every group (the cache refreshed, twice from it, twice
  without it); seed 13 without the cache; the probe as its own candidate: every line identical in either mode (log
  `oracles/logs/fs-surfio-probe-r44-2026-12-23.log`; the spec's §170.2). A pass takes 80 to 95 seconds beside other jobs.
- Relay 46 (2026-12-23), two more builds (`f5ebc294...`, `705a1245...`): the spec's §171.2 and §172.2.
- Relay 47 (2026-12-23), the build from `34f90798b` (`77110e46...`; a second build gave the same bytes): ten more groups (1,726 calls, 41 memory or crash lines, 20 exits), five passes that agree, the 22 older groups unchanged; the probe as its own candidate: no
  unexplained line in either mode (log `oracles/logs/fs-surfio-probe-r47b-2026-12-23.log`; the spec's §173.2). A pass of the new groups without the cache takes 13 to 17 minutes beside other jobs. The groups `stnear` and `sthits` run without the guard allocator: a table of many lists runs into its limit of memory maps.
- `licence_reach.py` on this build: the list above.
