# freesurfer-mri-ca-register-compare: `mri_ca_register` against FreeSurfer's own spread (open)

An **open comparison tool** for `mri_ca_register`'s program-level clean room
(`specs/freesurfer-mri-ca-register.md`). It holds no FreeSurfer code: FreeSurfer 8.2.0's official
`mri_ca_register` and `mri_ca_label` are run as black boxes, through the oracle-output cache
(`docs/validation/oracle-cache.md`), with `FREESURFER_HOME` and `FS_LICENSE` set
(`larmorx_validation.freesurfer_unit.freesurfer_env`), `FS_DISABLE_LANG=1`, and never a diagnostic setting
(`-V`, `DIAG*`: they would print FreeSurfer's licence). The measures and the band are the spec's §6.

## Inputs

The six recorded heads' one-thread classic runs (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/
subjects/<subject>/mri/`): `norm.mgz`, `brainmask.mgz`, `transforms/talairach.lta` (the program's inputs in
recon-all's call), and its outputs there, `transforms/talairach.m3z` and `talairach.label_intensities.txt`, the
reference; `aseg.auto_noCCseg.mgz` there is `mri_ca_label`'s output on that morph. Work folders:
`<workspace>/oracles/inputs/fs-ca-register/<head>/<variant>/` (`mri/` the run, `label/` its labels).

## Commands

```sh
T=validation/investigations/freesurfer-mri-ca-register-compare/compare.py
python -P $T heads                       # the heads and their files
# FreeSurfer's spread: the reference's labels, perturbed inputs (p<seed>) at 4 threads, 8-thread runs (t8)
scripts/orchestration/boxed.sh 22 python -P $T runs --heads ds000005-sub-01,ds000228-sub-pixar008,ds005003-sub-RS001 \
  --seeds 1,2,3 --threads 4 --t8 ds000005-sub-01,ds000228-sub-pixar008 --budget 8 --log oracles/logs/<log>
# seeds 4, 5 and 6 (the user's decision of 2026-12-15; made by the orchestrator, log oracles/logs/careg-band-p456.log)
scripts/orchestration/boxed.sh 24 python -P $T runs --heads ds000005-sub-01,ds000228-sub-pixar008,ds005003-sub-RS001 \
  --seeds 4,5,6 --threads 4 --budget 12 --log oracles/logs/<log>
# the three heads added by the user's decision of 2026-12-17 (relay 36, log oracles/logs/careg-band-heads456.log)
scripts/orchestration/boxed.sh 24 python -P $T runs --heads ds002422-sub-02,ds004173-sub-603309,ds005454-sub-16 \
  --seeds 1,2,3,4,5,6 --threads 4 --budget 8 --log oracles/logs/<log>
python -P $T band [--write]              # FreeSurfer's runs p1 to p6 and t8 against the reference, the limits; band.json
python -P $T candidate --head ds000005-sub-01 --candidate '<command line>' --threads 1 [--tag t] [--realisation p1] [--json out.json]
# the acceptance (spec section 6.3, the user's decisions of 2026-12-16 and 17): on six heads, seven runs per head
# (recorded, p1 to p6), each against FreeSurfer's run on the same inputs, judged by their mean against the limits
# (rule B: FreeSurfer's six-run average plus t(0.95, 5) x sqrt(1/6 + 1/7) x sd), the Dice per structure, the
# volumes per structure (rule B) and the first steps; no verdict on fewer than seven runs or without the first steps
python -P $T trial --tag <tag> [--candidate '<command line>' --threads 8] [--heads <heads>] [--json out.json] [--observe]
python -P $T trial --freesurfer          # FreeSurfer's own runs, each against itself (the pairing's self-check)
# the first steps (spec section 6.3 item 9): FreeSurfer's -levels 1 -N k runs (--fs; --affine-seeds: its own
# sensitivity to the affine's last digit) and a candidate's, judged
python -P $T first-steps [--heads <heads>] [--fs --affine-seeds 1,2] [--candidate '<command line>' --tag <tag>] [--judge]
python -P limits_chance.py               # how often a candidate as good as FreeSurfer passes the displacement limits
python -P battery_chance.py              # ... and every required check of the trial (no programs run)
# the whole-trial rule (spec section 6.3 item 11, the user's decision of 2026-12-17 evening; relay 37): its pass
# chance for a program as good as FreeSurfer (two models, and FreeSurfer's runs against themselves) and its power
python -P trial_rule.py [--design 'Dk:2:0.9995 S:11:4'] [--shape folded] [--draws 200000] [--power-draws 40000]
# left against right (spec section 6.3 item 11): FreeSurfer's band, its aff<k> runs, a candidate's trial file
python -P asymmetry.py [--cand <file written by trial --json>]
# the searched step's parabola (spec section 4.7 item 3, relay 38): FreeSurfer's own float matrix functions (the
# maths probe) in the spec's order on five pairs, beside the pseudo-inverse's order
python -P parabola.py --dt <d*> --rms <r*> <r2> <r3> <r4> <r5>    # or --sizes <t1> ... <t5>, or --demo
# FreeSurfer's whole runs on the recorded inputs with the affine's last digit changed (aff<seed>; relay 37)
scripts/orchestration/boxed.sh 24 python -P $T runs --heads <six heads> --affine-seeds 1,2 --threads 4 --budget 8 \
  --log oracles/logs/<log>
# FreeSurfer and a candidate on the same settings, their init RMS side by side (spec section 6.3 item 9, relay 37)
python -P $T experiment --head ds005454-sub-16 --tag atlas1 --extra '-tol 0.25 -SMOOTH 40 -levels 1 -N 1' \
  --without=-align-after --no-label --threads 1 --candidate '<command line>' --cand-tag <tag>
python -P $T cli [--candidate '<command line>'] [--show 4]      # 23 short command-line cases
python -P $T forms --head ds000005-sub-01 [--variants p1,cand-1] [--against recorded]   # line forms (spec section 5)
python -P $T steps --head ds000005-sub-01 [--log cand-1]   # steps per descent (spec section 6.7)
python -P $T speed --heads ds000005-sub-01 --candidate '<command line>' --threads 1,4,8 --repeats 3
# FreeSurfer itself with one documented setting changed (spec section 6.8): variant exp-<tag>
python -P $T experiment --head ds000228-sub-pixar008 --tag maxgrad-off --extra='-MAX_GRAD 1e30' --threads 8
python -P $T steps --head ds000228-sub-pixar008 --variants recorded,t8,exp-maxgrad-off
# a 16-bit unsigned input (spec sections 4.5 and 4.11, FS-1486): five short runs, is it blurred?
python -P validation/investigations/freesurfer-mri-ca-register-compare/ushort_blur.py [--head ds000005-sub-01] [--threads 8]
```

Run every command inside a memory box (`scripts/orchestration/boxed.sh <GiB> ...`): FreeSurfer's program needs about
2 GiB, `mri_ca_label` about 2 GiB; `runs` starts several at once under its thread budget. Start each shell with
`export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the cache's key holds it) on the reference machine.

- **`runs`**: jobs under a thread budget (the registers in the list's order, the labels on one thread each as soon as
  their morph exists): `ref` (the recorded morph's labels, which must equal the recorded `aseg.auto_noCCseg.mgz`
  voxel for voxel: `band` prints the check), `p<seed>` (the head's `norm.mgz` with every nonzero voxel moved by +1
  with probability 1/8 and by -1 with probability 1/8, kept within 1 to 255, seeded: the spec's §6.4), `t8` (the
  head's own inputs at 8 threads). Each run lands in its work folder; a run already in the cache is served.
- **`band`**: for each head and run, the morph's displacement from the reference in the brain (mean, 95th
  percentile, maximum, mm), the labels' agreement and Dice per structure, the morph's other fields, the label
  intensities; per head the band over the `p<seed>` runs: the largest displacements (the limits until 2026-12-16,
  kept for reference), the smallest Dice per structure, the displacement limits of rule B (the user's decision of
  2026-12-17: the six runs' average plus `t(0.95, 5) x sqrt(1/6 + 1/7) x sd` = average + 1.1210 x sd, t = 2.0150, sd
  with divisor 5; the `LIMITS` line) and each judged structure's volume limit by the same rule (the `VOLUMES` line);
  `--write` keeps it in `band.json` (`limit_mean_mm`, `limit_p95_mm` with the average, the sd and `limit_factor`;
  `judged`; `volume`).
- **`candidate`**: the candidate runs in `cand-<tag>/mri/` with recon-all's arguments after its own (its `PATH`
  without FreeSurfer's programs), then FreeSurfer's `mri_ca_label` on its morph; the measures beside the limits (or
  PLAN.md §11.3's floor, whichever is wider; the band's largest printed beside them) with a verdict per measure (one run: a diagnostic). With `--realisation
  p<k>` it runs on the band's perturbed `norm.mgz` of seed `k`, in `cand-<tag>-p<k>/`, and is measured against the
  band's FreeSurfer run `p<k>` (FreeSurfer's run on the same inputs).
