# freesurfer-mri-em-register-compare: `mri_em_register` against FreeSurfer's own spread (open)

An **open comparison tool** for `mri_em_register`'s program-level clean room (`specs/freesurfer-mri-em-register.md`).
It holds no FreeSurfer code: FreeSurfer 8.2.0's official programs are run as black boxes, through the oracle-output
cache (`docs/validation/oracle-cache.md`), with `FS_DISABLE_LANG=1` and never a diagnostic setting (they would print
FreeSurfer's licence). It uses the helpers of `../freesurfer-mri-ca-register-compare/compare.py` (the heads, the changed
inputs, the volumes, the limits' arithmetic) and runs `../freesurfer-mri-em-register-spec-check/score.py` for the
criterion of a transform: **that folder is closed to the clean room, which runs it through this tool and never reads it**.

## Inputs

The six recorded heads' one-thread classic runs (`<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/
<subject>/mri/`): `nu.mgz`, `brainmask.mgz`, and the outputs there, `transforms/talairach_with_skull.lta` and
`transforms/talairach.lta`, the reference. Two calls per head, recon-all's: `skull` and `brain` (the spec's §1). Work folders:
`<workspace>/oracles/inputs/fs-em-register/<head>/<variant>/<call>/`.

## Commands

```sh
T=validation/investigations/freesurfer-mri-em-register-compare/emreg.py
python -P $T heads
# FreeSurfer's spread: the recorded inputs at 4 and 8 threads on two heads, the changed inputs p1 to p6 on six heads
scripts/orchestration/boxed.sh 12 python -P $T runs --seeds 1,2,3,4,5,6 --threads 1 --budget 4 --log oracles/logs/<log> \
  --threads-check ds000005-sub-01:4,ds000005-sub-01:8,ds000228-sub-pixar008:4,ds000228-sub-pixar008:8
python -P $T band [--write]                 # every run against the recorded transform; band.json
python -P $T downstream --budget 4          # mri_watershed and mri_ca_normalize on every transform
python -P $T labels --heads <heads> --variants recorded,p1   # ... mri_ca_register and mri_ca_label after them (hours)
python -P $T snapshot                       # says why it is not run any more: -w is a diagnostic option (its counts are in the spec's 6.5)
python -P $T cli [--candidate '<command line>'] [--show 4]   # 25 short command lines
python -P $T forms --head ds000005-sub-01 --variants p1,cand-c
python -P $T candidate --head ds000005-sub-01 --candidate '<command line>' --threads 1 [--realisation p1] [--tag c]
python -P $T trial --tag <tag> [--candidate '<command line>' --threads 4] [--json out.json]
python -P $T speed --heads ds000005-sub-01 --candidate '<command line>' --threads 1,4,8 --repeats 3
```

Run every command inside a memory box (`scripts/orchestration/boxed.sh <GiB> ...`; FreeSurfer's program needs 0.65 GiB) with
`export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the cache's key holds it) on the reference machine. Four runs of one thread
finish sooner than one run of four threads; eight threads on four processors wait on each other for minutes.

- **`runs`**: `t<n>` (the head's own inputs at `n` threads), `p<seed>` (`nu.mgz` with every nonzero voxel moved by +1 with probability
  1/8 and by -1 with probability 1/8, kept within 1 to 255, seeded; the mask unchanged), and with `--settings` FreeSurfer's own
  program with one documented setting changed (`a25`: `-max_angle 25`; `c12`: `-max_scale 0.12`; `v25`: `-trans 25`; `r45`: `-prior
  0.45`). A finished run is kept (`DONE-<call>.json`).
- **`band`**: per head and call, each run's displacement in the brain from the recorded transform (mean, 95th percentile, largest;
  mm), the criterion of each transform on the recorded input, and over the changed inputs the average, the standard deviation, the
  largest and the trial's rule B limit.
- **`downstream`**: recon-all's next program with each transform, every other input the recorded one: the skull stripping's mask
  against the recorded one (Dice, volume), the normalised volume against the recorded one (mean absolute difference in the brain).
- **`trial`**: a candidate's seven runs per head and call (the recorded input, `p1` to `p6`), each against FreeSurfer's run on the
  same input, and their means beside FreeSurfer's spread; once every run exists, the verdict of the spec's §6.3 item
  by item (its downstream part after `downstream --variants cand-<tag>,cand-<tag>-p1,...`; its labels after `labels`).
- **`labels-limit`**: FreeSurfer's four label chains (the spec's §6.4) beside `mri_ca_register`'s own spread on the same
  heads, and the limits §6.3's item 5 takes from them.
- **`forms`**: the line forms (numbers replaced) in order; the lines whose number follows the search or the minimiser are counted
  apart.

## Results (the reference machine)

Relay 41 of the spec writer, 2026-12-22 (the spec's §6.4 has the tables; `band.json` the figures; logs `<workspace>/oracles/logs/fs-em-register-*-2026-12-22.log`): the thread count changes nothing (1, 4 and 8);
72 runs on changed inputs move FreeSurfer's transform by 1.34 / 2.40 mm on average (mean / 95th percentile in the brain; per head and call 0.01 to 3.9 mm; single runs 0.00 to 7.5), 15 of them not at all;
the skull stripping's mask by a Dice of 0.991 on average (lowest 0.958), the normalised volume by 0.54 units.
`whole_chance.py` (`pairs --write` measures every two of FreeSurfer's runs, `pairs.json`; `chance`): a program as good as FreeSurfer passes the
whole rule in 82 % of trials with 95 % margins, in 92 % with the rule's 99 %; one 1.25 times as far in 3 %. `rule_chance.py`: the displacements alone. `cli`: 25 cases (a value read at once and missing: a crash; a
name only kept: `(null)`; a letter's option taken from any word that starts with it).
