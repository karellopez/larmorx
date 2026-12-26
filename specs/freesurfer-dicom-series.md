# FreeSurfer 8.2.0 on a DICOM series: behaviour spec

Status: complete (queue item 3.7-17's FreeSurfer side, and 3.7-16). Written by the replica's author (track A, relay 85) as the spec writer, for the clean room, which
works from this file, `specs/freesurfer-io.md` (volumes and the format probe, §32), `specs/mri_convert.md`, the open crate `crates/larmorx-dcm2niix` (the main package's port
of dcm2niix, with FreeSurfer's switch: its `examples/freesurfer_series.rs` shows the call) and black-box runs of the official programs only. "Prints" is standard output,
"reports" standard error. `%f`, `%g` and `%d` are C's formats. The older loaders (`mri_convert --no-dcm2niix`): `specs/freesurfer-dicomread.md`.

## 1. A file stands for its series

Every program that reads a volume reads a DICOM file so, Siemens' (`SIEMENS_DICOM_FILE`) or another maker's (`DICOM_FILE`), also where only the header is asked. The whole series is converted.

1. Prints `mriio.cpp: starting DICOMRead3(<kind>)` (the kind's name above) and an empty line.
2. A file that cannot be opened: prints `ERROR: file <f> does not exist.`, status 1.
3. Prints `dicomfile = <f>` and `dicomdir = <the file's folder>` (with a list of files, 3: `dicomlist = <list>`).
4. Not DICOM for dcm2niix (`is_dicom`): prints `ERROR: <f> is not a dicom file or some other problem`, status 1.
5. The file's header is read once by itself (its messages come out, verbosity 0), then the folder is converted, five folders deep, with these options of dcm2niix: names `%4s.%d`, images neither turned nor
   cropped, rows as in the file, the series' number in the place of its UID, files stacked whatever their echo, coil or phase (`-m y`), series never joined, no sidecar, no compression; only the series of the file's number.
   Messages go to dcm2niix's own streams. Its verbose line for each stacked file is `(verbose) load Image #<n> <file> (autoscale factor: %f)` (1.000000 without a factor, 2), and the line about slices that are not flipped ends with the
   place in the source, in brackets: one constant text, read off the official program's line (any series whose slices run against the third axis).
6. dcm2niix's status other than 0: no volume (the program's end for an input it could not read, status 1 as a rule), without another message (FS-2110: by default `ERROR: no image could be made from <f>` is reported). The same when it converted nothing.

After any conversion that came as far as an image's name, the system's error number is 2: the next error message of the program begins with `No such file or directory` (`reproduce` alone).

## 2. A volume of each image

From the image's NIfTI header, its voxels as dcm2niix gives them, the header of the file whose numbers come first, and the gradients:

- Prints, when the header's slope is neither 0 nor (1 with intercept 0): an empty line, `Rescale Slope (scl_slope) = %f, Rescale Intercept (scl_inter) = %f`, `Voxel values need to be scaled!`; with the variable `NII_RESCALE_OFF` set, `Environment Variable NII_RESCALE_OFF set.
  Turn off voxel values scaling ...` (one line) and an empty line, and nothing is scaled.
- Types: unscaled 8-bit, signed and unsigned 16-bit (reports `INFO: This is an unsigned short.`), 32-bit integers and floats keep theirs; doubles become floats (prints `niiReadFromMriFsStruct(): detected input as 64 bit double, reading in as 32 bit float`); colour: error
  `niiReadFromMriFsStruct(): unsupported datatype 128 (with scl_slope = 0)`, no volume. Scaled or with factors: float.
- **Scale factors.** MGH's scanners multiply a slice's values before they save them and write `Scale Factor: <x>` in the comment (0020,4000), of which the first 23 characters count. For a series of several files each value is divided by its slice's factor. The slope and
  intercept are applied after that in float: `slope x value + intercept`. FreeSurfer keeps the factors of the files that tell one in a list, one after the other in the image's order, and takes the n-th for the n-th slice (FS-2107, FS-2123): by default each slice has
  its own file's factor, 1 without; a file with a volume gives it to all its slices, a series of one file too.
- Frames: the fourth dimension (times the fifth). Repetition time from the header's fifth size, in ms; echo and inversion times (an unknown inversion time is -1 in dcm2niix's reader: 0 for the kind `DICOM_FILE`; for Siemens' too by default, FS-2118), the flip
  angle in radians (pi x degrees / 180 in double), the field strength, the phase's direction `ROW` or `COL`.
- **Gradients**, when dcm2niix gives any (also the zeros it assumes): prints `IsDWI = 1, IsPhilipsDWI = <0|1>`; the b-values and directions of each volume. They are along the image's axes; FreeSurfer calls Philips' ones scanner directions (FS-2119).
- Geometry from the sform (reports `INFO: niiReadFromMriFsStruct() using NIfTI-1 sform (sform_code=<c>)`) as for a NIfTI file, else the qform, else the guess. **FS-2124**, for NIfTI files too: when the matrix's columns are longer or shorter than the
  header's voxel sizes by more than 0.001, FreeSurfer warns (`specs/freesurfer-io.md`) and keeps the header's sizes with the matrix's directions; by default the sizes are the columns' lengths.
- Prints `Voxel values scaling (nifti datatype=<t> => MRI_FLOAT) ... (Set environment variable 'NII_RESCALE_OFF' to turn off scaling)` and an empty line when slope and intercept are applied.

**Several images** (the echoes, phases or scales of one enhanced file; files kept apart): a program gets the last one (kept, FS-2105, noted). A second DICOM series in one run crashes FreeSurfer (FS-2106).

## 3. `mri_convert`

- **Several images** are all written: the output's name with each image's own ending before the extension (`o.mgz` gives `o_e1.mgz`, `o_ph.mgz`; `.nii.gz` counts as one extension), the volumes as they were read. By default (FS-2103, FS-2104) every option is applied to
  every image as a call of its own would, two equal names are numbered (`_2`, `_3`), and only the file's own name is looked at for the extension.
- `--dcm2niix-dicom-flist <list>`: the files of a text file, one a line, in its order, in place of the folder (its name must end in `.txt`; by default any name, FS-2114). The names are read as the program's own; `Found <n> files in '<list>'`.
- `--dcm2niix-singlefile`: the file alone; prints `[INFO] converting single dicom <f> ...` in place of the lines of 1.3 and 1.4; every other option of dcm2niix is ignored (FS-2109: followed by default).
- `--dcm2niix-opts <name=value,...>`: dcm2niix's `b` (`y`, `n`, `i`: read only, no image), `ba`, `f`, `i`, `m` (`y`, `n`, `2`; `o` has no effect), `v`, `o` (the folder of what is written), `t`, `p`, `x`, applied in their order, blanks before a name
  left out; another one: prints `[WARN] dcm2niix option <name>=<value> skipped`. Without `=`: a crash (FS-2108: by default an error, status 1). `%f` in `f` is empty (FS-2122: the folder's name by default).
- `-dcm2niix-createBIDS` (`-createBIDS`) adds `b=y`, `--dcm2niix-no-ForceStackSameSeries` `m=n`, `--dcm2niix-outdir <d>` `o=<d>`, after the options given. The sidecar is written there under dcm2niix's name for the image. `-createBIDS` without a folder: reports
  `ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS`, status 1.
- `--dcm2niix-info-dump <file>`: what the first image's file tells, as `<name> <value>` lines after `###### <file> ######`: Manufacturer, ScannerModel, SoftwareVersion, ScannerSerialNo, Institution, SeriesDescription, StudyUID, StudyDate, StudyTime, PatientName, SeriesNo,
  ImageNo, AcquisitionType (`3D`, `unknown`; FS-2117: `2D` by default), ImageType, ImagingFrequency, PixelFrequency, EchoNumber, FieldStrength, PulseSequence, ProtocolName, ScanningSequence, PatientPosition, FlipAngle, EchoTime, RepetitionTime, InversionTime, NPhaseEnc,
  PhaseEncDir, SliceDistance, SliceThickness, PixelSpacing (`x\y`), NRows, NCols, BitsPerPixel, ImageOrientation (six `%g`), ImagePosition (three `%f`), TransferSyntax; numbers that are not whole `%f`. The names are dcm2niix's own texts (blanks as it keeps them). Not a Siemens file: prints
  `Not Siemens --<maker>--`. Siemens with `-siemens-ascii-dump`: the text from the first `### ASCCONV BEGIN` to the line before `### ASCCONV END ###`, or two lines `ERROR: this looks like a SIEMENS DICOM File,` and `       but I can't find the start of the ASCII Header`; with
  `-siemens-ascii-alt-dump` besides, the text from the first `### ASCCONV BEGIN #` to a line that begins `### ASCCONV BEGIN ###`, characters that do not print as new lines, backspaces as blanks. A file that cannot be made: prints `WARN: couldn't open <file> for write`, goes on. No image: a crash (FS-2111).
- `--first-dicom <file>`: `ERROR: there is no first dicom file`, status 1, after the volume was written (FS-2112: by default the name of the first slice's file).
- `--no-rescale-dicom`, `--bvec-scanner`: no effect (FS-2120, FS-2121: by default the values unscaled; the directions turned to the scanner's axes). The options of the older loaders: no effect (FS-2113, noted). By default `--sdcmlist <list>` is
  followed: the last part of each name in the list (separated by blanks or line ends), in the folder of the file given, which is added where the list lacks it; `dicomlist = <list>` in place of `dicomdir = ...`.
- `DCM2NIIXFSWRAPPER_DEBUG=yes` in the environment: dcm2niix's messages also tell how each of the first six gradient directions is turned.

## 4. Validation plan

1. The seeded cases: `crates-freesurfer/`'s test holds the official programs' hash; a clean room makes the same folders with `crates/larmorx-dcm2niix/tests/shared/series.rs` (open) and runs the official `mri_convert` on them (`--dcm2niix-dicom-flist`, so that the disk's
   order plays no part).
2. The public validation sets (`validation/investigations/dcm2niix/dcm_qa.tsv`): the volume of a file of every folder, its files and messages, against the official program.
3. The truth: each slice of a series at the voxels its own position (0020,0032), directions (0020,0037) and spacing (0028,0030) give, with its values (`validation/investigations/dcm2niix/check_series.py` reads the slices); a diffusion direction (0018,9089) against the table's.
