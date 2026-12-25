# DICOM: the port of dcm2niix

Many people begin with the scanner's files. larmorx reads them with a port of **dcm2niix** (Chris Rorden and others, BSD-3-Clause), the program nearly every pipeline uses, in the version FreeSurfer 8.2.0 carries, v1.0.20241211. It serves two callers:

- **everyone**: `larmorx dcm2niix <the program's own arguments>` and `lx.dcm2niix(...)`, the whole program: NIfTI, sidecars, gradient tables, names by pattern, every format it writes;
- **FreeSurfer's programs**, which read every DICOM file through their own copy of it (66 programs wait for it: `docs/freesurfer/queue.md`, 3.7-17).

This page is the port's design and plan, and where it stands; for those who use it: [`docs/api/dcm2niix.md`](api/dcm2niix.md). Terms and origins: [`crates/larmorx-dcm2niix/PROVENANCE.md`](../crates/larmorx-dcm2niix/PROVENANCE.md).

## Where it stands (2026-12-25)

All nine parts are done: `larmorx dcm2niix` takes the program's own arguments, reads every kind of file it reads (DICOM in every form its releases decode, Philips' PAR/REC, ECAT 7) and does what it does, in every format it writes. `larmorx_dcm2niix::series::convert` finds the files, groups them, puts them in order, stacks their voxels, turns the image and hands it on, as a NIfTI, NRRD, MGH or JNIfTI file, compressed or not, with its gradient tables and its sidecar, or in memory; with FreeSurfer's switch it gives what FreeSurfer's programs get. `read_header`, `read_image` and `read_image_into` do the same for one file. `lx.dcm2niix` gives it all in Python, as files or in memory ([`docs/api/dcm2niix.md`](api/dcm2niix.md)). What is complete, row by row: [`docs/completeness/dcm2niix.md`](completeness/dcm2niix.md).

**Whole folders against the program**, the defects reproduced: the names of the files made, every byte of them (images, `.bval`, `.bvec`, `.mvec`), every line printed and the exit status (`compare_series.py`).

