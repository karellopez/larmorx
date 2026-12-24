# Connectome Workbench's `wb_command`: findings (restricted)

**Restricted: written from Workbench's source.** Closed to the implementers of Workbench's clean rooms
(`docs/licensing.md`), who work from `specs/wb-*.md`. Track W, from 2026-12-23. The replica:
`crates-gpl/larmorx-gpl-workbench`; the original: 2.2.1 (`tags/workbench-2.2.1`), its official Linux build and one made
here with GCC 14.3 (`scripts/build_workbench_oracle.sh`).

## Versions

- 2.2.1 (July 2026) is the newest release. fMRIPrep 25.2.6's image has 2.0.1 (conda-forge, GCC 13.3, Qt 6.8.3).
  Between the two, of the thirteen commands' own files, eight are unchanged; changed:
  `-surface-sphere-project-unproject` (17 lines, all of them help texts), `-metric-resample` and `-surface-resample`
  (6 each, help texts), `-volume-to-surface-mapping` (135), `-metric-dilate` (943: the options about maps, and one
  loop for all three methods in the place of three). The geodesic distances got new entry points and the same
  searches. **The numbers are the same**: [workbench-versions.md](workbench-versions.md).
- The workspace's clone of the development branch has the same thirteen files as 2.2.1.
- 2.2.1 reads GIFTI and palettes with Qt's `QXmlSimpleReader` (qt5compat), not with a parser of its own: the encoding,
  the entities, the messages and their line and column numbers are Qt's. The replica translates that parser
  (`src/qt/qxml.rs`, from qt5compat 6.9.1, the version the official build carries).
