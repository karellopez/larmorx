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
