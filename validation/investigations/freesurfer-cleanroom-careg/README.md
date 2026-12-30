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
part) and `fields.py` (two morphs' displacement fields per shell of distance from the brain mask's edge); relay 34: `affine_first_steps.py` (the candidate's `-levels 1 -N 1` run under the affine's
last-digit changes, FreeSurfer's realisations' seeds: is a first-step difference systematic or a tie) and
`volume_sides.py` (the trial's volume check per structure across the heads, left against right, beside FreeSurfer's
own differences); relay 35: `label_diff.py` (where the candidate's labels and FreeSurfer's differ for one structure:
26-connected pieces, their size, place and the two morphs there) and `side_shift.py` (the mean signed displacement of
the candidate's morph from FreeSurfer's by side, and the band's the same way); relay 36: `descents.py` (each descent's
`init RMS` and steps, FreeSurfer's runs beside a tag's: where each run pair parts, a window of descents per run, the
step counts per descent over the six heads' 42 runs, the descents that change nothing, each registration's last
energy, the unfoldings, the first-steps values of several tags), `systematic.py` (whether the candidate's seven morphs
are systematically apart from FreeSurfer's seven or only more spread: per node, per node label, per shell from the
brain mask's edge, the radial shift and sampled intensity per run, the morphs' fine-scale roughness),
`label_fits.py` (`mri_ca_label`'s own `-align` fit lines per run against FreeSurfer's on the same inputs, and where a
structure's voxels differ between groups of runs), `parabola.py` (the step search's parabola vertex under several
single-precision formulations) and `trace_steps.py` (the candidate's trace read per descent); relay 37:
`search_rounds.py` (the step search's rounds from a trace: the candidates after each round's best, what stopping a
round at a rise of the RMS saves and whether it changes a round's best).

Relay 37 added `LARMORX_CAREG_PROFILE=1` (the wall time of the program's parts summed over the whole run, on standard
error at its end: the gradient's label term, Jacobian term, terms' pass and smoothing; the search's line, starting and
trial energies; the step's move, unfolding and energy; the descents, the registrations, the program) and
`LARMORX_CAREG_X=FULLSEARCH` (every round of the step search tries every candidate up to its last, as before relay
37's stop at the first rise), and a speed check in the crate's tests (`cargo test --release -p larmorx-fs-atlas --
--ignored --nocapture convolution_speed`: the convolution's register blocks against the row form in turns).

Relay 38: every `LARMORX_CAREG_*` variable is read only in builds with the crate's feature `diagnostics`, which this
candidate has and larmorx itself does not. `tools/trial_chain.sh` makes a trial (the 42 registrations and labellings,
then `compare.py trial`): it runs at most the given number of runs at once, keeps what is complete, and stops with a
`CHAINSTOP` line when a labelling is killed by the memory box or fails (trial r38 first lost 21 of its 42 labellings
that way without a word). Two speed checks in the crate's tests: `lanes_speed` (the barrier's parts, nanoseconds per
node in each vector width) beside `convolution_speed`.

Relay 39 compares with FreeSurfer **node by node, in minutes, without a trial**: two runs with the same directions part only
by their step sizes, so a run of FreeSurfer's of a few steps, or of fixed steps, is a deterministic test. `tools/follow.py`
(`--rounds 1`: the candidate's final morph against FreeSurfer's of the same call, by half of the brain; more rounds: its searched
steps are given FreeSurfer's sizes, found by least squares, until what is left is the difference of the directions),
`step_sizes.py` (FreeSurfer's step sizes from its final morph, to seven digits, beside the parabola's vertex under both orders of
the float products), `label_nodes.py` (the label term's 731 nodes one by one), `halves.py` (the signed mean difference of the
morphs by half of the brain and node by node in the atlas's grid, over trials) and `lean.py` (whether a trial's misses lean to
one side, or the yardstick's: FreeSurfer's runs judged by the same limits, and all runs shuffled together). The candidate's switches
for them: `LARMORX_CAREG_DUMP_STEPS=<folder>` (the positions after every step), `LARMORX_CAREG_STEP_SIZES=<size>,...` (the
searched steps' sizes given), `LARMORX_CAREG_DUMP_LABEL=<file>` (the first label term's nodes before the front-back check),
`LARMORX_CAREG_X=KEEPSUMS` (the label term until relay 39). FreeSurfer's runs, through the open tool (one to thirteen minutes each):

```sh
C="scripts/orchestration/boxed.sh 10 python -P $T experiment --head ds000005-sub-01 --threads 4 --no-label"
$C --tag r39fix3 --extra="-FIXED -N 3" --without=                               # the whole schedule, 126 fixed steps
$C --tag r39momlab --extra="-levels 1 -N 12 -FIXED" --without=-align-after      # the momentum with the label term
$C --tag r39lab0 --extra="-LL 0.2 -J 0 -SMOOTH 0 -A 0 -FIXED -DT 0.5 -MAX_GRAD 1000 -NONEG -1 -levels 1 -N 1" --without=-align-after
python -P tools/follow.py --binary <candidate> --head ds000005-sub-01 --run exp-r39fix3 --rounds 1
```

Relay 36 added `LARMORX_CAREG_TRACE_SEARCH=1` (every trial of the step search, its `dt`, RMS and negative nodes, on
standard error), `LARMORX_CAREG_RENORM_MORPH=<morph file>` (§4.9's renormalisation through that morph's inverse, as
`-L` would map it; with `EXIT_AFTER_INT` and `-N 0` a quick look at the structures a final morph gives) with
`LARMORX_CAREG_RENORM_DUMP=<labels>` (those structures' sizes and histograms on standard error), and
`LARMORX_CAREG_X=PARAB_R35` (relay 35's single-precision formulation of the step search's parabola; removed in relay
37, which has `LARMORX_CAREG_X=PARAB_R36` instead: relay 36's order of the fit and its four sizes, for comparisons).

Relay 35 added `LARMORX_CAREG_BENCH=<repeats>` (a diagnostic: at registration 1's first descent each part of a step
timed alone, medians, on standard error, then the program ends) and `LARMORX_CAREG_X=NOBYTES` (the image sampled
from its `f32` copy instead of bytes: the same values, for timing comparisons).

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
| 34 | the three new heads of §6.3 (the user's decision of 2026-12-17: ds002422-sub-02, ds004173-sub-603309, ds005454-sub-16), seven runs each at 4 threads (the r33b build), then `compare.py trial --tag r33b` on all six heads (rule B, first steps, volumes) | **FAIL on all six heads, by the volumes alone** (`heads passed: 0 of 6`): the displacements inside on every head (mean of seven / limit, mean and 95th percentile: 0.312 / 0.634 and 0.925 / 1.667; 0.427 / 0.581 and 1.572 / 2.121; 0.611 / 0.746 and 2.026 / 2.627; 0.430 / 0.823 and 1.285 / 2.313; 0.697 / 0.874 and 2.181 / 2.685; 0.401 / 0.435 and 1.038 / 1.191 mm), no judged structure below its Dice limit, the first steps within 3e-4 on all six, all 42 runs keeping the fixed fields, no negative node and the forms; 18 of 215 volume checks outside (a program as good as FreeSurfer: about 19 by chance), 1, 5, 6, 1, 1 and 4 per head. Outside on two heads: labels 2, 3, 13, 17 and 26, all left; 14 of the 18 misses are left structures: FreeSurfer's own six differences are smaller on the left (its left limits tight), the candidate's about even on both sides (`tools/volume_sides.py`) |
| 34 | ds005454-sub-16's first step (relative 1.64e-4, the largest of six; `tools/affine_first_steps.py`) | systematic: the candidate's value under the affine's six last-digit realisations moves by 9e-6 (FreeSurfer's by up to 2.7e-5), about 1.5e-4 apart; not the renormalisation (its printed fits equal FreeSurfer's), the label energy or the smoothness along the line; registration 1's first step itself |
| 34 | §4.7's exact rule, item 2: a step with `c <= 0` is never improving (the clean room's bug, fixed in 528b2afc) | an undone searched step after an undone momentum step had repeated, identical and undone, to the 500th step (ds002422-sub-02 p1 and p6: 1,040 and 951 gradients, 17 and 23 min at 4 threads); fixed: 547 gradients, the same morph and label intensities (content) as before |
| 34 | §7's timing (`compare.py speed`, ds000005-sub-01, FreeSurfer 8.2.0 and the candidate in turns, commit 528b2afc's build; beside two other agents' work, load 8 to 55) | 1 thread: FreeSurfer 4,067.0 s, the candidate 848.1 s (**4.80 times as fast**); 4 threads: 1,903.6 s and 262.0 s (**7.27 times**, medians of 3); 8 threads: 1,819.6 s and 181.9 s (**10.0 times**, medians of 3) |
| 35 | §4.8 step 2's fill: every untrusted label node filled again in every pass until the largest change is below 0.05 (the clean room filled each node once; the spec's text), commit 43043ac3 | the first steps (`-levels 1 -N 1`, the first two values' largest relative difference, r33b to r35b): ds000005-sub-01 4.6e-5 to 1.2e-5, ds000228-sub-pixar008 3.0e-5 to 2.7e-5, ds002422-sub-02 5.5e-5 to 0.0, ds004173-sub-603309 7.4e-6 to 5.3e-5, ds005003-sub-RS001 2.6e-5 to 1.2e-6, ds005454-sub-16 1.6e-4 to 1.0e-5 (relay 34's item 228: on that head 135 of 731 label nodes are refilled at the first gradient) |
| 35 | `compare.py trial --tag r35b` (six heads, seven runs each at 4 threads, beside two other agents' work; §6.3 item 11, the whole-trial rule) | **3 of 6 heads pass every check** (r33b: 0): ds000005-sub-01 0.289 / 0.792 mm, ds005003-sub-RS001 0.556 / 1.841, ds005454-sub-16 0.329 / 0.908; ds002422-sub-02 0.563 / 1.839, 3 structures with a miss (2, 3, 63); ds004173-sub-603309 0.506 / 1.494, 1 (26); ds000228-sub-pixar008 0.574 / 1.903 (limit 0.581 / 2.121), 12 (2, 3, 18, 41, 44, 46, 51, 58, 60, 63, 77, 85). **Whole trial FAIL** by one part: 12 structures with a miss on ds000228-sub-pixar008 where 11 are allowed (its left white matter 2,000 to 2,800 mm³ more than FreeSurfer's in three of seven runs, and two runs in another basin, 0.80 and 0.83 mm); every other part passes (no head outside rule B, no structure missing on four or more heads, the first steps and every run's own checks). **The left-sided difference is gone**: volume misses left 6, right 7, midline 2 (r33b 14, 3, 1); one run at a time against the band 0.075 / 0.063 / 0.060 (r33b 0.104 / 0.051 / 0.048; FreeSurfer's own runs with the affine's last digit changed 0.051 / 0.050) |
| 35 | bit-exact speed changes (FREE: layout and order; commits 0b8b8951, a46c6424): the search's starting energy with the line's smoothness sum, buffers kept between steps, the image sampled from bytes when every voxel is one, trial positions computed where read, the Jacobian term slab by slab (each parallelepiped once), the exponentials batched per slab (`exp_in_place`, exactly `exp`'s bits) | the morph's and the label intensities' content the same as r35b's on ds000005-sub-01's recorded, p1 and p2 inputs; golden hashes unchanged; unit tests of the fill and of the batched exponentials' bits |
| 35 | §7's timing (`compare.py speed`, ds000005-sub-01, FreeSurfer 8.2.0 and the candidate in turns under the timing lock, 2026-12-21 03:54-10:08, the build of a46c6424 (the fill and every bit-exact change); beside two other agents' work and the orchestrator's merge checks, load 7 to 21) | 1 thread: FreeSurfer 5,881.6 s, the candidate 611.6 s (**9.6 times as fast**, one turn each); 4 threads: 2,831.8 s and 207.6 s (**13.6 times**, medians of 3); 8 threads: 2,351.1 s and 130.8 s (**18.0 times**, medians of 3). FreeSurfer's own times were 24 to 45 % longer than in relay 34 (heavier load beside it); the candidate's 21 to 28 % shorter (611.6 / 207.6 / 130.8 s against 848.1 / 262.0 / 181.9: the fill makes fewer steps, 585 gradients where 706, and the bit-exact changes). Against relay 34's FreeSurfer times instead: 6.6, 9.2 and 13.9 times |
| 36 | where ds000228-sub-pixar008's trial runs part from FreeSurfer's (`tools/descents.py`, `systematic.py`, `label_fits.py`, `trace_steps.py`; behaviour only) | the two far runs (`p2`, `p6`, 0.80 / 0.83 mm) end registration 2's descent 18 (averages 16, sigma 0.5) after 15 / 25 steps by §4.7's exact rule (a second momentum step raised the RMS), where FreeSurfer's nine distinct runs take 45 to 109, and never come back (last `init RMS` 0.4127 / 0.4079 against FreeSurfer's 0.3989-0.4047); the large volume misses come from `mri_ca_label`'s own `-align` fits: FreeSurfer's ten runs on this head print the same four cerebral fits, while `p2`, `p5`, `p6` print the left cortex at 1.12 instead of 1.10 (left white matter +2,001 / +2,797 / +2,372 mm3, 1,489 voxels in 812 small pieces over the left hemisphere) and `p3` the right cortex's second pass at 1.02 (right white matter -4,866); `mri_ca_register`'s own renormalisation lines equal FreeSurfer's in every run. No systematic morph difference on any of the six heads (per node, the mean of seven candidate morphs minus FreeSurfer's seven within noise: ratio of means 0.59 to 0.97, no node beyond three noise, every shell from the mask's edge below 1; the cortex's radial shift t 0.09 to 0.72); the candidate's own spread larger on ds000228 only (0.500 against 0.384 mm). Two systematic step differences: registration 4's first level-1 descent (FreeSurfer 2 steps that change nothing in 21 of 42 runs, the candidate 1: a null step's change of a few last bits in FreeSurfer) and registration 1's descent 10 (long, 7+ steps, in 13 of 42 candidate runs against 3 of 42) |
| 36 | the step search's parabola (§4.7) in single precision: a deterministic comparison with FreeSurfer (`compare.py experiment`, ds004173-sub-603309's recorded inputs, `-tol 0.25 -SMOOTH 40 -A 1 -levels 2` without `-align-after`), the candidate's step-search trace, `tools/parabola.py` | the vertex is often extrapolated beyond the five pairs, where the normal equations are ill-conditioned in single precision: the same pairs give 2.39 to 2.77 under plausible formulations (2.63 exactly). Relay 35's formulation (rows from `f32` dt, `inv (X'y)`): registration 4's descents 6 to 8 at 6.0e-4 to 7.8e-4 from FreeSurfer's `init RMS`, one step count apart; the rows rounded from the double products and the pseudo-inverse's float products (`inv X'` then `y`, `specs/freesurfer-maths.md` §8.1, §8.8, §17), commit 63c05b39: every step count as FreeSurfer's, 2.8e-5 to 4.8e-5. With it the descent-10 pattern is gone (descent 10's steps 4, 2, 3, 2, 4, 4 on the six runs where they were 10, 5, 10, 10, 12, 11; FreeSurfer 4, 4, 2, 2, 2, 3) and the first steps (`-levels 1 -N 1` and `-N 2`, six heads) come closer to FreeSurfer's: every value's mean relative difference 4.39e-5 to 3.35e-5 |
| 36 | `compare.py trial --tag r36` (a fresh whole trial after the parabola's formulation: six heads, seven new runs each at 4 threads, commit 63c05b39's build, beside the orchestrator's merge checks and this relay's gates; §6.3 item 11) | **WHOLE TRIAL PASS** (r35b: FAIL by one structure on ds000228): structures with a miss per head 1, 3, 5, 1, 2, 0 (at most 11; r35b 0, 12, 3, 1, 0, 0); no structure with a miss on four or more heads (2 and 28 on two each); every head within rule B and the wide limit: ds000005-sub-01 0.454 / 1.213 mm (limits 0.634 / 1.667), ds000228-sub-pixar008 0.354 / 1.202 (0.581 / 2.121), ds002422-sub-02 0.566 / 1.836 (0.746 / 2.627), ds004173-sub-603309 0.427 / 1.194 (0.823 / 2.313), ds005003-sub-RS001 0.570 / 1.850 (0.874 / 2.685), ds005454-sub-16 0.291 / 0.785 (0.435 / 1.191); no structure below its Dice limit; first steps 6 of 6; every run's fixed fields, folds and line forms kept. Heads passing every check alone: 1 of 6 (ds005454; the others by 1 to 5 volumes). Misses by side left 8, right 3, midline 1 (`asymmetry.py`: P(left >= 8 of 12) 0.053 for a program as good as FreeSurfer); one run at a time against the band, left 0.077, midline 0.063, right 0.057 (FreeSurfer's affine runs 0.051, 0.028, 0.050). Three ds004173 runs lie 0.10 to 0.14 mm from FreeSurfer's on the same inputs |
| 37 | where the time goes (`LARMORX_CAREG_PROFILE=1`: the parts' summed wall times on standard error at the end), ds000005-sub-01 recorded, 4 threads, r36's build | 219 s under load 12: the step search's trial energies 37 %, the gradient's terms' pass 19 % (its Jacobian term 6.5 %), the energy after each step 11 %, the smoothing 11 %, unfolding 6 %, moving and counting folds 4 %, the line's smoothness 3 %, the label term 2 % |
| 37 | bit-exact speed changes (FREE: layout, grouping and order of independent work; commits 060c46f1, 5a960a9d, 3299246f, 40a0b130, 918fb286): the smoothness sums by component four nodes at a time (`src/smooth.rs`); the energy slab by slab, the line's positions once per node into a ring of three planes, the volumes row by row and the barrier's arguments as selects; the search's starting energy with the barrier sum of the energy just computed at the same positions; negative nodes counted row by row; the smoothing's components converted in one pass, its x and y convolutions in register blocks; buffers kept between calls; slab chunks by thread count; the blurred input's gradient with each axis's part computed once; the saved positions swapped, not copied; the unfolding's dilation on threads | the morph's and the label intensities' content the same as the r36 trial's runs on ten runs of six heads (`same34.sh`); golden hashes unchanged; unit tests of each form against the plain one (select forms, register blocks, shared gradient, dilation). Whole runs side by side at the same time (4 threads each, ds000005 recorded, load 14 to 22): r36's build 311.0 s, relay 37's 271.2 s (**-12.8 %**) |
| 37 | the step search's rounds (`tools/search_rounds.py` on a trace, ds000005 recorded) | 206 of 641 steps searched; 11.5 round candidates per searched step, 3.8 of them after their round's best; stopping a round at its first rise of the RMS saves 24.7 % of the round candidates (18 % of the trial energies) and changes the best of no round in the trace's nine digits; one round is flat in those digits before its best, where a rise in the last bits can stop it (next row) |
| 37 | a round of the step search stops at its first rise of the RMS (FREE: the line search; `LARMORX_CAREG_X=FULLSEARCH` keeps every candidate; commit 810e8e9d), `compare.py trial --tag r37` (a fresh whole trial, six heads, seven runs each at 4 threads, 2026-12-22 09:14-12:12, on a busy machine, load 25 to 170; §6.3 item 11) | **WHOLE TRIAL PASS**, so the stop is kept: structures with a miss per head 1, 3, 5, 1, 2, 0 (at most 11); every head within rule B and the wide limit; none on four or more heads; first steps 6 of 6 (largest 4.42e-5); every run's own checks kept; heads passing every check alone 1 of 6. Misses by side left 8, right 3, midline 1 (P(left >= 8 of 12) 0.053); one run at a time against the band, left 0.077, midline 0.060, right 0.063 (FreeSurfer's affine runs 0.051, 0.028, 0.050). **This is not a second independent pass**: 41 of the 42 runs give r36's morph and label intensities to the last bit. The one that does not, ds004173-sub-603309 `p3`, goes from 0.750 / 1.942 to 0.992 / 2.590 mm (the head's mean 0.427 to 0.462, limit 0.823) and gives r36's morph again with `FULLSEARCH`: at its 33rd step the RMS is flat to nine digits over the first four candidates (0.717736468 to 0.717736467), a rise in the last bits stops the round at the second, and the step is null where the full round moves the nodes by 4e-5 on average; the runs part from there |
| 37 | the step search's parabola in FreeSurfer's order (§4.7 item 3, a MUST since the spec's relay 38, from the source: `M^-1 (X' y)`, not relay 36's `(M^-1 X') y`; the four sizes as `d - 0.2 d`, `d - 0.4 d`, `d + 0.2 d`, `d + 0.4 d` in double; the vertex in double), commit 24b713d5 | nine five-pair sets (eight searched steps of ds004173-sub-603309 and the spec's exact parabola) give the bits of FreeSurfer's own float matrix functions (`freesurfer-mri-ca-register-compare/parabola.py`), in both orders: a unit test. First steps 6 of 6 heads within 3e-4 (largest 5.27e-5). Relay 36's deterministic comparison again (ds004173-sub-603309, `-tol 0.25 -SMOOTH 40 -A 1 -levels 2`): with `-N 1` all eight `init RMS` within 2.4e-6 of FreeSurfer's, with `-N 2` every step count as its, registration 4 at 1.3e-5 to 8.6e-5; without `-N` one descent takes 4 steps where FreeSurfer takes 3, values 4.1e-5 to 7.8e-5 (relay 36's order: every count the same, 2.8e-5 to 4.8e-5). The 36 first-steps values' mean relative difference: 4.13e-5 (relay 36's order 3.35e-5, relay 35's 4.39e-5). These black-box figures lean slightly to relay 36's order, but they cannot tell the two apart: the vertex moves by percents with the last bits of the RMS values, which differ from FreeSurfer's anyway; the order is the source's |
| 37 | §7's timing of r36's build (63c05b39; `compare.py speed`, ds000005-sub-01, both in turns at the same thread count under the timing lock, 2026-12-22 08:05-17:11), **a busy-machine figure** (nine agents, gates and a trial beside it, load 10 to 170) | 1 thread: FreeSurfer 9,464.6 s, the candidate 1,350.6 s (7.0 times as fast, one turn each); 4 threads: 3,839.6 and 320.1 s (12.0 times, medians of 3); 8 threads: 3,236.7 and 206.9 s (15.6 times, medians of 3). The quiet machine's figure is still to be made |
| 38 | the parabola in FreeSurfer's order (row above), `compare.py trial --tag r38` (a fresh whole trial, six heads, seven runs each at 4 threads, 24b713d5's build, 2026-12-22 15:22 to 2026-12-23 00:18, on a busy machine; 21 labellings killed by the memory box made again on the kept morphs, `tools/trial_chain.sh`; §6.3 item 11) | **WHOLE TRIAL PASS**: structures with a miss per head 2, 4, 5, 4, 1, 2 (at most 11); every head within rule B and the wide limit (means 0.398, 0.391, 0.555, 0.617, 0.509, 0.346 mm); none on four or more heads (2 on three: one head short of the limit; 26 on two); first steps 6 of 6; every run's own checks kept. No head passes every check alone (r37: 1). All 42 runs differ from r37's, so this is a trial of its own. **Not in the verdict, but to be watched**: the misses lean to the left again, 11 left, 5 right, 2 midline (of the 17 volume misses 11 are left, which a program as good as FreeSurfer gives with probability 0.037); one run at a time against the band 0.098 left, 0.079 midline, 0.044 right (r37 0.077 / 0.060 / 0.063; FreeSurfer's affine runs 0.051 / 0.028 / 0.050) |
| 38 | the program as a command, `larmorx freesurfer mri_ca_register`, and `lx.freesurfer.mri_ca_register` (`docs/api/freesurfer-mri-ca-register.md`) | the 23 command lines of §6.6: FreeSurfer's exit status and output in `reproduce`, but for its two crashes and the table it writes past (FS-271, FS-273); recon-all's call gives the trial's morph byte for byte; peak memory 876 MiB, FreeSurfer's 1,277 |
| 38 | the loops in the copy compiled for AVX2 or AVX-512 (`larmorx_core::wide`), and work not done twice (FREE; the same bits): the barrier, its direction, the smoothness sums and the convolutions a row at a time; a column's inputs packed before it is convolved; the likelihood's nodes in lists with their class's numbers; the unfolding's rounds on the folded nodes and their neighbours instead of the whole grid; the folds along a line looked for without writing the positions; the input's two blurs made once instead of 48 times | the morph's and the intensities' content the same as trial r38's on ds000005 recorded, ds002422 `p1`, ds005003 `p2` and ds005454 `p3`. Whole runs side by side at the same time (ds000005 recorded, 4 threads each, load 69 to 88): relay 37's build 888.8 s, this one 456.6 s (**1.95 times as fast**). Per part, summed: trial energies 241 to 125 s, the gradient's terms 198 to 104, the energy after the step 121 to 60, the smoothing 104 to 66, the unfolding 86 to 13, the line 35 to 18 |
| 38 | what the vectors give, one thread, `lanes_speed` (ns per node, a busy machine) | the barrier whole 26.7 ordinary, 13.4 AVX2, 11.9 AVX-512; its direction 44.7 / 27.3 / 16.5; negative nodes 6.5 / 2.8 / 2.4. Not helped: the samples and the image's gradient (eight voxels gathered per node), the label term's search along a line (branches), moving the positions (memory) |
| 39 | the left lean of trials r36 to r38 (misses left / right / midline 8 / 3 / 1 and 11 / 5 / 2), three questions (`tools/lean.py`, `tools/halves.py`) | **the yardstick**: the left limits are tighter (0.78 of the right ones), but FreeSurfer's other pairs of runs miss as often on both sides by them (0.084 left, 0.089 right); **chance**: with the candidate's 21 runs (r35b, r36, r38) and FreeSurfer's nine shuffled together per head, a lean of +11 or more in 15 % of 2,000 draws (+0.5 +- 9.8; the misses come in clusters and all trials share one band and seven reference runs), 35 % when every run is paired with every other; the left misses are not more than expected (25 against 29.3), the right ones fewer (14 against 28.8); **the morphs**: no half drifts (lateral +0.003 / +0.007 mm, front +0.025 / -0.022, up -0.011 / +0.008, \|t\| at most 1.7 over the heads; FreeSurfer's own runs differ by 0.03 to 0.28 mm), node by node in the atlas's grid 1.7 % left and 1.0 % right of the nodes with \|t\| > 4 against 1.4 % (at most 2.7 %) for the other sign patterns |
| 39 | the label term node by node (`tools/label_nodes.py`; FreeSurfer's run of one unsmoothed fixed step, whose file holds each node's direction), six heads, 731 label nodes each | **a mistake of the clean room, two parts, corrected**: a node the outlier step removes loses what the search had added to its gradient (the spec did not say so), and in the front-back check along z a neighbour that has just gone is no label node any more (the spec's "the same"). Before: 26, 15, 10, 9, 12, 3 nodes apart by up to 1.2 voxels (38 left, 37 right; their summed size 21.3 left, 16.7 right); now none, every node of the grid within 4e-4 voxel |
| 39 | FreeSurfer's final morph against the candidate's, the same call, no help (`tools/follow.py --rounds 1`), ds000005-sub-01, mean over the brain's nodes left / right | **the whole schedule in fixed steps (`-FIXED -N 3`: four registrations, every level and blur, the renormalisation, the resets; 126 steps) 1.4e-5 / 1.2e-5 mm**, the file's float digits; the label term with momentum (24 steps) 1.3e-5 / 1.1e-5; with the step search 1.2e-5 / 0.9e-5 after 2 steps per registration (0.44 / 0.48 before the correction), 1.8e-5 / 1.0e-5 after 5 (20 steps), 8e-4 / 5e-4 after 7, 0.05 / 0.06 after 12: from there a last float digit of an RMS value moves the parabola's vertex |
| 39 | the parabola's order (§4.7 item 3), one step of registration 1 alone (`-LABEL 0 -levels 1 -N 1` without `-align-after`), FreeSurfer's size read from its morph by `tools/step_sizes.py` | FreeSurfer's 254.287173; the spec's order gives 254.28716 with the five values one or two last digits away from ours, relay 36's order cannot (254.190 to 254.200 within three digits): **the spec's order is FreeSurfer's**; with the corrected label term the vertices of ds000005 and ds002422 are FreeSurfer's to seven digits (262.0345, 237.3486, 153.3585; 172.0861, 265.4164) |
| 39 | the unfolding and the barrier the same way: large fixed steps (`-DT 1`, moves of 2.2 to 2.4 mm), folds allowed (`-NONEG 0 -DT 2`: five unfoldings of 3 to 12 rounds) | 1.2e-5 / 1.0e-5 and 1.5e-5 / 1.1e-5 mm. With `-FIXED -N 3 -DT 1` on the whole schedule (104 steps, folds, undone steps) FreeSurfer's log line for line but for the last digit of some energies, the morph 5.2e-3 / 5.4e-3 mm. These runs are the parity suite's `path-*` cases |
| 39 | speed, the same bytes (each build against the one before it, side by side at 4 threads each, a busy machine at load 60 to 99, so first estimates): a round of the step search looked for from the last search's best on (432 of 432 searches of two whole runs find the full scan's best, with half the candidates); each slab of the gradient made once in the cache, the label term's nodes instead of the grid; a searched step's energy taken from its search, folds looked for only where an energy counts a negative node | 330 to 306 s, 346 to 324 s, 323 to 308 s on ds000005-sub-01: about a fifth together |
| 39 | single precision (`src/barrier.rs`: the barrier and its direction relative to the grid the registration starts from, eight nodes at a time; the direction, the moves and the momentum as FreeSurfer keeps them, the positions in double), with r39's changes, checked node by node against FreeSurfer | the same agreement on the five deterministic runs of ds000005-sub-01 (mean 1.5e-5 to 1.7e-5 voxel, the file's digits), five searched steps per registration included. One thread, in turns at load 33: a gradient 218 to 175 ms, a trial energy 28 to 20 ms; a whole run at 4 threads side by side 112 to 97 s (load 35). The program of trial r40 |
| 39 | `compare.py trial --tag r39` (a fresh whole trial of relay 38's changes of the last bits, still with the former label term; six heads, seven runs each at 4 threads, 2026-12-23 00:18 to 06:26) | **WHOLE TRIAL PASS**: structures with a miss per head 2, 4, 8, 2, 2, 5 (at most 11), none on four heads or more; mean displacements 0.471, 0.347, 0.658, 0.507, 0.715, 0.373 mm, every head within rule B; first steps 6 of 6. Left / right / midline 13 / 6 / 4; one run at a time 0.095 / 0.083 / 0.091. The four trials together lean +17 to the left against +1.1 +- 12.9 when all runs are shuffled (P 0.12). The program with the corrected label term and single precision is trial r40's |
| 41 | `compare.py trial --tag r40` (a fresh whole trial of the program with the corrected label term and single precision, f3ba1291e; six heads, seven runs each at 4 threads, 2026-12-23 06:28 to 12:31) | **WHOLE TRIAL PASS**: structures with a miss per head 3, 5, 7, 1, 3, 3 (at most 11), none on four heads or more; mean displacements 0.422, 0.399, 0.556, 0.409, 0.656, 0.406 mm, every head within rule B; first steps 6 of 6. Misses left / right / midline 9 / 9 / 4: the left lean of trials r36 to r39 is gone |
| 42 | `compare.py trial --tag r44` (a fresh whole trial after `mri_ca_label`'s clean room had found FreeSurfer's precisions in the shared renormalisation: the atlas the program registers to is FreeSurfer's to the last bit now, and ds002422 and ds004173 take another path than in r40; 78790a93c; six heads, seven runs each at 4 threads, 2026-12-24 00:38 to 02:32). **The labels by larmorx's `mri_ca_label`** (`LABELLER` of `tools/trial_chain.sh`; seconds a run instead of half an hour), FreeSurfer's program on two runs chosen before the trial began, ds002422-sub-02 recorded and ds004173-sub-603309 `p4`: the two programs' labels, intensities and output are the same there | **WHOLE TRIAL PASS**: structures with a miss per head 3, 5, 1, 1, 3, 3 (at most 11), 2 and 28 on two heads, none on more; every head within rule B (means 0.422, 0.399, 0.452, 0.412, 0.656, 0.406 mm); left / right / midline 7 / 6 / 3; first steps 6 of 6, on ds000005 every printed digit FreeSurfer's |
| 42 | `compare.py trial --tag r45` (the whole trial again, the program having changed once more: the old peak of a too bright pallidum or putamen is a single-precision number, found with `mri_ca_label` and an atlas computed by the FLASH equation; the rule is reached on ds002422 and ds004173; 506ad8317; six heads, seven runs each at 4 threads, 2026-12-24 04:00 to 06:18). The labels by larmorx's `mri_ca_label`, FreeSurfer's program on two other runs chosen before the trial began, ds002422-sub-02 `p5` and ds004173-sub-603309 `p2`: the two programs' labels, intensities and output are the same there | **WHOLE TRIAL PASS**: all 42 morphs are r44's, bit for bit (no scale of these runs changes in single precision), so every figure of the row above holds; first steps 6 of 6 |
| 50 | `compare.py trial --tag r50c` (the whole trial again with FreeSurfer's arithmetic step by step: every sum, sample and size in the precision FreeSurfer has it in, "To the last bit" below; 3fa8273d2; six heads, seven runs each at 4 threads, 2026-12-29 13:09 to 13:59). The labels by larmorx's `mri_ca_label`, FreeSurfer's program on two runs chosen before the trial began, ds005003-sub-RS001 `p6` and ds000228-sub-pixar008 `p1`: the two programs' labels, intensities and output are the same there | **WHOLE TRIAL PASS**: **40 of the 42 morphs are FreeSurfer's, every node to the last bit** (r45: none); the two others are of ds004173: as recorded, 123,418 nodes at most 0.00055 voxel other; `p1` 0.04 mm on average (limit 0.82). No structure below its Dice limit, 215 of 215 volumes within theirs; first steps 6 of 6, every digit |

## The options recon-all does not use (relay 47)

`small.py` runs `mri_ca_register` on an atlas of 64³ voxels and small heads of plain arithmetic (those of
`../freesurfer-cleanroom-calabel/small.py`), FreeSurfer's official program beside a candidate, about a second a run:
129 command lines for the inputs, masks, earlier morphs, changes of the atlas, terms, schedules, several images, output
names, the ventricles registered first and squeezed nodes (`made.py` makes those heads, their atlas and that morph). The
steps are of a fixed size, so that nothing depends on a search's last digits and the two morphs can be compared node by
node; where a node may lie a last place away, `LAST` says how far.

```sh
python -P small.py --candidate <candidate> --mode reproduce --jobs 3 --show
python -P small.py --candidate <candidate> --mode fix --only 'two-.*'
```

They are the parity suite's `small-*` cases. With `reproduce` all of them are FreeSurfer's: the exit status, every line, every
file, and since 2026-12-29 the morph byte for byte too, but for the cases that `LAST` names (a last place or two of single
precision; `ventricles` 0.008 voxel).

`tools/options/` holds the trials that found the methods, one a script; `trials.py` runs either program on made
atlases, heads and morphs and has the energies and directions in numpy. They need `CANDIDATE` (the candidate's path) and
`WORK` (a folder for their files), and print the measured numbers beside the expected ones:

| Script | What it shows |
|---|---|
| `likelihood_point.py`, `likelihood_window.py`, `likelihood_places.py`, `likelihood_faces.py`, `likelihood_classes.py`, `likelihood_distance.py` | `-LIKELIHOOD`'s direction: the slope of the distance to the class's mean in a window blurred by itself; its size, its centre, the image's faces |
| `distance.py`, `distance_area.py`, `area_rule.py` | `-DIST` and `-area`: energies and directions |
| `edges.py`, `edges_check.py` | ... at the nodes that have no volume (hidden without averages, as the faces take their inner neighbour's direction) |
| `map_term.py`, `two_images.py` | `-MAP`; the likelihood of two images |
| `points.py`, `points_sides.py`, `lobe.py`, `relabel.py` | `-TWM`, `-TL`, `-RELABEL` |
| `second_pass.py`, `new_start.py` | `-align`: the second pass; the new linear start's numbers (its method: the specification's §4.13) |
| `uncompress_steps.py`, `relief.py` | `-uncompress`: the ways to its step sizes tried before §4.12 told the one; the rounds of both programs beside each other |
| `ventricles.py`, `ventricles_faces.py` | `-bigventricles`, level by level; the faces keep their own direction |
| `missing_values.py` | every option without its value: FreeSurfer's crash, or what it goes on with |

## The three options on whole heads (2026-12-27)

FreeSurfer's program through the oracle-output cache (`compare.py experiment`, tags `align1`, `bigA`, `bigB`, `bigfull`, `uncompress`), larmorx with `reproduce`:

| Call | Head | larmorx beside FreeSurfer |
|---|---|---|
| `-align -LEVELS 1 -N 1 -FIXED` | ds000005-sub-01 | every line of the new start, the label intensities and the RMS the same; nodes 0.00007 voxel away on average, below 0.0005 at the farthest |
| recon-all's whole call with `-uncompress` | ds002422-sub-02 | three runs of larmorx lie 0.49 to 0.52 voxel in the brain from FreeSurfer's, 0.17 to 0.41 from each other: a little more than its own spread (FreeSurfer's with this option is not measured); the option itself moves FreeSurfer's nodes by 1.10. Reliefs: FreeSurfer 83, larmorx 108 to 161. 282 s against 1 h 23 min on four threads (a first estimate) |

`-bigventricles` has its own section below: what relay 48 measured there held a mistake.

`tools/calls.py` compares any call on a copy of a recorded head and changes the affine's last digit beside it. Two calls it explains (ds000005-sub-01, fixed steps):
`-GSMOOTH 2 -S 1 -B 1 -USEVAR -A 4 -N 4` (two nodes of white matter 0.004 and 0.002 voxel from FreeSurfer's) and `-EXAMPLE ... -A 1 -N 4` (1,915 nodes round the
hippocampi, up to 1.4 voxels): larmorx moves the same nodes as far when a last digit of the affine changes (2 of 2; 1,825 of 1,915). Up to there the two agree to
0.00006 voxel; then the label term's search, or the sign of a slope that is all but flat, is decided by a last bit.

## `-bigventricles` inside FreeSurfer's own spread (2026-12-28)

On whole heads larmorx's morphs lay further from FreeSurfer's than FreeSurfer's runs from each other, although every made head agreed: the
made heads have their nodes on whole places and every class trained. The first difference stood at 4,096 averages, as `-MIN_AVGS` showed: 48
directions against 43, 0.457 voxel, while three runs with other digits agreed to 0.001. `v.mgz` told the reason: the ventricles
found in the head were other ones.

`tools/ventricles/` (they need `WORK`, and `CANDIDATE` for larmorx's runs):

| Script | What it does |
|---|---|
| `runs.py` | a run of either program on a head, the affine's seventh digit changed or not; `--first <n>` keeps `v.mgz` each time it is written |
| `spread.py` | the distances within FreeSurfer's runs, within larmorx's and between them, with the energy distance and how often shuffled runs give as large a one; the labels' dice the same way |
| `estimate.py`, `dump.rs.txt` | the rules tried for the prior points that hold a ventricle once the nodes have moved: one gives FreeSurfer's `v.mgz` to the voxel (0 of 1,958 other), the next best 16 |

What was wrong: the voxels follow the affine's own map, not the morph's inverse (146 voxels of 1,593); a class with no training subject counts as none (28);
at the second and third call a label's prior is read where the node lies now, and one that is not listed there counts `0.01 / t` (478 of 1,958). With them:

| Call (`reproduce`) | Head | FreeSurfer with itself | larmorx with itself | between |
|---|---|---|---|---|
| `... -bigventricles -N 0 -MIN_AVGS 4096` | ds004173 + noise | 0.0005 | - | 0.0003 |
| ... `-MIN_AVGS 1024` | the same | 0.0105 | - | 0.0066 |
| `-FIXED -levels 1 -bigventricles -A 4 -N 4` | the same (3 runs and 8) | 0.174; in the brain 0.265 | 0.172; 0.245 | 0.180; 0.259. As large an energy distance in a third of all ways to shuffle the runs |
| the same | ds002422-sub-02 (3 runs and 8) | 0.447; in the brain 0.440 | 0.651; 0.409 | 0.586; 0.462. As large in 22 of 100 (in the brain 9) |
| the labels made from those morphs, mean dice | ds004173 + noise | 0.9359 | 0.9430 | 0.9390 |
| | ds002422-sub-02 | 0.8963 | 0.9096 | 0.8996 |

FreeSurfer took 40 to 100 minutes a run on four threads, larmorx 44 to 170 seconds (a busy machine: a first estimate).

**FS-20 on four heads** (`tools/large_ventricles.py`; recon-all's call with `-bigventricles -smoothness 0.5`, three runs each with other digits of the affine): of the dark voxels
joined to the ventricles the labels lack

| Head | ventricles | without the option | as FreeSurfer (nothing grows) | the voxels counted (default) |
|---|---|---|---|---|
| ds002422-sub-02 | 166 mL | 9.1 % | 10.3 % (10.0 to 10.5) | 6.3 % (6.2 to 6.4) |
| ds004884-sub-M2079 (a stroke) | 41 mL | 10.3 % | 10.2 % (10.1 to 10.3) | 10.5 % (10.3 to 10.6) |
| ds004173-sub-603309 | 32 mL | 15.6 % | 15.9 % (15.5 to 16.4) | 15.6 % (15.6) |
| ds000005-sub-01 | 11 mL | 16.6 % | 16.6 % (16.2 to 16.8) | 16.7 % (16.4 to 16.9) |

The correction finds large ventricles and changes nothing measurable on the others. The option itself, in either mode, moves the other structures away from the labels of the usual call
(mean dice of 15 structures, FreeSurfer's way and the default: 0.892 and 0.865, 0.867 and 0.858, 0.936 and 0.930, 0.960 and 0.958).

## To the last bit (relay 50, 2026-12-29)

A registration of a head is some 500 steps, and FreeSurfer's own runs part when a voxel changes by one unit: so larmorx's morphs were
judged by that spread. But FreeSurfer's program gives the same bytes at 1, 2, 4 and 8 threads, so its arithmetic can be found. `tools/bits/`:

| Script | What it does |
|---|---|
| `bits.py barrier \| smoothness \| limit \| likelihood \| area` | a constant or rough image against the small atlas makes a step of any size stay: the file then holds the program's direction with all its bits, and a model of one term in numpy gives every number of it or not |
| `heads.py direction` | the same on a head at any state of a run: its front made bright. Every node's likelihood and label term, all bits, 25 seconds a state |
| `sweep.py` | whole small registrations drawn at random, a second each: thousands of them find what happens once in hundreds of steps, `--only` and `--change` reduce it to a step |
| `heads.py whole` | recon-all's call on the trial's 42 inputs beside FreeSurfer's runs |

What decides is rare, so most rules were found one event at a time: two labels whose densities lie 2e-6 apart at one node (the classifier's mean is a sum times a
single-precision reciprocal); an unknown node whose image is 8e-11, not 0; a cell all but flat, which turns when an unfolding rounds the places; a trial place that is an exact tie of the
rounding it is sampled with, broken by the last double bit that an earlier trial left; an RMS that lies 1e-11 of itself from the middle between two single-precision
numbers; a cell with no room left where a search starts, which the smallest size turns over and larger ones do not (`heads.py whole` with larmorx's every energy whole,
`LARMORX_CAREG_X=WHOLE`, against the ordinary run found that one: once in some twenty thousand steps). The atlas the last registrations match is renormalised on the way: one tissue's scale a last
place off makes two whole runs part while every step from every state, both programs given one atlas, is the same; FreeSurfer writes it (`-write_gca`). `crates/larmorx-fs-atlas/PROVENANCE.md` lists the rules' places in the source.

## Two ways (relay 51, 2026-12-30)

FreeSurfer's own arithmetic costs time: near the end of a search every energy is made whole, each size tried leaves its rounding in the places. So it is what
`--upstream-defects reproduce` asks for, and recon-all's options go a quick way by default (`crates/larmorx-fs-atlas/src/quick/`). Seconds of recon-all's call on
ds000005, four threads, the programs in turns on a busy machine (first estimates):

| Threads | relay 49's program | by default | with `reproduce` |
|---|---|---|---|
| 1 | 128.8 | 68.3 | 187.5 |
| 4 (medians of 2) | 39.7 | 23.9 | 59.2 |
| 8 (medians of 2) | 30.0 | 19.3 | 47.7 |

(Load 10 to 14 beside them; at a load of 20 to 25 four threads took 64.2 and 37.6 s. FreeSurfer's program took 64 min on four threads on such a machine.)

What the quick way does otherwise, and what it brought: one pass for a place's energy and its direction (the next step begins where the last one's energy was
looked for); the sizes of a search in one pass, a cell's volume along the line being a cubic in the size; the smoothness energy as `-2 sum d . (sum of the neighbours - 26 d)`, the
direction's own sum; the smoothing of a direction on every fourth or second node, a cubic B-spline between them (within 5e-5 of the kernel's sum); moves in place; a direction kept when its step
is taken back. The label term's classes are looked up where a half step of brightness has one winner for certain (both ways, the same answers).

The programs in turns: `tools/in_turns.py`; what the compiler made of a loop: `tools/kernels.py`. What the compiler does not say, found by measuring each kernel (`cargo test --release -p larmorx-fs-atlas --lib quick::tests::times -- --ignored --nocapture`): a closure
given to an array's `map` or `from_fn` is a function of its own, compiled for every processor (three times slower kernels); `if x > c { x } else { c }` squared becomes two squares, of which one may be a
denormal number (`max` does not); sums over sixteen lanes in single precision become vectors, comparisons gathered with `|` or counted in integers do not.

How near it comes: on small heads with recon-all's options the nodes lie within one last place of single precision from FreeSurfer's (`small.py --mode fix`); after a whole schedule in fixed steps 6e-6 voxel on average;
after twenty searched steps 0.05 voxel, for the size of a searched step hangs on five sums' last digits. Whole registrations: the trial below, as FreeSurfer's own runs on heads changed by one unit.

**`-bigventricles` once more** (`tools/ventricles/spread.py`, the program of relay 51 with `reproduce`, eight new runs a head beside FreeSurfer's three; every pair's distance: `results/ventricles-pairs.json`): the mean
distance of the nodes within FreeSurfer's runs, within larmorx's and between them 0.174, 0.245 and 0.211 voxel on ds004173 with noise (in the brain 0.265, 0.302, 0.279), 0.447, 0.439 and 0.400 on ds002422 (0.440, 0.423, 0.397). As large an
energy distance in 36 % and 98 % of all 165 ways to shuffle the runs: no difference between the programs.

**The trials** (`compare.py trial`): `r51`, the default, six heads with seven runs each: **PASS**. From FreeSurfer's morph on the same input 0.425, 0.411, 0.474, 0.455, 0.548 and 0.318 mm on average in the brain (ds000005, ds000228,
ds002422, ds004173, ds005003, ds005454; the limits 0.634, 0.581, 0.746, 0.823, 0.874, 0.435); 9 structures outside in all, at most 4 on a head; first steps 6 of 6. FreeSurfer's own seven morphs of a head lie 0.42 to 0.66 mm apart on average. `r51e`, the same calls
with `reproduce`: 40 of 42 morphs with every node the same; the two others are those of relay 50 (ds004173 as recorded, at most 0.00055 voxel; its `p1`, 0.04 mm on average).
