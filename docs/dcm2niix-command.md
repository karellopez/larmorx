# dcm2niix (DICOM files to images)

`larmorx dcm2niix` turns the scanner's files into NIfTI images with their BIDS sidecars and gradient tables. It is a port of **dcm2niix** (Chris Rorden and others), the program most pipelines begin with, in the version v1.0.20241211 that FreeSurfer 8.2.0 carries.

**The options are dcm2niix's own, spelled as there.** Put `larmorx` in front of a command you know:

```bash
larmorx dcm2niix -o nifti -f %p_%s -z y dicom
larmorx dcm2niix -h
larmorx --n-threads 4 dcm2niix -z y -o nifti dicom
```

The first makes compressed images named by protocol and series, each with its sidecar; the second lists every option; in the third larmorx's own options stand before the program.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it. A Python function follows (`lx.dcm2niix(...)`).

## The port

It is **the program ported** (`crates/larmorx-dcm2niix`: Apache-2.0 with dcm2niix's BSD-3-Clause and the notices of the pieces inside it, [PROVENANCE](../crates/larmorx-dcm2niix/PROVENANCE.md)), in `pip install larmorx`: nothing else has to be installed, on Linux, macOS and Windows alike. With `--upstream-defects reproduce` it writes the program's files byte for byte and prints its lines ([how that was compared](dcm2niix.md)). By default it differs where a defect of the program is corrected.

## The options

| Option | What it does |
|---|---|
| `-1` to `-9` | how much `-z y` compresses (1 fast, 9 small, 6 usual) |
| `-a y` | every folder is a series of its own |
| `-b y`, `n`, `o`, `i` | a BIDS sidecar beside each image (y, usual), none, the sidecars only, nothing (a test) |
| `-ba n` | the sidecar with the person's name, number, dates, size; without them unless you ask |
| `-bi`, `-bv` | the subject's and the session's label for the names `%h` |
| `-c` | a comment kept in the image; `-c ""`: none |
| `-d` | how deep folders are searched (5) |
| `-e y`, `o`, `j`, `b` | NRRD, FreeSurfer's MGH, JNIfTI as text, JNIfTI in binary form instead of NIfTI |
| `-f` | the images' names: text with codes, `%p` protocol, `%s` series, `%t` time, `%d` description, ... (`-h` lists them); `/` makes folders |
| `-g y`, `o`, `i` | keep these settings as your own (`~/.dcm2nii.ini`), set them back and keep that, or leave them out this time |
| `-i y` | derived images, localizers and single slices are left out |
| `-l y`, `n` | 16-bit values stretched over their range; unsigned ones that fit told as signed |
| `-m y`, `n`, `2`, `o` | which slices of a series become one image whatever their echo or phase |
| `-n` | only the series of this number, up to 16 times; `-n -1` lists them |
| `-o` | the folder for the images (the files' own unless given) |
| `-p n` | Philips' displayed values rather than the precise ones |
| `-q y`, `l` | only count the DICOM files, or name them |
| `-r y` | copy the files under names of their own instead of converting them |
| `-s y` | this file only, not its folder; for a `.txt` file: the files it lists |
| `-t y` | a text file with the person's details beside the image |
| `-v y`, `h` | tell more |
| `-w 0`, `1`, `2` | when a name is taken: skip, overwrite, add a letter (usual) |
| `-x y`, `i` | the neck cut from a 3D image; 3D images neither cut nor turned |
| `-y n` | the rows in the files' order |
| `-z y`, `n`, `3` | compressed images, not compressed (usual), a file for each volume. `y`, `o` and `i` are the same: larmorx compresses by itself, on several threads, with the bytes of the program's own compressor |
| `--big-endian y` | NIfTI files with the highest byte first |
| `--ignore_trigger_times`, `--terse`, `--progress y`, `--version`, `--xml` | trigger times not used; names without the endings that keep them apart; progress lines; the version (status 3); a description for 3D Slicer |

**Exit status:** 0 done; 1 an error, or an option that is wrong; 2 no DICOM images found; 3 the version was asked for; 5 no such folder; 6 and 7 the output's folder is missing or cannot be written; 8 some series converted and some not; 9 `-r` could not go on; 10 volumes are incomplete.

## What differs from dcm2niix

By default larmorx corrects what the program gets wrong and says so in a line (`larmorx: upstream defect DCM-..`); `larmorx --upstream-defects reproduce dcm2niix ...` leaves everything as the program has it. The defects are in [the register](findings/upstream-defects.md), DCM-01 to DCM-99; those most likely to matter:

- **MGH files** (`-e o`) can be read by FreeSurfer, compressed ones too; the repetition time and the flip angle are right (DCM-81, 82, 83, 99).
- **Diffusion series** keep their gradients in every format, and point the right way in NRRD (DCM-84, 87).
- **The slices of a tilted gantry**, uneven slices and series given in another order lie where the files say (DCM-42 to 62).
- **Sidecars** are JSON whatever a text holds, with slice times to the microsecond and the right repetition time for 3D EPI (DCM-64 to 80).
- **A wrong option ends the run** with status 1 and a message; the program goes on, or ends with 0 (DCM-96).

Different on purpose: `-u` does not ask the internet for a newer release; the settings are a file on Windows too; the first line and the sidecar name larmorx beside dcm2niix.

**Not read yet:** JPEG 2000 and JPEG-LS voxels (this version of the program, as FreeSurfer builds it, does not either), Philips PAR/REC and ECAT 7 files.

## Rust

`larmorx_dcm2niix::series::convert(folder, options, output)`: any number of folders side by side, into files (`Folder`), into memory (`Memory`) or into an `Output` of your own; `read_header` and `read_image` for one file; `cli::run` for the command.
