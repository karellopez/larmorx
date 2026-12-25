# DICOM through ITK: what one file gives, and where GDCM goes wrong

ANTs reads a single DICOM file through ITK 5.4.5's `GDCMImageIO` over the GDCM 3.0 it bundles. larmorx reads it the same way
since 2026-12-24: `crates/larmorx-io/src/itk_image/gdcm/`, a replica of GDCM's parser and image classes, and writes it the same
way since 2026-12-25 (`gdcm/write.rs`). The comparisons are the categories `dicom` and `dicom-written` of the parity suite
`ants-image-formats`: 220 files made for it element by element
(`validation/src/larmorx_validation/parity/ants_dicom_files.py`; nobody's images), and the files both programs write.

## What ITK gives for one file

- **When**: a file whose bytes 128 to 131 (or 0 to 3) are `DICM`, or that starts with a plausible group
  without a preamble, **and** that GDCM's `ImageReader` reads whole. The question alone parses the
  file and its pixel data; ITK reads it three times for one image.
- **The image**: always three dimensions (one slice: a third size of 1), so `antsApplyTransforms -d 2`
  refuses it ("Input image dimension does not match") while ImageMath reads it in 2D. The spacing,
  origin and direction come from GDCM's `ImageHelper` by the storage class (Pixel Spacing, Image
  Position and Orientation (Patient); the functional groups of enhanced files; the detector's
  spacing for others); ITK then makes the direction orthogonal by cross products, and for eight
  classes (ultrasound, hard copies, endoscopy) it reads (0028,0030) itself.
- **The values**: the stored ones, with Rescale Slope and Intercept applied in the smallest type that
  holds the result (`Rescaler::ComputeInterceptSlopePixelType`); MONOCHROME1 inverted; palettes
  and YBR turned to RGB; single bits as 0 and 255; planes interleaved.
- **The dictionary**: every element but sequences and the pixels, by `gggg|eeee`, as text; binary ones
  in base64. An operation in place writes them into an NRRD or MetaImage header (seen with a made
  file: 15 entries). **They hold the patient's name and dates**: an image converted by ANTs carries
  them on. larmorx keeps them by default, as ANTs does; `--personal-details remove` leaves out the
  elements that identify a person (the user, 2026-12-24).
- **A series**: ANTs never asks for one. A folder of slices is not an image to its programs.

## Where GDCM or ITK goes wrong

By rules A to D of [the defect policy](../porting-guide.md); `reproduce` gives ITK's result.

- **Memory for voxels**: a file whose pixels end early (ITK-148), values of 12 or 32 bits under MONOCHROME1 (ITK-150: GDCM
  inverts them in a buffer it never filled), the last bits of a mask whose size is no multiple of eight (ITK-152).
  *Corrected:* the first is refused, the others are read.
- **Refused though they are right**: a positive rescale intercept, for which ITK picks a type the result does not fit
  ("Pixel type larger than output type", ITK-149); 24 bits in words of 32, and 12 bits in padded words (ITK-153); a JPEG
  frame in several fragments, which the standard lets a writer do (ITK-155).
- **Wrong values**: signed values of 12 bits lose their sign (ITK-151); colours of 16 bits a sample in run lengths have their
  bytes mixed (ITK-154: planes are joined in the wrong order).

What GDCM reads that breaks the standard is read alike: files without preamble or header, elements of odd length, a
wrong group length, Philips' and Papyrus' variants, sequences without their end, values longer or shorter than the
image, `.jp2` files where a codestream should stand, bits other than the header's.

## JPEG-LS and progressive JPEG of 12 bits (2026-12-25)

- **JPEG-LS**: GDCM carries CharLS 2; larmorx has the port of CharLS made for dcm2niix (`larmorx_io::jpeg_ls`), which reads
  the same samples: without loss and nearly so, 8 to 16 bits, colours in each of the three orders, one or several fragments. Of one frame
  whose colours follow each other GDCM puts them together, of several frames it forgets to (ITK-173).
- **Progressive JPEG of 12 bits** (transfer syntax 1.2.840.10008.1.2.4.55): read by `gdcmjpeg`'s 12-bit library, and here.

## What ITK writes

Seen with ImageMath's `Byte`, `TriPlanarView` and `TensorColor` and with ResampleImage's pixel types, and read in
`itkGDCMImageIO.cxx`, `gdcmImageWriter.cxx`, `gdcmPixmapWriter.cxx` and `gdcmImageHelper.cxx`:

- **One slice** (2D, or 3D with one slice) is a secondary capture of any integer type up to 32 bits; its pixel size stands as the
  *nominal scanned* pixel spacing (0018,2010), its position and orientation nowhere (ITK-135). **Several slices** are a multi-frame
  secondary capture, of unsigned bytes, unsigned words or RGB only; spacing and orientation stand in the shared functional groups, the
  position in each frame's. Floats are refused ("A Floating point buffer was passed ...").
- **Gray pictures** are one lossless JPEG 2000 codestream a frame, by GDCM's OpenJPEG; `TensorColor`'s colours are written by a writer
  without compression, in the implicit syntax.
- **About 40 elements**, 7 of them new in every run: four identifiers from GDCM's root and random numbers, and the date and time.
  *larmorx:* the identifiers are UUIDs made of the image itself under the standard's root for them (2.25), so the same image gives the
  same file and another image other identifiers; date and time are empty, as the standard allows. Everything else is ITK's, byte for
  byte.
- Numbers are decimal strings of 16 characters, rounded for one more digit than the string then holds.

Where it goes wrong:

- **A series** (ITK-164): ITK hands GDCM the whole buffer and the size of the first three axes; GDCM divides the bytes by the slices, so
  frame *k* begins `k · n` slices into the series of `n` volumes. *larmorx:* an error, as no reader here takes a multi-frame file for a
  series.
- **Left-handed axes** (ITK-165): only two axes are written, and each frame's position is computed along their cross product. In an image
  whose first axis runs to the left (LAS, FSL's own order) the slices are placed on the other side of the first
  one. *Shown without larmorx:* ANTs reads its own file of such a volume, and one slice of seven lies where it was. *larmorx:* the slices are
  written from the last to the first, so that the axes are right-handed; ANTs reads every voxel at its place.
- **Few pixels** (ITK-166): GDCM gives a frame's code four bytes a pixel, and its encoder a buffer of twice the samples: noise in 8 by 8
  voxels ends the program, a picture of one row or column is refused. *larmorx:* written.
- **32 bits** (ITK-167): a slice of 32-bit integers is compressed, but GDCM cannot read JPEG 2000 of 32 bits ("Failed to change to Implicit
  Transfer Syntax"); and OpenJPEG shifts every coefficient up by six in 32 bits, so unsigned values lose the half they are measured from,
  signed ones beyond 2²⁵ their highest bits. *larmorx:* such a slice is written without compression, which ANTs reads.
