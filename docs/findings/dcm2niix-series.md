# dcm2niix's series: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release (`console/nii_dicom_batch.cpp`, `nii_ortho.cpp`) and run as built by `scripts/build_dcm2niix_oracle.sh`. The port: `crates/larmorx-dcm2niix/src/series/`; the state and the checks' numbers: [`docs/dcm2niix.md`](../dcm2niix.md). One file's header and voxels: [`dcm2niix-headers.md`](dcm2niix-headers.md), [`dcm2niix-voxels.md`](dcm2niix-voxels.md).

**How the truth is known here.** Beside the program, every slice of a series tells its own place (0020,0032 and 0020,0037), pixel spacing and scale. `check_series.py` looks for each slice, with its values, at the voxel of the image where its place falls: no comparison with a program. Of 39,720 slices of made-up series whose files agree with one another larmorx has all in their place, the program 27,945; of 5,397 slices of the public sets 5,297 and 5,143 (the other 100: slices at uneven distances and GE's reversed volumes, "kept" below).

## The defects

"Images" counts those of the 449 images of the 49 public validation sets that a correction changes (names by series and image number, usual options; ten images of `dcm_qa_ct` that also hang on memory the program never set are left out); "newest" is v1.0.20261029's source.

| ID | What the program does | Where | Images | Newest | Rule |
|---|---|---|---:|---|---|
| DCM-42 | a file that already is in an image goes into a second one, when the second one's first file is like it (two values within a tolerance of a third, or a repetition time the first image changed) | 10,014 | 0 | same | A |
| DCM-43 | files of one slice at several times are sorted by place as if there were slices times volumes of them: past the list's end | 3,246 | 0 | same | memory |
| DCM-44 | the folder's files come as the disk lists them: see below | 9,395 | 6 (a) | same | A |
| DCM-45 | the slices of every series are sorted, and scaled, by the frames of the folder's last file, where that is a multi-frame file | 9,874, 10,073 | 0 | not looked at | A |
| DCM-46 | `-l y` on an image that has no value above 0: a division by 0 ends the program | 5,890, 5,923 | 0 | same | memory |
| DCM-47 | a tilted gantry's slices are set straight by a rule of signs: see below | 6,016 to 6,232 | 11 | same (b) | A |
| DCM-48 | the straightened or evened image of floats is rounded to whole numbers | 6,106, 6,306 | 0 | the first same, the second corrected | A |
| DCM-49 | the distance of evened slices goes into the matrix's third row instead of its third column | 6,275 | 1 | corrected | A |
| DCM-50 | the scales of one part of a multi-frame file (an echo, a phase) are applied to the file's first slices, whose part may be another | 9,017 | 0 | not looked at | A |
| DCM-51 | every file of a series is copied with the first one's size: past the end of a file with fewer volumes | 8,498 | 0 | same | B |
| DCM-52 | `-n` with `-w 1`: the images of the series that are **not** converted are deleted | 4,132, before 8,547 | (option) | same | A |
| DCM-53 | `-q` (search only) converts the folder's multi-frame files | 9,871, before 9,883 | (option) | same | A |
| DCM-54 | an image that cannot be written (a name of more than 255 characters, a full disk) is not told | 5,746 | (names) | not looked at | A |
| DCM-55 | the image of a tilted gantry: see below | 8,707 | 13 | same (b) | A |
| DCM-56 | regions drawn on a series of several volumes: the `_ROI` image is empty | 8,789 | 3 | same (b) | A |
| DCM-57 | a Philips series whose files have scales of their own is scaled twice: see below | 8,632 | 1 | same | A |
| DCM-58 | the tilt found from the slices' places goes to the first file only | 8,060 | 0 | same | A |
| DCM-59 | the slices of the volumes are mixed: see below | 8,445 | 0 | same | A |
| DCM-60 | a Siemens CT series is cut where a slice lies nearer than the one before it | 5,978 | 0 | same | A |
| DCM-61 | FreeSurfer's build: the endings of a multi-frame file's images add up (`_e1_e2`), and the first image's gradients pass to the others | 3,960, 8,868 | FreeSurfer's | same | A |
| DCM-62 | a study's date or time that reads as `nan` (a damaged file): the file is not even like itself, an image is made of an empty list, and the program crashes (11 of 12 made-up series so changed; the twelfth, an XA scanner's, is grouped by its study) | 9,204, 10,060 | 0 | same | memory |
| DCM-102 | a gantry's tilt is estimated from the first and the last file: with files in another order, or slices that run down the bed, it is another angle (152.5 degrees for -27.5) | 3,099 | 0 | same | A |
| DCM-130 | a diffusion series in which no file lies at the first one's place (a position with a number that is none) has no b-values; the program looks at the first of them all the same: memory, so the warning of a missing B=0 image and the gradient files change from run to run (8 of 40 runs of one damaged series, in FreeSurfer's copy) | 2,685 to 2,703 | 0 | not looked at | memory |

