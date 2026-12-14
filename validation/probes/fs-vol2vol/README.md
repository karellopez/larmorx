# fs-vol2vol: `mri_vol2vol` against FreeSurfer 8.2.0's official program

**Closed to FreeSurfer clean-room implementers**: the scripts run the replica's example and name
its defect handling (the behaviour is `specs/mri_vol2vol.md`, whose §9 says how a clean room checks
itself).

What it shows: the replica `crates-freesurfer/larmorx-freesurfer-volumes` (`src/mri_vol2vol/`)
gives the official program's results bit for bit with `--upstream-defects reproduce` (exit status,
standard output, standard error, the files written), case by case, and differs by default only
where a defect it corrects is noted. Queue item 3.2-38: part 1 (track A, relay 53), every option's
reading and checks and every linear path; part 2 (relay 54), the morphs and their inverse,
`--filter`, `--gcam`/`--gcam0`, `--spm-warp`, `--map-point`, `--disp` and `--cost`.

## Files

- `check.py --seed <s> --n <n>`: the port's example `fs_vol2vol_probe` generates the cases (the
  fixed ones: the command line's oddities, every check, every registration, method, path and
  option, the v8 scripts' and fMRIPrep's forms; then seeded command lines), each with its files:
  moving and target volumes of several types, geometries and formats, transforms of every kind
  and their failures, and the case's own `fsh/` (`FREESURFER_HOME`: the Talairach subfov and
  MNI152 registrations), `subjects/` (`SUBJECTS_DIR`: `s1`'s `orig.mgz`, `brain.mgz`,
  `talairach.xfm`, `reg.mni152.2mm.dat`, the morphs `talairach.m3z` and `xb.m3z` and `regseg.mgz`;
  `s2`'s smaller `regseg`, `s4`'s of a refused type) and `fsl/` (`FSLDIR`); part 2's morphs (one
  with nodes outside its image and an invalid node), the LTAs of `--gcam`'s chains (conformed for
  `--gcam0`), an SPM warp and an LTA of two transforms; the official `mri_vol2vol`
  (`$FREESURFER_HOME/bin`, by name, `FS_DISABLE_LANG=1`, the licence from `FS_LICENSE`) runs each
  through the oracle-output cache at one thread, **every case in the same folder**
  (`<inputs>/fs-vol2vol/case`: names built from `SUBJECTS_DIR` or `FREESURFER_HOME` are absolute,
  and the cache stores output files as they are; the layout is keyed as an input, `layout.txt`),
  with a 30 s limit; the noise seed it prints (`SynthSeed`, from the clock without `--seed`) and
  `VmPeak` are volatile for the cache (`Policy.volatile`) and masked in the comparison, as `--gcam`'s
  `MRIvol2volGCAM: t=<seconds>`. The port
  runs the cases in both modes; compared line by line with the folder as `<DIR>`, the transforms'
  `# created by` line masked. `SKIP`: `CRASH` (the port's status is one FreeSurfer's build reaches
  by a signal: FS-1178's abort, FS-1179's division by 0, FS-1180's and FS-1181's crashes: the
  official run's unflushed standard output is lost) and `MEMORY` (FreeSurfer's result comes from
  memory contents: FS-931, FS-1184, FS-1185, FS-1187, FS-1192).
  `--golden`: the golden cases' official SHA-256 (`tests/mri_vol2vol_golden.rs`). `--dump <dir>`:
  every line of the three sides. No case sets `DIAG_NO`, and none `--gdiagno` above 0: FreeSurfer's
  licence check prints the licence's lines when the diagnostic number is above 0 (the script
  refuses such a case).
- `real.py --port <larmorx-freesurfer>`: the v8 stream's nine calls per head and fMRIPrep's
  (sMRIPrep's `ApplyVolTransform`) on the six recorded v8 heads, on their own files (the scripts'
  temporary inputs made again by the official `mri_vol2vol`, `mri_mask` and `lta_convert`, in
  `<inputs>/fs-vol2vol-real/`), and on the six recorded classic heads part 2's morphs through
  `mri_ca_register`'s `talairach.m3z`: `norm.mgz` and `aseg.mgz` (nearest) onto the atlas, `norm.mgz`
  through `--gcam`, the morphed `norm.mgz` (made by the official program) back onto the head.
- `record.py`: `docs/validation/freesurfer-mri-vol2vol.{json,md}`.
- `threads_carry.py --port <larmorx-freesurfer>` (relay 62 of track C): `MRIvol2Vol`'s per-thread value vectors on a
  source its samplers refuse (an `MRI_TENSOR` MGH volume), the official program at `OMP_NUM_THREADS` 1, 2, 4 and 8
  (through the oracle-output cache; the sinc calls never cached) and the port at `--n-threads` 1, 2, 4 and 8 in both
  modes: each output's voxel digest, the voxels not 0 and the error lines (`docs/findings/freesurfer-mri-vol2vol.md`
  §7). `real.py` with a wrapper that adds `--n-threads <n>` runs the real calls on threads.

## Results (relay 54: the whole program; the record `docs/validation/freesurfer-mri-vol2vol.md`)

Seed 1, 600 cases: 567 identical with `reproduce`, 33 `SKIP` (16 crashes, 17 memory contents), 0
different; `fix` differs on 138, each with a notice. Seed 2, 1,500 cases: 1,444 identical, 56
`SKIP` (23, 33), 0 different; `fix` differs on 279, each with a notice. The recorded calls,
fMRIPrep's and the classic heads' morphs: 96 on 12 runs, all identical in both modes. Recorded
test: `tests/fs_vol2vol_official.rs` (seed 1, 600 cases, 33 `SKIP`, `9742f37a...`; debug 3.3 s on
Linux, release 14.8 s on the Windows laptop). Golden: 19 cases, `b0853d29...` (official and
`reproduce`), `218b7910...` (`fix`).

    scripts/orchestration/boxed.sh 20 python -P validation/probes/fs-vol2vol/check.py --seed 1 --n 400
    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-vol2vol/check.py --golden
    scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-vol2vol/real.py --port <larmorx-freesurfer>
