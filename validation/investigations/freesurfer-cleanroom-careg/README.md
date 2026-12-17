# freesurfer-cleanroom-careg: the candidate of `mri_ca_register`'s program-level clean room

`candidate/` is a small program over `crates/larmorx-fs-atlas` (larmorx's program-level clean room of FreeSurfer
8.2.0's `mri_ca_register`, written from `specs/freesurfer-mri-ca-register.md`), in its own workspace (never part of
larmorx's build). It takes recon-all's arguments after its own, as the open comparison tool
`validation/investigations/freesurfer-mri-ca-register-compare/` gives them (the spec's §6.5):

```sh
fs-careg-candidate [--upstream-defects fix|reproduce] [--n-threads N] [--stage initial|reg1|reg2|reg3|full] <mri_ca_register's arguments>
```

`--stage initial` writes the initial morph (the affine's placement, §4.3) without registering (for checking the
files' fixed fields); `reg1` to `reg3` stop after that many registrations (`reg1` with the renormalisation) and write
their morph; the thread count is `--n-threads`, else `-threads`, else `OMP_NUM_THREADS`.

Diagnostics outside FreeSurfer's behaviour (environment variables, relay 28): `LARMORX_CAREG_TRACE=1` (a line per
descent step on standard error: kind, step, RMS, change, the end rule's state), `LARMORX_CAREG_FITDUMP=1` (the
renormalisation's fit objective near the scales 0.5 to 1.7), `LARMORX_CAREG_FORCE_SCALE=<label>:<scale>[,...]` (a
label's fitted scale replaced), `LARMORX_CAREG_RENORM_REGISTERED=1` (the renormalisation from the morph after
registration 1, the spec's literal reading, instead of the initial placement FreeSurfer's scales follow).

Relay 29 adds `LARMORX_CAREG_START=<k>:<morph>` (registration `k` from a morph file's positions),
`LARMORX_CAREG_EVAL=<morph>` (with `-N 0`: the energies at a morph file's original and final positions, then the end),
`LARMORX_CAREG_X=MOMTOL|MOMBASE|NOQUAD|UNDOSUB|UNFOLDCLR`, `LARMORX_CAREG_JACSCALE=<f>` (experiments: momentum steps with the searched tolerance, momentum steps of the
base size, the line search's smoothness in full) and, in the trace, each step's move and gradient lengths, its fold
retries and the label nodes per hemisphere.

`tools/` (relay 28): `by_label.py` (a morph's displacement from FreeSurfer's reference per node label, mean and 95th
percentile in the brain, for the tool's work folders or morph paths) and `label_shift.py` (the mean displacement
vector of given labels, current and original positions); `fits.py` (the renormalisation's fitted peaks against
FreeSurfer's recorded run); relay 29: `init_rms.py` (every descent's `init RMS` in FreeSurfer's recorded and band runs
beside candidate logs); relay 31: `pairs.py` (the distances between every pair of a head's morphs, FreeSurfer's and
the candidate's) and `matched.py` (a trial's four runs each against FreeSurfer's run on the same inputs, beside the
spec's §6.3 rule, which measures every run against FreeSurfer's recorded run); relay 32: `first_steps.py` (FreeSurfer
and the candidate with `-levels 1 -N k` and the same options, their `init RMS` lines side by side: where their steps
part) and `fields.py` (two morphs' displacement fields per shell of distance from the brain mask's edge).

Relay 32 added `LARMORX_CAREG_UFLOOR=<f>` (the likelihood direction over `max(|gradient|, f)`) and
`LARMORX_CAREG_X=ONESUB` (one blur sub-level per level); relay 33 removed both: the spec's relay 34 states the causes
(each blur stored in the input's type, bytes for recon-all's input, and the direction normalised only from
`FLT_EPSILON`; at most as many sub-levels as `-levels`), and the candidate follows them. `tools/first_steps.py` now
runs the candidate as it is (with `-levels 1` it runs one sub-level, as FreeSurfer does).

## Build and run (on the reference machine)

```sh
source scripts/orchestration/env.sh      # or the relay's env.sh
cd validation/investigations/freesurfer-cleanroom-careg/candidate
cargo build --release --offline -j 8     # its own Cargo.lock; target in $CARGO_TARGET_DIR
cd -
T=validation/investigations/freesurfer-mri-ca-register-compare/compare.py
scripts/orchestration/boxed.sh 10 python -P $T cli --candidate "$CARGO_TARGET_DIR/release/fs-careg-candidate --upstream-defects reproduce"
scripts/orchestration/boxed.sh 10 python -P $T candidate --head ds000005-sub-01 \
  --candidate "$CARGO_TARGET_DIR/release/fs-careg-candidate" --threads 6 --tag <tag>
```

Every command that runs an original program or uses the oracle cache starts with
`export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the cache's key holds it).

## Results

| Relay | What | Result |
|---|---|---|
| 27 | `cli` (23 cases), `reproduce` | 12 the same; 11 differ: the help's text (8 cases print FreeSurfer's 130-line help, not in the spec yet: the candidate prints its first 8 lines), FS-271 (`-dt`, `-T` alone: FreeSurfer crashes, the candidate ends with its message), FS-273 (101 `-ri`) |
| 27 | `cli`, `fix` | the same 12 apart from the 8 error cases, which differ by FS-01's NUL byte after the C-style error (corrected by default) |
| 27 | the initial morph (`--stage initial`) on ds000005-sub-01 | the header, geometries, type and affine tags, node coordinates and node labels equal FreeSurfer's reference |
| 27 | the whole program on ds000005-sub-01, 6 threads, 516 s (beside other work) | displacement in the brain mean 0.753 mm (band 0.614), 95th percentile 1.857 mm (band 1.599): outside by 23 % and 16 %; labels 99.673 % the same (band 99.716 %), 2 structures below their band (left choroid plexus 0.662 < 0.677, WM hypointensities 0.855 < 0.869); fixed fields equal; no negative node (smallest volume ratio 0.262); label intensities: the same 47 labels, largest difference 3 (FreeSurfer's band 2 to 4); line forms: the 325 forms in order, the same 26 fitted labels |
| 27 | the first `init RMS` and the renormalisation's 44 atlas peak lines | equal to FreeSurfer's printed values (with the prior of an unseen label as `specs/freesurfer-io.md` §132 item 6 gives it) |
| 28 | `cli` (23 cases), `reproduce` | 20 the same; 3 differ as expected: FS-271 (`-dt`, `-T` alone) and FS-273 (101 `-ri`); the help text is now FreeSurfer's (the spec's §2.8) |
| 28 | the descent of §4.7 (relay 29 of the spec: the exact end rule, the search's range and rounds), the momentum factor 0.9 (relay 27 added the whole last move) | ds000005-sub-01: the first descent 35 steps (FreeSurfer 32 recorded; 9, 9, 11 perturbed), the second `init RMS` 0.649 (0.646) |
| 28 | the renormalisation's structures from the initial (affine) placement instead of the morph after registration 1 | FreeSurfer's fitted peaks (`gca=`) reproduced on all but 2 to 3 labels per head (`tools/fits.py`); label intensities largest difference 1, 1 and 3 (before: 3, 11 and 18) |
| 28 | the whole program, 6 threads, beside two other agents (179 to 216 s) | ds000005-sub-01: 0.746 / 2.297 mm (band 0.614 / 1.599), 6 structures below; ds000228-sub-pixar008: 0.738 / 2.237 (0.422 / 1.454), 9 below; ds005003-sub-RS001: 0.581 / 1.755 (0.507 / 1.702), 9 below; all: fixed fields equal, no negative node, the 325 forms, the same 26 fitted labels. OUTSIDE on all three; the left hippocampus (17) below its band on all three |
| 28 | diagnostics | ds000005 with FreeSurfer's 26 fitted scales forced: 0.467 / 1.399 (inside); the two renormalisations (scales equal but for 53 and 54) differ by 0.7 mm after registration 2: the descent is the remaining gap (its momentum phases in the low-smoothness levels run 2 to 3 times FreeSurfer's steps) |
| 29 | the spec's answers 202-206: the renormalisation through the affine's exact map (FS-1482), the fit's grid accumulated in double with the scale stored as a float, the unfolding's exact rounds; §4.4.1's count by the original area; the fold descent | the fitted peaks equal FreeSurfer's on every label of ds000005-sub-01 and ds000228-sub-pixar008, all but one (50: 80.1 / 80.2) of ds005003-sub-RS001; label intensities: largest difference 0 on all three |
| 29 | the whole program, 6 threads, beside two other agents (214 to 232 s) | ds000005-sub-01: 0.799 / 2.549 mm (band 0.614 / 1.599), 3 structures below (17, 18, 77); ds000228-sub-pixar008: 1.053 / 2.873 (0.422 / 1.454), 24 below; ds005003-sub-RS001: 0.470 / 1.386 (0.507 / 1.702) INSIDE, 5 structures below (5, 15, 17 0.852, 31, 62); all: fixed fields equal, no negative node, the 325 forms, the same 26 fitted labels |
| 29 | diagnostics | the clean room's energy at FreeSurfer's final morph of ds000228-sub-pixar008: 0.3964 (after the reset; at its original positions 0.4071 against FreeSurfer's printed 0.4073): FreeSurfer's final state is a lower minimum of the same energy (its four runs end at `init RMS` 0.399 to 0.402, the candidate at 0.425); the `init RMS` sequence stays in FreeSurfer's spread through registration 1 and parts in registration 2. FreeSurfer's `Calls to` lines imply as many searched steps as the candidate's but half the momentum steps (the spec writer's item 207) |
| 30 | the spec's answers 207-208: the gradient's length limit per node (0.3, `-MAX_GRAD`, before the smoothing), the fold descent's lines and label state, §4.4's unknown labels | every descent's `init RMS` within or next to FreeSurfer's spread on the three heads (`tools/init_rms.py`); steps 605, 571, 612 (FreeSurfer 575-636, 484-661, 564-617; relay 29: 788, 852) |
| 30 | the whole program, 6 threads, beside another agent's timing loop (185 to 204 s) | ds000005-sub-01: 0.644 / 1.725 mm (band 0.614 / 1.599), 2 structures below (17 0.940, 18 0.935); ds000228-sub-pixar008: 0.486 / 1.773 (0.422 / 1.454), 2 below (5, 77); ds005003-sub-RS001: 0.509 / 1.624 (0.507 / 1.702: the mean 0.5 % over), 5 below (7, 15, 17, 31, 46); all: fixed fields equal, no negative node, label intensities max diff 0, the 325 forms; unfolding lines 172, 170, 138 (FreeSurfer's recorded 116, 108, 82) |
| 30 | diagnostics (`tools/folds.py`) | registrations 3 and 4 fold about twice FreeSurfer's nodes (unfoldings 86, 85, 69 against 38 to 67) and leave 3,259 to 6,926 cells below 0.2 of the median volume (FreeSurfer 134 to 653); the folds start at a = 64 in the right cortex and Unknown at the brain's surface; an undone step that subtracts its move (`LARMORX_CAREG_X=UNDOSUB`) gives 0.366 / 1.309, 0.631 / 1.745, 0.508 / 1.539 mm with the same folds; no momentum after a folding step (`UNFOLDCLR`) leaves the folds too (the spec writer's items 209, 210) |
| 31 | the spec's answers 209-210: the barrier's original volumes kept from the affine's placement for the whole program (a reset changes the original positions only), the fold descent's last round as the last move, step 11's ranks in single precision | folds in FreeSurfer's range on ds000005-sub-01's four runs: unfoldings 40, 72, 61, 55 (FreeSurfer 54-67), cells below 0.2 of the median volume 198, 81, 63, 148 (FreeSurfer 134-338; relay 30: thousands); steps 616, 633, 608 (FreeSurfer 575-636) |
| 31 | `compare.py trial` (§6.3: four runs per head, recorded and p1-p3, judged by their mean against FreeSurfer's recorded run), the runs at 8 (ds000005 recorded) and 4 threads (the same bytes at any count), beside two other agents | ds000005-sub-01: 0.620 / 1.692 mm (limits 0.614 / 1.599), 1 structure below (18); ds000228-sub-pixar008: 0.444 / 1.564 (0.422 / 1.454), 4 below (44, 63, 72: 2 voxels in one run, 77); ds005003-sub-RS001: 0.562 / 1.759 (0.507 / 1.702), 5 below; FAIL on all three by 1 to 11 %; every run: fixed fields equal, no negative node, the line forms |
| 31 | diagnostics (`tools/pairs.py`, `tools/matched.py`) | each run against FreeSurfer's run on the same inputs: means 0.400 / 1.193 (ds000005, inside), 0.326 / 1.101 (ds000228, inside; label 72's 2 voxels below), 0.630 / 2.296 (ds005003, outside: the candidate's p2 run lies about 1.0 mm from every other run, after an early end of its descent 17, and FreeSurfer's p1 is its own outlier there); all 16 pairs of a candidate run and a FreeSurfer run against FreeSurfer's own 6 pairs: 0.451 / 0.492, 0.370 / 0.356, 0.580 / 0.495 mm. FreeSurfer's perturbed runs cluster away from its recorded run (ds000005: p-p 0.41, ref-p 0.57), so the rule's perturbed runs carry that shift and the implementation's difference together |
| 32 | where the trial's ds005003-sub-RS001 runs part from FreeSurfer's on the same inputs (`compare.py steps`, `tools/init_rms.py`, `tools/pairs.py`) | two basins, decided by registration 1's first descent (a = 256): 22 to 38 steps (FreeSurfer's recorded, p2, p3; the candidate's recorded, p1), or 12 to 14 steps ending by the exact rule (FreeSurfer's p1; the candidate's p2, p3); morphs within a basin 0.25 to 0.42 mm apart, across 0.56 to 0.68; the candidate's p2 run follows FreeSurfer's p1 for 11 descents, then ends registration 2's descent 17 early (about 1 mm from every run) |
| 32 | FreeSurfer's first steps beside the candidate's (`tools/first_steps.py`: `-levels 1 -N k`, `-FIXED`, one term switched off at a time; `tools/fields.py`) | the candidate's first steps lowered the energy faster (one searched step: RMS 0.806 against FreeSurfer's 0.833); not the label, Jacobian or smoothness terms, nor the length limit or the Gaussian's width; FreeSurfer's displacement field is smaller toward the brain mask's edge. The likelihood direction over `max(|gradient|, 0.5)` (a unit vector only where the blurred input's gradient is longer than 0.5 per voxel) fits: field correlation 0.99999, mean difference 0.0045 voxel (0.091 before); the first searched steps 0.832858 / 0.832621, 0.804943 / 0.804798, 0.766092 / 0.765593; neutral on ds000005-sub-01, better on ds000228-sub-pixar008. Also observed: `-A` sets only registrations 1 and 2 (3 and 4 print 256); `-N 1` or `2` runs one blur sub-level |
| 32 | §4.11's options against FreeSurfer (ds000005-sub-01, `-levels 1 -N 1`, `-write_gca`'s atlas compared class by class) | §4.9 step 11 keeps each corrected mean in single precision (48 classes differed, 22 by 0.5 or more; then 27, last bits only); `.gcz` is gzip; `-ri`'s messages, `-RH`'s mapping line, `-VF`'s layout and class means, `-B`, `-scale_smoothness 0` and `-RESET`'s schedule lines as FreeSurfer's; after `-RH` step 11 still differs at 31 nodes holding several label-0 classes (for the spec writer) |
| 32 | `compare.py trial --tag r32e` (the corrected §6.3: each run against FreeSurfer's run on the same inputs; the runs at 4 threads, commit e3c7219b's build) | ds000005-sub-01 PASS 0.425 / 1.188 mm (limits 0.614 / 1.599); ds000228-sub-pixar008 FAIL 0.581 / 2.035 (0.422 / 1.454; its recorded and p1 runs 0.730 and 1.032, 5 structures below); ds005003-sub-RS001 FAIL 0.561 / 1.738 (0.507 / 1.702; 3 below); every run's fixed fields, folds and forms kept. The steps follow FreeSurfer's closely now (registration 1's first 8 steps on ds000005-sub-01's recorded inputs within 1e-4 of its RMS), but single descents still end at another step (a near-tie of the line search's discrete choice before a switch), and each such flip moves a run by 0.5 to 1 mm: relay 31's runs passed 2 heads, these 1 |
| 33 | the spec's answers 213-219 (its relay 34): each blur stored in the input's type (bytes rounded after each pass for recon-all's input) with the likelihood direction normalised only from `FLT_EPSILON` (relay 32's floor removed), §4.5's settings per registration, at most `-levels` sub-levels, §4.9 step 11's means in double with the `FLT_EPSILON` rule and `j` from the ranking after; FS-271's kept names, FS-1486 | registration 1's first searched steps on ds005003-sub-RS001's p2 inputs 0.832640 / 0.832621 (FreeSurfer), 0.804790 / 0.804798, 0.765737 / 0.765593; `-write_gca`'s atlas against FreeSurfer's: 9 classes differ in the last bits (max 1.9e-6; relay 32: 27), after `-RH -NOCEREBELLUM` 44 (max 7.6e-6; relay 32: 31 nodes by 0.5 or more); `-NONEG 2`'s schedule lines as FreeSurfer's; `cli` `reproduce` 20 the same, 3 as expected |
| 33 | `compare.py trial --tag r33b` (§6.3 on seven runs per head: the recorded inputs and p1-p6, each against FreeSurfer's run on the same inputs; the runs at 4 threads, commit 0273f117's build, beside three other agents' work) | **PASS on all three heads**: ds000005-sub-01 0.312 / 0.925 mm (limits 0.621 / 1.656; the user's limits of 2026-12-16, FreeSurfer's six-run average plus its one-sided 95 % margin, 0.616 / 1.617); ds000228-sub-pixar008 0.427 / 1.572 (0.597 / 2.088; 0.550 / 1.998); ds005003-sub-RS001 0.697 / 2.181 (1.089 / 3.356; 0.793 / 2.420); no judged structure below its Dice limit; every run's fixed fields, folds and forms kept. ds005003-sub-RS001's three far runs (about 1 mm) end registration 2's descent 17 elsewhere than FreeSurfer's run on the same inputs, as FreeSurfer's own p4 run does against its recorded run (5 steps against 63) |