(a) With their files listed by name, backwards and shuffled, the program gives other bytes for 6 images, and 15 names go to another image (`disk_order.py`): duplicates of one number and time, of which the first is kept, and the letters that keep equal names apart. larmorx's answer is the one by name.

(b) The validation set `dcm_qa_ct` says the authors corrected these after that release (2026-11-18 and 2026-12-19): the same defects, found from the other side.

**Tilted gantries (DCM-47, 55, 58).** The bed moves aslant to the slices' plane, so its step is longer than the distance between two planes. The program writes that distance along the bed into the matrix (sform): only the first slice lies where its file says; in the two tilted series of a patient in `dcm_qa_ct` the last of 54 slices is 6.8 mm off, the last of 58 5.9 mm. It also finds the direction in which a slice must be moved from the sign of the angle, which fails for descending and feet-first series, and moves the origin of an image tilted the other way by a whole number of rows along the wrong axis. larmorx takes both from the positions: the third column is the step from slice to slice, and each slice moves by its share of that step along its columns. An angle a file does not tell counts for all files, not the first. A quaternion cannot hold a slant: the qform keeps the planes' directions, as the program's does, and is 42 mm off at that last slice; the sform is exact. A program that reads only the qform should be given the `_Tilt` image, where the two agree. A tilt along the rows cannot be set straight by moving rows: larmorx says so and writes the image as it is. An image that is told to be tilted but whose slices lie above one another (the file's tag alone says so), or whose tilt runs along its rows, is left as it is and noted too; the program shears the first and adds a row. A slice without an end (a thickness beyond a `float`) keeps the place its file tells.

**Mixed volumes (DCM-59).** DICOM's instance number may run by slice, or in no order. The program exchanges the axes for GE, Philips and unknown makers when the first two files share a place; for the others, and for any other order, it writes an image whose volumes hold slices of several moments or places, sometimes after a message ("Check sorted order"). larmorx looks at the finished order: where a volume's slices do not lie as the first volume's, or do not rise or fall, and every place has as many files as there are volumes, each file goes to its place, its volume by date, time and number. No public set needs it.

**Philips' scales (DCM-57).** Where the scales of a series' files differ, the voxels become floats with each file's *shown* scale applied; the header then gets the *precise* scale of the first file on top. In `dcm_qa_philips_asl` (series 301, eight volumes) the values come out 5.9 times too small. larmorx applies each file's precise scale (PMC3998685) to its voxels.

## Which key separates

Ten slices, of which the last five have another value of one key: how many images come of them (`keys_table.py`; the two programs agree in every cell).

| Key | SIEMENS: usual, `-m y`, `-m o` | GE: usual, `-m y`, `-m o` | Philips: usual, `-m y`, `-m o` |
|---|---|---|---|
| series number | 2, 2, 2 | 2, 2, 2 | 2, 2, 2 |
| series UID | 2, 2, 2 | 2, 2, 2 | 2, 2, 2 |
| study UID | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| study date | 1, 1, 1 | 2, 2, 2 | 2, 2, 2 |
| study time | 1, 1, 1 | 2, 2, 2 | 2, 2, 2 |
| acquisition number | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| acquisition time | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| acquisition date | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| modality | 2, 2, 2 | 2, 2, 2 | 2, 2, 2 |
| maker | 2, 2, 2 | 2, 2, 2 | 1, 1, 1 |
| derived | 2, 2, 2 | 2, 2, 2 | 2, 2, 2 |
| phase | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| real | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| imaginary | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| echo number | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| echo time | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| repetition time | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| inversion time | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| flip angle | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| coil | 1, 1, 2 | 1, 1, 2 | 1, 1, 2 |
| protocol | 2, 1, 2 | 2, 1, 2 | 2, 1, 2 |
| no protocol | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| series description | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| sequence name | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| trigger time | 1, 1, 1 | 1, 1, 1 | 2, 1, 2 |
| temporal position | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| slope | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| intercept | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| software | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| slice thickness | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| bits stored | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| sign | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| comment | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| patient position | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |
| exposure | 1, 1, 1 | 1, 1, 1 | 1, 1, 1 |

