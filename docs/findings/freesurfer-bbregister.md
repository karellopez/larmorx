# Findings: FreeSurfer 8.2.0's `bbregister` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `scripts/bbregister`, `IsLTA`,
`reg2subject`, `stem2fname`). The behaviour is in `specs/bbregister.md`; the defects' texts in `larmorx_core::defects`
(FS-2054 to FS-2056).

## 1. How the port runs it

On the volume crate's shell model (`script.rs`), the programs in the same process. Three things are different from the other scripts:

- **`tkregister2_cmdl`** is CorTechs' code under other terms (`docs/licensing.md`): never linked, always a program of its own: larmorx's
  (`larmorx-nc-tkregister2 freesurfer tkregister2_cmdl <arguments>`: `LARMORX_NC_TKREGISTER2_BIN`, else beside this program, else in `PATH`), else the `tkregister2_cmdl` in `PATH`. Without one: tcsh's
  `tkregister2_cmdl: Command not found.` and status 1, as in FreeSurfer. fMRIPrep's calls need it (`--lta`).
- **`mri_fwhm`, `fslregister`, `spmregister`, `mni152reg`** (options `--fwhm`, `--init-fsl`, `--init-spm`, `--feat`) are not ported and taken from `PATH` in the same way. The last three need FSL or SPM anyway; no pipeline of ours gives these options. `mri_fwhm` (1,658 lines, 60 options; bbregister starts it only for `--fwhm`, which it calls "for testing purposes") stays there too (decided 2026-12-23).
- **Threads.** FreeSurfer's script puts `OMP_NUM_THREADS` to 1 unless `FS_OMP_NUM_THREADS` or `--threads` says otherwise, so fMRIPrep's own setting never reaches `mri_coreg`. The port runs every step on larmorx's threads (`--n-threads`): the answers
  do not depend on them; the text of `mri_coreg --nthreads <n>` is FreeSurfer's.

## 2. The defects

- **FS-2054.** `set IncludeZeroVoxels = 1` in both branches.
- **FS-2055.** With `--init-best` the script goes to `final:` past the line that sets `MinCostFile`; `--cost-fail`'s block reads it: an empty cost, so `bc`'s syntax error and no failure.
- **FS-2056.** `echo "$FinalCost > $CostFailThresh" | bc -l`: `bc` knows no exponents and no leading `+`: `(standard_in) 1: syntax error`, an empty answer, which `if` takes for false.
- FS-1926 through `mri_segreg`: `--init-surf-cost-only` stands before `--mask`, `--no-cortex-label`, `--vsm` in both lists, `--penalty-abs` before `--initcost`: with `--abs --initcost <f>` FreeSurfer's script fails (`ERROR: Option <f> unknown`).
- FS-1931 through `mri_segreg`: `--nearest` is without effect unless `--no-brute2` is given.

## 3. Kept

- `--feat` sets `InitFSL = 1` and leaves `InitCoreg = 1`: `fslregister` runs, then `mri_coreg` writes over its registration.
- `--init-header` and `--init-reg` leave `InitRR` as it was.
- `set lhrms = $tmpdir/rh.rms`.
- `--wm-proj-abs` reaches pass 2 only.
- `check_params` has an `endif` too many; the exit after `goto final` in the `--init-best` block is never reached.
