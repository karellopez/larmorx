# DICOM: the port of dcm2niix

Many people begin with the scanner's files. larmorx reads them with a port of **dcm2niix** (Chris Rorden and others, BSD-3-Clause), the program nearly every pipeline uses, in the version FreeSurfer 8.2.0 carries, v1.0.20241211. It serves two callers:

- **everyone**: `larmorx dcm2niix <the program's own arguments>` and `lx.dcm2niix(...)`, the whole program: NIfTI, sidecars, gradient tables, names by pattern, every format it writes;
- **FreeSurfer's programs**, which read every DICOM file through their own copy of it (66 programs wait for it: `docs/freesurfer/queue.md`, 3.7-17).

This page is the port's design and plan, and where it stands. Terms and origins: [`crates/larmorx-dcm2niix/PROVENANCE.md`](../crates/larmorx-dcm2niix/PROVENANCE.md).

## Where it stands (2026-12-23)

Parts 1 and 2 are done: one file at a time. `larmorx_dcm2niix::read_header` gives everything the program keeps of a file's header; `read_image` its voxels and their NIfTI header, `read_image_into` the same straight into a place of a larger image. No series and no command yet.

Compared with the program itself, with the defects reproduced: every field of its structures (floating point by its bits), every message, the 348 bytes of the NIfTI header, and every slice's voxels as loaded, with the scales applied, and with slices and rows turned as a series is.

| Files | As | Read | The same | Different | The program crashed |
|---|---|---:|---:|---:|---:|
| the public validation sets, whole | the release | 36,989 | 36,986 | 0 | 3 |
| ... up to 12 files of each folder | every element listed (`-v 2`) | 2,720 | 2,717 | 0 | 3 |
| ... the same files | FreeSurfer 8.2.0's own library | 2,720 | 2,717 | 0 | 3 |
| nibabel's samples | every element listed | 9 | 9 | 0 | 0 |
| small images made in every form of voxels | the release; FreeSurfer's own library | 6,000 | 5,456 | 0 | 544 |
| ... damaged | the release | 6,000 | 5,407 | 0 | 593 |
| headers made from nothing | every element listed | 12,000 | 11,780 | 0 | 220 |
| real headers with faults | `-v 1` | 6,000 | 5,634 | 0 | 366 |

The last two rows are part 1's, headers only. A value the program never sets (memory left as it was) is counted apart where larmorx's is another; every image it touches has a defect noted. Where the program crashes, larmorx reads on or says what is wrong; the address sanitizer and the sources name the causes (DCM-13, 17, 19, 22, 26, 31).

By default, with the defects corrected:

- 1,388 of the 36,989 headers change: the in-plane acceleration of 630 Siemens files (DCM-24), GE table positions that were never told in 422 (DCM-11), a flag of 328 phase images (DCM-09), and 8 files for the rest ([`dcm2niix-headers.md`](findings/dcm2niix-headers.md));
- the images of 10 change: 6 compressed multi-frame files, of which the program decodes a part or crashes, and 4 whose colours are luminance and chrominance ([`dcm2niix-voxels.md`](findings/dcm2niix-voxels.md)). **They are right**: the public sets hold the same images in other forms, and each compressed form gives its uncompressed one, each colour form the picture it was made from; and of 4,545 made files whose voxels are known, every one comes out as it was made (22 multi-frame ones in the disk's order, where the program's reader finds no other).

## The design

**The original** is one program with global state: it lists a folder, reads every file's header into a structure of 10 kB, sorts and compares them, loads the voxels of each series file by file, and writes. FreeSurfer's copy leaves its results in global lists.

**Here**, five steps, each a function of its inputs, nothing global, so any number of folders can be converted side by side:

