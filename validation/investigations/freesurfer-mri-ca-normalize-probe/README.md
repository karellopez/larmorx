# freesurfer-mri-ca-normalize-probe: `mri_ca_normalize` as a black box (open)

An **open probe** for `mri_ca_normalize`'s clean room (`specs/mri_ca_normalize.md`, §14): it runs FreeSurfer
8.2.0's official program and a candidate on the same command lines and compares what they give. It holds no
FreeSurfer code: the official program is run, never read, and the inputs are written by this script from the open
specs (the atlas file's layout is `specs/freesurfer-io.md` §132's). The behaviour it checks is the spec's.

## What it runs

- The official program: `$FREESURFER_HOME/bin/mri_ca_normalize` of the FreeSurfer 8.2.0 installation in the
  workspace (`<workspace>/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0/`), found on the `PATH` by its
  name as recon-all runs it, with `FREESURFER_HOME` and `FS_LICENSE` set
  (`larmorx_validation.freesurfer_unit.freesurfer_env`), `FS_DISABLE_LANG=1`, `OMP_NUM_THREADS=1`, through the
  oracle-output cache (`docs/validation/oracle-cache.md`; every file of the case's folder, and an atlas named by its
  absolute path, is an input of the key). **No case gives a diagnostic setting**: neither `-v` (a debugging number)
  nor `-diag`, nor any `DIAG*`/`diag` variable: the official program's licence check prints the licence file from a
  diagnostic level of 1; the probe refuses such a case. Run it with standard input from `/dev/null`. Every side gets
  `FS_PROBE_ARGS` (the case's arguments; FreeSurfer does not read it): an `FS*` variable is part of the cache's key,
  and the cache keys a file argument by its content, not by its name, so without it a case naming the same file
  another way (`talairach.lta`, `transforms/talairach.lta`) is served the run that printed the other name.
- The candidate: `--candidate '<command line>'`, the program to check, given the case's arguments after its own;
  `{mode}` in it becomes `reproduce` (FreeSurfer's results, which it must give) and then `fix` (the default, which
  may differ only where it prints a `larmorx: upstream defect` notice).

## The cases

`compare.py` writes seeded inputs into `<workspace>/oracles/inputs/fs-canorm-open/<seed>/s/` once per seed:

- `atlas.gca`: an atlas file of version 5 without neighbour statistics: 16^3 prior points (spacing 2) and 8^3 nodes
  (spacing 4) over a 32^3 template of 1 mm (LIA, centre (0.5, -2, 1)); the head pattern's labels (white matter 2/41,
  cortex 3/42, lateral ventricles 4/43, cerebellar white matter 7/46 and cortex 8/47, brain stem 16, fluid 24,
  background 0): each prior point the label at its 2 x 2 x 2 block's centre (0.75) and at its corner (0.25) when
  they differ, else the centre's alone (1); each node every label of its eight prior points with the tissue's mean
  (110 white matter, 75 cortex, 35 ventricles, 100 and 80 cerebellum, 95 brain stem, 30 fluid, 2 background) plus
  a small node-dependent change and a variance of 25 and more; `atlas_param.gca` (T1 and PD means, neighbour
  statistics), `atlas_flash.gca` and `atlas_flash2.gca` (FLASH, one and two sequences);
- `in.mgz` (bytes: the pattern moved by (2, -1, 1), bright vessel voxels of 175 in the white matter, noise 0 to 4),
  `inf.mgz` (`float`, another shift, quarter steps), `mask.mgz` (110 inside the fluid's shell, a few voxels of 1:
  edited off), `t2.mgz` (the fluid bright), `aseg.mgz` and `aseg_float.mgz` (the labels), `flash20.mgz` and
  `flash25.mgz` (inputs carrying their TR, flip angle and TE);
- `init.lta` (a small voxel-to-voxel move), `ident.lta`, `ras.lta` (RAS to RAS: refused at the first mapping),
  `control.dat` (a control-point file of five points), `ctrl_in.mgz` (a control-point volume of three passes:
  labels in frames 0-2, means in 3-5), renormalisation files (`renorm.txt`, one with a short line, one whose first
  line is not a number pair), tissue files for `-flash`.

