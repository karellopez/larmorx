# Provenance: larmorx-gpl-workbench

**Replica: translated from the source.** A step-by-step Rust translation of commands of Connectome
Workbench 2.2.1's `wb_command`, written to give its files, messages and exit status byte for byte. It is
part of the `larmorx-gpl` package (`docs/licensing.md`, "A replica package is a program"). The behaviour
specs for the clean rooms are `specs/wb-*.md`; their implementers never open this crate.

## The upstreams

- **Connectome Workbench 2.2.1** (13 July 2026): git tag `v2.2.1`, commit
  `01164ffa47f2778088bd6ff472ec9cd9a57f5b42`; GitHub's archive of the tag, SHA-256
  `e8c4c1d76df7dc657840c3a9756d83a418cdcd03037d4054819249d72f0d8477` (in the workspace's `tags/workbench-2.2.1`; `scripts/build_workbench_oracle.sh` checks what it builds).
  Copyright (C) 2014 Washington University School of Medicine; GNU GPL, version 2 or later.
- **qt5compat 6.9.1**, the version inside Workbench's official build: `qt5compat-everywhere-src-6.9.1.tar.xz`,
  SHA-256 `96c726ac3f0d5c40570e75196e4ab5c95d3de7c85d15604fe97ac2a6573d917a`; and **qtbase 6.9.1**,
  SHA-256 `40caedbf83cc9a1959610830563565889878bc95f115868bbf545d1914acf28e`. Copyright (C) 2016 The Qt
  Company Ltd.; commercial, LGPL-3.0-only, GPL-2.0-only or GPL-3.0-only: used under GPL-3.0-only. So the
  crate as a whole is GPL-3.0-only.
- **Unicode Character Database 16.0.0** (Unicode License v3): general categories, for `src/qt/unicode.rs`.

## PNPOLY

`SignedDistanceHelper::pointInTri` (here `in_triangle`, `src/winding.rs`) and `RibbonMappingHelper`'s
`TriInfo::vertRayHit` (here `Eight`, `src/ribbon.rs`) come from PNPOLY
(http://www.ecse.rpi.edu/Homepages/wrf/Research/Short_Notes/pnpoly.html), whose notice stays with them:

> Copyright (c) 1970-2003, Wm. Randolph Franklin
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
> associated documentation files (the "Software"), to deal in the Software without restriction, including
> without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
> following conditions:
>
> 1. Redistributions of source code must retain the above copyright notice, this list of conditions and
>    the following disclaimers.
> 2. Redistributions in binary form must reproduce the above copyright notice in the documentation and/or
>    other materials provided with the distribution.
> 3. The name of W. Randolph Franklin may not be used to endorse or promote products derived from this
>    Software without specific prior written permission.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
> LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
> EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
> IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
> USE OR OTHER DEALINGS IN THE SOFTWARE.

## Files translated

| larmorx | Workbench 2.2.1 (`src/`) |
|---|---|
| `manager.rs` | `Commands/CommandOperationManager.cxx`, `CommandLine/wb_command.cxx`, `Common/ApplicationInformation.cxx.in` |
| `params.rs` | `Commands/CommandParser.cxx`, `OperationsBase/OperationParameters.cxx`, `Common/ProgramParameters.cxx`, `Common/AString.cxx` (`fixUnicodeHyphens`) |
| `error.rs`, `fileinfo.rs`, `log.rs` | `Common/CaretException.cxx`, `DataFileException.cxx`, `FileInformation.cxx`, `DataFile.cxx`, `CaretLogger.cxx`, `LogLevelEnum.cxx`, `LogHandlerStandardError.cxx` |
| `maths.rs`, `space.rs` | `FilesBase/VolumeSpace.cxx`, `Common/Vector3D.cxx`, `MathFunctions.cxx`, `FloatMatrix.cxx`, `MatrixFunctions.h` |
| `heap.rs`, `closest.rs`, `winding.rs`, `topology.rs` | `Common/CaretHeap.h`, `Common/OctTree.h`, `Files/SignedDistanceHelper.cxx`, `Files/TopologyHelper.cxx`, `Common/BoundingBox.cxx`; the test of a point in a triangle after PNPOLY (below) |
| `quick.rs` | not translated: larmorx's own index, whose answers are `SignedDistanceHelper`'s to the last bit (the reasoning stands at its head) |
| `resampling.rs` | `Files/SurfaceResamplingHelper.cxx`, `SurfaceResamplingMethodEnum.cxx`, `SurfaceFile.cxx` (`computeNodeAreas`, `getNodesSpacingStatistics`), `Common/FastStatistics.cxx` |
| `ribbon.rs` | `Files/RibbonMappingHelper.cxx`; the crossing of a ray and a triangle after PNPOLY (above) |
| `spline.rs` | `Files/VolumeSpline.cxx`, `Common/CubicSpline.cxx` |
| `geodesic.rs` | `Files/GeodesicHelper.cxx` |
| `dilation.rs`, `commands/metric_dilate.rs` | `Algorithms/AlgorithmMetricDilate.cxx` |
| `files/gifti.rs`, `array.rs`, `metadata.rs`, `labels.rs`, `structure.rs`, `base64.rs`, `istream.rs` | `Gifti/GiftiFile.cxx`, `GiftiFileSaxReader.cxx`, `GiftiFileWriter.cxx`, `GiftiDataArray.cxx`, `GiftiMetaDataSaxReader.cxx`, `GiftiLabelTableSaxReader.cxx`, `Xml/GiftiMetaData.cxx`, `FilesBase/GiftiLabelTable.cxx`, `Common/StructureEnum.cxx`, `Common/Base64.cxx` (after VTK's `vtkBase64Utilities`) |
| `files/metric.rs`, `surface.rs` | `Files/GiftiTypeFile.cxx`, `MetricFile.cxx`, `SurfaceFile.cxx` |
| `files/palette.rs` | `Palette/PaletteColorMapping.cxx`, `PaletteColorMappingSaxReader.cxx` and their enumerations |
| `files/xml_writer.rs`, `output.rs` | `Xml/XmlWriter.cxx`, `XmlUtilities.cxx` |
| `files/hierarchy.rs` | `Common/CaretHierarchy.cxx`; its form as XML after the output of Qt's `QXmlStreamWriter`, its reader written here |
| `files/volume.rs` | `Files/VolumeFile.cxx` (writing), `Files/CaretVolumeExtension.cxx`, `Nifti/NiftiIO.h` |
| `files/source.rs`, `extension.rs` | `Files/VolumeFile.cxx` (reading, `interpolateValue`), `FilesBase/VolumeBase.cxx`, `Nifti/NiftiIO.h`, `Files/CaretVolumeExtension.cxx`, `Xml/XmlUnexpectedElementSaxParser.cxx` |
| `files/affine.rs`, `nifti.rs`, `binary.rs` | `Files/AffineFile.cxx`, `Nifti/NiftiHeader.cxx`, `NiftiIO.cxx`, `Common/CaretBinaryFile.cxx` |
| `commands/create_signed_distance_volume.rs` | `Algorithms/AlgorithmCreateSignedDistanceVolume.cxx` |
| `commands/metric_regions.rs` | `Algorithms/AlgorithmMetricFillHoles.cxx`, `AlgorithmMetricRemoveIslands.cxx` |
| `commands/resample.rs` | `Algorithms/AlgorithmMetricResample.cxx`, `AlgorithmSurfaceResample.cxx` |
| `commands/surface_affine_regression.rs`, `surface_modify_sphere.rs` | `Algorithms/AlgorithmSurfaceAffineRegression.cxx`, `AlgorithmSurfaceModifySphere.cxx` |
| `commands/metric_mask.rs` | `Operations/OperationMetricMask.cxx` |
| `commands/surface_apply_affine.rs` | `Algorithms/AlgorithmSurfaceApplyAffine.cxx` |
| `commands/surface_apply_warpfield.rs` | `Algorithms/AlgorithmSurfaceApplyWarpfield.cxx`, `Files/WarpfieldFile.cxx` |
| `commands/volume_to_surface_mapping.rs` | `Algorithms/AlgorithmVolumeToSurfaceMapping.cxx`, `AlgorithmSurfaceToSurface3dDistance.cxx` |
| `commands/surface_sphere_project_unproject.rs` | `Algorithms/AlgorithmSurfaceSphereProjectUnproject.cxx` |
| `text/*.txt` | the help texts of the files above, as the program prints them |

| larmorx | Qt 6.9.1 |
|---|---|
| `qt/qxml.rs` | qt5compat `src/core5/sax/qxml.cpp`, `qxml_p.h` (`QXmlSimpleReader`, `QXmlInputSource`) |
| `qt/codec.rs` | the same (the choice of the encoding), qt5compat `src/core5/codecs`, qtbase's UTF-8 decoder |
| `qt/number.rs` | written from the behaviour of `QString::number`, `toDouble`, `toFloat`, `toInt` in the C locale |

## Changes

- Written in Rust, without Workbench's class hierarchy; files read side by side, columns compressed and
  vertices looked up on several threads, the same result for any number. The octree is grown level by
  level, not one triangle after the other (the same tree), and most searches go through `quick.rs`; the
  crossings of a ray are counted by column or by cell, not through the octree. Points of a voxel above each
  other share the faces a ray meets; the weights of points serve every map; columns whose bad vertices are the
  same share a dilation's search.
- `exp` and `pow` are correctly rounded by default and glibc's with `reproduce` (GLIBC-07).
- WB-01 to WB-24 are corrected by default (D13); `reproduce` gives Workbench's results.
- The outputs' `ProgramProvenance` and `-version` name larmorx.
- Left out: network addresses, wb_view's preferences, encodings other than UTF-8, UTF-16, UTF-32,
  ISO-8859-1 and -15, the traces of the levels below INFO, everything of the graphical program.

## What other crates contribute

`larmorx_core::zlib` (zlib 1.2.11's deflate, for the same compressed bytes), `larmorx_io::znz` (zlib's gz
layer), `larmorx_core::x87` (`long double`), `larmorx_core::cscan` (C's number reading), and from crates.io
flate2 (inflate), unicode-normalization (form C) and jiff (the local time).
