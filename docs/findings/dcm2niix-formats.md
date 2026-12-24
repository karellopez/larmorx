# dcm2niix's other formats and its command: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release (`console/nii_dicom_batch.cpp`: `nii_saveNII`, `nii_saveForeign`, `nii_saveMGH`, `nii_saveNRRD`, `nii_savejnii`, `nii_savebnii`, `searchDirRenameDICOM`, `readIniFile`; `main_console.cpp`) and run as built by `scripts/build_dcm2niix_oracle.sh`. The port: `crates/larmorx-dcm2niix/src/series/files/`, `series/rename.rs`, `series/progress.rs` and `src/cli/`; the state and the checks' numbers: [`docs/dcm2niix.md`](../dcm2niix.md). The headers, voxels, series and sidecars: [`dcm2niix-headers.md`](dcm2niix-headers.md), [`dcm2niix-voxels.md`](dcm2niix-voxels.md), [`dcm2niix-series.md`](dcm2niix-series.md), [`dcm2niix-sidecar.md`](dcm2niix-sidecar.md).

**How the truth is known here.** A file in another format is right when a reader somebody else wrote gives the NIfTI image from it (`check_formats.py`): ITK and pynrrd for NRRD, nibabel for MGH (FreeSurfer's own `mri_info` once), the authors' `jdata` and `bjdata` for JNIfTI, `gzip -t` for every compressed file. Compared are the values with their scale, the place in the scanner, and for diffusion series each volume's direction in the scanner, which `.bvec` tells by FSL's rule and an NRRD file by its measurement frame.

## The defects

| ID | What the program does | Where | Rule |
|---|---|---|---|
| DCM-81 | `.mgz` files are damaged: the four values behind the voxels (repetition time, flip angle, echo and inversion time) are given to the compressor after it was told that the stream ends, so they are missing, and the check sum counts them: `gzip -t` and every reader that checks refuse the file | 4,418 | A |
| DCM-82 | the flip angle of an MGH file is written in degrees; FreeSurfer keeps radians | 4,482 | A |
| DCM-83 | the voxels of an MGH file lose their scale where it is no whole number or the scaled values do not fit (Philips' files, `-l y`): the format has no place for it | 5,574 | A |
| DCM-84 | a diffusion series in MGH or JNIfTI files has no gradients at all: the tables are not written beside another format, and these hold none; a single volume in an NRRD file neither, whose header tells gradients of several only | 2,993 | A |
| DCM-85 | MGH and JNIfTI files are not looked for when a name is chosen: the second image of a name replaces the first, whatever `-w` says | 3,460 | A |
| DCM-86 | an NRRD file of a colour image tells three thicknesses for four axes; ITK refuses it (`parsed 3 values, but dimension is 4`) | 4,638 | A |
| DCM-87 | NRRD: the measurement frame is the matrix with its rows divided by the voxel's sizes; its columns are meant. In an oblique image whose voxels are no cubes the gradients point elsewhere. And FSL's tables, whose first axis runs the other way in an image of right-handed axes (`-y n`), are taken over without that | 4,776 | A |
| DCM-88 | NRRD: a series that tells one b-value for every volume (an echo-planar series of Siemens' tells 0) is called a diffusion image, with the gradients that stand in memory from the file read last or the image written last | 4,768 | A |
| DCM-89 | JNIfTI, colour images: the voxels are NIfTI's triplets, the sizes beside them say planes (the format's own words for `rgb24`); a third of the numbers is counted, and the binary file, which gives that count as the length of the voxels, cannot be read past them | 5,261, 5,503 | A |
| DCM-90 | JNIfTI: the place of the voxels in the DICOM file is told as the NIfTI file's (`NIIByteOffset`), NIfTI's unused field `regular` under the name of another (`A75DataTypeName`: 114), a comment as the bytes it has, UTF-8 or not | 5,483, 5,493 | A |
| DCM-91 | images of 4 GB and more: left uncompressed (told), compressed in part only in JNIfTI files (not told), and with more than 2,147,483,647 voxels their bytes are not turned while the header's are (`--big-endian`) | 5,670, 4,872, 2,486 | A |
| DCM-92 | `-g o` (set the settings back and keep them) writes nothing: the file's own name is set back too | 10,422, 10,552 | A |
| DCM-93 | `-r y`: a file that is not copied, as one of that name is there or it cannot be read, is counted as converted | 9,518, 9,680 | A |
| DCM-94 | `-r y` stops at a link that leads nowhere, with status 9 and, without `-v`, no word | 9,630 | A |
| DCM-95 | an uncompressed `.bnii` file ends its voxels' description before the order of the axes (the text form and the compressed one tell it): the format's readers take the last axis for the fastest and mix the image | 5,309 | A |
| DCM-96 | a wrong value ends the run with status 0; an option the program does not know, or without its value, is told and passed over; `-n word` is series 0, which no series is; a folder that is not there may be taken for a file of the current folder (`stat` fails and its answer is read all the same: memory never set) | main_console.cpp 186, 582, 591; 221 | B |
| DCM-97 | without a folder the program shows an example of the names, and makes the folders of that name, with `%h` and `%v` a data set's files too, where it is run | 4,153 | A |
| DCM-98 | `--xml`, 3D Slicer's question, is answered with a first line without its quotes: no XML | main_console.cpp 240 | A |
| DCM-99 | MGH files have the wrong byte order where the program is built with GCC, the usual compiler on Linux: it asks for `__LITTLE_ENDIAN__`, a name Clang defines and GCC does not. The first number, the version, reads as 16,777,216, and FreeSurfer refuses the file. `reproduce` writes what the oracle, built with GCC, writes | 4,485, 4,538, 4,548 | A |
| DCM-100 | in a file's name every byte of a text is a letter of ISO 8859-1: `Schädel` in UTF-8 (`ISO_IR 192`, or from `-f` on every Linux and macOS terminal) becomes `SchA_del`, `脑部` becomes `e_e_`. larmorx writes one plain letter for each (`Schadel`; every marked letter of the Latin alphabet), and one `_` for each letter that has none (`__`); a letter cut in two at the end of its field goes. A text that is no UTF-8 is ISO 8859-1 as in the program | nii_dicom_batch.cpp 3,504 to 3,557 | A |
| DCM-101 | the table of ISO 8859-1 letters gives `O` for `Ù Ú Û Ü`, `o` for `ð` and `_` for `ß Þ þ`: `Übersicht` becomes `Obersicht`. larmorx: `U`, `d`, `ss`, `Th`, `th` | 3,526 to 3,548 | A |
| DCM-103 | a series' number filled up with zeros (`-f %5s`) goes through 32 bits: 2614947004 becomes -1680020292, where `%s` gives it whole. DICOM's own numbers stay below 2^31; damaged ones and those of other programs do not | 3,925 | A |

## What readers find

`check_formats.py` on the 49 public validation sets, the options `-b n -f %s_%r`: how many images of the other format are the NIfTI image, for a reader somebody else wrote.

| Files | larmorx: 488 images | dcm2niix: 449 images | what is wrong with the rest of dcm2niix's |
|---|---:|---:|---|
| `.mgh` | 468 | 0 | refused (the byte order); 81 replaced by another of their name; 19 in colour |
| `.mgz` | 468 | 0 | refused (`gzip -t`: crc error); 82 replaced; 19 in colour |
| `.jnii`, base 64 | 488 | 235 | 81 replaced, 47 more hold another image of their name; 52 without their gradients; 19 colour images refused; 15 hang on memory never set |
| `.jnii`, compressed | 488 | 225 | the same |
| `.bnii` | 488 | 6 | the axes mixed in nearly all |
| `.bnii`, compressed | 488 | 225 | as `.jnii` |
| `.nrrd` | 488 | 351 | 71 called diffusion images; 13 colour images refused; 10 with gradients that point elsewhere; 3 single volumes without theirs |
| `.nhdr` with `.raw.gz` | 488 | 341 | the same |

The 20 of larmorx's that are missing in MGH are in colour; the program refuses them too. With `-y n` (the rows as in the files, the image's axes right-handed) larmorx's are the same 488 again. "Values": images that hang on memory the program never set, another in each run. FreeSurfer's `mri_info` reads a `.mgz` of larmorx with its sizes, `TR: 7750.00 msec`, `TE: 52.00 msec` and `flip angle: 90.00 degrees`, and finds no MGH file in the program's.

**`-z y` never calls pigz.** The program looks for `pigz` when it sets its options, finds it, and clears its name some lines below (`setDefaultOpts`, 10,407 and 10,421): in this release `-z y`, `-z o` and `-z i` are the same internal compressor, miniz, with the same bytes. Nothing of pigz is missing here.

**`.mgz` without its last values.** A FreeSurfer program that does read such a file (after the byte order) would find no repetition time and no flip angle; with DCM-82 it would find 90 radians.

## Behaviours kept (rule C)

- MGH holds neither colours nor 64-bit floats: the program says so (`MGH format does not support NIfTI datatype 128`) and ends that series with an error; so does larmorx.
- NRRD and MGH images of 2 GB and more are left uncompressed, "many GZip tools have 2 Gb limit": told, and meant so.
- NRRD: a scale that is no whole number is told as the range of the values (`oldmin`, `oldmax`), as the format has it; ITK does not apply it. A whole one is put into the voxels where they stay within their type.
- JNIfTI: `Orientation` says `l`, `a`, `s` for every image, by the format's own rule for NIfTI's `pixdim[0]`; the matrix is NIfTI's.
- Levels: 10 is 9 in a gzip file and a level of its own in JNIfTI, 11 is 6 in a gzip file and 10 in JNIfTI.
- `-r` copies the files and leaves the first ones where they are; it reads them without `-v` and the like.
- `-b o` followed by `-b y` stays "only", `-b n` after it writes nothing.

## Larmorx's own words

The first line names larmorx and the release it follows (`larmorx <its version>, a port of Chris Rorden's dcm2niiX version v1.0.20241211`); `-v` and `--version` answer as the program does (`v1.0.20241211`, status 3), as other programs read it. NRRD and JNIfTI files name larmorx beside dcm2niix where the program names itself. On Windows the settings file is a file in the user's folder as everywhere; the program keeps it in the registry there. `-u` asks nobody: it says so and ends with 3, the program's status when it got no answer.

## miniz on several threads

Compression takes nine tenths of the time with `-z y`. The compressor's parser looks back 32 KiB, and for every three bytes at the place where they stood last, which hangs on the data alone, not on what was found; so a part of the data can be parsed on a thread of its own as if it began afresh, and the part before goes on into it until both stand at the same place with nothing kept back: from there on both would find the same (`crates/larmorx-core/src/miniz/deflate/side_by_side.rs`). The blocks are cut one after the other and their codes made side by side. **The bytes are miniz's on any number of threads.** Level 1 keeps a table that hangs on the matches before, and stays on one thread.
