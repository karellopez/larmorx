# larmorprepx: checks beside the recorded runs

The comparison with the recorded fMRIPrep runs is `python -m larmorx_validation prep` (docs/larmorprepx/comparison.md). Here is what those
runs cannot show.

- `conform_check.py`: larmorprepx's grid and conform against niworkflows' `TemplateDimensions` and `Conform` on 60 random participants (150
  small images: orientations, oblique axes, voxel sizes a little and much apart, larger matrices, four data types). No recorded participant's T1w is ever resampled.
  2026-12-24: the same data, header and affine for all 140 images that niworkflows conforms, against niworkflows 1.15.3 with nilearn 0.14.1
  (`.venv`) and 1.15.2 with nilearn 0.11.1 (fMRIPrep 25.2.6's image). It stops on the other 10: they lie wholly outside the grid it made for them (PIPE-92).

```
python -P conform_check.py original /tmp/x && python -P conform_check.py compare /tmp/x
apptainer exec --cleanenv --contain --env OPENBLAS_CORETYPE=Haswell -B FOLDER:/export -B .:/code fmriprep-25.2.6.sif python /code/conform_check.py original /export/image
```

- `normalization_spread.py`: which of its inputs moves a participant's normalisation: the registration run again with fMRIPrep's T1w and mask,
  larmorprepx's, or one of each, by larmorx or by ANTs itself at a number of threads.
- `bbr_schedule.py`: larmorprepx's schedule for the boundary-based registration (`data/bbr.sch`) is written from `specs/flirt.md`, whose words leave four
  choices open. The 144 readings on three made-up heads, compared with FSL's own file by `flirt`'s matrix alone (the file is handed to `flirt`, never opened).
  2026-12-25: one reading gives FSL's results to the last bit, and it is the one in use; the next is 0.035 away.
- `stripped_check.py`: the stage for a T1w that comes without its skull against niworkflows' `init_n4_only_wf` in fMRIPrep's image, which no recorded run used.
- `stage_memory.py`: the peak memory of each stage of the anatomy, and of the programs fMRIPrep ran on the same head.
- `astray_check.py`: what becomes of ds005454-sub-16's two T1w images (PIPE-95).
- `expected_brain.py`: how often the template's brain that tells N4 where to look lies beside the functional head in fMRIPrep's recorded runs, and what it costs (PIPE-101:
  3 of 26; docs/findings/fmriprep-functional.md).
- `fit_check.py`: several ways of one participant to the template side by side: how well each fits it, by the registration's own measure.
- `outputs_check.py`: an output folder of the `larmorprepx` command beside fMRIPrep's recorded one: the files, the images, the JSON fields.
- `affine_start.py`: the affine start of a normalisation with ITK's learning rate carried over (ITK-21) and corrected, on fMRIPrep's images and on larmorprepx's. ds000228-sub-pixar008, 2026-12-25: the original moves by 2.63 mm
  between the two, the corrected one by 0.16; they lie 6.43 mm apart.
- `functional_causes.py`: why the bias field and the template's brain of some functional runs differ from fMRIPrep's: ANTs' own programs with fMRIPrep's recorded words, on 1 and 6 threads, and with exactly rounded maths. ds002422-sub-02
  `task_arithm_run_01`, 2026-12-25: N4 as built gives the record, with exactly rounded maths larmorx's result; `antsAI` gives the record on 6 threads and another start on one.
