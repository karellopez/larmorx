# ITK's image formats: what its readers and writers do, and where they go wrong

ITK 5.4.5 as ANTs 2.6.5 builds it, read from its source and compared with the ANTs programs file by
file (parity suite `ants-image-formats`, record
[ants-image-formats](../validation/ants-image-formats.md)). The port is
`crates/larmorx-io/src/itk_image/`; the user's page is
[docs/api/ants-image-formats.md](../api/ants-image-formats.md). NIfTI has its own page
([itk-nifti.md](itk-nifti.md)).

## How ITK picks a format

- The build registers 21 image classes and asks them in one order: BMP, BioRad, Bruker2dseq, GDCM,
  GE4, GE5, Gipl, HDF5, JPEG, JPEG2000, LSM, MGH, MINC, MRC, Meta, Nifti, Nrrd, PNG, Stimulate, TIFF,
  VTK. The first that says it can read a file reads it; the first that can write a name writes it.
- Most look at the file's first bytes, whatever the name (PNG, BMP, TIFF, HDF5, MRC, NRRD); MetaImage,
  Stimulate, GIPL, VTK and MGH want the name's ending first. So `.tif` files of Zeiss are LSM files,
  and an MRC file may be called anything.
- `ANTs::WriteImage` turns compression on for every format; the plain `ImageFileWriter` some programs
  use (MultiplyImages, Atropos' partial results, antsApplyTransforms' vectors and displacement fields)
  does not. The same image is a `.zraw` beside its `.mhd` in one program and a `.raw` in another.
- zlib's level 2 with zlib-ng 2's matching gives ITK's compressed bytes; zlib-rs, which larmorx uses,
  gives the same ones on x86-64 for MetaImage, NRRD, MGH and VTK. PNG's differ now and then: libpng asks
  for the "filtered" strategy.

## What is lost without a word

- **The direction** (ITK-135): VTK, GIPL, MRC, Stimulate, TIFF, PNG, JPEG, BMP and BioRad have no place
  for it. *Kept (rule C):* it is the format's nature. larmorx says so when the image was turned.
- **Slices and volumes** (ITK-146): `PNGImageIO` writes the first slice of a volume, `LSMImageIO` the
  first volume of a series; both succeed. *Corrected (rule B):* refused.
- **The unit of a JPEG's spacing** (ITK-138): where dots per centimetre fit the spacing better than dots
  per inch, the numbers are marked as having no unit, and nothing reads them back.

## Files ITK writes that nothing reads

- **MGH in 2D and 4D** (ITK-131): a series gets a header of one frame, its first volume, and then
  the bytes that follow in memory; a 2D image a depth of 0 and memory for voxels. *Shown without
  larmorx:* two runs with memory filled differently (`MALLOC_PERTURB_`) write different files, which
  the completeness table asks of every row that differs.
- **MGH names with a second dot** (ITK-133): the writer compares `GetFilenameExtension`, everything
  after the first dot. `sub-01.mean.mgh` aborts.
- **Stimulate's unsigned types** (ITK-129): the format has none; `dataType:` stays empty.
- **BioRad's 16-bit voxels** (ITK-144): the writer swaps them to big-endian, the reader (and the
  format) want little-endian.
- **GIPL's 32-bit integers** (ITK-134): the header is written, then "Pixel Type Unknown".
- **LSM in 2D** (ITK-143): the Zeiss block is written only for three dimensions, so the file is a plain
  TIFF without spacing.
- **`.nia`**, NIfTI's text header: nifti_clib writes it, and `is_nifti_file`, which ITK asks before
  reading, looks for the binary header's magic only. ANTs crashes on its own file.
- **JPEG 2000**: the program crashes reading what it wrote; files of other programs are read.

## Values that are not in the file

- **Memory read as voxels** (ITK-136, ITK-140): VTK, GIPL, MRC and MGH readers do not look at how
  much they read, so the end of a file cut short is what the memory held; TIFF files of 32-bit
  integers are never copied at all. *Corrected:* the short files are refused, the integers read.
- **MetaImage text data** (ITK-126) of several channels: one value per voxel is read.
- **Stimulate's `LWORD`** (ITK-128): the search for `WORD` finds it inside `LWORD`.
- **TIFF pages after a thumbnail** (ITK-141): the page's place is counted with the pages left out, so
  the last ones are written behind the image.
- **Gray and alpha** (ITK-142): each row holds the first half of the file's row, alternating.
- **Old BMP palettes** (ITK-139): entries of three bytes read as four.
- **MGH frames** (ITK-132): a 4D `.mgz` is a 3D image of channels to ITK, so a scalar program makes
  one gray value of the first three or four volumes, with the weights of red, green and blue.
  *Corrected:* the frames are a series, its repetition time the header's.

## Files ITK should read and does not

- **VTK without `LOOKUP_TABLE`** (ITK-127): ITK then looks for a line's end inside the binary data.
- **Stimulate in the current folder** (ITK-130): the folder of `x.spr` is empty, and `/x.sdt` is
  looked for.
- **Big-endian MRC in fewer dimensions** (ITK-137): the swap runs over the whole file's length in a
  buffer of one slice; `free` finds the damage.
- **BioRad's notes** (ITK-145): they stand after the last slice; ITK looks after the first, and a later
  note of another variable resets the count of the axes found.

## Known differences

- **A MetaImage cut short, read in fewer dimensions.** ITK reads the first slice alone and never
  meets the end; larmorx reads the file whole and refuses it.
- **HDF5.** Object times are 0. The dictionary's `bool` and `long` entries come back as the numbers
  stored (ITK marks them by an attribute).
- **HDF5 strings in UTF-8** in `MetaData` stop ITK ("H5Dread failed for variable length string");
  larmorx reads them. Big-endian numbers stop both.
- **Tensors.** On random matrices about one voxel in 300 differs from ANTs in the last digit: the
  matrix logarithm's `log` and `exp` are the C library's in ANTs and correctly rounded here.

## Not yet in larmorx

MINC, JPEG 2000, DICOM ([itk-dicom-study.md](itk-dicom-study.md)), Bruker's `2dseq`, GE Signa 4.x and
5.x; colour JPEG (libjpeg 9 scales the colour planes inside its cosine transform); what ITK hands to
libtiff's RGBA reader (tiles, separate planes, 1 to 4 bits, other colour spaces and codecs); TIFF files
over 2 GiB. Each is refused by its name.
