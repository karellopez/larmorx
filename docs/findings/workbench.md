# Connectome Workbench's `wb_command`: findings (restricted)

**Restricted: written from Workbench's source.** Closed to the implementers of Workbench's clean rooms
(`docs/licensing.md`), who work from `specs/wb-*.md`. Track W, from 2026-12-23. The replica:
`crates-gpl/larmorx-gpl-workbench`; the original: 2.2.1 (`tags/workbench-2.2.1`), its official Linux build and one made
here with GCC 14.3 (`scripts/build_workbench_oracle.sh`).

## Versions

- 2.2.1 (July 2026) is the newest release. fMRIPrep 25.2.6's image has 2.0.1 (conda-forge, GCC 13.3, Qt 6.8.3).
  Between the two, of the thirteen commands fMRIPrep runs, eight files are unchanged; changed:
  `-surface-sphere-project-unproject` (17 lines), `-metric-resample` and `-surface-resample` (6 each),
  `-volume-to-surface-mapping` (135), `-metric-dilate` (943). The final comparisons with fMRIPrep need 2.0.1's paths for
  these, or an explained difference.
- The workspace's clone of the development branch has the same thirteen files as 2.2.1.
- 2.2.1 reads GIFTI and palettes with Qt's `QXmlSimpleReader` (qt5compat), not with a parser of its own: the encoding,
  the entities, the messages and their line and column numbers are Qt's. The replica translates that parser
  (`src/qt/qxml.rs`, from qt5compat 6.9.1, the version the official build carries).
- A CMake build of 2.2.1 with Qt 6.12 and GCC 14.3 gives the same values as the official build on 542 of the 547
  chosen lines. The other five: its help says `Commit Date: unknown` (4 lines; it is built from an archive), and its zlib
  1.3.2 does not report a cut `.gz` volume when it closes it (1.2.11's does). Its compressed bytes differ (another zlib), so it is compared by value (`LARMORX_WORKBENCH_ORACLE=gcc14`).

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

WB-11 cannot come from the spheres fMRIPrep uses, which have no such triangle; a registration that collapses an edge
gives one.

fMRIPrep's own calls meet none of WB-12 to WB-20, but for WB-20, whose condition (two parts of a region whose areas differ by
less than 1 mm² around the largest) a real cortex does not have, and WB-17, which needs a flat surface.

## Kept as it is

- `-create-signed-distance-volume`: the choice between marking voxels around vertices and looking at every one, by cost, changes
  which voxels are exact, so a value beyond the exact limit can change with the number of voxels far away.
- The same command: a voxel that a long step of the way outwards touched, without the way passing through it, keeps that
  value when the way inwards does not reach it, and is 0 in `-roi-out`.
- `-nifti-output-range` goes through `float`; `NiftiIO::convertWrite` takes `::floor(double)` of its `long double` sum (the
  header is inside `namespace caret`, without `std::`'s overloads), so whole numbers above 2^53 are rounded first.
- `FLOAT128` volumes hold x86's 80-bit `long double` in 16 bytes, not IEEE's 128-bit number.
- `-metric-dilate -match-maps` uses the selected column, -1 without `-column`: for the relay that ports it.
- `int tempindex`: more than 2^31 voxels overflow; larmorx refuses such a volume.
- A mask of several columns: only the first counts, silently.
- `hasNodeCorrespondence` accepts triangles turned over: two spheres of one mesh with opposite orientation.
- The nearest triangle is the first one visited among equally near ones, by the octree's and the heap's order. On a
  sphere it changes only the rounding.
- `ThresholdFailureInGreen` is read and not kept.
- `PALETTE_THRESHOLD_RANGE_MODE_FILE` replaces the file's mode whenever the threshold type is off.
- The error for a second dimension prints the number of dimensions.

## Arithmetic

Everything in the three commands is `float`, as written: `Vector3D` (each operation rounded), sums in `double` only in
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

Workbench uses its threads in the signed distance and the resamplers' searches, and runs everything else on one. Most of
larmorx's time in the small commands is deflate at level 6 (`larmorx_core::zlib`, a translation of zlib 1.2.11 for the same
bytes): of 380 ms of `-surface-apply-affine`, 297 are the larger array's one zlib stream, which cannot be shared among
threads without other bytes; reading takes 49 (XML 32, base64 and inflating 17, in one pass each).

**Where the speed of the distance comes from** (`src/quick.rs`, `src/winding.rs`), the answers bit for bit the original's:

- The nearest triangle: a tree of eight boxes a node, searched from the last answer's triangle, with each triangle's plane
  worked out once. The original's search visits every triangle of a leaf nearer than its best distance so far, so a triangle
  that has the smallest distance of all, in a leaf nearer than that, is what it finds; where rounding leaves this open, or two
  triangles share the distance and it matters which, its own search answers (0 of 354,000 voxels of a head).
- The side: a volume whose third, second or first axis is vertical needs one look at the crossed triangles for each column, not
  one ray through the octree for each voxel; other volumes a grid in the x-y plane. Where rounding says "crossed" beyond the
  triangle's own range, the octree decides, as the original's boxes would.
- The octree: grown level by level and in parallel. The original inserts one triangle after the other and splits a leaf at the
  first multiple of 50 whose test passes; the children then get every triangle in the same order, so the tree is the same.
