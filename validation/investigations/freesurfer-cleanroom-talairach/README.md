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
$B $P spread               # FreeSurfer's own spread and the limits           -> results/spread.json
$B $P steps --head ds000005-sub-01             # the chain program by program  -> results/steps/
$B $P cases                # failures and synthetic inputs                    -> results/cases/, cases.json
$B $P analyse              # the steps' files read as data (formats, maths)   -> results/analyse.json
$B $P qa                   # recon-all's QA of the log, on cut-down logs     -> results/qa.json
I="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/imgreg.py"
$B $I cases                # imgreg_4dfp on 20 synthetic pairs               -> results/imgreg.json
$B $I model                # the similarity against every number printed (after cases and steps) -> imgreg-model.json
$B $I search               # the local search against a head's printed iterations -> results/imgreg-search.json
$I schedule                # the search's schedule against every log so far   -> results/imgreg-schedule.json
$B $I frame                # compute_vox2vox with odd and even source grids  -> results/frame.json
D="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/downstream.py"
$B $D uchar                # mri_make_uchar after floor-sized changes        -> results/uchar.json
E="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/borders.py"
$B $E gauss ; $B $E lengths ; $B $E points     # beyond the image's faces      -> results/borders.json
A="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/atlasgrid.py"
$B $A sampling             # an atlas on another grid: how it is sampled     -> results/atlas-grid.json
$B $A reach ; $B $A run --program P ; $B $A odd --program P  # P: the clean room's program (below)
```

The clean room judged (spec §6.3; after `heads`, `cases` and `steps`):

```
$B cargo build --release --manifest-path validation/investigations/freesurfer-cleanroom-talairach/candidate/Cargo.toml \
   --target-dir target
C="<workspace>/.venv/bin/python -P validation/investigations/freesurfer-cleanroom-talairach/candidate.py"
$B $C reference            # FreeSurfer's blurred image, last t4 and voxel map per head (work folder)
$B $C trial                # §6.3 items 1 to 9, the verdict                  -> results/candidate.json
$B $C cases                # §2.2's cases through the clean room             -> results/candidate-cases.json
$B $C time                 # both programs in turns, medians of five         -> results/candidate-time.json
                           # (results/command-time.json: --program target/release/larmorx, the command, relay 4)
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
| `spread` | each band's runs (input, header, field of view) against the run on the recorded input, and `talairach_afd` on every transform: displacement of the brain's voxels (recorded `brainmask.mgz`) in MNI305 mm (mean, 95th percentile, largest), the eTIV's relative change (eTIV = 1948106 / det, observed), the limits (spec §6, decided 2026-12-22) |
| `steps` | the chain run program by program, every intermediate file kept (`snap/<n>-<label>/` in the work folder), the final transform against `talairach_avi`'s |
| `cases` | missing, unreadable and unknown arguments, `--log`, `--atlas`, an output in a new folder, zeros, float and short voxels, two frames, another voxel order, 2 mm voxels, a cropped volume, a head moved or rotated in the scanner's space, a 32³ random volume |
| `analyse` | the intermediate files read as data: the Analyze and 4dfp headers and voxel orders, the blur against a Gaussian of the documented half frequency, the t4 file after each registration call, how `compute_vox2vox`'s matrix and the `.xfm` follow from the t4 and the images' geometries |
| `imgreg.py cases` | `imgreg_4dfp` (run, never opened) on designed 256³ pairs: an image against itself, scaled, offset, another image, white noise, masks of other values, a shift, a rotation, a large translation, no mask; the translation grid on seven pairs; the first and last `eta,q`, the grid rows and the t4 written |
| `imgreg.py model` | those numbers, and a head's step-by-step run, against the similarity the spec states (§4.5): the cosine over the frame's lattice points of 5, 9 or 12 mm, trilinear samples, points outside the source left out; the final report's curvatures |
| `imgreg.py search` | the local search the spec states (§4.5), run here from each stage's own t4 file, against every iteration's printed parameters, cuts and count, and the t4 written |
| `imgreg.py schedule` | the schedule's rules (iterations left, `rscale`, the radii's growth, the early end) on every local stage of every log of these probes |
| `imgreg.py frame` | the source's frame from `compute_vox2vox` with the identity t4 for odd and even grid sizes (§4.2) |
| `downstream.py uchar` | `mri_make_uchar` on each head with the recorded transform and with eight transforms moved by the judging rule's floor: its mapping line and its output's bytes (§6.5) |
| `borders.py gauss`, `lengths` | `gauss_4dfp` on random images of odd and even sizes at 1 to 4 mm against the filter the spec states (the ring, the third axis's fading planes, §4.3), every voxel; the padded sizes of 145 grids against the rule |
| `borders.py points` | which lattice points `imgreg_4dfp` compares when the head's grid is smaller than the atlas's or cuts the head (§4.5): every profile printed for the 32³ random volume and the head cropped to 200 planes |
| `candidate.py reference`, `trial` | the clean room (`candidate/`: a program around `crates/larmorx-fs-classic` with recon-all's arguments) on the six heads' seven inputs, the header band, the RAS voxel order and four thread counts, each against FreeSurfer's run on the same input: spec §6.3's items and the verdict |
| `candidate.py cases` | every case of `probe.py cases` through the clean room: exit status, standard output, files left, transform; the differences §8 decides are named |
| `candidate.py time` | elapsed and CPU seconds of `talairach_avi` (one thread at any setting) and of the clean room at 1, 4 and 8 threads, in turns, with the machine's load |
| `atlasgrid.py sampling` | `imgreg_4dfp` with targets of 8 and 4 mm voxels: the target sampled trilinearly at the lattice's points, the mask at one voxel (§4.4); the translation grids' 507 rows |
| `atlasgrid.py reach` | the lattice's extent for 24 source grids of 1 to 12 mm voxels, odd and even: every printed rank and ratio against the rule of §4.5 |
| `atlasgrid.py run` | `talairach_avi --atlas` with a 32³ atlas of 8 mm: refused beside the standard mask, accepted beside a small one with a transform an eighth of the head's size (FS-1736); the clean room beside it, reproduced and corrected |
| `atlasgrid.py odd` | a recorded head cropped to even and odd sizes: the clean room within 0.008 mm of FreeSurfer on each |
