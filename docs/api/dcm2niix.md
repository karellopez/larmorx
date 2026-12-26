# dcm2niix (`larmorx dcm2niix`, `lx.dcm2niix`)

`larmorx dcm2niix` and `lx.dcm2niix` turn the scanner's files into NIfTI images with their BIDS sidecars and gradient tables: DICOM files, Philips' PAR/REC and ECAT 7 (emission images). They are a replica of **dcm2niix** (Chris Rorden and others), the program most pipelines begin with, in the version v1.0.20241211 that FreeSurfer 8.2.0 carries.

**On the command line the options are dcm2niix's own, spelled as there.** Put `larmorx` in front of a command you know:

```bash
larmorx dcm2niix -o nifti -f %p_%s -z y dicom
larmorx dcm2niix -h
larmorx --n-threads 4 dcm2niix -z y -o nifti dicom
```

The first makes compressed images named by protocol and series, each with its sidecar; the second lists every option; in the third larmorx's own options stand before the program.

**In Python the options are named by what they do**, and the images come as files or in memory:

```python
import larmorx as lx

done = lx.dcm2niix("dicom", "nifti", name="%p_%s", compress=True, n_threads=4)
for one in done:
    print(one.path, one.sidecar["RepetitionTime"], len(one.files))

bold = lx.dcm2niix("dicom")[0]          # nothing is written
print(bold.image.shape, bold.image.affine, bold.sidecar.get("SliceTiming"))
```

