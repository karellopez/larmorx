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
| `autorecon1.py` | `recon-all -i <file> -autorecon1` with every program larmorx's against FreeSurfer's own recorded run: one file from what the tools below say |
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
# trial.json: the summary.json of a random-testing run (docs/validation/difftest.md)
python -m larmorx_validation difftest --tools freesurfer-mri-convert-dicom,freesurfer-mri-info-dicom --budget 0.5 --jobs 2 --seed <seed> --out <trial>
```

`autorecon1.json` (the first head of `dcm_qa_mprage`, unzipped):

```
RECON_STAGES=-autorecon1 validation/investigations/freesurfer-oracle/run_recon.sh <freesurfer home> <licence file> <one of its files> head <recording> 4 -no-v8
W="python -P validation/investigations/freesurfer-whole-stream/whole_stream.py"
$W tree <tree-fix> --larmorx <larmorx-freesurfer> --defects fix          # and `reproduce`, whose bin/larmorx starts FreeSurfer's talairach_avi (that folder's README)
$W run <recording> <own-fix> --tree <tree-fix> --threads 4 --recon-all "<larmorx-freesurfer> --n-threads 4 --upstream-defects fix freesurfer recon-all"
$W finished <recording> <own-fix>/subjects/head --home <tree-fix>/home > finished-fix.log
python -m larmorx_validation freesurfer-replay run <recording> 1 2 3 4 5 7 8 9 10 11 12 --threads 4 --json replay-fix.json \
    --command "<larmorx-freesurfer> --n-threads 4 --upstream-defects fix freesurfer {program}"
python -P validation/probes/fs-dicom-series/autorecon1.py <recording> --replays replay-reproduce.json replay-fix.json --finished finished-reproduce.log finished-fix.log \
    --runs <own-reproduce>/recon-all.out <own-fix>/recon-all.out --json autorecon1.json
```