- **`trial`**: the spec's §6.3 rule, the acceptance. Per head (by default the six, each with its band since relay 36) the candidate's seven
  runs `cand-<tag>` (recorded inputs) and `cand-<tag>-p1` to `-p6` (made first with `--candidate` where missing,
  one after the other), each measured against FreeSurfer's run on the same inputs (the recorded run; the band's
  `p1` to `p6`: the orchestrator's correction of 2026-12-15, the user's seven runs of 2026-12-15); the means over the
  seven runs of the mean and 95th percentile displacement in the brain and of each judged structure's Dice
  (`MIN_VOXELS`: at least 100 voxels in the recorded labels, the set of the band's `dice_min`) against the limits:
  the displacements' average over the band plus `t(0.95, 5) x sqrt(1/6 + 1/7) x sd` (rule B, the user's decision of
  2026-12-17; the rule of 2026-12-16 had `t x sd / sqrt 6`; the band's largest, the limits until then, printed below
  for reference) and the smallest Dice per structure (the band
  itself: `band` measures FreeSurfer's perturbed runs against its recorded run); the mean over the seven runs of each
  judged structure's absolute volume difference against rule B's limit from FreeSurfer's six (the user's decision of
  2026-12-17); the first steps (`first-steps`, below); per run the fixed fields, no negative node and the line forms against its reference's;
  `PASS` or `FAIL` per head (naming what failed) (exit status 0 only when all pass). A head with fewer than seven runs gets no verdict:
  `verdict: none, INCOMPLETE (<n> of 7 runs; missing ...)`; `--observe` prints the means over the runs there against
  the limits all the same, as an observation, never a verdict. `--freesurfer` judges FreeSurfer's own runs, each
  against itself: 0 mm and Dice 1 by construction, so it checks the pairing and the per-run checks only (relay 34:
  all 21 runs pass). Relay 33 on the clean room's relay-31 runs (`--tag r31a`, then four runs per head): means of the
  four 0.400 / 1.193, 0.326 / 1.101 and 0.630 / 2.296 mm against the limits on three realisations 0.614 / 1.599,
  0.422 / 1.454 and 0.507 / 1.702 mm. Relay 34, `--observe` against the limits on six realisations (0.621 / 1.656,
  0.597 / 2.088 and 1.089 / 3.356 mm): `r31a` inside on all three heads; `r32e` (the clean room's relay 32) 0.425 /
  1.188, 0.581 / 2.035 (five structures below their Dice limits) and 0.561 / 1.738 mm; no verdicts (four of seven
  runs). Relay 35, the first verdicts, under the new limits (0.6157 / 1.6171, 0.5502 / 1.9976 and 0.7931 / 2.4199
  mm): `--tag r33b` (the clean room's relay 33, seven runs per head) means of the seven 0.3115 / 0.9253, 0.4273 /
  1.5723 and 0.6970 / 2.1812 mm, no structure below its Dice limit, every run's checks kept: PASS on all three heads
  (also under the band's largest); `--freesurfer` 3 of 3 PASS (21 runs).
- **`first-steps`**: the spec's §6.3 item 9. FreeSurfer's runs with `-levels 1 -N k` (k 1 and 2, `--ks`) before recon-all's
  arguments on each head's recorded inputs (`fs-first-n<k>`, one thread; `--fs` makes the missing ones through the
  cache; `--affine-seeds 1,2` also on copies of the affine whose twelve entries are each multiplied by `1 ± 2^-23`,
  `fs-first-n<k>-a<seed>`: FreeSurfer's own movement under a last-bit change), the recorded full runs' 48 `init RMS`
  lines at one thread against recon-all's four-thread run and the eight-thread run (`t8`); with `--candidate` the
  candidate's runs `cand-<tag>-first-n<k>` (made where missing) and the verdict per head: the first two `init RMS`
  values of the `-N 1` run (registration 1's start and its energy after the first step) within 3e-4 (relative) of
  FreeSurfer's; the `-N 2` run and the later values are shown, never judged (`--judge`: the runs already made).
  `trial` uses the same check and makes the candidate's `-N 1` run where it is missing.
- **`cli`**: the spec's §6.6 cases, FreeSurfer's status and line counts, the candidate's beside them.
- **`forms`**: a run's line forms (numbers replaced, the atlas's path masked) against the recorded run's, in order; the empty
  lines (one per descent step but the last of each descent), the unfolding lines and the standard-error lines are counted apart, and the
  renormalisation's block is compared by its first and last lines, its fitted labels and its rejections (spec §5).
  `band` and `candidate` also print the morph's folds: negative nodes, the smallest volume ratio against the file's
  original positions, and the ratios below -10 (FS-272's range).
- **`steps`**: the step count of each of the 48 descents (registration, level, sub-level, `init RMS`) in the recorded
  run and the band runs, and a candidate's beside them (`OUTSIDE` when outside FreeSurfer's counts); each step but the
  one that ends a descent prints an empty line (spec §5), so the count is the empty lines plus one. A diagnostic: the
  counts are not judged.
- **`speed`**: FreeSurfer (never served from the cache) and the candidate in turns at each thread count; medians.
- **`experiment`**: FreeSurfer's own program through the cache with `--extra` options (one of its documented options,
  given before recon-all's arguments; write it as `--extra='-OPTION value'`) on a head's own inputs, in
  `exp-<tag>/mri/` (the options kept in `exp-<tag>/EXTRA.txt`), then `mri_ca_label` on its morph; its measures beside
  the band as a candidate's, the gradients and likelihood energies it counted (its `Calls to` lines) and its last
  descent's `init RMS` beside the recorded run's, and its line forms. `band` and `steps` leave `exp-` runs out of the
  band and of their default columns (name one with `steps --variants`). It shows what one setting does to
  FreeSurfer's own result (the spec's §6.8: the gradient's length limit switched off).

## Results (the reference machine)

See the spec's §6.4 and `band.json` (written by `band --write`). Relays 27 and 28 of the spec writer (2026-12-10):
the tool's reference labels equal the recorded ones voxel for voxel on ds000005-sub-01, ds000228-sub-pixar008 and
ds005003-sub-RS001; three perturbed realisations per head moved the morph by 0.38 to 0.61 mm on average and 1.14 to
1.70 mm at the 95th percentile in the brain, with 99.58 to 99.80 % of the label voxels unchanged and the smallest Dice
0.68, 0.78 and 0.78 per head; eight threads gave the recorded morphs byte for byte (ds000005-sub-01,
ds000228-sub-pixar008); every run kept the 325 line forms in order, and no final morph had a negative node.

Relay 34 (2026-12-16), the band on six realisations (FreeSurfer's runs on seeds 4, 5 and 6 made by the orchestrator
on 2026-12-15): limits (largest mean / 95th percentile, smallest Dice) 0.621 / 1.656 mm and 0.674 on ds000005-sub-01
(on three: 0.614 / 1.599, 0.677), 0.597 / 2.088 mm and 0.777 on ds000228-sub-pixar008 (0.422 / 1.454, 0.781),
1.089 / 3.356 mm and 0.702 on ds005003-sub-RS001 (0.507 / 1.702, 0.779; its `p4` run alone sets the displacement
limits); labels 99.33 to 99.80 % unchanged; every run kept the line forms, the fixed fields and no negative node.
`band` and `steps` read FreeSurfer's runs `p1` to `p6` and `t8` only.

Relay 35 (2026-12-16), the limits of the user's decision of that day (`band --write`; the band's runs unchanged):
the average of the six plus `2.0150 x sd / sqrt 6`, mean / 95th percentile: 0.6157 / 1.6171 mm on ds000005-sub-01
(average 0.5658 / 1.4792, sd 0.0606 / 0.1676), 0.5502 / 1.9976 mm on ds000228-sub-pixar008 (0.4663 / 1.6576, 0.1019 /
0.4134), 0.7931 / 2.4199 mm on ds005003-sub-RS001 (0.5692 / 1.6903, 0.2722 / 0.8869). A candidate exactly as good as
FreeSurfer (normal draws of one spread) passes each measure with a probability of 0.900 and both with 0.88 (spec
section 6.3; `limits_chance.py`, 2,000,000 draws; the rule until then: 0.96). Logs: `<workspace>/oracles/logs/fs-ca-register-r35-{band,trial-freesurfer,trial-r33b}-2026-12-16.log`.

Relay 36 (2026-12-17), the user's answers of that day. Rule B's limits (`band --write`, mean / 95th percentile):
0.6338 / 1.6671 mm (ds000005-sub-01), 0.5806 / 2.1210 (ds000228-sub-pixar008), 0.7455 / 2.6269 (ds002422-sub-02),
0.8225 / 2.3133 (ds004173-sub-603309), 0.8744 / 2.6846 (ds005003-sub-RS001), 0.4349 / 1.1905 (ds005454-sub-16); the
three new heads' six runs each (log `<workspace>/oracles/logs/careg-band-heads456.log`, three `p6` runs made beside it
at one thread, `careg-band-heads456-extra*.log`): the reference labels equal the recorded ones voxel for voxel, every
run keeps the fixed fields, no negative node and the 325 forms. `trial --freesurfer`: 6 of 6 (42 runs). The first steps
(`first-steps --fs --affine-seeds 1,2,3,4,5,6`): FreeSurfer's energy after registration 1's first step moves by at most
2.7e-5 under the affine's last-digit changes on five heads and by up to 1.12e-4 on ds004173-sub-603309 (three nearly
equal steps), hence 3e-4; at one, four and eight threads the full runs' 48 `init RMS` lines are the same. `trial --tag
r33b`: FAIL on its three heads by the volumes alone (1, 5 and 1 structures outside), INCOMPLETE on the three new heads
(no runs). `limits_chance.py`: 0.95 per measure, 0.93 both (correlation 0.93 over 36 band runs), 0.66 on all six
heads. `battery_chance.py`: a program exactly as good as FreeSurfer passes every check of a head with about 0.008
(independent checks) to 0.016 (one common factor), of all six heads with 2e-13 to 2e-11, failing about 28 of the 448
checks (the volumes about 3.2 per head, the Dice 1.4). Logs `<workspace>/oracles/logs/fs-ca-register-r36-*-2026-12-17.log`.
The tool's Dice means no longer count the background as a structure (relay 36; each mean about 0.002 lower).

Relay 38 (2026-12-22): `parabola.py --demo` (the exact parabola `0.82 - 0.004 t + 0.0004 t^2`, vertex 5, at the
sizes 1.2 to 2.8 around `d* = 2`): FreeSurfer's order alpha `39be0000`, beta `bb058000`, vertex 5.621052631578947;
the pseudo-inverse's order alpha `39bb5800`, beta `bb03e000`, vertex 5.631359466221851 (both far from 5: single
precision); `--dt 0`: no fit (the inverse is not returned) **(observed)**. `mri_ca_label`'s cerebral fit lines (labels
2, 3, 41, 42, both passes) of every run's `label.log` against FreeSurfer's run on the recorded inputs (spec section
6.3, the recorded limitation): FreeSurfer's runs differ on ds000005-sub-01 0 of 9, ds000228-sub-pixar008 0 of 9,
ds002422-sub-02 3 of 8, ds004173-sub-603309 7 of 8, ds005003-sub-RS001 6 of 8, ds005454-sub-16 7 of 8; on
ds000228-sub-pixar008 the clean room's `r36` 2 of 7, `r35b` 4 of 7, `r33b` 1 of 7, `r32e` 2 of 4, `r31a` 2 of 4,
the replica with FS-1482's correction 5 of 7 **(observed)**.

Relay 37 (2026-12-20), the whole-trial rule (spec section 6.3 item 11; `trial_rule.py --draws 200000 --power-draws
40000 --design 'Dk:2:0.9995 S:11:4'`): a program as good as FreeSurfer passes the whole trial with 0.957 (independent
checks) and 0.951 (one common factor), 0.934 / 0.928 with the least favourable volume shape; FreeSurfer's runs against
themselves (one left out per head, 46,656 ways) 0.587 against the models' 0.698 / 0.549 for that configuration;
power: every difference x1.25, x1.5, x2: 0.000; the morphs alone x1.25 0.215, x1.5 0.001; one hemisphere x1.25 or
x1.5: 0.000; one structure's volume moved by 2x its band difference on every head 0.023 (at most 0.129), by 3x 0.000.
`trial --tag r33b` on six heads: WHOLE TRIAL PASS (no head passes every check); `trial --freesurfer`: 6 of 6 and
PASS. FreeSurfer's twelve whole runs with the affine's last digit changed (`runs --affine-seeds 1,2`, 4 threads, log
`<workspace>/oracles/logs/careg-affine-runs-r37.log`): `asymmetry.py --cand <r33b trial json> --morphs r33b`: each as
a one-run candidate against the band misses 9 of 178 left and 9 of 180 right volume checks (0.051, 0.050); the clean
room's runs 65 of 623 left (0.104), 32 of 630 right (0.051) (log
`<workspace>/oracles/logs/fs-ca-register-r37-band-aff-2026-12-20.log`). The clean room's item 228 (`experiment ...
--without=-align-after --no-label --candidate`, logs `fs-ca-register-r37-item228*-2026-12-20.log`): its first step
agrees within 2.2e-5 with the original atlas, the renormalised atlas's energy at the affine placement in all six
digits, after the first step 1.57e-4 (spec section 6.4).

Relay 34 (2026-12-16), `ushort_blur.py` on ds000005-sub-01 (`-levels 1 -N 1`, 8 threads): the 16-bit input's runs
print `MRIconvolve1d: unsupported dst pixel format 10` 12 times (three per blur, one blur per registration) and 15
with `-B 1`; its morphs with the default blur, with `-B 1` and with `-S 0` are byte-identical (FreeSurfer never blurs
such an input); the byte input's morphs with the default blur and with `-S 0` differ; the 16-bit and byte inputs'
unblurred morphs differ too (spec section 9). The oracle cache recorded four disputes on these runs, each only a
`Calls to ... tmin =` line (CPU minutes).

Relay 29 (2026-12-13), `steps` on the three heads: FreeSurfer's step counts move widely under the perturbations
(totals 575 to 636, 484 to 661 and 564 to 617 steps; the first descent 9 to 32, 22 to 26 and 14 to 38 steps); the
recorded total equals the run's `Calls to gcamComputeGradient` (629 on ds000005-sub-01). The spec's §6.7 has the table.
