# Wave 3.5's programs: the official programs against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica).

One harness (`harness.py`: the golden cases' official value, the calls on the recorded runs, the Linux-only cases, the timings)
and one short module per program (`mrisp_paint.py`, `mris_curvature_stats.py`, ..., `mri_vol2surf.py`; the tcsh scripts `label_cortex.py`, `pctsurfcon.py`, `vertexvol.py`,
`mri_mergelabels.py`, `fsr_getxopts.py`, whose golden cases are one test, `scripts_golden.rs`). `record.py` makes a program's validation record from
their outputs. The earlier programs of the wave have folders of their own (`fs-autodet-gwstats`, `fs-curvature`,
`fs-jacobian`), with the same commands.

Every official run but the timings goes through the oracle-output cache (one thread unless said; `FS_DISABLE_LANG=1`; never
`DIAG`, `DIAG_NO` or the diagnostic vertex: the harness refuses them).

```
B=<larmorx-freesurfer>; P=validation/probes/fs-cortex/<program>.py
scripts/orchestration/boxed.sh 12 python -P $P --golden --compare $B > golden.log
scripts/orchestration/boxed.sh 12 python -P $P --real $B > real.log
scripts/orchestration/boxed.sh 12 python -P $P --extra $B > extra.log
scripts/orchestration/boxed.sh 12 python -P $P --time $B --json times.json
LARMORX_FREESURFER_BIN=$B scripts/orchestration/boxed.sh 12 python -m pytest -s \
  tests/parity/test_memory_peak.py -k <program> > memory.log
python -P validation/probes/fs-cortex/record.py <program> --replays replays.txt --real real.log --golden-log golden.log \
  --extra extra.log --memory memory.log --times times.json --golden <reproduce sha> --golden-fix <fix sha> \
  --beside "<what else ran>"
```

`deep_cortex.py <larmorx-freesurfer>`: whether the correction of FS-1647 (`mri_relabel_hypointensities`) gives the right labels: the
voxels it changes on every recorded run, their distance to the white surface, their intensity against the head's white matter,
cortex and hypointensities, the ribbon's label and the final segmentation's.

Relay 5's modules: `mri_segstats.py` (the brain volume statistics without their cache; the record `mri_segstats-brainvol`), `mri_volsynth.py`, `dicomread.py` (`mri_convert
--no-dcm2niix`: made-up series, and nibabel's public samples with `--extra`), `register_order.py` (`mris_register`'s two streams in one pipe, line by line), `statistics_overlays.py` (`mris_convert --splitgifti` on files with statistics: FS-394, FS-2145), `rca_surfreg.py` (its golden cases are its own test), and `fft_gain.py <larmorx-freesurfer>` (FS-2006: what the
Fourier smoothing does to a volume of ones, official and port, and how the default compares with the smoothing in space).

A script's streams hold the date, process numbers and the machine: its calls on the recorded runs are compared by status and files, its golden and extra cases with those
parts masked (`tests/scripts_golden/common.rs`). `record.py` makes the record of a script no recorded step runs (`mri_mergelabels`, `fsr-getxopts`) without `--real`, `--memory` and
`--times`.
