# fs-dicom-series: FreeSurfer 8.2.0's programs on DICOM files, against larmorx's

**Closed to FreeSurfer clean-room implementers**: the scripts name the replica's defect handling (the behaviour is
`specs/freesurfer-dicom-series.md`).

What it shows: a program of FreeSurfer's that is given a DICOM file gives the same volume, files, messages and exit status as larmorx's
with `--upstream-defects reproduce`; by default larmorx differs only where a defect it corrects is noted, and then it is right by what the files
themselves say. Track A, relay 85.

| File | What it does |
|---|---|
| `check.py` | real and made-up series through both programs: the public validation sets (some files of every folder), or `--data`; `--set plain`, `info`, `options` (18 ways to ask `mri_convert`), `more` (other names for the file, what follows the reading), `programs` (the other programs that read volumes); `--fix`: what the default changes |
| `golden.py` | the official programs on the seeded cases of `crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series_official.rs`: its constants |
| `places.py` | no comparison with a program: every slice at the voxels its own file puts it, with its values; both programs told |
| `gradients.py` | a diffusion series' directions in the axes their table names, against those the files tell |
| `heads.py` | whole heads: time, memory, and `recon-all -i <file>` up to `orig.mgz` |
| `record.py` | `docs/validation/freesurfer-dicom-series.{json,md}` from their JSON files |

A series is read in the order the disk lists its folder, so nothing is served from the oracle-output cache; the seeded cases give a list of their files
instead. Where the two programs differ, FreeSurfer's runs again with its memory filled with a pattern: what then differs from its first run was never
set by it.

```
python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <workspace>/oracles/inputs/dcm2niix/qa
python -P validation/investigations/dcm2niix/made_series.py <made> --count 1000 --seed 8501
python -P validation/investigations/dcm2niix/made_series.py <clean> --count 400 --seed 8503 --clean
S="scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-dicom-series"
$S/check.py --scratch /dev/shm/<mine> --set plain --set info --json plain.json      # 5 minutes
$S/check.py --scratch /dev/shm/<mine> --set options --per-folder 1 --json options.json   # an hour
$S/check.py --scratch /dev/shm/<mine> --set programs --set more --data <four folders> --per-folder 1 --json programs.json
$S/check.py --scratch /dev/shm/<mine> --data <made>/0* --per-folder 1 --json made.json
$S/check.py --scratch /dev/shm/<mine> --set plain --fix --json fix.json
$S/places.py --scratch /dev/shm/<mine> --data <clean>/0* --json places-made.json; $S/places.py --scratch /dev/shm/<mine> --json places.json
$S/gradients.py --scratch /dev/shm/<mine> --json gradients.json; $S/gradients.py --scratch /dev/shm/<mine> --official --json gradients-official.json
$S/heads.py --scratch /dev/shm/<mine> --json heads.json; $S/golden.py --scratch /dev/shm/<mine> > golden.log
```
