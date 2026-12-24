# ANTs programs: the image formats

Every ANTs program reads and writes images through ITK, which knows 21 formats. larmorx's ANTs
programs (`larmorx ants <program>`) and the functions of `lx.ants` take the same files by the same
rules: a file is recognised by its content or its name as ITK does it, and written in the format its
name asks for. NIfTI is described on the programs' own pages.

```bash
larmorx ants ImageMath 3 t1.nii.gz m t1.mha 1          # MetaImage to NIfTI
larmorx ants N4BiasFieldCorrection -d 3 -i t1.nrrd -o t1_n4.mgz
larmorx ants antsApplyTransforms -d 3 -i bold.nrrd -e 3 -r ref.nii.gz -t warp.mha -o out.nii.gz
```

```python
import larmorx as lx

smooth = lx.ants.smooth_image("t1.nrrd", 2.0)   # any of the formats, by its path
```

## The formats

| Format | Endings | Dimensions written | Pixel types written | Kept beside the voxels |
|---|---|---|---|---|
| NIfTI | `.nii`, `.nii.gz`, `.hdr`/`.img` (`.gz`), `.nia` (written only) | 2 to 4 | all | everything |
| MetaImage | `.mha`, `.mhd` with `.raw` or `.zraw` | 2 to 4 | all, vectors, tensors | everything, ITK's dictionary |
| NRRD | `.nrrd`, `.nhdr` with `.raw` or `.raw.gz` | 2 to 4 | all, vectors, tensors | everything, the dictionary |
| HDF5 | `.h5`, `.hdf5`, `.hdf`, `.hd5`, `.h4`, `.hdf4`, `.he4`, `.he5` | 2 to 4 | all, vectors, tensors | everything, the dictionary |
| MGH | `.mgh`, `.mgz`, `.mgh.gz` | 2 to 4 | 8-bit unsigned, 16- and 32-bit integers, float | geometry; five scan parameters |
| VTK | `.vtk` | 2, 3 | all, vectors, tensors | spacing, origin |
| GIPL | `.gipl`, `.gipl.gz` | 2, 3 | all | spacing, origin |
| MRC | `.mrc`, `.rec` | 2, 3 | 8-bit unsigned, 16 bits, float | spacing, origin |
| Stimulate | `.spr` with `.sdt` | 2 to 4 | signed integers, float, double | spacing, origin |
| TIFF | `.tif`, `.tiff` | 2, 3 | 8 and 16 bits, float | spacing in the plane |
| LSM | `.lsm` | 2, 3 | 8 and 16 bits unsigned | spacing |
| PNG | `.png` | 2 | 8 and 16 bits unsigned | spacing |
| JPEG | `.jpg`, `.jpeg` | 2 | 8 bits, gray | spacing, in whole dots |
| BMP | `.bmp` | 2 | 8 bits | spacing, in whole dots a metre |
| BioRad | `.pic` | 2, 3 | 8 and 16 bits unsigned | the first axis' spacing |

"All" is 8-, 16- and 32-bit integers, float and double. ImageMath's `Byte` operation and
antsApplyTransforms' `-u uchar` make the 8-bit images the picture formats want. A program whose
pixel type a format cannot hold stops and says so, as in ANTs.

**The direction is lost** in every format from VTK down: read back, the image lies elsewhere. larmorx
says so when the image is turned (ITK-135). For brain images use NIfTI, MetaImage, NRRD, HDF5 or MGH.

**Not yet**: MINC (`.mnc`), JPEG 2000 (`.jp2`, `.j2k`), DICOM
([what it needs](../findings/itk-dicom-study.md)), Bruker's `2dseq` and GE Signa files; colour JPEG;
TIFF in tiles, in separate planes, of 1 to 4 bits or in rarer codecs. larmorx names the format and stops.

**What ANTs itself cannot do**: read its own `.nia` and JPEG 2000 files (it crashes), write `.jpt`, read
or write MINC transforms (`.xfm`: its build has no such reader).

## Transforms

A displacement field may be an image of any of these formats that holds vectors (`-t warp.mha`), but
the endings `.h5`, `.hdf5`, `.hdf4`, `.mat`, `.txt` and `.xfm` always mean a transform file, in ANTs and
here: a field written as `field.h5` with `-e 1` cannot be given to `-t`.

## Upstream defects (D13)

By default larmorx corrects them and says so when they mattered; `upstream_defects="reproduce"`
(`LARMORX_UPSTREAM_DEFECTS=reproduce`, `--upstream-defects reproduce`) gives ITK's result. Where that
is the computer's memory, larmorx writes zeros.

| ID | ITK (what `reproduce` gives) | larmorx's default |
|---|---|---|
| ITK-126 | MetaImage text data of several channels: one value per voxel read, the rest memory; the text's values swapped when the header names the other byte order; a crash in another dimension than the file's | every value |
| ITK-127 | a VTK file without a `LOOKUP_TABLE` line refused or not by its data | read |
| ITK-128 | Stimulate's 32-bit integers read as 16-bit ones | 32 bits |
| ITK-129 | unsigned types written to Stimulate files nothing can read | an error |
| ITK-130 | `x.spr` in the current folder looks for its voxels in `/` | beside the header |
| ITK-131 | series and 2D images as MGH: the header of one volume and memory after it | every frame; the slice |
| ITK-132 | the frames of an MGH file are channels: one gray value of the first three or four volumes | the volumes of a series |
| ITK-133 | `sub-01.mean.mgh` not written | written |
| ITK-134 | 32-bit integers in GIPL files: an error after the header | written and read |
| ITK-135 | the direction lost without a word | the same, with a notice |
| ITK-136 | VTK, GIPL, MRC and MGH files cut short: memory for the missing voxels | an error |
| ITK-137 | a big-endian MRC file read in fewer dimensions: a crash | read (in both modes) |
| ITK-138 | a JPEG's spacing in dots per centimetre has no unit | its unit |
| ITK-139 | the palette of old BMP files read four bytes an entry | three |
| ITK-140 | TIFF of 32-bit integers: memory | the integers |
| ITK-141 | TIFF pages after a thumbnail or mask placed a page too far, the last beyond the image (`reproduce` refuses such a file) | the pages one after the other |
| ITK-142 | gray TIFF with alpha: half of each row | the gray values |
| ITK-143 | a 2D LSM file lacks its spacing | written |
| ITK-144 | 16-bit BioRad voxels written with swapped bytes | in the format's order |
| ITK-145 | the spacing in a BioRad stack's notes missed | read |
| ITK-146 | a volume as PNG, a series as LSM: the first slice (volume) alone | an error |

## How it was checked

[Record](../validation/ants-image-formats.md): each ending with each pixel type and dimension, about
90 made files covering every kind of each format ITK reads, vectors and tensors, each program from one
format into another, and displacement fields, against the ANTs 2.6.5 programs. Written files are
identical byte for byte once their compressed parts are opened (HDF5: in everything they hold). What
is open, format by format and program by program:
[completeness](../completeness/ants.md). Details: [findings](../findings/itk-image-formats.md).