It runs the command line's cases (no arguments, too few, the help options and `-uns`, the version options, an unknown
option, `-`, each value-taking option given last, missing files, the RAS-to-RAS transform, two inputs, an even
argument count, an output into a missing folder), every option on the masked head (recon-all's `-mask`) and alone
(the `-n` values 0, 1, 2, `-c`, `-fsamples`, `-nsamples`, `-noedit`, `-dilate`, `-prior`, `-p`, `-sigma` with `-f`,
`-fonly`, `-extra_norm`, `-novar`, `-lh`, `-rh` and both, `-nocerebellum`, `-renorm` and its odd files, `-t2mask`,
`-amask`, `-aseg`, `-seg` (bytes and `float`), `-long` (and with `-seg`), `-r` (and with `-c`), `-W`,
`-debug_voxel`, `-debug_node`, `-tr`/`-te`/`-alpha`, `-example`, a name in upper case), the unmasked head, the
`float` head, the identity, the FLASH and parameter atlases, `-flash`, then `--n` seeded combinations of options.

With `--heads` it adds 7 cases on two recorded heads (`ds000005-sub-01-classic`, `ds004173-sub-603309-v8`: their
`nu.mgz`, `brainmask.mgz` and `transforms/talairach.lta`, copied into
`<workspace>/oracles/inputs/fs-canorm-open/heads/`, with FreeSurfer's atlas `RB_all_2020-01-02.gca`): recon-all's
call on both, and on the first `-n 2`, `-prior 0.5`, `-extra_norm 0.1`, `-noedit 1 -dilate 1`, `-fsamples` with
`-n 1`. Then 10 cases with a nonlinear morph in place of the linear transform (cases 1007 to 1016: each classic
head's `transforms/talairach.m3z`, copied with the rest): recon-all's call on the six classic heads (`ds000005`,
`ds000228`, `ds002422`, `ds004173`, `ds005003`, `ds005454`), and on `ds000005` `-n 2`, `-fsamples` with `-n 1`,
`-nsamples` with `-n 1`, `-debug_voxel 120 110 130` with `-n 1`.

Each case runs in a folder of its own (a copy of its input folder) for the official program and for each mode of the
candidate. Compared: the exit status (a signal `n` as `128 + n`), standard output and standard error (the time in
`normalization took ...` and `--all-info`'s `TimeStamp` masked, the case's folder masked, the candidate's `larmorx:`
notices left out) and every file written (`larmorx_validation.freesurfer.files`: FreeSurfer's provenance aside).

## The verdicts

`identical` (`reproduce` gives FreeSurfer's), `different`; `fix-identical`, `fix-explained` (a difference with a
notice), `fix-unexplained`; `*-skip` for the cases whose `reproduce` run notes a defect where FreeSurfer reads or
writes memory it does not own or never wrote (FS-22, FS-52, FS-53, FS-615, FS-1462, FS-1463, FS-1467, FS-1472,
FS-1474, FS-1477): counted, not compared. The script ends with status 1 when a case is `different` or
`fix-unexplained`.

## Commands

    python -P validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py --seed 1 --n 30 --heads \
        --candidate '<program> --upstream-defects {mode} freesurfer mri_ca_normalize' --json s1.json < /dev/null

Every run in a memory box (`scripts/orchestration/boxed.sh 22 ...`; the heads' cases take about 700 MiB each).

## Results (observed)

The replica (`larmorx-freesurfer`, track D's relay 63, from 068265c5 with this folder's final script), every run in a
box, 2026-12-14 (log `oracles/logs/freesurfer-canorm-open-probe-r63c.log`):

- seed 1 with `--heads`: 122 cases (115 synthetic, 7 on the heads); `reproduce` 104 identical, 0 different, 18
  counted (FS-1462 12, FS-22 2, FS-52 2, FS-1463, FS-1472, FS-1474, FS-1477, FS-615: a case may note several); `fix`
  12 identical, 92 with a notice, 0 without.
- seed 2: 125 cases; `reproduce` 100 identical, 0 different, 25 counted; `fix` 11 identical, 89 with a notice, 0
  without.
- The morph's cases (the replica of track D's relay 64, `--only 1007,...,1016`, 2026-12-15, log
  `oracles/logs/freesurfer-canorm-open-probe-r64-morph.log`): 10 cases, `reproduce` 10 identical (exit status,
  standard output and error, `norm.mgz`, `ctrl_pts.mgz` and every samples' volume); `fix` 2 identical, 8 with a
  notice (FS-1461, FS-1469, FS-225, GLIBC-07), 0 without. The official program takes about 54 s on `ds000005`'s
  morph at one thread (the linear call about 33 s).
- The first run (the replica before 068265c5) found two differences: `-lh -rh` ended the replica with a panic (status
  101; FreeSurfer reads before an empty histogram's bins and ends with status 0: now FS-22, counted) and a head case
  served another spelling's cache entry (now `FS_PROBE_ARGS`).
- `spacings.py <folder> [seeds]` (2026-12-25): FS-1462 by itself: atlases with prior points 2 or 4 and nodes 4 or 8 voxels apart, each small head as it is
  (smallest value 1) and with one voxel of 0. FreeSurfer crashes by chance on the first kind (`double free or corruption`, status 134: 2 of 4 heads with the
  widest atlas) and never on the second. (A build of the program that checks every address names one bad write, the histogram's count past its end.)