"Usual" is `-m 2`: CT files are stacked as with `-m y`. For Siemens' XA scanners the study's date and time do not separate, as they differ within a study there. The inversion time never does: the two inversions of an MP2RAGE with one series number would be stacked (Siemens gives each its own).

## Behaviours kept (rule C)

- Uneven slices: NIfTI has one distance. The image keeps the first two slices' (with the program's warning), the `_Eq` image has slices at the smallest distance, mixed from their neighbours. In a 4D image uneven slices are not even told.
- Multi-frame Philips files whose frames have scales of their own: decided since (DCM-63, [`dcm2niix-sidecar.md`](dcm2niix-sidecar.md)): the precise values with `-p y`, as for classic files.
- The slope of Philips' precise scale is a difference of two floats, 0.007 % off for a phase image: 0.0004 radians at most.
- GE's reversed volumes of its two-direction EPI (`kGE_EPI_PEPOLAR_*`) are turned without their matrix, as GE stores them unturned.
- A series whose count of slices (0020,1002; 0021,104f) contradicts its positions ends in an error for GE.
- Slice times: decided with the sidecar (DCM-77 and 78). So are the folders a file's own text can make (DCM-72).

## Speed and memory

Whole folders, from the files to uncompressed NIfTI on the disk, five rounds in turn, medians; load 50 to 60, a first estimate (`-f %s_%r`):

| Set | The program | larmorx, 1 thread | 4 threads | Memory, MB |
|---|---:|---:|---:|---|
| `dcm_qa_sag` (2,715 files) | 0.95 s | 0.56 s | 0.55 s | 49 / 39 |
| `dcm_qa_philips_asl` (4,144) | 1.22 s | 0.56 s | 0.46 s | 83 / 71 |
| `dcm_qa_ge` | 1.31 s | 0.60 s | 0.51 s | 83 / 70 |
| `dcm_qa_trt` | 1.85 s | 1.05 s | 0.87 s | 91 / 74 |
| `dcm_qa_xa30` | 0.29 s | 0.20 s | 0.23 s | 20 / 12 |
| `dcm_qa_stc` | 0.35 s | 0.26 s | 0.26 s | 66 / 60 |
| `dcm_qa_ct` | 1.16 s | 1.00 s | 1.04 s | 109 / 107 |

The program has one thread. Threads help larmorx little here: these sets are small, and writing the images, one after the other, takes most of the time. The first file of a series is read once (the program reads it twice), headers and voxels side by side, each file straight into its place.

## Numbers that fit no whole number (random testing, 2026-12-24)

C leaves open what a floating-point number becomes that is too large for an `int`; on x86 it is the least one, -2,147,483,648. The program meets that in damaged headers: a slice's thickness over a spacing of 0 (8,178), a place 1.5e19 mm away when slices are set at even distances (6,261: the count is negative and nothing is done), a tilt of 90 degrees (6,052: the header keeps 16 bits of the number of rows, which are the old ones). With `reproduce` larmorx has the same numbers; by default it says that such a tilted image cannot be kept (DCM-36), and the others are as in the program.

**DCM-45 reaches the values too.** The scales of the folder's last file, a multi-frame one, are applied to a series whose files have scales of their own (Philips): in a made-up folder a value of 28,797.6 stayed 21,329. larmorx used each file's own from the start; since 2026-12-24 it says so. By default larmorx reads a folder in the names' order, so the last file it reads may be another than the disk's: the notice looks at the one the original reads last (since 2026-12-27; a trial of random calls had found a series that differed without a word).

**DCM-77 without times at all.** Where every slice time is the same (0 to 0) the program calls them corrupted and writes none; larmorx then looks at the order Siemens' protocol tells, as for a mosaic without times, and gives those times, with a notice since 2026-12-24.
