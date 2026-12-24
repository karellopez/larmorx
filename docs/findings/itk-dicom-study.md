# DICOM through ITK: what one file gives, and where GDCM goes wrong

ANTs reads a single DICOM file through ITK 5.4.5's `GDCMImageIO` over the GDCM 3.0 it bundles. larmorx reads it the same way
since 2026-12-24: `crates/larmorx-io/src/itk_image/gdcm/`, a replica of GDCM's parser and image classes. It does not write
DICOM (below). The comparisons are the category `dicom` of the parity suite `ants-image-formats`: 220 files made for it
element by element (`validation/src/larmorx_validation/parity/ants_dicom_files.py`; nobody's images).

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

## What larmorx does not read

- **JPEG-LS** (CharLS, 4,600 lines) and **12-bit progressive JPEG**: refused by name. No scanner's file of either has been
  asked for yet.
- **Writing** is not there yet; larmorx refuses the name `.dcm`. What ANTs writes, seen with ImageMath's `Byte` (the only
  pixel type its programs reach the writer with: floats and signed types are refused):
  - an image of 2 dimensions as a secondary capture, one of 3 as a multi-frame grayscale byte secondary capture, of a series the
    first volume alone (of an oblique one nothing: "Invalid direction cosines"); always in lossless JPEG 2000, one codestream a frame (GDCM's OpenJPEG, every pass kept);
  - 40 elements: new identifiers from GDCM's root for the file, the study, the series and the frame of reference, the
    time of writing, empty patient elements, the rescale of 0 and 1; in 3D the spacing and the orientation in
    functional groups, the position nowhere; in 2D neither spacing nor position (a nominal scanned spacing of 1);
  - no image whose codestream is longer than four bytes a pixel: GDCM's room for it is that large, so an image of 8 by 8 voxels
    ends the program ("Could not change the Transfer Syntax for Compression").
  A port needs identifiers and a time that do not change from run to run.

## Which parts follow which source

| Part | GDCM's files |
|---|---|
| the stream, the elements, sequences, fragments, the readers of broken files | `gdcmReader`, `gdcmDataSet`, `gdcmDataElement`, `gdcmExplicitDataElement`, `gdcmImplicitDataElement`, `gdcmVR16ExplicitDataElement`, `gdcmUNExplicitDataElement`, `gdcmCP246ExplicitDataElement`, `gdcmSequenceOf*`, `gdcmFileMetaInformation` |
| the geometry by storage class | `gdcmImageHelper`, `gdcmMediaStorage`, `gdcmPixmapReader`, `gdcmImageReader`, `gdcmOrientation` |
| the pixels | `gdcmBitmap`, `gdcmPixelFormat`, `gdcmRescaler`, `gdcmLookupTable`, `gdcmImageApplyLookupTable`, `gdcmImageChange*`, `gdcmOverlay` |
| run lengths, JPEG, JPEG 2000 | `gdcmRLECodec`, `gdcmJPEGCodec` (IJG 6b with K. Murchison's lossless mode), `gdcmJPEG2000Codec` (OpenJPEG 2.3.0) |
| the dictionary's representations, the storage classes | generated from `gdcmDefaultDicts.cxx`, `gdcmMediaStorage.cxx` (`validation/investigations/itk-dicom/`) |