- A CMake build of 2.2.1 with Qt 6.12 and GCC 14.3 gives the same values as the official build on 542 of the 547
  chosen lines. The other five: its help says `Commit Date: unknown` (4 lines; it is built from an archive), and its
  zlib 1.3.2 does not report a cut `.gz` volume when it closes it (1.2.11's does). Its compressed bytes differ
  (another zlib), so it is compared by value (`LARMORX_WORKBENCH_ORACLE=gcc14`).

## Defects

| Id | Class | Where | What |
|---|---|---|---|
| WB-01 | e | `CommandParser`, `AString::fixUnicodeHyphens` | every argument is normalized to form C and its dashes become `-`, file names too |
| WB-02 | c | `XmlWriter::writeCharacters` | bytes are tested as `signed char`, so every byte from 0x80 on counts as a control character |
| WB-03 | c | `XmlWriter::writeElementCData` | `]]>` is not split |
| WB-04 | c | `GiftiDataArray::writeAsXML`, `readFromText` | the `ASCII` branch keeps the file's `endian`, which writing repeats over native bytes |
| WB-05 | e | `Base64::decode` through VTK | white space counts as an invalid character and ends the decoding |
| WB-06 | a | `GiftiDataArray::convertToDataType` | `static_cast<int32_t>` of any `float`: undefined, 0x80000000 on x86-64 |
| WB-07 | e | `GiftiFile::writeFile` | the name goes through `toLatin1`-like filtering for `std::ofstream`, after `QFile::remove` of the given one |
| WB-08 | a | `OperationMetricMask` | `getValuePointerForColumn(0)` of a mask without columns |
| WB-09 | a | `GiftiDataArray::readFromText` | `vtkBase64Utilities::Decode` writes whole groups of 3 bytes, up to the text's end, into a buffer of the array's size |
| WB-10 | f | `MetricFile::validateDataArraysAfterReading` | `std::vector::resize` of a negative count: the exception's text is the message |
| WB-11 | c | `SignedDistanceHelper::unsignedDistToTri` | with `v0 == v1` the x axis is 0, `sanity` tests the y axis only, and the "inside" test passes for the whole half-plane, here a half-line |
| WB-12 | a | `NiftiIO::clamp` | `TO(in)` of NaN; `max() < in` compares with the type's maximum rounded up to `double`, so 2^63 and 2^64 pass |
| WB-13 | c | `MathFunctions::matrixToQuatern` | the dot products of the columns are tested without `abs` |
| WB-14 | c | `SignedDistanceHelper::computeSign` | `curSign` stays 0 at a vertex all of whose triangles fail `normalVector` |
| WB-15 | a | `TopologyEdgeInfo` | the constructor leaves `tiles[1]` unset; `computeSign` reads `tiles[1].tile` of an edge with one triangle |
| WB-16 | e | `AffineFile::write44` | C's `remove()` of the output's name deletes an empty folder |
| WB-17 | c | `AlgorithmSurfaceAffineRegression` | `rref` of a singular system goes on into the right-hand sides, and the rows are taken by number |
| WB-18 | c | `SurfaceResamplingHelper::computeWeightsAdapBaryArea` | `currentAreas / correctionSum` with a sum of 0 |
| WB-19 | a | `SignedDistanceHelperBase::addTriangle` | the split test passes for triangles at one point, and a box between two neighbouring `float`s is its own child: endless recursion |
| WB-20 | c | `AlgorithmMetricFillHoles`, `AlgorithmMetricRemoveIslands` | `float thisArea = (int)areas[i].first` |
| WB-21 | a | `AlgorithmMetricDilate` | the loop over all columns sets `badNodeMap = columnNum`, which is -1 there, not `thisCol`: `columnDataPointers[-1]` |
| WB-22 | a | `AlgorithmMetricDilate` | the comparison of the numbers of maps stands in the block that has just thrown for the number of vertices |
| WB-23 | a | `RibbonMappingHelper`, `precomputeWeightsMyelin` | `(int)ceil(...)`, `(int)floor(...) + 1` of any `float`: 0x80000000 on x86-64 |
| WB-24 | a | `precomputeWeightsMyelin` | `thickness->getValuePointerForColumn(0)[node]` for every vertex of the surface |
| WB-25 | c | `SignedDistanceHelper::unsignedDistToTri` | the y axis is what is left of the second side without its part along x, normalized: for corners on one line it is the rounding of that subtraction. `sanity == 0` or `abs(xhat.dot(yhat)) > 0.01` send most such triangles to their edges; the rest have an axis nearly at right angles by chance, all three "inside" tests compare with 0, and the point counts as over the face |
| WB-26 | c | `GeodesicHelperBase` | the unfolding turns the far vertex about the edge along the direction from the edge to the base vertex; that direction is 0 when the base vertex is on the edge's line, so the far vertex's height is lost |
| WB-27 | c | `GeodesicHelperBase` (`m_avgNodeSpacing`), `GeodesicHelper::aStarLine` | the mean of all edge lengths, NaN when one is NaN, scales the penalty for leaving the line: every cost and key is NaN, `<` is never true, and the heap hands its first and then always its last entry out |
| WB-40 | c | `AlgorithmCreateSignedDistanceVolume` | the offers of both passes are written into the output at once, and nothing takes back those of voxels that were never frozen (the author's own comment expects none: "'have value' (2 or 16) should now be the same"); only neighbours by a face put a voxel on the heap, so one offered a value by a longer step at the edge of the limit is left |

**WB-25 was found by random testing** (2026-12-24, 3 of 41,688 calls): measured on 20,000 drawn triangles of each
kind, 0.2 % of those with their last two corners at one place and 0.9 % of those with three corners in a row (drawn,
so not exactly in a row) pass the two tests. The replica had it wrong in one way (its fast index left such a triangle
out when it was far, with `reproduce`) and did not name it by default. **WB-26 was found by the checker by value**
(`parity/workbench_ties.py`), whose ways along the surface are worked out from the specification: at one of 1,490
vertices looked at Workbench's distance was shorter than any way there is.

WB-11, WB-25 and WB-26 need a triangle whose corners lie on one line. None of the 84 million triangles of 330 surfaces has a
height below a millionth of its longest side (white, pial, inflated and spherical surfaces of all recorded runs, smriprep's
atlases, fsLR's spheres; 2026-12-24); a registration that collapses an edge gives one.

**WB-27 was found by writing the specification** (2026-12-24, asked what a vertex without a place gives): one such vertex on a
sphere of 578 changes the values of 75 others with `-linear` and a distance of 40 mm. The other methods take no mean of
lengths. **WB-40 was found by the clean room** (2026-12-24): 552 of 22,440 voxels around a ball of 100 mm in 8 mm voxels
with the limits 15 and 45; 3,714 of 21,840 around one of 10 mm in 1 mm voxels with the limits 1 and 3. Of the suite's chosen
lines 283 of 613 meet it, most with the limits 3 and 6. With the default limits (5 and 20) and fMRIPrep's calls it does not
occur: the chain on a recorded head gives the same files with both modes.

fMRIPrep's own calls meet none of WB-12 to WB-40, but for WB-20, whose condition (two parts of a region whose areas
differ by less than 1 mm² around the largest) a real cortex does not have, and WB-17, which needs a flat surface.

## Kept as it is

- `-create-signed-distance-volume`: the choice between marking voxels around vertices and looking at every one, by
  cost, changes which voxels are exact, so a value beyond the exact limit can change with the number of voxels far
  away.
- `-nifti-output-range` goes through `float`; `NiftiIO::convertWrite` takes `::floor(double)` of its `long double` sum (the
  header is inside `namespace caret`, without `std::`'s overloads), so whole numbers above 2^53 are rounded first.
- `FLOAT128` volumes hold x86's 80-bit `long double` in 16 bytes, not IEEE's 128-bit number.
- `-metric-dilate -data-roi` without `-bad-vertex-roi`: a vertex of value 0 *outside* the region is bad and gets a
  value too; the help says that only vertices with data are. The HCP's pipelines and fMRIPrep mask afterwards.
- `-metric-dilate`: with a region the mean is a `double` sum over `float` weights computed once; without one, `float`
  sums in one pass. The two differ in the last bits for the same vertices and weights. NaN as the distance passes the
  check (`distance < 0`) and reaches the neighbours alone.
- `-ribbon-constrained -gaussian`: the distances come from the signed distance's algorithm with the exact limit 3
  times the largest sigma and its *default* approximate limit of 20 mm (the call gives one argument fewer than its
  comment suggests: the first 3 sigma is the fill value). Voxels beyond 3 of the largest sigma so have approximate
  distances; their weights are below 0.011 of a voxel on the surface.
- `-gaussian` at a vertex whose two surfaces meet divides by a width of 0: a voxel exactly on the surface there gives 0 / 0,
  and the vertex is NaN. (With FreeSurfer's surfaces the two meet all over the medial wall, but there the polyhedra
  are empty.)
- `-interpolate` leaves `-gaussian`'s distances exact (`SignedDistanceHelper::dist` at each point).
- `-myelin-style` with sigma 0 divides 0 by 0: every value is NaN.
- `validateSpline` runs for volumes of one slice too, whose splines are never used: it reads one value before a row of one
  (`data[length - 2]`); larmorx only gives the warning about values that are no numbers.
- Of two NaN in one sum the official build keeps the accumulator's in the ribbon's means and in the dilation, and the
  new one's in `-interpolate`'s: the compiler's order of operands. Seen only with NaN of either sign in one volume.
- `int tempindex`: more than 2^31 voxels overflow; larmorx refuses such a volume.
- A mask of several columns: only the first counts, silently.
- `hasNodeCorrespondence` accepts triangles turned over: two spheres of one mesh with opposite orientation.
- The nearest triangle is the first one visited among equally near ones, by the octree's and the heap's order. On a
  sphere it changes only the rounding.
- `ThresholdFailureInGreen` is read and not kept.
- `PALETTE_THRESHOLD_RANGE_MODE_FILE` replaces the file's mode whenever the threshold type is off.
- The error for a second dimension prints the number of dimensions.

## Arithmetic

Everything in these commands is `float`, as written: `Vector3D` (each operation rounded), sums in `double` only in
`MatrixFunctions` products, no contraction into fused operations on x86-64. `FloatMatrix::inverse` of a 4 x 4 matrix
reduces the 4 x 8 matrix with `rref_big` (forward, then back from the last pivot), not the plain Gauss-Jordan of
narrower ones: the last bit differs for dense matrices. Qt prints -0 as `0` and rounds exact ties away from zero, unlike
C's `printf`.

## Speed

First estimates on a busy computer (load 40 to 50), wall time in ms, Workbench / larmorx, with the peak of memory at one
thread:

| Call | 1 thread | 4 threads | 8 threads | Memory (MiB) |
|---|---|---|---|---|
| `-metric-mask`, 123,004 vertices, 60 columns | 2081 / 1559 | 2140 / 1071 | 2072 / 987 | 187 / 34 |
| `-metric-mask`, 1 column | 79 / 33 | 67 / 34 | 67 / 37 | 32 / 6 |
| `-surface-apply-affine` | 517 / 413 | 539 / 381 | 535 / 407 | 54 / 20 |
| `-surface-sphere-project-unproject`, fMRIPrep's | 2968 / 1195 | 2979 / 641 | 2958 / 677 | 175 / 124 |
| `-create-signed-distance-volume`, fMRIPrep's, 256 x 256 x 256 voxels | 48930 / 3474 | 16753 / 2227 | 10719 / 2154 | 371 / 179 |
| `-metric-resample`, fMRIPrep's, 2 columns, to 163,842 vertices | 6694 / 1662 | 3921 / 886 | 3255 / 738 | 358 / 141 |
| the same, 60 columns | 9356 / 3514 | 6915 / 1838 | 5322 / 2494 | |
| `-surface-resample`, sMRIPrep's | 4088 / 1226 | 2483 / 1205 | 2022 / 950 | 257 / 115 |
| `-metric-fill-holes`; `-metric-remove-islands` is the same work | 353 / 357 | 847 / 217 | 761 / 150 | 111 / 21 |
| `-surface-affine-regression` | 259 / 130 | 266 / 85 | 317 / 80 | 66 / 28 |
| `-surface-modify-sphere` | 583 / 430 | 621 / 406 | 553 / 401 | 56 / 20 |
| `-volume-to-surface-mapping`, fMRIPrep's, 240 volumes of 50 x 54 x 39 voxels (load 45 to 60 from here on) | 21442 / 5768 | 12310 / 2935 | 10788 / 2014 | 502 / 232 |
| the same, 1 volume | 12853 / 1561 | 5408 / 978 | 4039 / 688 | |
| the same, `-thin-columns -gaussian 0.8` | 29805 / 2451 | 8903 / 1021 | 6004 / 857 | 472 / 185 |
| the same, `-interpolate TRILINEAR` | 13684 / 1492 | 4974 / 722 | 3453 / 563 | |
| `-trilinear`, 240 volumes | 6943 / 5931 | 6949 / 2598 | 7333 / 2021 | |
| `-cubic`, 240 volumes | 10501 / 9553 | 9723 / 4097 | 11210 / 3743 | 387 / 226 (8 threads) |
| `-myelin-style`, 1 volume | 2060 / 548 | 1759 / 719 | 1946 / 525 | |
| `-metric-dilate`, fMRIPrep's, 240 columns | 142115 / 5863 | 44742 / 3314 | 25847 / 3909 | 569 / 264 |
| the same, a mean, 1 column | 5185 / 2790 | 3984 / 1692 | 4126 / 1632 | |
| `-surface-apply-warpfield` | 739 / 558 | 742 / 725 | 1088 / 666 | 70 / 36 |

**A call that waits.** In the child's chain of 2026-12-24 (load 60) larmorx's `-metric-mask` of 60 columns took 24 and
27 s, once. It did not happen again: in 29 runs the same day, on another head's 60 columns, its processor time was 1.4 to
1.5 s and its wall time 0.8 to 1.4 s at a load of 45, also beside 6 GB of other writing (Workbench 1.9 to 2.5 s); traced,
its longest single wait in the system was 15 ms. In a memory box full of written files that are not yet on the disk it took
0.8 to 2.3 s with the same processor time: the system holds back whoever writes there. So the waiting is most likely the
box's and the disk's (the program writes its 33 MB in one go), but the 24 s themselves were not reproduced.

Workbench uses its threads in the signed distance, the resamplers' searches, the ribbon, the means of each map and the
dilation, and runs everything else on one. Most of
larmorx's time in the small commands is deflate at level 6 (`larmorx_core::zlib`, a translation of zlib 1.2.11 for the same
bytes): of 380 ms of `-surface-apply-affine`, 297 are the larger array's one zlib stream, which cannot be shared among
threads without other bytes; reading takes 49 (XML 32, base64 and inflating 17, in one pass each).

**Where the speed of the distance comes from** (`src/quick.rs`, `src/winding.rs`), the answers bit for bit the original's:

- The nearest triangle: a tree of eight boxes a node, searched from the last answer's triangle, with each triangle's
  plane worked out once. The original's search visits every triangle of a leaf nearer than its best distance so far,
  so a triangle that has the smallest distance of all, in a leaf nearer than that, is what it finds; where rounding
  leaves this open, or two triangles share the distance and it matters which, its own search answers (0 of 354,000
  voxels of a head).
- The side: a volume whose third, second or first axis is vertical needs one look at the crossed triangles for each
  column, not one ray through the octree for each voxel; other volumes a grid in the x-y plane. Where rounding says
  "crossed" beyond the triangle's own range, the octree decides, as the original's boxes would.
- The octree: grown level by level and in parallel. The original inserts one triangle after the other and splits a
  leaf at the first multiple of 50 whose test passes; the children then get every triangle in the same order, so the
  tree is the same.

**Where the speed of the mapping and the dilation comes from** (`src/ribbon.rs`, `src/geodesic.rs`, `src/dilation.rs`):

- The ribbon: the original asks each of a voxel's 27 points against each of some 36 triangles. In a volume with a vertical
  axis (any fMRIPrep makes) the points above each other share the outline test: it is made once for each column of points,
  eight triangles at a time in the processor's widest vectors, and a point then only compares its height with the planes of
  the few triangles that are left. In a turned volume every point has its own test, still eight at a time.
- The weights are kept as a voxel's number and a `float` (8 bytes; the original's have 32) in one list.
- `-gaussian`: the volume of distances is only made when a voxel's exact distance is not certain to be what it would hold
  (`near_distances`); else each weight's voxel is measured alone.
- `-interpolate`: the points' places in voxels, the region's values and the bell are worked out once, not for every map.
- The dilation: without a region the original searches anew for every column. Columns that are 0 at the same vertices (all
  volumes of a run, where the ribbon meets no voxel) share one search: 240 for one.
- A volume's maps are read one ahead of their conversion; a scaled value is worked out in `double` when that settles the
  original's 80-bit result (`source.rs`, `scaled`), else in 80 bits.