| Step | Takes | Gives | Data | Threads |
|---|---|---|---|---|
| 1 `find` | a folder or a file, a depth | the DICOM files, by name (the original takes them as the disk lists them; part 3 measures where that shows) | names only | one |
| 2 `read_header` | a file | everything the program keeps of it, its messages, the defects that mattered | the header only, read in pieces of 64 KiB to 1 MiB; the voxels are never touched | one per file; the results in the files' order |
| 3 `group` | all headers | the series, each a list of files in the image's order | the headers, once | one: a sort |
| 4 `load` (`read_image_into`: done for a file) | a series | the voxels in their final place, the NIfTI header, the gradients, the slices' times | each file once, straight into its place in the image; frames of a file in the disk's order, each to its own place; a frame passes through a buffer of its own only where it changes form (a mosaic's tiles, triplets of colours, scales); no second copy but where the image is turned | one per file |
| 5 `write` | an image | NIfTI (gzip or not), NRRD, MGH, JNIfTI; sidecar and gradient tables | the image once; gzip as a stream | one per series: a gzip stream is one stream, so its bytes do not depend on the threads |

- **One answer for any thread count.** Files are read side by side but their messages are kept with each file and printed in the files' order; every sum is over whole numbers or within one file.
- **Messages** are the program's own, with their stream, kept in order (`Messages`): the command line prints them, the Python wrapper gives them, FreeSurfer's programs print them.
- **Two builds in one.** FreeSurfer compiles the program with a switch (`USING_DCM2NIIXFSWRAPPER`) that changes some answers. The release holds that switch too; here it is an option at run time (`Prefs::freesurfer`). What FreeSurfer changed beyond it stays in `crates-freesurfer/`, as functions given to steps 3 and 4.
- **Defects** are `DCM-01` and on, corrected by default, reproduced on request, as everywhere (D13).
- **The same limits on every platform**: 65,535 frames in a file, the Linux build's.

## The plan, in parts

Sizes in lines of the original, comments included.

| Part | What | Lines | Depends on |
|---|---|---:|---|
| 1 (done) | the header reader: every element of every maker, Siemens' own header, multi-frame files | 5,600 | |
| 2 (done) | the voxels of one file: uncompressed, run lengths (DICOM's and Philips'), lossless and lossy JPEG (the codecs FreeSurfer's build has), mosaics, colours, 1 and 12 bits; the NIfTI header of one file: position, directions, slices | 4,300 | 1 |
| 3 | series: finding files, grouping, ordering, stacking, uneven slices and gantry tilt, slice times, gradients; an uncompressed NIfTI image comes out | 4,500 | 2 |
| 4 | FreeSurfer's side (`crates-freesurfer/`): `DICOMRead3`, the scale factors, the series' information, `mri_convert`'s options, each of the 66 programs' DICOM input | 1,100 | 3 |
| 5 | the BIDS sidecar, `.bval` and `.bvec`, names by pattern, GE's and Siemens' protocol texts, guessed BIDS names | 3,100 | 3 |
| 6 | the other formats: gzip at every level with miniz's own bytes, pigz, NRRD, MGH, JNIfTI; cropping, 16-bit scaling, renaming, big endian, the settings file | 2,000 | 3 |
| 7 | `larmorx dcm2niix` and `lx.dcm2niix`: every argument, message and exit status; the pages, records, golden and random tests | 700 | 5, 6 |
| 8 | Philips PAR/REC and ECAT 7 files, which the program reads too | 1,400 | 7 |
| 9 | JPEG 2000 and JPEG-LS voxels, which dcm2niix's own releases read and FreeSurfer's build does not (from permissive code: OpenJPEG, two-clause BSD; CharLS, three-clause BSD) | | 7 |

`dcm2niibatch`, a second program that takes its jobs from a YAML file, is a program of its own, for later.

FreeSurfer's programs read DICOM after part 4, everyone after part 7.

## How it is checked

- **The oracles.** The program built from the same release with FreeSurfer's options (`scripts/build_dcm2niix_oracle.sh`, conda-forge GCC 14.3; `oracles/dcm2niix-1.0.20241211`, its `BUILD_INFO.txt`), and a harness from the same source that prints every field of the reader's structures, each image's NIfTI header and a hash of each slice; the same harness on FreeSurfer 8.2.0's own library (its copy of the source, its compiler GCC 8.4.0: the unit oracle's build). FreeSurfer's programs for part 4: their version line is `v1.0.20241211  GCC8.4.0 x86-64`, with neither JPEG 2000 nor JPEG-LS (FreeSurfer installs no `dcm2niix` or `dcm2fsm` program).
- **Uninitialised memory.** The harness is built twice, its unset memory filled with zeros and with a pattern: a field that differs between the two was never set by the program. A third build with the address sanitizer names the places.
- **The data.** 49 public validation sets of dcm2niix's authors (github.com/neurolabusc, BSD or CC0 licences: `validation/investigations/dcm2niix/dcm_qa.tsv`, each at a fixed commit with its SHA-256), 54,627 files of Siemens (VB to XA), GE, Philips, Canon, Toshiba, United Imaging, Bruker, Mediso and others; nibabel's samples; headers made from nothing and real ones with faults (`made_up.py`), and small images in every form the program decodes, with what their voxels are (`made_voxels.py`). Four of the authors' repositories name no licence and are not used.
- **The truth**, where larmorx corrects the program: `check_corrected.py`, on made files whose voxels are known and on two public sets that hold one image in many forms.
- **On every platform**: `crates/larmorx-dcm2niix/tests/header_golden.rs` and `image_golden.rs`, 480 files each that the tests make themselves, whose hashes are the program's own.

The tools and their commands: [`validation/investigations/dcm2niix/README.md`](../validation/investigations/dcm2niix/README.md).

## Every option of the program

Read from the program's source by `validation/investigations/dcm2niix/options.py`; "part N" is the plan's.

<!-- options: begin (options.py) -->
78 entries: 70 open, 3 file done, 3 not needed, 1 different on purpose, 1 another program.

**Arguments**

| | What it does | The port |
|---|---|---|
| `-1..-9` | gzip level (1 the fastest, 9 the smallest; 6 by default; 11 with zopfli's pigz) | open: part 6 |
| `-a` | adjacent files: every folder is a series of its own (y/n, default n) | open: part 3 |
| `-b` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | open: part 5 |
| `-ba` | sidecar without personal details (y/n, default y) | open: part 5 |
| `-bi` | the subject's label for BIDS names | open: part 5 |
| `-bv` | the session's label for BIDS names | open: part 5 |
| `-c` | a comment kept in the image (`aux_file`, 23 characters; empty: none) | open: part 3 |
| `-d` | how deep folders are searched (0 to 9, default 5) | open: part 3 |
| `-e` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | open: part 6 |
| `-f` | the output's name, with the codes below (default `%f_%p_%t_%s`) | open: part 5 |
| `-g` | the settings file: write (y), reset and write (o), ignore (i) (default n) | open: part 6 |
| `-h` | the help | open: part 7 |
| `-i` | leave out derived, localizer and 2D images (y/n, default n) | open: part 3 |
| `-j` | undocumented: compare GE's slice times with (0021,105e) | open: part 5 |
| `-l` | 16-bit whole numbers stretched to their range (y/n/o, default o: as they are) | open: part 6 |
| `-m` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | open: part 3 |
| `-n` | convert these series only, by their number (up to 16; negative: list them) | open: part 3 |
| `-o` | the output's folder | open: part 3 |
| `-p` | Philips' precise values rather than the displayed ones (y/n, default y) | open: part 3 |
| `-q` | search only: how many DICOM files (y), and which (l) | open: part 3 |
| `-r` | rename the files instead of converting them (y/n, default n) | open: part 6 |
| `-s` | convert this file only (y/n, default n) | open: part 3 |
| `-t` | withdrawn: a text file with personal details (y/n, default n) | open: part 5 |
| `-u` | ask GitHub for a newer release (not on Windows) | different on purpose: larmorx never asks the internet by itself; it says so in a line and ends with the original's status (part 7) |
| `-v` | what the program tells (n/y/h or 0/1/2); alone: the version | file done |
| `-w` | when the output exists: skip (0), overwrite (1), another name (2, the default) | open: part 3 |
| `-x` | crop a 3D image (y), or neither crop nor turn it (i) (default n) | open: part 6 |
| `-y` | undocumented: the rows' order (y: turned, the default; n: as in the file) | open: part 3 |
| `-z` | gzip: with pigz (y), piped to it (o), inside (i), none (n, the default), a file per volume (3) | open: part 6 |
| `--big-endian` | the voxels' byte order (y/n/o, default o: the machine's) | open: part 6 |
| `--diffCyclingModeGE` | undocumented: GE's gradient cycling (0 to 3) | open: part 5 |
| `--ignore_trigger_times` | (0018,1060) and (0020,9153) are not used | file done |
| `--progress` | progress lines for 3D Slicer (y/n/2, default n) | open: part 7 |
| `--terse` | names without the endings that keep them apart | open: part 5 |
| `--version` | the version, exit status 3 | open: part 7 |
| `--xml` | a description for 3D Slicer | open: part 7 |

**File-name codes (`-f`)**

| | What it does | The port |
|---|---|---|
| `%a` | coil | open: part 5 |
| `%b` | the file's own name | open: part 5 |
| `%c` | comment | open: part 5 |
| `%d` | series description | open: part 5 |
| `%e` | echo number | open: part 5 |
| `%f` | the input folder's name | open: part 5 |
| `%g` | accession number | open: part 5 |
| `%h` | undocumented: a guessed BIDS name with its folders | open: part 5 |
| `%i` | patient ID | open: part 5 |
| `%j` | series UID | open: part 5 |
| `%k` | study UID | open: part 5 |
| `%l` | undocumented: the procedure step's description | open: part 5 |
| `%m` | maker (two letters) | open: part 5 |
| `%n` | patient name | open: part 5 |
| `%o` | the image's UID | open: part 5 |
| `%p` | protocol | open: part 5 |
| `%q` | sequence number | open: part 5 |
| `%r` | instance number | open: part 5 |
| `%s` | series number | open: part 5 |
| `%t` | date and time | open: part 5 |
| `%u` | acquisition number | open: part 5 |
| `%v` | maker (its name), or a ReproIn name | open: part 5 |
| `%w` | undocumented: the patient's weight | open: part 5 |
| `%x` | study ID | open: part 5 |
| `%y` | undocumented: the raw data run's number | open: part 5 |
| `%z` | sequence name | open: part 5 |

**The settings file (`~/.dcm2nii.ini`; on Windows the registry)**

| | What it does | The port |
|---|---|---|
| `isGZ` | `-z` | open: part 6 |
| `isMaximize16BitRange` | `-l` | open: part 6 |
| `isBIDS` | `-b` | open: part 6 |
| `filename` | `-f` | open: part 6 |

**Environment variables**

| | What it does | The port |
|---|---|---|
| `HOME` | where the settings file lies | open: part 6 |
| `PATH` | where pigz is looked for | open: part 6 |
| `MGH_DCMUNPACK_IMAGELIST` | FreeSurfer's build only: where the list of a series' files goes | open: part 4 |
| `DCM2NIIXFSWRAPPER_DEBUG` | FreeSurfer's build only: what it finds of a diffusion series | open: part 4 |

**Build options (what the program is compiled with)**

| | What it does | The port |
|---|---|---|
| `USE_JNIFTI` | JNIfTI and BJNIfTI (on) | open: part 6 |
| `BUILD_DCM2NIIXFSLIB` | the library FreeSurfer uses | file done |
| `USE_JPEGLS` | JPEG-LS voxels, with CharLS (off, as in FreeSurfer 8.2.0) | open: part 9 |
| `USE_OPENJPEG` | JPEG 2000 voxels, with OpenJPEG (off, as in FreeSurfer 8.2.0) | open: part 9 |
| `USE_JASPER` | JPEG 2000 voxels, with JasPer (off) | not needed: another library for the files OpenJPEG's option reads; no function is missing without it |
| `USE_TURBOJPEG` | lossy JPEG voxels with libjpeg-turbo instead of the program's own decoder (off) | not needed: another library for the files the program's own decoder reads, which is ported; no function is missing without it |
| `BATCH_VERSION` | a second program, `dcm2niibatch`, that takes its jobs from a YAML file (off) | another program: later, on its own |
| `USE_STATIC_RUNTIME` | how the program is linked | not needed: larmorx is one file |

<!-- options: end -->

## What the newest release changes

v1.0.20261029 (its archive's SHA-256: `be5d1a54604672110ec090fdb3a47904f8e742bbf0dbe193ccff85d33af3c5b7`), five releases later. A list only: a later part brings it, once this version is whole.

- Its terms are now the two-clause BSD licence (2014 to 2025).
- The header reader differs in 1,881 lines, series and output in 6,303, the command line in 200.
- New: ReproIn names (`reproin.cpp`), multi-fragment compressed images put together (`dicom_fragments.cpp`), a faster lossless JPEG decoder, the CMRR sequences' measurement UUID.
- Four of the defects below were corrected there in the same way: DCM-04, DCM-05, DCM-11 and DCM-16. DCM-01, 02, 03, 06, 07, 08, 09, 10, 15, 23 and 24 are still there.
