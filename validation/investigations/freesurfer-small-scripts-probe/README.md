# `recon-all`'s small programs as black boxes (open probe)

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs, never reads them. The behaviour of the first fifteen is `specs/freesurfer-small-scripts.md`'s: `UpdateNeeded`, `fsr-checkxopts`, `fsr-getxopts` (`specs/fsr-getxopts.md`), `fname2stem`, `csvprint`, `rca-config`, `rca-config2csh`, `fs-check-version`, `fs-check-os`, `make_upright`,
`rca-base-init`, `longmc`, `rca-long-tp-init`, `mri_add_new_tp`, `mri_seg_diff`; that of `mri_diff`, `mri_compile_edits`, `mri_fuse_segmentations`, `mri_concatenate_lta`, `mri_map_cpdat` `specs/freesurfer-longitudinal.md`'s; that of `avi2talxfm` and `fs_temp_dir` `specs/freesurfer-classic-small.md`'s; `vertexvol`, `pctsurfcon` and `defect2seg` have texts of their own (`specs/<name>.md`).

- `calls/<program>.txt`: every call with FreeSurfer 8.2.0's answer: the status, both streams, the files it leaves (dates, process numbers, times, names of the machine and of the official build's folder masked; a line that ends in a blank is closed by `<`; of a Python error only the last line). A volume is one line: its type, its size, a hash of its values, the last few of them with their counts; so is a file of numbers by vertex: how many, a hash of the file, the first six, their sum.
- `cases.py`, `cases_longitudinal.py`, `cases_surfaces.py`: the calls and the files they find. The scripts that start large programs run with **stand-ins** in front of FreeSurfer's programs on the `PATH` (small shell scripts: each writes down its call, makes its output files, and fails when the variable `FAIL` names it); their calls `real*` run FreeSurfer's own programs on small made heads.
- `compare.py`: makes the tables, and asks a candidate the same calls.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
P=validation/investigations/freesurfer-small-scripts-probe
scripts/orchestration/boxed.sh 6 python -P $P/compare.py --program longmc --table            # calls/longmc.txt again (seconds: the oracle cache)
scripts/orchestration/boxed.sh 6 python -P $P/compare.py --program longmc --table --call no-lta   # one call, printed
scripts/orchestration/boxed.sh 6 python -P $P/compare.py --program csvprint \
    --candidate '<larmorx> --n-threads 1 --upstream-defects {mode} freesurfer csvprint' [--modes reproduce,fix] [--only 'short*']
```

A candidate that starts its programs by their names on the `PATH` is compared with the stand-ins like FreeSurfer's script; one that does not can only be asked the calls `real*` (`--only 'real*'`) and those that end before a program starts. With several runs `longmc` takes them in the order the file system lists them
(FS-2081), so its calls `many-runs*` may differ from machine to machine. Lines that say how long something took are masked. An official program is never given a debugging option.
