# dcm2niix's header reader: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release and run as built by `scripts/build_dcm2niix_oracle.sh`. The port: `crates/larmorx-dcm2niix`; the checks and their numbers: [`docs/dcm2niix.md`](../dcm2niix.md). Line numbers are `console/nii_dicom.cpp`'s.

## The defects

"Files" counts the files of the 49 public validation sets (36,989 read) whose header a correction changes; "newest" is v1.0.20261029's source.

| ID | What the program does | Where | Files | Newest | Rule |
|---|---|---|---:|---|---|
| DCM-01 | `RF` spoiling (0018,9016) becomes "RF and gradient": the test asks for `RF` twice | 5,880 | 4 | same | A |
| DCM-02 | a signed 16-bit number of a big-endian file is its low byte, twice | 1,215 | 0 | same | A |
| DCM-03 | an empty element is not passed over: numbers are taken from the next element's bytes, and an empty number written as text is 0 (a rescale slope of 0) | 5,332 | 0 | same | A |
| DCM-04 | the percent sampling (0018,0093) is also the percent phase field of view, until (0018,0094) follows | 6,644 | 0 | corrected | A |
| DCM-05 | with several repetition times (2005,1030) the first one's bits are the volume's number, and the true one is never taken | 6,913 | 2 | corrected | A |
| DCM-06 | United Imaging's private group moved by an archive is not found: the creator's name is compared in capitals with a mixed one | 5,290 | 0 | same | A |
| DCM-07 | Siemens' group 0019 moved by an archive is not found: a second test for the same creator overwrites the first | 5,239, 5,247 | 0 | same | A |
| DCM-08 | the place of Siemens' series header is counted from the start of the piece in memory | 6,382, 7,278, 7,788 | 0 | same | A |
| DCM-09 | the image history's `CC:ComplexAdd` is never found: four characters are compared | 1,356 | 328 | same | D, then A |
| DCM-10 | the prepulse INV (2001,101c) is no inversion, every other one is | 7,153 | 1 | same | A |
| DCM-11 | GE's table shift (0019,107f) without a table position (0043,10b2) gives a position from unset memory | 7,490 | 422 | corrected | A |
| DCM-12 | a file name of 65 characters or more loses its end mark | 4,201 | 163 (a) | same | memory |
| DCM-13 | a value across the end of a piece of 1,000,000 bytes, or of the file, is read from other memory | 1,044 and others | 0 | same | memory |
| DCM-14 | more than 1,024 slice times are written past their table | 5,670, 6,612 | 0 | not looked at | memory |
| DCM-15 | `_MoCo` after a protocol name of more than 60 characters overwrites the sequence variant | 7,928 | 0 | same | A |
| DCM-16 | the deep-learning element (2005,1110) opens the state of the private per-frame sequence | 7,199 | 0 | corrected | A |
| DCM-17 | Siemens' ICE dimensions (0021,1106) of one item crash the program | 6,418 | 0 | not looked at | memory |
| DCM-18 | the frames of a file without dimension indices keep scales and times from unset memory | 8,147 | 12 (a) | not looked at | memory |
| DCM-19 | a Siemens image header that ends early, or a tag with fewer numbers than wanted, is read past its end | 1,531, 1,470 | 0 | not looked at | memory |
| DCM-20 | an image orientation told again in part is compared with unset memory, and the file is refused as a localizer | 7,556 | 0 | not looked at | A |
| DCM-21 | slice times left empty in the Siemens header are unset memory | 1,510 | 0 | not looked at | memory |
| DCM-22 | an item of the Siemens header without an end mark is read into the memory after it | 1,307, 1,329 | 3 (a) | not looked at | memory |
| DCM-23 | in a list of numbers, one after a blank and a separator (`0.5 \0.5`) is 0; of `1\\2` the second is 0 and the third is lost | 1,565 | 0 | same | A |
| DCM-24 | of an acceleration `p2s4` (0021,1009; 0051,1011) the in-plane factor is lost: a number followed by anything is refused | 6,364, 6,801 | 630 | same | A |
| DCM-41 | the missing number of a pixel spacing (0028,0030) of one number is unset memory | 6,340 | 0 | not looked at | memory |

(a) The defect is met; the header larmorx gives is the program's where that is defined.

**DCM-03, the reasoning.** The line before the choice by element says `if (lLength > 0) // issue695: skip empty tags`. Between it and the choice stands another `if`, added later for the de-identification codes, so the test guards only that one. larmorx passes empty elements over, as the comment says, except the four that ask for their own length (the transfer syntax and the voxels).

**DCM-09, measured.** Of the 36,989 files 328 have the step in their image history. In every one the image type already says that it is a phase image, so the correction changes one flag and no image; it never contradicts the image type. Corrected.

**DCM-18, seen in the program's own answers.** Series 9 of `dcm_qa_parametermap` has frames without dimension indices. With `-z n` the program makes one image of it, with `-z i` three (`_e1`, `_e1a`, `_e2_imaginary`): which one hangs on what the memory held. larmorx makes one, always.

**DCM-24, who meets it.** Siemens images accelerated in the plane and between slices, the usual multiband EPI: `p2s4`. 669 files of the sets have such a text; in 630 the program's header says no in-plane factor; in the other 39 another element tells it. To the sidecar it does nothing in the public sets (measured with part 5: none of 443 changes): Siemens' protocol text, in (0029,1020) or, for XA, (0021,1019), tells the factor again and is taken first. Files whose protocol an anonymiser took out lose it.

**DCM-23, who meets it.** DICOM pads each number of a list with blanks on either side (PS3.5, 6.2, "DS"). A blank before the separator is legal and rare: none of the 36,989 files has one that matters. A file with `-10.5 \-20 \30` as its position would be placed at (-10.5, 0, 0).

## Behaviours kept (rule C)

- A trigger delay is kept as a double in the header and as a float per volume: a delay that is not a float's own value makes the volumes seem to differ. To be measured once volumes are written (part 3).
- The program's limits differ by platform (65,535 frames on Linux, 131,070 elsewhere); larmorx has Linux's everywhere.

## Speed and memory

12,000 files (GE and Philips), one thread, both printing every field, three rounds in turn, load 37 to 41 (a first estimate): the program 10.4, 11.1, 11.2 s and 14.6 MB; larmorx 4.4, 4.5, 4.0 s and 2.8 MB. The program reads 1,000,000 bytes of every file, larmorx 64 KiB and more only where the header is longer.
