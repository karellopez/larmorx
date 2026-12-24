# DICOM through ITK: what a port would need (a study, 2026-12-24)

ANTs reads a single DICOM file through ITK 5.4.5's `GDCMImageIO` over the GDCM 3.0 it bundles, and
writes one from integers. larmorx does neither yet. This page says what one file gives, how much of
GDCM that takes, and what larmorx has already.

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
  them on. larmorx should say so when it copies them, and by default leave the identifying ones out;
  that is a decision for the user (rule D asks for one: nothing measured can settle it).
- **A series**: ANTs never asks for one. A folder of slices is not an image to its programs.

## How much of GDCM

| Part | Lines (sources, headers) | For |
|---|---|---|
| the parser: files, elements, sequences, fragments, transfer syntaxes, the known broken encoders | 13,600 | everything |
| the image: storage classes, spacing and direction, pixel formats, rescaling, palettes | 14,500 | everything |
| the codecs' own code | 7,400 | compressed pixels |
| the public and private dictionaries' lookups | 2,400, and tables of 26,400 | implicit files; the dictionary's text |
| the JPEG libraries for 8, 12 and 16 bits (IJG 6b, lossless by K. Murchison) | 28,000 in three copies | JPEG and lossless JPEG |
| CharLS | 4,600 | JPEG-LS |
| OpenJPEG | 23,600 | JPEG 2000 (shared with ITK's own `.jp2` reader) |

A reader of uncompressed and RLE files with a faithful header is about 6,000 lines of Rust (the parser
and the image part without GDCM's class scaffolding). The dictionary's text needs the public tables
(5,000 rows, generated). GDCM is under a BSD-3-Clause licence: a replica may live in the main package.

## What larmorx has already

- **`larmorx-dcm2niix`** (the main package): dcm2niix's own header reader, 6,300 lines. It answers
  other questions (series, gradients, slice times, vendors' private headers) and keeps no list of
  elements; its rules for spacing, position and broken files are dcm2niix's, not GDCM's. Useful here:
  the pixel codecs it will bring (its plan's later parts: JPEG lossless, RLE, JPEG-LS, JPEG 2000).
- **`larmorx-io`'s `dicom` module** (CTN 3.0.6's parser, for FreeSurfer): a list of elements with their
  value representations, sequences included, explicit and implicit, with CTN's own dictionary and
  behaviour on broken files.
- **`larmorx-io`'s `jpeg` module** (IJG 6b, 8 bits): the baseline and progressive decoder.

## The proposal

1. A module of its own, `itk_image/gdcm.rs`, that follows GDCM: its parser is the behaviour (which
   broken files are read, and how), so neither of the two readers above can stand in for it.
2. First uncompressed, deflated and RLE files of the classes MR, CT, PET and secondary capture, single
   and enhanced; every other class and codec refused by its name.
3. The codecs once, shared with `larmorx-dcm2niix`: JPEG lossless first (the scanners' usual one).
4. Writing last: GDCM makes new UIDs and dates in every file, so it is compared element by element.

Data: `larmorx-testdata`'s `dcm-qa` collection (public domain) has compressed and plain files of the
large vendors.
