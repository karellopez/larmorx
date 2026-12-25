# dcm2niix's sidecar: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release (`console/nii_dicom_batch.cpp`: `nii_SaveBIDSX` and what it calls) and run as built by `scripts/build_dcm2niix_oracle.sh`. The port: `crates/larmorx-dcm2niix/src/series/sidecar/` and `series/times.rs`; the state and the checks' numbers: [`docs/dcm2niix.md`](../dcm2niix.md). The headers, voxels and series: [`dcm2niix-headers.md`](dcm2niix-headers.md), [`dcm2niix-voxels.md`](dcm2niix-voxels.md), [`dcm2niix-series.md`](dcm2niix-series.md).

**How the truth is known here.** Three ways beside the program. The authors of dcm2niix keep the sidecars they checked with their public validation sets (`Ref/*.json`, mostly by the newest release): `check_sidecars.py` makes ours with the same options and compares the keys that corrections of motion, slice times and distortion read. Made files say what they hold: slices measured at known times, volumes at known distances, a person with a name found nowhere else (`tests/truth.rs`). And a sidecar must be JSON.

## The defects

"Sidecars" counts those of the 443 of the public validation sets that a correction changes (`check_sidecars.py`, the options of each set's own script); "newest" is v1.0.20261029's source.

| ID | What the program does | Where | Sidecars | Newest | Rule |
|---|---|---|---:|---|---|
| DCM-63 | `-p y`, Philips' precise values and the program's default, is passed over without a word for a multi-frame file whose slices have scales of their own: the image holds the values shown | 6,383 | 0 (an image) | same | A |
| DCM-64 | the sidecar is no JSON where a text holds a tabulator (written `\9`), a character 11 or another control character, or where a list (`ImageType`, `ImageTypeText`, `DeidentificationMethod`) holds a quote or a character that is not ASCII | 1,123, 1,173, 1,445 | 0 | the tabulator corrected | A |
| DCM-65 | every text is taken for ISO 8859-1: `Café` in UTF-8 becomes `CafÃ©` | 1,186 | 0 | same | A |
| DCM-66 | a text is escaped into 2,048 bytes; the sequence's own text (`WipMemBlock`) may have 65,536: past the room, perhaps a crash | 1,148 | 0 | corrected | memory |
| DCM-67 | seconds have no leading zero (`10:11:5.500000`), which ISO 8601 readers refuse, and five decimals of the file's six; 59.999999 s becomes 60; a birth date that is no date comes from memory never set | 1,405, 1,537, 1,542 | 66 | corrected but the birth date | A |
| DCM-68 | a key comes twice with two values: `LabelingDuration` of `tgse_pcasl` (1.5 s from the protocol, then 1.51 s by the rule of another sequence), `InversionTime` of a pulsed labelling, two shim settings | 1,910, 1,917 and others | 6 | the labelling corrected | A |
| DCM-69 | `nan` and `inf` are written as they are, a list whose volumes end early ends with a comma, a code without its meaning too; the labelling plane of an Oxford sequence is printed from memory never set where the protocol does not tell it; more volumes than files tell of: memory again | 1,684, 1,506, 2,027 | 0 | same | A, memory |
| DCM-70 | `RepetitionTimePreparation` of Siemens' labelled perfusion series is in milliseconds; BIDS wants seconds | 1,895, 1,909, 1,946 | 6 | same | A |
| DCM-71 | GE's reconstructions `VPFXS` and `VPHD-S` are never found (a test for the shorter `VPFX`, `VPHD` stands before them); 34 subsets are told as 4, 36 iterations as 6 | 1,627, 1,632, 1,661 | 0 | same | A |
| DCM-72 | `-f %v` makes folders of the study's description as it stands in the file: with `..` it leaves the output's folder; a character 7 in any text makes a folder too | 3,752 | (names) | not looked at | A |
| DCM-73 | GE's acceleration (0043,1083) of one number: the second one comes from memory never set | nii_dicom.cpp 7,450 | 0 | not looked at | memory |
| DCM-74 | the phase-encoding direction of echo-planar 3D series is left out: their distortion cannot be corrected | 2,401 | 22 | corrected | A |
| DCM-75 | `RepetitionTime` of 3D series whose files hold a volume each is the time between two excitations: 0.046 s for 1.01 s. The image's header has it too | 8,227 | 10 | corrected | A |
| DCM-76 | the multiband factor of a series of one volume (Siemens XA) is not told, though three slices share each time | 7,945 | 11 | corrected | A |
| DCM-77 | slice times the program calls corrupted (longer than the repetition time) are written all the same | 6,700, 6,688 | 5 | corrected but for localizers | A |
| DCM-78 | slice times from the files' times of day: see below | 6,570 to 6,720, 7,772 | 26 | the end of a volume corrected | A |
| DCM-79 | `-b o`: sidecars of two images of one name overwrite one another (only images are looked for) | 4,132 | 28 (missing) | not looked at | A |
| DCM-80 | the number of GE's diffusion volumes without weighting (0019,10df) is the one header field in use that is never cleared: a file that does not tell it gets that of a file read before | nii_dicom.cpp 798 to 1,050 | 0 | same | memory |

**Slice times from times of day (DCM-78).** Siemens' images of one slice (fields maps, spin-echo and diffusion series saved without mosaics) and all of United Imaging's tell when each slice was measured as a time of day, `135300.024500`. The program keeps it as a `float`: seven digits, steps of 1/64 s in the afternoon. A gradient-echo field map whose slices follow one another every 10 ms gets the times 0, 0, 0.0156, 0.0156, ... ; larmorx 0, 0.010, 0.020, .... A volume that passes midnight keeps the times of a day (the test compares with `<` where `>` is meant), and one of United Imaging that passes the end of a minute is replaced by the second volume's times of day, as if they were milliseconds. The span is compared, in seconds, with a repetition time in milliseconds, so that no span is ever too long. For an XA scanner whose files do not tell the time after the start (0021,1104), taken out by an anonymiser, the program mixes the times of day with "not told". larmorx counts in microseconds from the first slice, across midnight, and compares milliseconds with milliseconds.

**3D EPI (DCM-74, 75).** The validation set `dcm_qa_ep3d` (Siemens XA60, DZNE's sequence) has a volume in each file, the shot's repetition time 46.1 ms in (0018,0080), and 1.0142 s from volume to volume. fMRIPrep takes `RepetitionTime` for the time between volumes: slice-time correction, filters and the confounds' high-pass would be wrong by a factor of 22. larmorx measures the time between the volumes where they follow one another evenly and keeps the shot's as `RepetitionTimeExcitation`, as the program itself does for 3D series saved as single slices; the ten references say the same. Labelled perfusion series, whose delays differ by design, are left alone.

**Against the authors.** Of 32 keys compared in 373 sidecars, larmorx's default differs from the authors' in 14 values: the slice times of four series that DCM-77 leaves out (52 s between slices of a field map whose repetition time is 0.4 s; the newest release writes them too), the unit of six `RepetitionTimePreparation` (theirs is still in milliseconds), and `PostLabelingDelay` and `M0Type` of two files of one sequence the newest release has a rule of its own for (`tgse_pcasl_loft`). The program ported differs in 59. Slice times count as the same within 1/64 s, the authors' own step.

## What was looked at and is right

- **GE's `EffectiveEchoSpacing` and `TotalReadoutTime`.** The first is divided by the lines acquired, the second multiplied by those of the image: right for an interpolated image, since a shift is a share of the field of view (`GE/README.md` of the original says it with GE's own numbers). 212 of 212 and 218 of 218 with the authors.
- **DCM-24** (the in-plane factor of `p2s4` lost in the header): **none of the 443 sidecars loses it.** Siemens' protocol text, which these files have (V systems in (0029,1020), XA in (0021,1019)), tells `sPat.lAccelFactPE` and is taken over the short text. A file whose protocol an anonymiser took out would lose it; there larmorx's default gives it.
- **Two trigger delays** ([`dcm2niix-headers.md`](dcm2niix-headers.md), "kept"): `TriggerDelayTime` is the double's; no public sidecar changes with it.
- **The anonymous form** (`-ba y`, the default) holds nothing of the 44 elements of a person, those who treated them, the visit and its dates that DICOM's own profile for de-identification (PS3.15, table E.1-1) names, for ten makers (`check_anonymous.py`; `-ba n`: 12 of them). Neither do the image's header and name. What stays: the time of day without its date (`AcquisitionTime`), the scanner, the institution, and free texts in which people may write anything: `ImageComments` (`-c ""` leaves it out), the descriptions of study, series and protocol.

## Behaviours kept (rule C)

- `TotalAcquiredPairs`: counted by the original for labelled perfusion series, never written (a variable declared twice). Not written here either: whether it counts pairs of all delays or of one the original does not decide.
- `TimeZero` of an emission image is its time of acquisition; the newest release leaves it out on purpose.
- Images made of an image (`_ADC`, `_Tilt`, `_Eq`, `_Crop`, `_ROI`) have no sidecar of their own.
- A warning that the acceleration in the files and in the protocol differ can never be printed: the second has taken the first one's place before they are compared.
- For a de-identification code sequence the first file is read again, and its warnings are printed again.
- `TotalReadoutTime` of United Imaging is the acquisition's duration where no bandwidth is told.

## Larmorx's own words

By default the sidecar says who made it: `"ConversionSoftware": "larmorx (dcm2niix)"`, `"ConversionSoftwareVersion": "v1.0.20241211 (larmorx <its version>)"`; the data set's own files that `%h` and `%v` make (`README.md`, `dataset_description.json`) name larmorx and leave out the authors the original puts there (its own). `reproduce` writes the original's words.