Its status is *experimental*. It is in `main` and comes with the next release: 0.1.0rc1 does not have it. The numbers: [its record](../validation/dcm2niix.md) and [the port's page](../dcm2niix.md).

## The port

It is a **replica** (`crates/larmorx-dcm2niix`: Apache-2.0 with dcm2niix's BSD-3-Clause and the notices of the pieces inside it, [PROVENANCE](../../crates/larmorx-dcm2niix/PROVENANCE.md)), in `pip install larmorx`: nothing else has to be installed, on Linux, macOS and Windows alike. With `--upstream-defects reproduce` it writes the program's files byte for byte and prints its lines ([how that was compared](../dcm2niix.md)). By default it differs where a defect of the program is corrected.

## The options

| Command | Python | What it does |
|---|---|---|
| the last argument | `dicom` | a folder, or one file of it; in Python also a list of files |
| `-o` | `output` | the folder for the images. Without it the command writes beside the DICOM files, and the function gives the images in memory |
| `-f` | `name` | the images' names: text with codes, `%p` protocol, `%s` series, `%t` time, `%d` description, ... (`-h` lists them); `/` makes folders |
| `-z y`, `n`; `-1` to `-9` | `compress=True`, `False`, 1 to 9 | compressed images or not (usual). `-z y`, `o` and `i` are the same: larmorx compresses by itself, on several threads, with the bytes of the program's own compressor |
| `-z 3` | `split_volumes=True` | a file for each volume |
| `-e y`, `o`, `j`, `b` | `format="nrrd"`, `"mgh"`, `"jnifti"`, `"bjnifti"` | NRRD, FreeSurfer's MGH, JNIfTI as text, JNIfTI in binary form instead of NIfTI |
| `--big-endian y` | `big_endian=True` | NIfTI files with the highest byte first |
| `-w 2`, `1`, `0` | `existing="letter"`, `"overwrite"`, `"skip"` | when a name is taken: add a letter (usual), overwrite, skip |
| `-b y`, `n`, `o` | `sidecar=True`, `False`, `"only"` | a BIDS sidecar beside each image (usual), none, the sidecars only |
| `-b i` | | nothing is written (a test of the reader) |
| `-ba n` | `anonymous=False` | the sidecar with the person's name, number, dates, size; without them unless you ask |
| `-bi`, `-bv` | `subject`, `session` | the labels for the names `%h` |
| `-c` | `comment` | a comment kept in the image; `""`: none |
| `-t y` | `person_text=True` | a text file with the person's details beside the image |
| `-d` | `depth` | how deep folders are searched (5) |
| `-a y` | `folder_is_series=True` | every folder is a series of its own |
| `-s y` | `single_file=True` | this file only, not its folder; on the command line a `.txt` file lists files |
| `-n` | `series` | only the series of this number (`DicomSeries.key`); `-n -1` lists them |
| `-i y` | `ignore_derived=True` | derived images, localizers and single slices are left out |
| `-m n`, `y`, `2` | `stack="never"`, `"always"`, `"series-number"` | which slices of a series become one image whatever their echo or phase |
| `-m o` | `stack_varying=False` | series whose numbers or coils differ stay apart |
| `-p n` | `philips_precise=False` | Philips' displayed values rather than the precise ones |
| `-l y`, `n` | `range16="stretched"`, `"signed"` | 16-bit values stretched over their range; unsigned ones that fit told as signed |
| `-x y` | `crop=True` | also a 3D image without the neck |
| `-x i` | `turn_3d=False` | 3D images neither cut nor turned |
| `-y n` | `turn_rows=False` | the rows in the files' order |
| `--terse` | `name_endings=False` | names without the endings that keep a series' images apart |
| `--ignore_trigger_times` | `ignore_trigger_times=True` | trigger times not used |
| `-j y`, `--diffCyclingModeGE` | `compare_ge_times`, `ge_gradient_cycling` | GE's slice times against the files' clock; how GE's diffusion gradients take turns |
| `-v y`, `h` | `verbose=1`, `2` | tell more (`Conversion.messages`) |
| `-q y`, `l` | `lx.dicom.find_files(folder)` | only count the DICOM files, or name them |
| `-r y` | `lx.dicom.rename_files(folder, output)` | copy the files under names of their own instead of converting them |
| `-g y`, `o`, `i` | | keep these settings as your own (`~/.dcm2nii.ini`), set them back and keep that, or leave them out this time. The function never reads them |
| `--progress y`, `--version`, `--xml` | | progress lines; the version (status 3); a description for 3D Slicer |
| `larmorx --n-threads N` | `n_threads` | threads that read and compress; the result is the same for any number |
| `larmorx --upstream-defects reproduce` | `upstream_defects="reproduce"` | the program's own results, bit for bit |
| `larmorx --personal-details remove` | | nothing of the person in names and files: [below](#personal-details) |

**Exit status:** 0 done; 1 an error, or an option that is wrong; 2 no DICOM images found; 3 the version was asked for; 5 no such folder; 6 and 7 the output's folder is missing or cannot be written; 8 some series converted and some not; 9 `-r` could not go on; 10 volumes are incomplete.

## Personal details

A sidecar does not name the person (`-ba y`, dcm2niix's own default): no name, number, birth date, sex, size, weight or age, no accession number, no UIDs, no day of the examination. It does name the institution, the scanner and its serial number, and the names of the images hold the date and time of the examination (`%t`).

```bash
larmorx --personal-details remove dcm2niix -o nifti dicom
```

This writes `nifti/dicom_T1w_3.nii`, without a date. **What `remove` (or `LARMORX_PERSONAL_DETAILS=remove`) takes out is one list for all of larmorx's programs**, that of the ANTs programs: DICOM's groups of the patient, the request and the visit; every name of a person, every date and time; every text and identifier of a clinical trial, a procedure, an order or a report; institution, department, station, operators, serial numbers, numbers and UIDs of study, series and image; comments and descriptions, as DICOM's basic confidentiality profile (PS 3.15) lists them. It holds everywhere:

- **the sidecar**: also without `InstitutionName`, `InstitutionAddress`, `InstitutionalDepartmentName`, `StationName`, `DeviceSerialNumber`, `AcquisitionTime`, `ProtocolName`, `StudyDescription`, `SeriesDescription`, `ProcedureStepDescription`, `ImageComments`;
- **the image's header**: without the time in its description and the comment of the DICOM files (your own, `-c`, stays);
- **what is printed**: with `-v 1` and `-v 2` too, `removed` stands for the value of every element of the list and of every private element, whose maker alone knows what is in it;
- **the names**: the images are called `%f_%p_%s`, and a call that asks for more of the person ends with status 1 and a sentence that says what it was: `%n`, `%i`, `%g`, `%x`, `%w`, `%v`, `%j`, `%k`, `%o`, `%c` and `%t` in `-f` or in your settings file, `-ba n`, `-t y` and `-r y` (copies of the DICOM files). `%p`, `%d` and `%l`, the words the scanner's staff gave the protocol, the series and the step, may be in a name, because an image has to be called something.

`keep`, the default, changes nothing. In Python: `name="%f_%p_%s"`, and leave `anonymous` and `person_text` as they are; for the whole list use the command.

**FreeSurfer's exact replicas take it too** (`larmorx --personal-details remove freesurfer mri_convert ...`): where they read a DICOM file they print its person's name, the examination's day and more, and a log keeps them. By the same list `removed` stands there then, also in the file of `--dcm2niix-info-dump`, and `--dcm2niix-opts` cannot ask for more.

**This is no full anonymisation**: a face stays in the voxels; a name typed into a free text stays where that text does (a protocol's or a series' name in the images' names, a scanner's own protocol in the sidecar's `WipMemBlock` or `PulseSequenceDetails`), and so do the names that files and folders have already (`%f`, `%b`).

## What the function gives

`lx.dcm2niix(...)` returns a `Conversion`: a sequence of `DicomSeries`, one for each image, with `messages` (everything the program prints), `status` (its exit status) and `files` (the DICOM files found).

| `DicomSeries` | What it is |
|---|---|
| `name` | the image's name, with its folders, without extension |
| `image` | the image in memory (`lx.Image`), the same as `lx.load` reads from its file; a colour image is `uint8` with the colours along the last axis, without a header |
| `path` | the image's file, where an output folder was given; `load()` gives the image either way (NIfTI files) |
| `others` | images made from this one, by the ending of their name: `_Eq` even slices, `_Tilt` a tilted gantry set straight, `_Crop` without the neck, `_ADC` the volumes a scanner computed, `_ROI1` a drawn region |
| `sidecar`, `sidecar_text` | the BIDS sidecar as a dict, and its text |
| `gradients` | for a diffusion series: `bvals`, and `bvecs` with a row for each volume, in the image's axes as FSL's files have them |
| `files` | its DICOM files in the order of the image |
| `number`, `uid`, `key` | the series' number and UID, and what `series=` takes |

Where nothing can be converted the function raises `lx.dicom.DicomError` with the program's `status` and `messages`; where only some series fail, a `DicomWarning` says so. A corrected defect is an `lx.UpstreamDefectWarning`, as everywhere in larmorx.

## What differs from dcm2niix

By default larmorx corrects what the program gets wrong and says so in a line (`larmorx: upstream defect DCM-..`); `larmorx --upstream-defects reproduce dcm2niix ...` leaves everything as the program has it. The defects are in [the register](../findings/upstream-defects.md), DCM-01 and on; those most likely to matter:

- **MGH files** (`-e o`) can be read by FreeSurfer, compressed ones too; the repetition time and the flip angle are right (DCM-81, 82, 83, 99).
- **Diffusion series** keep their gradients in every format, and point the right way in NRRD (DCM-84, 87).
- **The slices of a tilted gantry**, uneven slices and series given in another order lie where the files say (DCM-42 to 62).
- **Sidecars** are JSON whatever a text holds, with slice times to the microsecond and the right repetition time for 3D EPI (DCM-64 to 80).
- **Philips PAR/REC and ECAT files**: places, times, names, see above.
- **Names of files** have one plain letter for each marked one, whichever way the scanner writes them: `Schädel` gives `Schadel`, `Übersicht` `Ubersicht`, `Fuß` `Fuss`; a letter of another alphabet is a `_`, one for each. The program gives `SchA_del`, `A_bersicht` or `Obersicht`, and `Fu_` (DCM-100, 101).
- **A wrong option ends the run** with status 1 and a message; the program goes on, or ends with 0 (DCM-96).

Different on purpose: `-u` does not ask the internet for a newer release; the settings are a file on Windows too; the first line and the sidecar name larmorx beside dcm2niix.

As in the program, a computed-tomography series of a tilted gantry is not the same to the last unit in every format: 1 voxel in 77,000 differs by one between NIfTI and NRRD or MGH, where the values' offset goes in before the slices are set straight, not after.

## Files it reads

- **DICOM**, with or without the preamble, in every transfer syntax dcm2niix's own releases decode: uncompressed (implicit, explicit, big endian), run lengths (DICOM's and Philips' own), lossy and lossless JPEG, JPEG-LS, JPEG 2000. Not: the whole file deflated, high-throughput JPEG 2000, video: the message names a program that unpacks them.
- **Philips PAR/REC**, versions 3 to 4.2: name the folder, the `.PAR` or the `.REC` file. Every slice lies where its own line says, scans of part of a stack, surveys of several directions and release 11's coronal scans too; volumes have their repetition time; a series of several echoes, or of magnitude and phase, is an image of each (DCM-104 to 116: the program goes wrong there).
- **ECAT 7** (`.v`, or any such file in a folder): the frames in the order of their numbers, each with its own scale, duration and beginning in the sidecar; the file's place in the scanner is not known, so the image is centred, as SPM begins (DCM-117 to 123). Files larger than 2 GiB are read whole; dcm2niix refuses them (DCM-129).

A volume with a scale of its own (Philips) is an image of its own, as in the program: `a`, `b`, ... behind the name.

## Rust

`larmorx_dcm2niix::series::convert(folder, options, output)`: any number of folders side by side, into files (`Folder`), into memory (`Memory`) or into an `Output` of your own; `read_header` and `read_image` for one file; `cli::run` for the command.
