# ANTs programs: the image formats

Every ANTs program reads and writes images through ITK, which knows 21 formats. larmorx's ANTs
programs (`larmorx ants <program>`) and the functions of `lx.ants` take the same files by the same
rules: a file is recognised by its content or its name as ITK does it, and written in the format its
name asks for. NIfTI is described on the programs' own pages.

```bash
larmorx ants ImageMath 3 t1.nii.gz m t1.mha 1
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
| MINC 2 | `.mnc`, `.mnc2` | 2, 3 | all, vectors, tensors | everything; its variables, `history`, the order of the dimensions, the stored type |
| JPEG 2000 | `.jp2`, `.j2k` | 2 | 8 and 16 bits unsigned, 8-bit colours, without loss | nothing |
| DICOM | read by its content; written as `.dcm`, `.dicom` (or in capitals) | 2, 3 | one slice: integers of 8 to 32 bits; a volume: 8 and 16 bits unsigned, 8-bit colours; without loss | read: geometry, every element of its public dictionary; written: a volume's geometry |
| GE Signa 4.x, 5.x | by its content | read only | – | read: geometry, the patient's number, the date |
| Bruker | `2dseq` beside its `visu_pars` | read only | – | read: geometry, the parameters |

"All" is 8-, 16- and 32-bit integers, float and double. ImageMath's `Byte` operation and
antsApplyTransforms' `-u uchar` make the 8-bit images the picture formats want. A program whose
pixel type a format cannot hold stops and says so, as in ANTs.

**The direction is lost** in every format from VTK down: read back, the image lies elsewhere. larmorx
says so when the image is turned (ITK-135). For brain images use NIfTI, MetaImage, NRRD, HDF5 or MGH.

**Read in the forms ANTs reads**: TIFF in strips, tiles or separate planes, of 1 to 32 bits, gray, with a palette, RGB, inks (CMYK),
luma and chroma, L\*a\*b\*, either byte order, BigTIFF, plain or packed as LZW, Deflate, PackBits, JPEG, CCITT's fax codes, NeXT,
ThunderScan or SGILog; JPEG with gray values, colours of any sampling or four inks, baseline or progressive, with Huffman or arithmetic coding;
DICOM plain or packed as run lengths, JPEG (8 to 16 bits), JPEG-LS or JPEG 2000. A picture with colours is refused where one value
per voxel is wanted (ITK-124); antsApplyTransforms `-e 4` reads the colours as channels.

**Not read**, with an error that says so: TIFF files whose pages have several sizes (in ANTs the pages after the first are memory),
and the two extensions of JPEG that only the Independent JPEG Group's own program writes (blocks of other sizes than 8 by 8, and its
reversible colours).

**What ANTs itself cannot do**: read its own `.nia` (it crashes), read or write `.jpt`, read MINC 1 files (netCDF)
and `.mnc.gz`, read or write MINC transforms (`.xfm`: its build has no such reader).

### One file, one image

- **DICOM**: one file is one image, or all frames of a multi-frame file. A folder of slices is no image to ANTs' programs; make
  one with a converter first (`larmorx dcm2niix`). Uncompressed, deflated, run-length, JPEG (lossless, lossy, 8 to 16
  bits) and JPEG 2000 pixels are read; the geometry comes from the elements the storage class puts it in, functional groups
  included. The values have the rescale slope and intercept applied.
- **Written DICOM** is a secondary capture, for looking at a result in a DICOM viewer: a slice, or one multi-frame file of a
  volume, without a patient, a date or the acquisition ([every element](../findings/itk-dicom-study.md)). ANTs makes new
  identifiers from random numbers in every run; larmorx makes them from the image, so the same image gives the same file.
  One slice has no place for its position (ITK-135).
- **GE Signa**: any slice names the volume. The others are the files beside it of the same series, echo and size.
- **Bruker**: the whole `2dseq`, each frame with its slope and offset, as the `visu_pars` beside it says.
- **MINC**: time points are a series (ITK-156). Files are written with a fixed text where libminc writes the user's name, the
  machine's, the time and the process (`ident`).

## Personal details

ITK keeps what it finds in a file's header beside the image and writes it into the formats with room for it. An
operation that works on the image in place (ImageMath's `Normalize`, for one) thus carries a DICOM file's patient name, birth date and numbers into the **NRRD, MetaImage, HDF5 and MINC** files it writes. NIfTI files
and the others have no place for them.

**They stay by default, as in ANTs.** To take them out:

```bash
larmorx --personal-details remove ants ImageMath 3 out.nrrd Normalize slice.dcm
```

or set `LARMORX_PERSONAL_DETAILS=remove`; in Rust, `FileStore { personal_details: PersonalDetails::Remove }`. (The
functions of `lx.ants` return arrays and geometry, never such a file, so they have no argument for it; `lx`' programs run from
Python, `larmorx.cli`, take the option.) What goes: DICOM's groups of the patient, the request and the visit; every name of a
person, date and time; every text and identifier of a clinical trial, a procedure, an order, a specimen or a report; institutions, stations, serial numbers, identifiers and descriptions, as DICOM's basic confidentiality
profile lists them; the same in MINC's variables; GE's patient number and date.

**This is no full anonymisation.** A face stays in the voxels; a name typed into a free text (a comment, MINC's
`history`) or into a file's name stays too.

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
| ITK-171 | a TIFF picture in tiles, in separate planes or stored turned round goes through libtiff's interface for displays: 8-bit colours with an alpha channel (a gray value comes out 255 times too large), 32-bit samples refused; pictures of 1 to 4 bits too | read like the same picture in strips; 1 to 4 bits as gray levels of 0 to 255 or as colours, without an alpha channel the file does not have |
| ITK-172 | in tiles cut off by the picture's right edge, that interface takes the pixels of a 16-bit gray picture (or of a gray or palette one with further samples, or of one in luma and chroma) from a wrong place | from their own |
| ITK-174 | a big-endian TIFF picture one pixel wide, packed with a predictor: its values' bytes turned round | in their order |
| ITK-175 | TIFF pictures of 1 bit in CCITT's codes in 16-bit words (compression 32771) lose a word after some rows | every row from its own word |
| ITK-176 | TIFF pictures packed with PackBits across the rows: every run is cut at its row's end, and wrong values follow | the runs go on |
| ITK-177 | a damaged tile in CCITT's codes: what follows in it stays empty, without an error | an error |
| ITK-144 | 16-bit BioRad voxels written with swapped bytes | in the format's order |
| ITK-145 | the spacing in a BioRad stack's notes missed | read |
| ITK-146 | a volume as PNG or JPEG 2000, a series as LSM: the first slice (volume) alone | an error |
| ITK-147 | JPEG 2000 laid out otherwise than ITK's own: memory around an image that does not start at its grid's first point; a crash at tiles in several parts; precincts without code-blocks and packet headers in the main header refused; a crash writing one row or column | read, written |
| ITK-148 | a DICOM file cut short, or with fewer voxels than its header says: memory | an error |
| ITK-149 | DICOM values of a positive rescale intercept refused | read |
| ITK-150 | MONOCHROME1 of 12 or 32 bits: memory | inverted |
| ITK-151 | signed DICOM values of 12 bits lose their sign | signed |
| ITK-152 | the bits after the last whole byte of a DICOM mask: memory | the bits |
| ITK-153 | DICOM values of 24 bits in 32, or 12 in padded words, refused | read |
| ITK-154 | the bytes of 16-bit colours in run lengths mixed | in their order |
| ITK-155 | a JPEG frame in several fragments refused | read |
| ITK-173 | several colour frames in JPEG-LS, each colour by itself: taken for colours side by side | put together |
| ITK-156 | the time points of a MINC file are channels; a file with one refused | the volumes of a series |
| ITK-157 | MINC files in the format of HDF5 1.10 or later refused | read |
| ITK-158 | any file beside a `visu_pars` read as Bruker's voxels; a Bruker spectrum without its slope and offset; a Bruker image as MetaImage: a crash | the file's own format; scaled; written |
| ITK-159 | JPEG 2000: signed samples read as unsigned, 16-bit colours mixed; other types than unsigned integers, and pictures of a few pixels, written as a file without a picture | their values; an error; written |
| ITK-164 | a series written as DICOM: one volume of slices from several of its volumes | an error |
| ITK-165 | the slices of a left-handed image (LAS, FSL's order) written as DICOM on the wrong side of the first | each at its place |
| ITK-166 | a DICOM file of a few pixels, or of one row or column: refused, or a crash | written |
| ITK-167 | a slice of 32-bit integers as DICOM: a file ITK itself cannot read, with other values | written without compression |
| ITK-168 | a NIfTI displacement field (intent 1006) in 2D or 4D: the signs of two of every three values changed, read and written | x and y of every vector |

## How it was checked

[Record](../validation/ants-image-formats.md): each ending with each pixel type and dimension, about
700 made files covering every kind of each format ITK reads (240 of DICOM, 65 of MINC, 80 of JPEG 2000, 172 of TIFF, 44 of
JPEG), vectors and
tensors, each program from one format into another, and displacement fields, against the ANTs 2.6.5 programs. No
file is a person's. Written files are
identical byte for byte once their compressed parts are opened (HDF5: in everything they hold). What
is open, format by format and program by program:
[completeness](../completeness/ants.md). Details: [findings](../findings/itk-image-formats.md).
