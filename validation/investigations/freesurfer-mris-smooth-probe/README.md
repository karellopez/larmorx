# freesurfer-mris-smooth-probe: `mris_smooth` as a black box (open)

An **open probe** for `mris_smooth`'s clean room (`specs/mris_smooth.md`, §11): it runs FreeSurfer 8.2.0's official
program and a candidate on the same command lines and compares what they give. It holds no FreeSurfer code: the
official program is run, never read; the inputs are fsaverage5's `lh.white` (FreeSurfer's own subject) and, with
`--heads`, the recorded heads' surfaces. The behaviour it checks is the spec's.

## What it runs

- The official program: `$FREESURFER_HOME/bin/mris_smooth` of the FreeSurfer 8.2.0 installation in the workspace
  (`<workspace>/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0/`), found on the `PATH` by its name as
  recon-all runs it, with `FREESURFER_HOME` and `FS_LICENSE` set (`larmorx_validation.freesurfer_unit.freesurfer_env`),
  `FS_DISABLE_LANG=1`, `OMP_NUM_THREADS=1`, standard input from `/dev/null`, through the oracle-output cache
  (`docs/validation/oracle-cache.md`; every file of the case's folder is an input of the key, and `FS_PROBE_ARGS`, the
  case's arguments, which FreeSurfer does not read, keys the arguments' spelling). The cases with a name of 1,021
  bytes or more run uncached (the cache cannot key a file name that long). **No case gives a diagnostic setting**:
  neither `-v` nor `-w` (both set a diagnostic level or bit), nor any `DIAG*` variable: the official program's
  licence check prints the licence file from a diagnostic level of 1; the probe refuses such a case.
- The candidate: `--candidate '<command line>'`, the program to check, given the case's arguments after its own;
  `{mode}` in it becomes `reproduce` (FreeSurfer's results, which it must give: `SAME`) and then `fix` (the default:
  `SAME`, or different with a `larmorx:` notice: `FIXED`).

## The cases

Each case runs in a copy of its inputs of its own (`lh.in`, `rh.in`, `surf.in`: fsaverage5's `lh.white`, 10,242
vertices): recon-all's two calls (`-nw -seed 1234`, `-n 3 -nw -seed 1234`), the defaults, `-a 3 -normalize -n 2`,
`-c`/`-b` names, `-r`, `-nbrs` 1, 3, 4 and 0, `-area -m 0.5 -d 3 -p 2 -n 1 -nw`, `-n 0 -a 0`, a right hemisphere and a
name with neither hemisphere, `-gt 0.9 -d 2 -p 2` and `-gt 2`, `-g 20 2` and `-g 20 4 -m 0.5` (one iteration), no
arguments and one, the help options (`--help`, `-u`, `-?`), the version options (`--version` alone, with surfaces,
after an option), an unknown option, `-`, value-taking options given last (`-n`, `-g 20`, `-gt 0.9 -area -n`), a
missing input, 1,100-byte names for `-c` and `-b`, a 1,021-byte `-c` name (the truncation line). `-g 20 3` (FS-1137:
FreeSurfer never ends) runs on the candidate only. `--heads [<run,...>]` adds recon-all's four calls on the recorded
heads' surfaces (`<hemi>.orig.nofix` and `<hemi>.white.preaparc` of `<workspace>/oracles/freesurfer-8.2.0/runs/<run>/`;
by default ds000005's and ds000228's classic runs).

## How to run it

From the repository's root, with the validation package on the path, inside a memory box:

```
export PYTHONPATH=$PWD/python:$PWD/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 16 python -P validation/investigations/freesurfer-mris-smooth-probe/compare.py \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_smooth' --heads
```

`--only <case,...>` runs some cases, `--modes reproduce` one mode. It writes its inputs and every case's folder under
`<workspace>/oracles/inputs/fs-smooth-open/` (replaced at each run). It prints one line per case and mode and
`COMPARE-PASS` or `COMPARE-FAIL <n>`; the exit status is 0 or 1.

## Results

**(observed)** the replica (`larmorx-freesurfer`, track D's relay 67), 2026-12-16, with `--heads`: 44 cases; with
`reproduce` 43 `SAME` and `-g 20 3` on the candidate only; with the default 35 `SAME`, 8 `FIXED` (the three missing
values, FS-1138; the 1,100-byte names, FS-1139; `-nbrs 4` and `-nbrs 0`, FS-03; the missing input's error line,
FS-01) and `-g 20 3`; `COMPARE-PASS`.
