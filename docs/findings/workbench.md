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

WB-11 cannot come from the spheres fMRIPrep uses, which have no such triangle; a registration that collapses an edge
gives one.

## Kept as it is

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

First estimates on a busy computer (load 45 to 50), wall time in ms, Workbench / larmorx, with the peak of memory at one
thread:

| Call | 1 thread | 4 threads | 8 threads | Memory (MiB) |
|---|---|---|---|---|
| `-metric-mask`, 123,004 vertices, 60 columns | 2081 / 1559 | 2140 / 1071 | 2072 / 987 | 187 / 34 |
| `-metric-mask`, 1 column | 79 / 33 | 67 / 34 | 67 / 37 | 32 / 6 |
| `-surface-apply-affine` | 517 / 413 | 539 / 381 | 535 / 407 | 54 / 20 |
| `-surface-sphere-project-unproject`, fMRIPrep's | 2703 / 1381 | 2614 / 1776 | 2747 / 657 | 176 / 45 |

Workbench runs these on one thread whatever it is given. Most of larmorx's time is deflate at level 6
(`larmorx_core::zlib`, a translation of zlib 1.2.11 for the same bytes) and inflate.
