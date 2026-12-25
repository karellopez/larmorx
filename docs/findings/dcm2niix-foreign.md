# dcm2niix's other inputs: PAR/REC, ECAT 7, JPEG 2000 and JPEG-LS: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release (`console/nii_dicom.cpp`: `nii_readParRec`, `nii_loadImgCoreOpenJPEG`, `nii_loadImgJPEGLS`; `console/nii_foreign.cpp`: `readEcat7`; `console/charls/`) and run as built by `scripts/build_dcm2niix_codecs_oracle.sh`, with both decoders, as its own releases are. The port: `crates/larmorx-dcm2niix/src/par/`, `src/ecat.rs`, `src/series/foreign.rs`, `src/voxels/jpeg_ls.rs`, and larmorx-io's JPEG 2000 decoder; the state and the checks' numbers: [`docs/dcm2niix.md`](../dcm2niix.md). The headers, voxels, series, sidecars and formats: [`dcm2niix-headers.md`](dcm2niix-headers.md), [`dcm2niix-voxels.md`](dcm2niix-voxels.md), [`dcm2niix-series.md`](dcm2niix-series.md), [`dcm2niix-sidecar.md`](dcm2niix-sidecar.md), [`dcm2niix-formats.md`](dcm2niix-formats.md).

**How the truth is known here.** Every line of a PAR file tells its slice's middle, angles, scale and place in the series, and nibabel's own formula (not dcm2niix's) gives each pixel's place from them: `check_foreign.py` looks for every slice of the `.REC` file, with Philips' precise values, at those places, and asks that a volume holds slices of one echo, dynamic scan, kind and gradient. ECAT files are read by nibabel's `ecat`. The voxels of the made JPEG 2000 and JPEG-LS files are known (`made_codecs.py --check`).

| Checked by default | larmorx | dcm2niix |
|---|---:|---:|
| nibabel's 32 PAR files (Philips scanners' of versions 4.0 to 4.2, releases to 11; most without their voxels, which were made): files with every slice at its place | 32 | 26 |
| ... slices at their place | 1,841 of 1,841 | 1,474 of 1,841 (154 in no image) |
| 1,500 made PAR files, what a scanner writes, the lines in any order: slices at their place | 50,274 of 50,274 | 32,347 of 50,274 (7,730 in no image) |
| 500 made ECAT files, 9,971 frames: files with every frame, text and time right | 500 | 21 |
| 900 made series in JPEG 2000 and JPEG-LS: right | 896 (the others: CharLS's own files that no reader takes) | 597 |

## The defects

Lines are `nii_dicom.cpp`'s unless another file is named.

| ID | What the program does | Where | Rule |
|---|---|---|---|
| DCM-104 | the images of a PAR file with several volumes have no repetition time: it is read (or measured from the dynamic scans' times), then taken from memory never set, as a rule 0. Every functional series: `pixdim[4]` 0 and no `RepetitionTime` | nii_dicom_batch.cpp 9,000 | A |
| DCM-105 | the scan's technique (`FEEPI`) is kept as the patient's ID, in names (`%i`) and sidecars | 2,038 | A |
| DCM-106 | names in a PAR file: the first five words are kept (`fMRI rest eyes open run 2` and `run 1` are the same), the end of a word of 50 letters or more is doubled, and what is longer than 65 letters runs on into the texts behind it: the sequence's variant, the accession number | 2,002 to 2,087 | A |
| DCM-107 | Philips' release 11 writes `Max. number of Diffusion values`: the number is not found, all volumes fall on one place and nothing is converted | 2,113 | A |
| DCM-108 | two volumes get one place where the program's count does not fit: several b-values in several dynamic scans, versions 3 and 4.0 (which tell no gradients; nibabel's `DTIv40.PAR`), several mixes, a number too small at the top: `Catastrophic error`, nothing is converted | 2,249 to 2,310 | A |
| DCM-109 | release 11 calls the slices of a coronal scan transverse (nibabel's `R11_T2W_TSE.PAR`: they advance from back to front, and the field of view says so too). The image is turned by the word: every voxel but the middle at a wrong place, up to 40 mm. nibabel does the same | 2,593 | A |
| DCM-110 | a file with a part of a stack (an export of some slices; nibabel's `ASL_3D_Multiecho.PAR`, 8 of 30) is put around the whole stack's centre: 28 mm off. And where neither order of the positions fits the centre, the lesser misfit is taken for Philips' exchanged columns | 2,615, 2,656 | A |
| DCM-111 | a survey, three stacks of three directions in one file (nibabel's `NA.PAR`): one image, as if all nine slices were parallel | 2,167 | A |
| DCM-112 | kinds of image without a name (11, 16, 17: computed maps) all go where the real images are: two of them in one file are not converted (nibabel's `umass_anonymized.PAR`) | 2,343 | A |
| DCM-113 | a line that begins with a zero byte is read for ever; a file whose top tells no volumes ends the program (a division by 0); a version without its `V` is that of the PAR file before it, or what memory holds; a line of the top that has lost its point (`9    Reconstruction nr`) is a slice, put where the counts told up to it say (left out by default) | 1,947, 2,146, 2,532 | memory |
| DCM-114 | `--ignore_trigger_times` is forgotten: volumes of different trigger times are images of their own | 2,366 | A |
| DCM-115 | in versions 3 and 4.0 (and where no line has echo, dynamic scan, phase and gradient 1) the place of the file's first line stands for the first slice's: a file that begins with another slice gives a wrong thickness, 0 where it is the last one, and perhaps the other direction | 2,231 | A |
| DCM-116 | a stopped scan whose incomplete volumes have as many slices together as whole ones: the slices of one volume fill the gaps of another, without a word. (Else the program refuses, as larmorx does here) | 2,449 | A |
| DCM-117 | an ECAT file whose last list of frames is full (31, 62, ... frames) is read for ever: that list points back to the first | nii_foreign.cpp 235 | memory |
| DCM-118 | the frames come as the lists have them, not by their numbers, deleted ones (status -1) too | nii_foreign.cpp 283 | A |
| DCM-119 | an ECAT file that ends before its last frame gives no image and no word | nii_foreign.cpp 344 | B |
| DCM-120 | the gantry's tilt is told with its bytes in the wrong order: 12.5 degrees as `2.59198e-41` | nii_foreign.cpp 432 | A |
| DCM-121 | options do not reach ECAT files: a search alone (`-q`) converts them, `-n` too; `-c` and `-z 3` do nothing; an NRRD file does not tell the scanner | nii_foreign.cpp 437, nii_dicom_batch.cpp 9,426 | A |
| DCM-122 | the sidecar of an ECAT file tells the mean time between frames as the duration of every frame (a duration from memory never set, as a rule 0, is replaced by it) and not when they begin. BIDS asks for both | nii_dicom_batch.cpp 2,511 | A |
| DCM-123 | the header's layout has an accession number that ECAT 7 has not: all that follows is read 16 bytes too late. The first half of the patient's name is the accession number, the second the name; the study's description loses its first 16 letters; the dose is another number (nibabel's `tinypet.v`: `ain_Mode)_4_ite` for `fdg em - Iter(Brain Mode) 4 ite`) | nii_foreign.cpp 101 | A |
| DCM-124 | more than 26 images of one name: the letters a to y are given, the other images lost with an error. A Philips series whose volumes have scales of their own makes one image of each | nii_dicom_batch.cpp 4,144 | A |
| DCM-125 | a compressed image in several pieces, as DICOM allows, is refused (JPEG, JPEG 2000, JPEG-LS; told: `decompress with gdcmconv`) | 7,776 | A |
| DCM-126 | JPEG-LS keeps the bits of a number below 0 and does not say so: -1 in ten bits is 1,023. (Twelve bits are set right elsewhere) | 3,786 | A |
| DCM-127 | `-v 2` prints a GE scanner's protocol with `%s`, and the text has no end in the file: what memory holds may follow (about 1 of 300 such calls, found by random testing) | nii_dicom_batch.cpp 1,113 | memory |
| DCM-128 | a PAR or REC file given by its name is looked for as `.PAR` and `.par`, `.REC` and `.rec`: `x.Par` ends without an image, a word or a reason (`stat`'s answer for the REC file stands for the PAR file's) | nii_dicom_batch.cpp 10,197 | A |
| DCM-129 | an ECAT file's lists and image headers are looked for with 32 bits (`(lhdr.r[k][1] - 1) * 512`): behind the first 2 GiB at another place, a negative one, where the file is read on from wherever it stands. A long dynamic scan (a high-resolution brain scanner's is larger than that) gives `Error: Error: ECAT volumes have varying image dimensions` and no image; where the place comes round to another frame's header (every 4 GiB), that frame's scale and time. The voxels are read at the right place. Checked with files of holes against nibabel (`large_ecat.py`); found through a damaged file by random testing | nii_foreign.cpp 237, 253 | A |

Two older ones reach here too: DCM-26 (of several frames in JPEG 2000 or JPEG-LS only the first is decoded, the rest is memory) and DCM-29 (a JPEG-LS image that holds each colour by itself is taken for triplets unless the file calls it planar).

## Behaviours kept (rule C)

- **A volume with a scale of its own is an image of its own.** `saveDcm2Nii` says that it is meant so; PAR files and Philips' multi-frame DICOM alike. nibabel's `phantom_varscale.PAR`, three dynamic scans, is three images.
- The words of a name are joined without the blanks between them (`EPI_asc CLEAR`: `EPI_ascCLEAR`): files have been named so for years.
- Versions 3 and 4.0 are placed half a voxel from 4.1 and 4.2 (`x/2`, not `(x - 1)/2`): the source says "guess". Philips' own DICOM files say that the guess is right: [below](#which-voxel-philips-calls-the-centre).
- An aborted scan is refused (`acquisition aborted`), as nibabel does unless asked.
- A kind of image without a name is called `_real`.
- ECAT images are centred, as SPM begins; the file's own offsets and its matrix are not used (`Spatial transforms unknown`). A 16-bit file whose frames have scales of their own becomes floats; one of 8 or 32 bits is refused.
- The scan's start, sex, weight and dose times of an ECAT file, and the flip angle, EPI factor and water-fat shift of a PAR file, are not told: nothing wrong is, either.
- CharLS takes a file's largest sample only beside a reset value of its own, and wants no segment between two scans.

## Which voxel Philips calls the centre

A PAR file tells where an image lies by its centre (`Off Centre midslice`, `image offcentre`). dcm2niix takes this for the middle of the image in versions 4.1 and 4.2, and for the voxel half a step beyond it in both directions of the plane in versions 3 and 4.0; nibabel and dicm2nii take the middle for every version. No public scan exists as a real version 4.0 file (nibabel's `DTIv40.PAR` and `phantom_fake_v4.PAR` are version 4.2 files with columns taken away, one says so in its first lines), so the numbers of such a file must be judged by what Philips' software means with them. Its DICOM files tell: they hold the same centre as private elements, and beside it the centre of the first voxel, which the standard defines. Measured by `validation/investigations/dcm2niix/philips_centre.py` on every public Philips file at hand (dcm_qa_philips and its four sisters, GDCM's test data, nibabel's, nitest-balls1):

| Philips' release | files | the centre told is |
|---|---:|---|
| 9.5.2, 10.4.1, 12.1.5 (Intera, 2003 to 2009) | 6 | half a voxel beyond the middle, in both directions |
| 1.2.1, 1.2.2, 2.1.3 (2005 to 2009) | 3 | the same |
| 2.5.3 (2008) | 2,040 | the same |
| 3.2.2, 3.2.3 (2012, 2014) | 9 | the middle |
| 5.1.1, 5.3.0, 5.7.1 | 4,849 | the middle |

So the meaning changed between releases 2.5.3 and 3.2.2, in every file without an exception, and versions 3 and 4.0 of the PAR format belong to the software before it. Decision: **kept (rule C)**, in both modes: a version 3 or 4.0 file lies where the scanner's own DICOM would put it. The same scan as PAR/REC and DICOM (nitest-balls1, release 3.2.3, version 4.2, seven scans) agrees with the middle to 0.006 of a voxel.

Two consequences:
- **A version 4.1 or 4.2 file of a scanner before release 3 lies half a voxel (about 1 mm) from the scanner's DICOM**, in dcm2niix, nibabel, dicm2nii and larmorx: the file does not tell its scanner's release, so no reader can know.
- **Philips' own export to NIfTI is half a voxel off its own DICOM** (nitest-balls1's six files, release 3.2.3): it is no reference for the place. This is the disagreement nibabel's test notes (`PHILIPS_AFFINE`).

## Where larmorx and the program still differ with `reproduce`

- PAR files whose version has no `V`: the program's answer hangs on the file before it; larmorx's is version 0 (refused).
- Damaged JPEG 2000: of 350 series with some bytes changed OpenJPEG refuses 14 that larmorx's decoder reads, or says so at another place.
- High-throughput JPEG 2000 (transfer syntaxes 1.2.840.10008.1.2.4.201 and .203): the program knows the names, the OpenJPEG its release is built with cannot decode them; both refuse such a file with the same message.