| Folders | As | Runs | Files made | Different |
|---|---|---:|---:|---:|
| the 49 public validation sets, whole | the release, ten sets of options (`-a -c -d -f -i -j -l -m -n -p -q -v -x -y -z 3`, `--terse`) | 490 | 6,865 | 0 |
| 2,400 folders of made-up series, and each 1,200 of them as one folder | the release, six sets of options | 14,412 | 71,032 | 0 |
| the 49 public validation sets, with their **sidecars** | the release, eight sets of options (`-b y -b o -b i -ba -bi -bv -t`, names by `%h` and `%v`) | 392 | 7,817 | 0 |
| the 49 public validation sets, **compressed** | the release, `-z i` at levels 1, 6 and 9 | 147 | 2,188 | 0 |
| the 49 public validation sets, in the **other formats** | the release, fifteen sets of options (`-e y -e o -e j -e b`, compressed and not; `--big-endian y`; `-r y`; `--progress`) | 735 | 77,770 | 0 |
| seven of those sets **keep their files compressed** (`.dcm.gz`, an archive), 17,620 files that dcm2niix does not read as they are: unpacked | the release, four sets of options | 28 | 1,597 | 0 |
| 3,000 folders of made-up series, two thirds of them telling much more, in the other formats | the release, eight sets of options | 24,000 | 102,639 | 0 |
| 3,000 folders of made-up series that **tell much more** (`--told`: every element the reader knows, Siemens' protocol with every key, texts with accents, quotes and control characters) | the release, five sets of options with sidecars | 15,000 | 53,228 | 0 |
| 2,700 folders of made **PAR/REC and ECAT 7** files, 1,000 of them damaged | the release, sixteen sets of options | 11,100 | 21,039 | 0 |
| nibabel's 32 PAR files of Philips scanners | the release, three sets of options | 96 | 244 | 0 |
| 900 made series in **JPEG 2000 and JPEG-LS** | the release | 900 | 1,482 | 0 |
| the public sets, up to three files of each folder | FreeSurfer's side, the release, three sets of the wrapper's options | 147 | 2,884 images | 0 |
| ... the same files | FreeSurfer 8.2.0's own library | 49 | 854 images | 0 |
| made-up series, one file each | FreeSurfer's side: the release (two sets of options) and FreeSurfer 8.2.0's own library | 3,600 | 3,745 images | 0 |

**The command, call by call** (`compare_command.py`): 27,000 calls with random arguments, right and wrong ones in every order, with and without a settings file: the exit status, every line on both streams and every file left are the program's in 25,948; in 301 the program crashes, in 751 its answer hangs on memory it never set (told by a second run), and none differs.

The rows of before 2026-12-24, 10:00 were run again with the last code: 441 runs of the first, 294 of the third, FreeSurfer's side of the public sets (147): none differs.

All 49 public sets were run once more on 2026-12-25, with the program that has both decoders (`scripts/build_dcm2niix_codecs_oracle.sh`): 686 runs in fourteen sets of options, 10,195 files, and 14 runs of the unpacked sets, 456 files: none differs.

In 9 of the public runs the program crashes (one set in compressed multi-frame files, DCM-26); where something in its answer hangs on memory it never set (16 public runs, 140 made ones), told by a second run with other memory, only that is left out. The folders are read with the disk's own order, as the program does.

**The command as it is installed, and `lx.dcm2niix`**: the parity suite `dcm2niix` ([its record](validation/dcm2niix.md)) runs `python -m larmorx dcm2niix` beside the program on every public set, made-up folders and random calls, in both modes, and compares the function's images in memory with the command's files. On the public sets the function gave the 2,872 images of the command, voxel by voxel, with their headers as `lx.load` and nibabel read them, their gradients and sidecars, and 676 more on the unpacked ones. Since 2026-12-25 it also runs nibabel's PAR files and made PAR/REC, ECAT 7, JPEG 2000 and JPEG-LS files, where the default is held to the files themselves too: 139 of 139 cases.

**Random testing** (`difftest`, tool `dcm2niix`: a folder of made-up series and a random call, or a conversion with random options in both modes): half an hour with the seed `20261224` gave 14,860 cases, a quarter of them damaged; 14,857 agree. What it and the trials before it found is mended and kept as permanent cases (`validation/difftest/cases/dcm2niix/`, 19): numbers that fit no whole number (a slice's thickness over a spacing of 0, a slice 1.5e19 mm away, a tilt of 90 degrees, frames' times), which the program's processor turns into a negative one ([`dcm2niix-series.md`](findings/dcm2niix-series.md)); an image of -248 rows; and corrections that were right but not told (DCM-03, 04, 16, 45, 77, 78, 102), which are now. Half an hour more on 2026-12-25 (seed `20261225`), with the other kinds of files among them: 19,227 cases, no fault of larmorx. And half an hour with the seed `20261226`: 24,245 cases, 7 differences, one of them the program's own memory. Behind the first stood a defect that matters, ECAT files larger than 2 GiB (DCM-129); the others were a damaged line of a PAR file's top (DCM-113), a PAR file given by its name with `.dcm` in `-f`, b-values of 1e23 and times left by the series before (DCM-69). With all of them mended, 10,075 cases more (`20261227`): none differs.

**Damaged files** (`made_series.py --damaged`: some bytes of half of the files changed): 1,900 folders (seeds 31 and 32), every image and line the program's; a debug build of larmorx, which stops at any overflow, went through 13,000 more folders in two or three ways (71001 to 71005, 72001 to 72006, and 301 and 302 with `--told`): two faults, both mended, none since; 3,900 damaged folders more on 2026-12-25 (2,500 of PAR/REC and ECAT 7 files, 600 of JPEG 2000 and JPEG-LS) in both modes: none. And a fault that is left would end its own series only: it becomes an error that names the file and asks for a report, and the other series are converted.

**One file at a time** (`compare_headers.py`): every field of the program's structures (floating point by its bits), every message, the 348 bytes of the NIfTI header, and every slice's voxels as loaded, with the scales applied, and with slices and rows turned as a series is.

| Files | As | Read | The same | Different | The program crashed |
|---|---|---:|---:|---:|---:|
| the public validation sets, whole | the release | 36,989 | 36,986 | 0 | 3 |
| ... those kept compressed, unpacked | the release | 17,614 | 17,614 | 0 | 0 |
| ... up to 12 files of each folder | every element listed (`-v 2`) | 2,720 | 2,717 | 0 | 3 |
| ... the same files | FreeSurfer 8.2.0's own library | 2,720 | 2,717 | 0 | 3 |
| nibabel's samples | every element listed | 9 | 9 | 0 | 0 |
| small images made in every form of voxels | the release; FreeSurfer's own library | 6,000 | 5,456 | 0 | 544 |
| ... damaged | the release | 6,000 | 5,407 | 0 | 593 |
| headers made from nothing | every element listed | 12,000 | 11,780 | 0 | 220 |
| real headers with faults | `-v 1` | 6,000 | 5,634 | 0 | 366 |

The last two rows are part 1's, headers only. A value the program never sets (memory left as it was) is counted apart where larmorx's is another; every image it touches has a defect noted. Where the program crashes, larmorx reads on or says what is wrong; the address sanitizer and the sources name the causes (DCM-13, 17, 19, 22, 26, 31).

**By default, with the defects corrected**, checked against what the files themselves say:

- **PAR/REC and ECAT 7** (`check_foreign.py`; [`dcm2niix-foreign.md`](findings/dcm2niix-foreign.md)): every slice of nibabel's 32 PAR files (1,841) and of 1,500 made ones (50,274) lies where its own line puts it, with its value, and every volume tells the time to the next; the program puts 1,474 of the 1,841 and 32,347 of the 50,274 there, and gives no series of volumes its repetition time. Every frame, name and time of 500 made ECAT files (9,971 frames) is nibabel's; the program has something wrong in 479 of them.
- **JPEG 2000 and JPEG-LS** (`made_codecs.py --check`): of 900 made series whose voxels are known 896 come out as they were made (the other four are streams CharLS writes and no reader takes); the program: 597.
- **The sidecars tell what the files tell** (`check_sidecars.py`; [`dcm2niix-sidecar.md`](findings/dcm2niix-sidecar.md)). Against the 373 sidecars the authors of dcm2niix keep with their sets, the keys fMRIPrep reads: `RepetitionTime` 320 of 320 (the program ported: 310; ten 3D EPI series), `PhaseEncodingDirection` 240 of 240 (224), `TotalReadoutTime` 218 of 218 (218), `EffectiveEchoSpacing` 212 of 212, `MultibandAccelerationFactor` 76 of 76 (66), `ParallelReductionFactorInPlane` 173 of 173, `EchoTime` 316 of 316, `SliceTiming` 223 of 227: the other four are impossible times that larmorx leaves out. Every sidecar is JSON, also of made-up series whose texts no program should trip over: 1,981 of 1,981 (the program: 1,088 of 1,725). The anonymous form holds nothing of the person (`check_anonymous.py`).
- **The other formats hold the same images** for readers that others wrote (`check_formats.py`: ITK, pynrrd, nibabel, the JNIfTI authors' own; [`dcm2niix-formats.md`](findings/dcm2niix-formats.md)): each of the 488 images of the public sets, plain and compressed, with every value, its place and its gradients (MGH refuses the 20 in colour, as the program does), also with the rows left as they are. Of the 449 images the program makes, the same readers find in its own files: none in MGH, 6 in uncompressed and 225 in compressed binary JNIfTI, 235 and 225 in text JNIfTI, 351 and 341 in NRRD.
- **Every slice lies where its file puts it.** `check_series.py` looks for each slice, with its scaled values, at the voxel its position falls on. In 3,000 made-up folders whose files agree with one another, in every order: 39,720 of 39,720 slices (the program: 27,945), and in the images of tilted gantries that are set straight 64,596 of 64,596 voxels. In the public sets 5,297 of 5,397 sampled slices (the program: 5,143); the other 100 are 20 slices at uneven distances, which NIfTI cannot say, and 80 of GE's reversed volumes, turned as the program turns them.
- Of the 449 images of the public sets 33 change: 28 in one computed-tomography set, of tilted gantries or with drawn regions (10 more there hang on memory the program never set, eight of them tilted), one Philips series whose files have scales of their own, and 4 in colour ([`dcm2niix-series.md`](findings/dcm2niix-series.md)).
- 1,388 of the 36,989 headers change: the in-plane acceleration of 630 Siemens files (DCM-24), GE table positions that were never told in 422 (DCM-11), a flag of 328 phase images (DCM-09), and 8 files for the rest ([`dcm2niix-headers.md`](findings/dcm2niix-headers.md)).
- The images of 10 files change: 6 compressed multi-frame files, of which the program decodes a part or crashes, and 4 whose colours are luminance and chrominance ([`dcm2niix-voxels.md`](findings/dcm2niix-voxels.md)). **They are right**: the public sets hold the same images in other forms, and each compressed form gives its uncompressed one, each colour form the picture it was made from; and of 4,545 made files whose voxels are known, every one comes out as it was made (22 multi-frame ones in the disk's order, where the program's reader finds no other).

**Personal details** (`larmorx --personal-details remove dcm2niix`; [what goes and what stays](api/dcm2niix.md#personal-details)): the list is the ANTs programs', `larmorx_io::itk_image::identifies_person`. `tests/person.rs` puts every element of it that DICOM's dictionary names, and two private ones into the files of 60 made folders, each with a value that is found again, and finds none of them in what is printed with `-v 0`, `1` and `2`, in the sidecars, headers and names, in any format, in both modes; without the option the same calls tell them all. No full anonymisation: a face stays in the image, and free texts where they stay.

## The design

**The original** is one program with global state: it lists a folder, reads every file's header into a structure of 10 kB, sorts and compares them, loads the voxels of each series file by file, and writes. FreeSurfer's copy leaves its results in global lists.

**Here**, five steps, each a function of its inputs, nothing global, so any number of folders can be converted side by side:

| Step | Takes | Gives | Data | Threads |
|---|---|---|---|---|
| 1 `search` (`series/folder.rs`) | a folder or a file, a depth | the DICOM files, by name (the original, and `reproduce`, take them as the disk lists them: DCM-44) | names only | one |
| 2 `read_header` | a file | everything the program keeps of it, its messages, the defects that mattered | the header only, read in pieces of 64 KiB to 1 MiB; the voxels are never touched | one per file; the results in the files' order |
| 3 `group`, `order` | all headers | the series one after the other, each a list of files in the image's order | the headers, once | one: a sort |
| 4 `image` (`read_image_into` for each file) | a series | the voxels in their final place, the NIfTI header, the gradients, the slices' times | each file once, straight into its place in the image; frames of a file in the disk's order, each to its own place; a frame passes through a buffer of its own only where it changes form (a mosaic's tiles, triplets of colours, scales); no second copy but where the image is turned | one per file |
| 5 `Output` | an image, its gradients, its sidecar, what the series told | a file or memory: `Folder` (NIfTI, NRRD, MGH, JNIfTI, compressed or not, gradient tables, sidecars), `Memory`, or the caller's own | the image once; compressed, base 64 and in the other byte order as a stream, straight into the file | an image's parts are compressed side by side, with the bytes of one thread (`larmorx_core::miniz::deflate`) |

- **One answer for any thread count.** Files are read side by side but their messages are kept with each file and printed in the files' order; every sum is over whole numbers or within one file.
- **Messages** are the program's own, with their stream, kept in order (`Messages`): the command line prints them, the Python wrapper gives them, FreeSurfer's programs print them.
- **Two builds in one.** FreeSurfer compiles the program with a switch (`USING_DCM2NIIXFSWRAPPER`) that changes some answers. The release holds that switch too; here it is an option at run time (`Prefs::freesurfer`). What FreeSurfer changed beyond it stays in `crates-freesurfer/`: the 57 lines read each file's comment, which a series hands on with its files.
- **Defects** are `DCM-01` and on, corrected by default, reproduced on request, as everywhere (D13).
- **The same limits on every platform**: 65,535 frames in a file, the Linux build's.

## The plan, in parts

Sizes in lines of the original, comments included.

| Part | What | Lines | Depends on |
|---|---|---:|---|
| 1 (done) | the header reader: every element of every maker, Siemens' own header, multi-frame files | 5,600 | |
| 2 (done) | the voxels of one file: uncompressed, run lengths (DICOM's and Philips'), lossless and lossy JPEG (the codecs FreeSurfer's build has), mosaics, colours, 1 and 12 bits; the NIfTI header of one file: position, directions, slices | 4,300 | 1 |
| 3 (done) | series: finding files, grouping, ordering, stacking, uneven slices and gantry tilt, slice times, gradients, regions, cropping, 16-bit scaling, names by pattern, guessed BIDS names; an uncompressed NIfTI image comes out | 6,900 | 2 |
| 4 (done for `mri_convert` and `mri_info`) | FreeSurfer's side (`crates-freesurfer/`): `DICOMRead3`, the scale factors, the series' information, `mri_convert`'s options, each of the 66 programs' DICOM input | 1,100 | 3 |
| 5 (done) | the BIDS sidecar with the rest of GE's and Siemens' protocol texts, the slice times' own defects, `%h` and `%v` names, `-t` | 1,600 | 3 |
| 6 (done) | the other formats: gzip at every level with miniz's own bytes (this release never calls pigz), NRRD, MGH, JNIfTI as text and binary; renaming, big endian, the settings file | 1,700 | 3 |
| 7 (done) | `larmorx dcm2niix`: every argument, message and exit status; then `lx.dcm2niix`, the record, the Python golden cases, random testing, the memory test and the site's page | 700 | 5, 6 |
| 8 (done) | Philips PAR/REC and ECAT 7 files, which the program reads too | 1,400 | 7 |
| 9 (done) | JPEG 2000 and JPEG-LS voxels, which dcm2niix's own releases read and FreeSurfer's build does not: larmorx-io's JPEG 2000 decoder (OpenJPEG, two-clause BSD), a port of CharLS's decoder (three-clause BSD) | 5,000 | 7 |

`dcm2niibatch`, a second program that takes its jobs from a YAML file, is a program of its own, for later.

## How it is checked

- **The oracles.** The program built from the same release with the two decoders its own releases have, JPEG 2000 and JPEG-LS (`scripts/build_dcm2niix_codecs_oracle.sh`; `oracles/dcm2niix-1.0.20241211-codecs`; until 2026-12-24 the program without them, as FreeSurfer builds it: `scripts/build_dcm2niix_oracle.sh`, `oracles/dcm2niix-1.0.20241211`, conda-forge GCC 14.3, each with its `BUILD_INFO.txt`), and a harness from the same source that prints every field of the reader's structures, each image's NIfTI header and a hash of each slice; the same harness on FreeSurfer 8.2.0's own library (its copy of the source, its compiler GCC 8.4.0: the unit oracle's build). For whole series the program itself, and `series_dump`, what FreeSurfer's wrapper gives for the series of a file, on the release built with FreeSurfer's switch and on FreeSurfer's own library. FreeSurfer's programs for part 4: their version line is `v1.0.20241211  GCC8.4.0 x86-64`, with neither JPEG 2000 nor JPEG-LS (FreeSurfer installs no `dcm2niix` or `dcm2fsm` program).
- **Uninitialised memory.** The harness is built twice, its unset memory filled with zeros and with a pattern: a field that differs between the two was never set by the program. A third build with the address sanitizer names the places.
- **The data.** 49 public validation sets of dcm2niix's authors (github.com/neurolabusc, BSD or CC0 licences: `validation/investigations/dcm2niix/dcm_qa.tsv`, each at a fixed commit with its SHA-256; seven keep their DICOM files compressed: `fetch_dcm_qa.py --unpack`), 54,627 files of Siemens (VB to XA), GE, Philips, Canon, Toshiba, United Imaging, Bruker, Mediso and others; nibabel's samples, DICOM, PAR and ECAT; PAR/REC and ECAT files made from nothing (`made_foreign.py`) and series in JPEG 2000 and JPEG-LS (`made_codecs.py`); headers made from nothing and real ones with faults (`made_up.py`), small images in every form the program decodes, with what their voxels are (`made_voxels.py`), and folders of small series of every maker, order and contradiction (`made_series.py`). Four of the authors' repositories name no licence and are not used.
- **The truth**, where larmorx corrects the program: `check_corrected.py`, on made files whose voxels are known and on two public sets that hold one image in many forms; `check_series.py`, every slice at the place its file gives it; `check_sidecars.py`, the authors' own sidecars; `tests/truth.rs`, slices and volumes measured at known times, Philips' values, a person whose name must not come out.
- **The other formats**: `check_formats.py`, readers that others wrote, on every public set, also with the rows left as they are (`-y n`).
- **The command**: `compare_command.py`, random calls beside the program's (`--command "larmorx dcm2niix"`: as it is installed); `crates/larmorx-dcm2niix/tests/command.rs` on every platform.
- **The compressor**: miniz itself, from the program's own source, on 6,600 made data sets at levels 1 to 10 (`compare_deflate.py`), 3,600 of them large and parsed on two to eight threads; and the public sets compressed on three threads beside the program.
- **On every platform**: `crates/larmorx-dcm2niix/tests/header_golden.rs` and `image_golden.rs`, 480 files each, and `series_golden.rs`, 240 folders under five sets of options, 120 of them with sidecars, and 40 of them in every other format, big endian and renamed, all made by the tests themselves, whose hashes are the program's own; `foreign.rs`, 80 PAR/REC and ECAT files, likewise; `codecs.rs`, 16 small codestreams of a picture the test computes itself; `truth.rs`.

The tools and their commands: [`validation/investigations/dcm2niix/README.md`](../validation/investigations/dcm2niix/README.md).

## Every option of the program

Read from the program's source by `validation/investigations/dcm2niix/options.py`; "part N" is the plan's.

<!-- options: begin (options.py) -->
78 entries: 72 done, 3 not needed, 1 different on purpose, 1 open, 1 another program.

**Arguments**

| | What it does | The port |
|---|---|---|
| `-1..-9` | gzip level (1 the fastest, 9 the smallest; 6 by default; 10 and 11 differ by format) | done |
| `-a` | adjacent files: every folder is a series of its own (y/n, default n) | done |
| `-b` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | done |
| `-ba` | sidecar without personal details (y/n, default y) | done |
| `-bi` | the subject's label for BIDS names | done |
| `-bv` | the session's label for BIDS names | done |
| `-c` | a comment kept in the image (`aux_file`, 23 characters; empty: none) | done |
| `-d` | how deep folders are searched (0 to 9, default 5) | done |
| `-e` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | done |
| `-f` | the output's name, with the codes below (default `%f_%p_%t_%s`) | done |
| `-g` | the settings file: write (y), reset and write (o), ignore (i) (default n) | done |
| `-h` | the help | done |
| `-i` | leave out derived, localizer and 2D images (y/n, default n) | done |
| `-j` | undocumented: compare GE's slice times with (0021,105e) | done |
| `-l` | 16-bit whole numbers stretched to their range (y/n/o, default o: as they are) | done |
| `-m` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | done |
| `-n` | convert these series only, by their number (up to 16; negative: list them) | done |
| `-o` | the output's folder | done |
| `-p` | Philips' precise values rather than the displayed ones (y/n, default y) | done |
| `-q` | search only: how many DICOM files (y), and which (l) | done |
| `-r` | rename the files instead of converting them (y/n, default n) | done |
| `-s` | convert this file only (y/n, default n) | done |
| `-t` | undocumented: a text file with personal details beside the image (y/n, default n) | done |
| `-u` | ask GitHub for a newer release (not on Windows) | different on purpose: larmorx never asks the internet by itself; it says so in a line and ends with the status of an answer that did not come (3) |
| `-v` | what the program tells (n/y/h or 0/1/2); alone: the version | done |
| `-w` | when the output exists: skip (0), overwrite (1), another name (2, the default) | done |
| `-x` | crop a 3D image (y), or neither crop nor turn it (i) (default n) | done |
| `-y` | undocumented: the rows' order (y: turned, the default; n: as in the file) | done |
| `-z` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | done |
| `--big-endian` | the voxels' byte order (y/n/o, default o: the machine's) | done |
| `--diffCyclingModeGE` | undocumented: GE's gradient cycling (0 to 3) | done |
| `--ignore_trigger_times` | (0018,1060) and (0020,9153) are not used | done |
| `--progress` | progress lines for 3D Slicer (y/n/2, default n) | done |
| `--terse` | names without the endings that keep them apart | done |
| `--version` | the version, exit status 3 | done |
| `--xml` | a description for 3D Slicer | done |

**File-name codes (`-f`)**

| | What it does | The port |
|---|---|---|
| `%a` | coil | done |
| `%b` | the file's own name | done |
| `%c` | comment | done |
| `%d` | series description | done |
| `%e` | echo number | done |
| `%f` | the input folder's name | done |
| `%g` | accession number | done |
| `%h` | undocumented: a guessed BIDS name with its folders | done |
| `%i` | patient ID | done |
| `%j` | series UID | done |
| `%k` | study UID | done |
| `%l` | undocumented: the procedure step's description | done |
| `%m` | maker (two letters) | done |
| `%n` | patient name | done |
| `%o` | the image's UID | done |
| `%p` | protocol | done |
| `%q` | sequence number | done |
| `%r` | instance number | done |
| `%s` | series number | done |
| `%t` | date and time | done |
| `%u` | acquisition number | done |
| `%v` | undocumented: folders named by the study (ReproIn's way), a guessed BIDS name, the maker's name | done |
| `%w` | undocumented: the patient's weight | done |
| `%x` | study ID | done |
| `%y` | undocumented: the raw data run's number | done |
| `%z` | sequence name | done |

**The settings file (`~/.dcm2nii.ini`; on Windows the registry)**

| | What it does | The port |
|---|---|---|
| `isGZ` | `-z` | done |
| `isMaximize16BitRange` | `-l` | done |
| `isBIDS` | `-b` | done |
| `filename` | `-f` | done |

**Environment variables**

| | What it does | The port |
|---|---|---|
| `HOME` | where the settings file lies | done |
| `PATH` | where pigz is looked for, to no effect: its name is forgotten before it is used | done |
| `MGH_DCMUNPACK_IMAGELIST` | FreeSurfer's build only: where the list of a series' files goes | open: FreeSurfer's mri_probedicom alone asks for it |
| `DCM2NIIXFSWRAPPER_DEBUG` | FreeSurfer's build only: `yes` tells how the first six gradients are turned | done |

**Build options (what the program is compiled with)**

| | What it does | The port |
|---|---|---|
| `USE_JNIFTI` | JNIfTI and BJNIfTI (on) | done |
| `BUILD_DCM2NIIXFSLIB` | the library FreeSurfer uses | done |
| `USE_JPEGLS` | JPEG-LS voxels, with CharLS (on in dcm2niix's own releases, off in FreeSurfer 8.2.0) | done |
| `USE_OPENJPEG` | JPEG 2000 voxels, with OpenJPEG (on in dcm2niix's own releases, off in FreeSurfer 8.2.0) | done |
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
- Four of the defects below were corrected there in the same way: DCM-04, DCM-05, DCM-11 and DCM-16. DCM-01, 02, 03, 06, 07, 08, 09, 10, 15, 23 and 24 are still there. Of the series' ones DCM-49 and a part of DCM-48 were corrected; the authors' validation set tells of corrections of DCM-47, 55 and 56 since. Of the sidecar's (DCM-63 to 80) seven were corrected, in whole or in part ([`dcm2niix-sidecar.md`](findings/dcm2niix-sidecar.md)); new keys there: `PulseSequenceType`, `NumberShots`, factors of 1, the lists of a multi-delay labelling (`tgse_pcasl_loft`), and `-ba o`, which keeps the date and time.
