# dcm2niix: what is complete and what is not

Everything dcm2niix v1.0.20241211 does, with the decoders of its own releases (JPEG 2000, JPEG-LS), beside
what `larmorx dcm2niix` does of it. Made by `validation/investigations/completeness/dcm2niix.py` from the
program's source and runs of both on small made files. Not edited by hand.

*same*: with `--upstream-defects reproduce` the exit status, every line printed and every byte of every
file are the program's; *both fail*: likewise, and the program refuses the file. How larger sets compare:
`docs/dcm2niix.md`.

## The states

| State | Complete | Meaning |
|---|---|---|
| same | yes | both programs ran on the probe and wrote the same bytes |
| cases | yes | passing parity cases use it (their number is given) |
| both fail | yes | the original fails or crashes on the probe, and larmorx refuses it too |
| dead | yes | the original refuses this whatever is given (the detail names its line), larmorx too |
| memory | yes | the original's file holds memory it never wrote, so no two runs agree; larmorx writes the rest alike and zeros there, and by default the right file |
| empty | yes | the original writes a file that holds nothing and that it cannot read back; larmorx says so and writes none |
| differs | no | both ran on the probe and the results differ |
| refused | no | the original does it; larmorx answers that it does not support it yet |
| fails | no | the original does it; larmorx fails with another message |
| missing | no | larmorx has no such operation yet |
| unproved | no | both fail on the probe, and nothing the original accepts here has been tried |
| no case | no | larmorx accepts it, and no parity case uses it: nothing proves it |
| on purpose | yes | larmorx answers in a way of its own, on purpose (the detail says how) |

## The counts

| Program | Items | Complete | Open | same | cases | both fail | dead | memory | empty | differs | refused | fails | missing | unproved | no case | on purpose |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| dcm2niix | 422 | 422 | 0 | 394 | 0 | 26 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| **all** | 422 | 422 | 0 | 394 | 0 | 26 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |

**Not here, and why:** `dcm2niibatch`, a second program that takes its jobs from a YAML file; exit statuses
4 and 11, which the program names and never ends with; FreeSurfer's switch, whose caller is
`mri_convert` (`docs/completeness/freesurfer.md`).

## dcm2niix

