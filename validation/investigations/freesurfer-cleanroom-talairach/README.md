# FreeSurfer's Talairach step, measured as a black box (the clean room's probes)

The Talairach clean room (`talairach_avi` and the programs it runs; a clean room only, the user's decision of
2026-11-12) is written from behaviour: these probes RUN FreeSurfer 8.2.0's programs (never open them: the scripts in
its `bin/` included) on the six recorded heads' `orig_nu.mgz` and on synthetic inputs, and record what they take,
write, print and how their result moves. Their findings are in `specs/freesurfer-talairach.md`; this folder holds the
tools and their results. It holds no FreeSurfer code and no code of Washington University's 4dfp tools.

Every official run goes through the oracle-output cache (`oracle_cache.run`, family `freesurfer`, runners
`fs-talairach-cleanroom-*`), in a memory box. Work folders are under `<workspace>/oracles/inputs/fs-talairach-cleanroom/`
(never committed). Results have the workspace, the home folder, the user and the machine replaced by placeholders.

## How to run

```
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64      # the oracle cache's key holds it
B="scripts/orchestration/boxed.sh 12"
P="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/probe.py"
$B $P help                 # every program's usage text and exit status      -> results/help/
$B $P trace                # strace of one run: programs started, files read  -> results/trace.txt
$P recorded                # the recordings' transforms side by side (no run) -> results/recorded.json
$B $P heads --repeat 2 --tag determinism       # the six heads, two runs each -> results/heads-determinism.json
$B $P heads --seeds 1 2 3 4 5 6 --tag band     # the six perturbed inputs per head -> results/heads-band.json
$B $P heads --moves 1 2 3 4 5 6 --tag pose     # the header moved (rigid)      -> results/heads-pose.json
$B $P heads --shifts 1 2 3 4 5 6 --tag fov     # the field of view shifted     -> results/heads-fov.json
$B $P spread               # FreeSurfer's own spread and the PROPOSED limits  -> results/spread.json
$B $P steps --head ds000005-sub-01             # the chain program by program  -> results/steps/
$B $P cases                # failures and synthetic inputs                    -> results/cases/, cases.json
$B $P analyse              # the steps' files read as data (formats, maths)   -> results/analyse.json
$B $P qa                   # recon-all's QA of the log, on cut-down logs     -> results/qa.json
```

## What each shows

| Command | Shows |
|---|---|
| `help` | the usage texts (`talairach_avi --help`, `mpr2mni305`, `analyzeto4dfp`, `ifh2hdr`, `gauss_4dfp`, `imgreg_4dfp`, `compute_vox2vox`, `avi2talxfm`, recon-all's next step `talairach_afd`, `tal_QC_AZS`) and their exit statuses |
| `trace` | `strace -f -e trace=execve,openat`: the programs a run starts in order with their arguments, the data files it reads (the atlases) and writes |
| `recorded` | the recorded heads' `talairach.auto.xfm` of the classic stream at 4 and 1 threads (identical: the input `orig_nu.mgz` has the same voxels) and the v8 stream's `talairach.xfm` (another method: `mri_synthmorph`) |
| `heads` | `talairach_avi` as recon-all calls it on each head's `orig_nu.mgz` (copied from the classic 1-thread recording) and on six copies with every nonzero voxel moved by ±1 with probability 1/8 each (seeds 1..6, the mri_ca_register trial's design); `--repeat 2`: a second run in the same folder, never cached, its files' SHA-256 against the first (determinism); elapsed and CPU seconds |
| `heads --moves`, `--shifts` | the header moved by a seeded rigid motion (±3°, ±3 mm; the voxels unchanged: the transform should follow exactly), and the voxels shifted by −8..8 whole voxels inside the grid with the header compensating (the same head in the same place, another field of view) |
| `qa` | `extract_talairach_avi_QA.awk` and `tal_QC_AZS` (recon-all's QA, run as black boxes) on a run's log and on cut-down copies: which lines they read |
| `spread` | each band's runs (input, header, field of view) against the run on the recorded input, and `talairach_afd` on every transform: displacement of the brain's voxels (recorded `brainmask.mgz`) in MNI305 mm (mean, 95th percentile, largest), the eTIV's relative change (eTIV = 1948106 / det, observed), the PROPOSED limits |
| `steps` | the chain run program by program, every intermediate file kept (`snap/<n>-<label>/` in the work folder), the final transform against `talairach_avi`'s |
| `cases` | missing, unreadable and unknown arguments, `--log`, `--atlas`, an output in a new folder, zeros, float and short voxels, two frames, another voxel order, 2 mm voxels, a cropped volume, a head moved or rotated in the scanner's space, a 32³ random volume |
| `analyse` | the intermediate files read as data: the Analyze and 4dfp headers and voxel orders, the blur against a Gaussian of the documented half frequency, the t4 file after each registration call, how `compute_vox2vox`'s matrix and the `.xfm` follow from the t4 and the images' geometries |
