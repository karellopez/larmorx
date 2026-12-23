# fs-segreg

**Closed to FreeSurfer clean-room implementers** (it runs the replica).

- `heads.py`: fMRIPrep's `bbregister` call on the BOLD references of five fMRIPrep reference runs with the FreeSurfer recordings of the same
  subjects: the port's registration against FreeSurfer's, and FreeSurfer's own spread (a voxel in a thousand moved by a thousandth of the mean; the first
  registration moved by 0.01 mm and 0.01 degrees). Its table is in `docs/validation/freesurfer-mri-segreg.md` (`record.py --heads`,
  `validation/probes/fs-blackbox-golden/`). About a quarter of an hour with four jobs.