### dcm2niix: options (95 of 95 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `-h` | the help | same | 4 runs, status 0, 8 |
| `-a y` | adjacent files: every folder is a series of its own (y/n, default n) | same | 4 runs, status 0, 8 |
| `-a n` | adjacent files: every folder is a series of its own (y/n, default n) | same | 4 runs, status 0, 8 |
| `-b y` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | same | 4 runs, status 0, 8 |
| `-b n` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | same | 4 runs, status 0, 8 |
| `-b o` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | same | 3 runs |
| `-b i` | BIDS sidecar (y/n/o/i; o: the sidecar only; i: read only, for development; default y) | same | 3 runs |
| `-c a comment` | a comment kept in the image (`aux_file`, 23 characters; empty: none) | same | 4 runs, status 0, 8 |
| `-c ""` | a comment kept in the image (`aux_file`, 23 characters; empty: none) | same | 4 runs, status 0, 8 |
| `-d 0` | how deep folders are searched (0 to 9, default 5) | same | 4 runs, status 0, 8 |
| `-d 1` | how deep folders are searched (0 to 9, default 5) | same | 4 runs, status 0, 8 |
| `-d 9` | how deep folders are searched (0 to 9, default 5) | same | 4 runs, status 0, 8 |
| `-e n` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | same | 4 runs, status 0, 8 |
| `-e y` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | same | 4 runs, status 0, 8 |
| `-e o` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | same | 4 runs, status 0, 8 |
| `-e j` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | same | 4 runs, status 0, 8 |
| `-e b` | format: NIfTI (n), NRRD (y), MGH (o), JNIfTI (j) or BJNIfTI (b) | same | 4 runs, status 0, 8 |
| `-g y` | the settings file: write (y), reset and write (o), ignore (i) (default n) | same | 4 runs, status 0, 8 |
| `-g o` | the settings file: write (y), reset and write (o), ignore (i) (default n) | same | 4 runs, status 0, 8 |
| `-g i` | the settings file: write (y), reset and write (o), ignore (i) (default n) | same | 4 runs, status 0, 8 |
| `-i y` | leave out derived, localizer and 2D images (y/n, default n) | same | 4 runs, status 0, 8 |
| `-i n` | leave out derived, localizer and 2D images (y/n, default n) | same | 4 runs, status 0, 8 |
| `-j y` | undocumented: compare GE's slice times with (0021,105e) | same | 4 runs, status 0, 8 |
| `-j n` | undocumented: compare GE's slice times with (0021,105e) | same | 4 runs, status 0, 8 |
| `-l y` | 16-bit whole numbers stretched to their range (y/n/o, default o: as they are) | same | 4 runs, status 0, 8 |
| `-l n` | 16-bit whole numbers stretched to their range (y/n/o, default o: as they are) | same | 4 runs, status 0, 8 |
| `-l o` | 16-bit whole numbers stretched to their range (y/n/o, default o: as they are) | same | 4 runs, status 0, 8 |
| `-m n` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | same | 4 runs, status 0, 8 |
| `-m y` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | same | 4 runs, status 0, 8 |
| `-m 2` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | same | 4 runs, status 0, 8 |
| `-m o` | join the 2D images of a series whatever their echo or exposure (y/n/o/2, default 2: by modality) | same | 4 runs, status 0, 8 |
| `-p y` | Philips' precise values rather than the displayed ones (y/n, default y) | same | 4 runs, status 0, 8 |
| `-p n` | Philips' precise values rather than the displayed ones (y/n, default y) | same | 4 runs, status 0, 8 |
| `-r y` | rename the files instead of converting them (y/n, default n) | same | 3 runs |
| `-r n` | rename the files instead of converting them (y/n, default n) | same | 4 runs, status 0, 8 |
| `-q y` | search only: how many DICOM files (y), and which (l) | same | 3 runs |
| `-q l` | search only: how many DICOM files (y), and which (l) | same | 3 runs |
| `-q n` | search only: how many DICOM files (y), and which (l) | same | 4 runs, status 0, 8 |
| `-s y` | convert this file only (y/n, default n) | same | 4 runs, status 0, 8 |
| `-s n` | convert this file only (y/n, default n) | same | 4 runs, status 0, 8 |
| `-t y` | undocumented: a text file with personal details beside the image (y/n, default n) | same | 4 runs, status 0, 8 |
| `-t n` | undocumented: a text file with personal details beside the image (y/n, default n) | same | 4 runs, status 0, 8 |
| `-u` | ask GitHub for a newer release (not on Windows) | on purpose | larmorx never asks the internet: it says so and ends with 3, the program's status without an answer |
| `-v n` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-v y` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-v h` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-v 0` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-v 1` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-v 2` | what the program tells (n/y/h or 0/1/2); alone: the version | same | 4 runs, status 0, 8 |
| `-w 0` | when the output exists: skip (0), overwrite (1), another name (2, the default) | same | 4 runs, status 0, 8 |
| `-w 1` | when the output exists: skip (0), overwrite (1), another name (2, the default) | same | 4 runs, status 0, 8 |
| `-w 2` | when the output exists: skip (0), overwrite (1), another name (2, the default) | same | 4 runs, status 0, 8 |
| `-x y` | crop a 3D image (y), or neither crop nor turn it (i) (default n) | same | 4 runs, status 0, 8 |
| `-x n` | crop a 3D image (y), or neither crop nor turn it (i) (default n) | same | 4 runs, status 0, 8 |
| `-x i` | crop a 3D image (y), or neither crop nor turn it (i) (default n) | same | 4 runs, status 0, 8 |
| `-y y` | undocumented: the rows' order (y: turned, the default; n: as in the file) | same | 4 runs, status 0, 8 |
| `-y n` | undocumented: the rows' order (y: turned, the default; n: as in the file) | same | 4 runs, status 0, 8 |
| `-z y` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | same | 4 runs, status 0, 8 |
| `-z o` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | same | 4 runs, status 0, 8 |
| `-z i` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | same | 4 runs, status 0, 8 |
| `-z n` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | same | 4 runs, status 0, 8 |
| `-z 3` | gzip (y, o, i: all by the program itself, whose release forgets the pigz it finds), none (n, the default), a file per volume (3) | same | 4 runs, status 0, 8 |
| `-f %p_%s` | the output's name, with the codes below (default `%f_%p_%t_%s`) | same | 4 runs, status 0, 8 |
| `-o out` | the output's folder | same | 4 runs, status 0, 8 |
| `-n 1` | convert these series only, by their number (up to 16; negative: list them) | same | 3 runs |
| `-n -1` | convert these series only, by their number (up to 16; negative: list them) | same | 3 runs |
| `-ba y` | sidecar without personal details (y/n, default y) | same | 4 runs, status 0, 8 |
| `-ba n` | sidecar without personal details (y/n, default y) | same | 4 runs, status 0, 8 |
| `-bi M2` | the subject's label for BIDS names | same | 4 runs, status 0, 8 |
| `-bv A` | the session's label for BIDS names | same | 4 runs, status 0, 8 |
| `--big-endian y` | the voxels' byte order (y/n/o, default o: the machine's) | same | 4 runs, status 0, 8 |
| `--big-endian n` | the voxels' byte order (y/n/o, default o: the machine's) | same | 4 runs, status 0, 8 |
| `--big-endian o` | the voxels' byte order (y/n/o, default o: the machine's) | same | 4 runs, status 0, 8 |
| `--ignore_trigger_times` | (0018,1060) and (0020,9153) are not used | same | 4 runs, status 0, 8 |
| `--terse` | names without the endings that keep them apart | same | 4 runs, status 0, 8 |
| `--version` | the version, exit status 3 | same | 6 runs, status 3 |
| `--progress y` | progress lines for 3D Slicer (y/n/2, default n) | same | 4 runs, status 0, 8 |
| `--progress n` | progress lines for 3D Slicer (y/n/2, default n) | same | 4 runs, status 0, 8 |
| `--progress 2` | progress lines for 3D Slicer (y/n/2, default n) | same | 4 runs, status 0, 8 |
| `--xml` | a description for 3D Slicer | same | 3 runs |
| `--diffCyclingModeGE 0` | undocumented: GE's gradient cycling (0 to 3) | same | 4 runs, status 0, 8 |
| `--diffCyclingModeGE 1` | undocumented: GE's gradient cycling (0 to 3) | same | 4 runs, status 0, 8 |
| `--diffCyclingModeGE 2` | undocumented: GE's gradient cycling (0 to 3) | same | 4 runs, status 0, 8 |
| `--diffCyclingModeGE 3` | undocumented: GE's gradient cycling (0 to 3) | same | 4 runs, status 0, 8 |
| `-1` | the compression's level | same | 2 runs |
| `-2` | the compression's level | same | 2 runs |
| `-3` | the compression's level | same | 2 runs |
| `-4` | the compression's level | same | 2 runs |
| `-5` | the compression's level | same | 2 runs |
| `-6` | the compression's level | same | 2 runs |
| `-7` | the compression's level | same | 2 runs |
| `-8` | the compression's level | same | 2 runs |
| `-9` | the compression's level | same | 2 runs |
| `-10` | the compression's level | same | 2 runs |
| `-11` | the compression's level | same | 2 runs |

### dcm2niix: codes of a file's name (26 of 26 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `%a` | coil | same | 4 runs, status 0, 8 |
| `%b` | the file's own name | same | 4 runs, status 0, 8 |
| `%c` | comment | same | 4 runs, status 0, 8 |
| `%d` | series description | same | 4 runs, status 0, 8 |
| `%e` | echo number | same | 4 runs, status 0, 8 |
| `%f` | the input folder's name | same | 4 runs, status 0, 8 |
| `%g` | accession number | same | 4 runs, status 0, 8 |
| `%h` | undocumented: a guessed BIDS name with its folders | same | 4 runs, status 0, 8 |
| `%v` | undocumented: folders named by the study (ReproIn's way), a guessed BIDS name, the maker's name | same | 4 runs, status 0, 8 |
| `%i` | patient ID | same | 4 runs, status 0, 8 |
| `%j` | series UID | same | 4 runs, status 0, 8 |
| `%k` | study UID | same | 4 runs, status 0, 8 |
| `%l` | undocumented: the procedure step's description | same | 4 runs, status 0, 8 |
| `%m` | maker (two letters) | same | 4 runs, status 0, 8 |
| `%n` | patient name | same | 4 runs, status 0, 8 |
| `%o` | the image's UID | same | 4 runs, status 0, 8 |
| `%p` | protocol | same | 4 runs, status 0, 8 |
| `%q` | sequence number | same | 4 runs, status 0, 8 |
| `%r` | instance number | same | 4 runs, status 0, 8 |
| `%s` | series number | same | 4 runs, status 0, 8 |
| `%t` | date and time | same | 4 runs, status 0, 8 |
| `%u` | acquisition number | same | 4 runs, status 0, 8 |
| `%w` | undocumented: the patient's weight | same | 4 runs, status 0, 8 |
| `%y` | undocumented: the raw data run's number | same | 4 runs, status 0, 8 |
| `%x` | study ID | same | 4 runs, status 0, 8 |
| `%z` | sequence name | same | 4 runs, status 0, 8 |

### dcm2niix: the settings file (9 of 9 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `isGZ=0` | `-z` | same | 3 runs, status 0, 8 |
| `isGZ=1` | `-z` | same | 3 runs, status 0, 8 |
| `isMaximize16BitRange=0` | `-l` | same | 3 runs, status 0, 8 |
| `isMaximize16BitRange=1` | `-l` | same | 3 runs, status 0, 8 |
| `isMaximize16BitRange=2` | `-l` | same | 3 runs, status 0, 8 |
| `isBIDS=0` | `-b` | same | 3 runs, status 0, 8 |
| `isBIDS=1` | `-b` | same | 3 runs, status 0, 8 |
| `filename=%s_own` | `-f` | same | 3 runs, status 0, 8 |
| `filename=%f %p` | `-f` | same | 3 runs, status 0, 8 |

### dcm2niix: exit statuses (10 of 10 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| `0` | done | same | 1 run |
| `1` | an error | same | 1 run, status 1 |
| `2` | no DICOM images found | same | 1 run, status 2 |
| `3` | the version was asked for | same | 1 run, status 3 |
| `5` | no such folder | same | 1 run, status 5 |
| `6` | no such output folder | same | 1 run, status 6 |
| `7` | an output folder that cannot be written | same | 1 run, status 7 |
| `8` | some series converted, others not | same | 1 run, status 8 |
| `9` | files that cannot be renamed | same | 1 run, status 9 |
| `10` | an image of incomplete volumes | same | 1 run, status 10 |

### dcm2niix: inputs (7 of 7 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| a folder | searched to the depth asked for | same | 1 run |
| a folder with a `/` behind it | as DICOM has it | same | 1 run |
| a file of a folder | its whole folder | same | 1 run |
| a single file (`-s y`) | as DICOM has it | same | 1 run |
| a `.PAR` file | its pair | same | 1 run |
| a `.REC` file | its pair | same | 1 run |
| a `.v` file | ECAT 7 | same | 1 run |

### dcm2niix: transfer syntaxes of DICOM (28 of 28 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| implicit, little endian (`1.2.840.10008.1.2`) | as DICOM has it | same | 4 runs, status 0, 1 |
| explicit, little endian (`1.2.840.10008.1.2.1`) | as DICOM has it | same | 3 runs |
| encapsulated uncompressed (`1.2.840.10008.1.2.1.98`) | as DICOM has it | both fail | 8 runs, status 2 |
| the whole data set deflated (`1.2.840.10008.1.2.1.99`) | as DICOM has it | both fail | 8 runs, status 2 |
| explicit, big endian (`1.2.840.10008.1.2.2`) | as DICOM has it | same | 4 runs, status 0, 1 |
| JPEG, baseline (process 1) (`1.2.840.10008.1.2.4.50`) | as DICOM has it | same | 4 runs; 1 more crash or show memory never set |
| JPEG, extended (2 and 4) (`1.2.840.10008.1.2.4.51`) | as DICOM has it | same | 4 runs; 1 more crash or show memory never set |
| JPEG, lossless (14) (`1.2.840.10008.1.2.4.57`) | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction (`1.2.840.10008.1.2.4.70`) | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless (`1.2.840.10008.1.2.4.80`) | as DICOM has it | same | 3 runs |
| JPEG-LS, near-lossless (`1.2.840.10008.1.2.4.81`) | as DICOM has it | same | 4 runs, status 0, 1 |
| JPEG 2000, lossless only (`1.2.840.10008.1.2.4.90`) | as DICOM has it | same | 4 runs, status 0, 2 |
| JPEG 2000 (`1.2.840.10008.1.2.4.91`) | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG 2000 part 2, lossless only (`1.2.840.10008.1.2.4.92`) | as DICOM has it | both fail | 8 runs, status 2 |
| JPEG 2000 part 2 (`1.2.840.10008.1.2.4.93`) | as DICOM has it | both fail | 8 runs, status 2 |
| JPIP referenced (`1.2.840.10008.1.2.4.94`) | as DICOM has it | both fail | 8 runs, status 2 |
| JPIP referenced, deflated (`1.2.840.10008.1.2.4.95`) | as DICOM has it | both fail | 8 runs, status 2 |
| MPEG2, main level (`1.2.840.10008.1.2.4.100`) | as DICOM has it | both fail | 8 runs, status 2 |
| MPEG2, high level (`1.2.840.10008.1.2.4.101`) | as DICOM has it | both fail | 8 runs, status 2 |
| MPEG-4, level 4.1 (`1.2.840.10008.1.2.4.102`) | as DICOM has it | both fail | 8 runs, status 2 |
| HEVC, main profile (`1.2.840.10008.1.2.4.107`) | as DICOM has it | both fail | 8 runs, status 2 |
| JPEG XL, lossless (`1.2.840.10008.1.2.4.110`) | as DICOM has it | both fail | 8 runs, status 2 |
| JPEG XL (`1.2.840.10008.1.2.4.112`) | as DICOM has it | both fail | 8 runs, status 2 |
| high-throughput JPEG 2000, lossless only (`1.2.840.10008.1.2.4.201`) | as DICOM has it | same | 4 runs, status 0, 2 |
| ... with RPCL options (`1.2.840.10008.1.2.4.202`) | as DICOM has it | both fail | 8 runs, status 2 |
| high-throughput JPEG 2000 (`1.2.840.10008.1.2.4.203`) | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| run lengths (`1.2.840.10008.1.2.5`) | as DICOM has it | same | 3 runs |
| Philips' own run lengths (PMSCT_RLE1) (`1.3.46.670589.33.1.4.1`) | as DICOM has it | same | 8 runs; 7 more crash or show memory never set |

### dcm2niix: forms of voxels (94 of 94 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| implicit, little endian: 1 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 8 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 8 bits, colour | as DICOM has it | same | 5 runs, status 0, 1 |
| implicit, little endian: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| implicit, little endian: 12 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| implicit, little endian: 16 bits, 12 stored | as DICOM has it | same | 2 runs |
| implicit, little endian: 16 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| implicit, little endian: 32 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 32 bits, with a sign | as DICOM has it | same | 3 runs |
| implicit, little endian: 64 bits | as DICOM has it | same | 3 runs |
| implicit, little endian: 6420 bits, 8 stored | as DICOM has it | same | 2 runs |
| explicit, little endian: 1 bits | as DICOM has it | same | 3 runs |
| explicit, little endian: 8 bits | as DICOM has it | same | 3 runs |
| explicit, little endian: 8 bits, colour | as DICOM has it | same | 5 runs, status 0, 1 |
| explicit, little endian: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| explicit, little endian: 12 bits | as DICOM has it | same | 3 runs |
| explicit, little endian: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| explicit, little endian: 16 bits | as DICOM has it | same | 3 runs |
| explicit, little endian: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| explicit, little endian: 32 bits | as DICOM has it | same | 3 runs |
| explicit, little endian: 32 bits, with a sign | as DICOM has it | same | 3 runs |
| explicit, little endian: 64 bits | as DICOM has it | same | 3 runs |
| explicit, big endian: 1 bits | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| explicit, big endian: 8 bits | as DICOM has it | same | 3 runs |
| explicit, big endian: 8 bits, colour | as DICOM has it | same | 7 runs, status 0, 1 |
| explicit, big endian: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| explicit, big endian: 12 bits | as DICOM has it | same | 3 runs |
| explicit, big endian: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| explicit, big endian: 16 bits | as DICOM has it | same | 3 runs |
| explicit, big endian: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| explicit, big endian: 32 bits | as DICOM has it | same | 3 runs |
| explicit, big endian: 32 bits, with a sign | as DICOM has it | same | 3 runs |
| explicit, big endian: 64 bits | as DICOM has it | same | 3 runs |
| JPEG, baseline (process 1): 8 bits | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG, baseline (process 1): 8 bits, colour | as DICOM has it | same | 3 runs |
| JPEG, baseline (process 1): 8 bits, colour by planes | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG, lossless (14): 8 bits, 2 to 7 stored | as DICOM has it | same | 3 runs |
| JPEG, lossless (14): 8 bits | as DICOM has it | same | 3 runs |
| JPEG, lossless (14): 8 bits, colour | as DICOM has it | same | 3 runs |
| JPEG, lossless (14): 8 bits, colour by planes | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG, lossless (14): 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| JPEG, lossless (14): 16 bits | as DICOM has it | same | 3 runs |
| JPEG, lossless (14): 16 bits, with a sign | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 8 bits, 2 to 7 stored | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 8 bits | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 8 bits, colour | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 8 bits, colour by planes | as DICOM has it | same | 7 runs; 4 more crash or show memory never set |
| JPEG, lossless, first-order prediction: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 16 bits | as DICOM has it | same | 3 runs |
| JPEG, lossless, first-order prediction: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless: 8 bits | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless: 8 bits, colour | as DICOM has it | same | 9 runs, status 0, 1, 2; 2 more crash or show memory never set |
| JPEG-LS, lossless: 8 bits, colour by planes | as DICOM has it | same | 5 runs, status 0, 1 |
| JPEG-LS, lossless: 16 bits, 10 stored | as DICOM has it | same | 5 runs, status 0, 1 |
| JPEG-LS, lossless: 16 bits, 10 stored, with a sign | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless: 16 bits, 12 stored | as DICOM has it | same | 5 runs, status 0, 1 |
| JPEG-LS, lossless: 16 bits, 12 stored, with a sign | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless: 16 bits | as DICOM has it | same | 3 runs |
| JPEG-LS, lossless: 16 bits, with a sign | as DICOM has it | same | 5 runs, status 0, 2 |
| JPEG-LS, near-lossless: 8 bits | as DICOM has it | same | 3 runs |
| JPEG-LS, near-lossless: 8 bits, colour | as DICOM has it | same | 3 runs |
| JPEG-LS, near-lossless: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| JPEG-LS, near-lossless: 16 bits, 10 stored | as DICOM has it | same | 5 runs, status 0, 1 |
| JPEG-LS, near-lossless: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| JPEG-LS, near-lossless: 16 bits | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG 2000, lossless only: 8 bits | as DICOM has it | same | 5 runs, status 0, 2 |
| JPEG 2000, lossless only: 8 bits, colour | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG 2000, lossless only: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| JPEG 2000, lossless only: 16 bits, 10 stored | as DICOM has it | same | 7 runs, status 0, 2; 2 more crash or show memory never set |
| JPEG 2000, lossless only: 16 bits, 10 stored, with a sign | as DICOM has it | same | 3 runs |
| JPEG 2000, lossless only: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| JPEG 2000, lossless only: 16 bits, 12 stored, with a sign | as DICOM has it | same | 7 runs, status 0, 2; 2 more crash or show memory never set |
| JPEG 2000, lossless only: 16 bits | as DICOM has it | same | 7 runs, status 0, 2; 2 more crash or show memory never set |
| JPEG 2000, lossless only: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| JPEG 2000: 8 bits | as DICOM has it | same | 7 runs; 4 more crash or show memory never set |
| JPEG 2000: 8 bits, colour | as DICOM has it | same | 7 runs; 4 more crash or show memory never set |
| JPEG 2000: 8 bits, colour by planes | as DICOM has it | same | 5 runs, status 0, 2 |
| JPEG 2000: 16 bits, 10 stored | as DICOM has it | same | 3 runs |
| JPEG 2000: 16 bits, 10 stored, with a sign | as DICOM has it | same | 3 runs |
| JPEG 2000: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| JPEG 2000: 16 bits, 12 stored, with a sign | as DICOM has it | same | 3 runs |
| JPEG 2000: 16 bits | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| JPEG 2000: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| run lengths: 8 bits | as DICOM has it | same | 5 runs; 2 more crash or show memory never set |
| run lengths: 8 bits, colour | as DICOM has it | same | 7 runs; 4 more crash or show memory never set |
| run lengths: 8 bits, colour by planes | as DICOM has it | same | 3 runs |
| run lengths: 16 bits, 12 stored | as DICOM has it | same | 3 runs |
| run lengths: 16 bits | as DICOM has it | same | 3 runs |
| run lengths: 16 bits, with a sign | as DICOM has it | same | 3 runs |
| run lengths: 32 bits, with a sign | as DICOM has it | same | 3 runs |
| Philips' own run lengths (PMSCT_RLE1): 16 bits, 12 stored | as DICOM has it | same | 15 runs; 12 more crash or show memory never set |
| Philips' own run lengths (PMSCT_RLE1): 16 bits, with a sign | as DICOM has it | memory | 16 runs: the program crashes, or its answer hangs on memory it never set |

### dcm2niix: Philips PAR/REC (35 of 35 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| a scale for each kind | nii_dicom.cpp:1830 | same | 3 runs |
| a scale for each slice | nii_dicom.cpp:1830 | same | 3 runs |
| a scale for each volume | nii_dicom.cpp:1830 | same | 3 runs |
| coronal slices | nii_dicom.cpp:1830 | same | 3 runs |
| kind 0 (magnitude) | nii_dicom.cpp:1830 | same | 3 runs |
| kind 1 (real) | nii_dicom.cpp:1830 | same | 3 runs |
| kind 11 (no name) | nii_dicom.cpp:1830 | same | 4 runs, status 0, 1 |
| kind 16 (no name) | nii_dicom.cpp:1830 | both fail | 2 runs, status 1 |
| kind 17 (no name) | nii_dicom.cpp:1830 | same | 3 runs, status 0, 1 |
| kind 18 (a field map in Hz) | nii_dicom.cpp:1830 | same | 4 runs, status 0, 1 |
| kind 2 (imaginary) | nii_dicom.cpp:1830 | same | 3 runs |
| kind 3 (phase) | nii_dicom.cpp:1830 | same | 3 runs |
| kind 4 (no name) | nii_dicom.cpp:1830 | same | 2 runs |
| kind 5 (no name) | nii_dicom.cpp:1830 | both fail | 2 runs, status 1 |
| lines by slices | nii_dicom.cpp:1830 | same | 3 runs |
| lines by volumes | nii_dicom.cpp:1830 | same | 3 runs |
| lines in another order | nii_dicom.cpp:1830 | same | 3 runs |
| one scale | nii_dicom.cpp:1830 | same | 3 runs |
| sagittal slices | nii_dicom.cpp:1830 | same | 3 runs |
| several b-values | nii_dicom.cpp:1830 | same | 4 runs, status 0, 1 |
| several cardiac phases | nii_dicom.cpp:1830 | same | 3 runs |
| several directions | nii_dicom.cpp:1830 | same | 4 runs, status 0, 1 |
| several dynamic scans | nii_dicom.cpp:1830 | same | 3 runs |
| several echoes | nii_dicom.cpp:1830 | same | 3 runs |
| several label types | nii_dicom.cpp:1830 | same | 3 runs |
| several slices | nii_dicom.cpp:1830 | same | 3 runs |
| transverse slices | nii_dicom.cpp:1830 | same | 3 runs |
| version 2.9 | nii_dicom.cpp:1830 | both fail | 8 runs, status 1 |
| version 3 | nii_dicom.cpp:1830 | same | 3 runs |
| version 3.0 | nii_dicom.cpp:1830 | same | 4 runs, status 0, 1 |
| version 4 | nii_dicom.cpp:1830 | same | 5 runs, status 0, 1 |
| version 4.1 | nii_dicom.cpp:1830 | same | 3 runs |
| version 4.2 | nii_dicom.cpp:1830 | same | 3 runs |
| version 4.25 | nii_dicom.cpp:1830 | same | 5 runs, status 0, 1 |
| version 5.0 | nii_dicom.cpp:1830 | same | 8 runs, status 0, 1; 2 more crash or show memory never set |

### dcm2niix: ECAT 7 (19 of 19 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| a scale for each frame | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| file type 0 | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| file type 1 | nii_foreign.cpp:62 | same | 4 runs, status 0, 2 |
| file type 10 | nii_foreign.cpp:62 | same | 4 runs, status 0, 2 |
| file type 14 | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| file type 15 | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| file type 2 | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| file type 6 | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| file type 7 | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| one frame | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| several frames | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| several lists of frames | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| the highest byte first | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |
| the lowest byte first | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| voxels of type 1 (bytes) | nii_foreign.cpp:62 | same | 7 runs, status 0, 2 |
| voxels of type 2 (VAX, 16 bits) | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| voxels of type 5 (floats) | nii_foreign.cpp:62 | both fail | 8 runs, status 2 |
| voxels of type 6 (16 bits) | nii_foreign.cpp:62 | same | 7 runs, status 0, 2 |
| voxels of type 7 (32 bits) | nii_foreign.cpp:62 | same | 8 runs, status 0, 2 |

### dcm2niix: formats written, from each type of voxels (99 of 99 complete)

| Item | In the original | larmorx | Detail |
|---|---|---|---|
| NIfTI, `.nii`, from 1 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 12 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 16 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 16 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 32 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 32 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 64 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from 8 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii`, from colours | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 1 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 12 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 16 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 16 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 32 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 32 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 64 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from 8 bits | as DICOM has it | same | 1 run |
| NIfTI, `.nii.gz`, from colours | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 1 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 12 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 16 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 16 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 32 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 32 bits, signed | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 64 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from 8 bits | as DICOM has it | same | 1 run |
| NIfTI, highest byte first, from colours | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 1 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 12 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 16 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 16 bits, signed | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 32 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 32 bits, signed | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 64 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from 8 bits | as DICOM has it | same | 1 run |
| NRRD, `.nrrd`, from colours | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 1 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 12 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 16 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 16 bits, signed | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 32 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 32 bits, signed | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 64 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from 8 bits | as DICOM has it | same | 1 run |
| NRRD, `.nhdr` with `.raw.gz`, from colours | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 1 bits | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 12 bits | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 16 bits | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 16 bits, signed | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 32 bits | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 32 bits, signed | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from 64 bits | as DICOM has it | both fail | 1 run, status 1 |
| MGH, `.mgh`, from 8 bits | as DICOM has it | same | 1 run |
| MGH, `.mgh`, from colours | as DICOM has it | both fail | 1 run, status 1 |
| MGH, `.mgz`, from 1 bits | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 12 bits | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 16 bits | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 16 bits, signed | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 32 bits | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 32 bits, signed | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from 64 bits | as DICOM has it | both fail | 1 run, status 1 |
| MGH, `.mgz`, from 8 bits | as DICOM has it | same | 1 run |
| MGH, `.mgz`, from colours | as DICOM has it | both fail | 1 run, status 1 |
| JNIfTI as text, `.jnii`, from 1 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 12 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 16 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 16 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 32 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 32 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 64 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from 8 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, `.jnii`, from colours | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 1 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 12 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 16 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 16 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 32 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 32 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 64 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from 8 bits | as DICOM has it | same | 1 run |
| JNIfTI as text, compressed, from colours | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 1 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 12 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 16 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 16 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 32 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 32 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 64 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from 8 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, `.bnii`, from colours | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 1 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 12 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 16 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 16 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 32 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 32 bits, signed | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 64 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from 8 bits | as DICOM has it | same | 1 run |
| JNIfTI in binary form, compressed, from colours | as DICOM has it | same | 1 run |
