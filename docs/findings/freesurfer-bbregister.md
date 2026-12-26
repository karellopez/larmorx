# Findings: FreeSurfer 8.2.0's `bbregister` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `scripts/bbregister`, `IsLTA`,
`reg2subject`, `stem2fname`, `fslregister`, `mni152reg`). The behaviour is in `specs/bbregister.md` and `specs/fslregister.md`; the defects' texts in `larmorx_core::defects`
(FS-2054 to FS-2056, FS-2234 to FS-2236).

## 1. How the port runs it

On the volume crate's shell model (`script.rs`), the programs in the same process. Three things are different from the other scripts:

- **`tkregister2_cmdl`** is CorTechs' code under other terms (`docs/licensing.md`): never linked, always a program of its own: larmorx's
  (`larmorx-nc-tkregister2 freesurfer tkregister2_cmdl <arguments>`: `LARMORX_NC_TKREGISTER2_BIN`, else beside this program, else in `PATH`), else the `tkregister2_cmdl` in `PATH`. Without one: tcsh's
  `tkregister2_cmdl: Command not found.` and status 1, as in FreeSurfer. fMRIPrep's calls need it (`--lta`).
- **`mri_fwhm`** (`--fwhm`) is larmorx's own since relay 8 of track G, **`fslregister`** and **`mni152reg`** (`--init-fsl`, `--feat`) since relay 10 (§4). **`spmregister`** (`--init-spm`) is taken from `PATH` in the same way: all it does is start MATLAB with SPM.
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

## 4. `fslregister` and `mni152reg` (relay 10)

FreeSurfer's own scripts (832 and 278 lines of tcsh); what they start of FSL's stays FSL's: `src/fslregister/fsl.rs` says where each program is looked for (FreeSurfer's copy, the user's FSL, larmorx-nc's
replica, larmorx's clean room), `reproduce` takes the script's own name from `PATH` alone. FreeSurfer 8.2.0 ships FLIRT 5.5 as `flirt.fsl`; both sides of the probe run it.

- **FS-2234.** `set tmp = (`cat $regfile`); echo $tmp[1] \< 0 | bc -l`: the first word of a `register.dat` is the subject's name. To `bc` a name is an expression: lower-case letters are variables (0),
  so `sub-01` is 0 - 1, below 0: every BIDS name with a number after a dash warns of a left-right reversal, `sub-A` too (`A` is 10), `Bert` is a syntax error on standard error. Reproduced for names of letters,
  digits and `- + * _` (GNU bc 1.07.1). By default the matrix's first number is looked at, against the sign of the volume's determinant: a volume stored the other way round (positive) has a negative one in a right
  registration (measured: ds000005's BOLD reference as it is, 0.9993, and turned over, -0.9993, the same head in the same place).
- **FS-2235.** `if($BBRMask == 0) set cmd = ($cmd --no-mask)` stands after `$cmd |& tee`, so the option does nothing; and tcsh's `if` sets `$status` to 0, so the `if($status)` after it never sees a failed `mri_segreg`.
- **FS-2236.** `bet.fsl` and `fslswapdim.fsl` are FSL's shell scripts: they start `${FSLDIR}/bin/remove_ext`, `imtest`, `bet2`, `fslswapdim_exe`. Without `FSLDIR` `bet.fsl` prints five errors and ends with status 0, its output not
  written: `--betmov` registers the whole head. `fslswapdim.fsl` ends with status 1 there, so a volume of a positive determinant ends the script. `--betref` runs `bet`, not `bet.fsl`.
- The schedule files are FSL's: `fsl.5.0.2.xyztrans.sch` is `etc/flirtsch/xyztrans.sch` with a comment more; `flirt.newdefault.20080811.sch` is a search FSL gave FreeSurfer in 2008 and has in FLIRT since (its own comment).
  larmorx ships neither. Measured on ds000005's BOLD reference (FreeSurfer's FLIRT 5.5): with and without the 2008 file the same matrix, digit for digit; without the first run over translations another minimum, turned by 7 degrees about the
  z axis, with every FLIRT (5.5, 6.0.7, larmorx-nc's replica of 6.0.7.23, whose matrix is FSL's own). So the default without FreeSurfer's and FSL's files says that the first run is missing and the result may be worse.
- Without any program of FreeSurfer's or FSL's (`PATH=/usr/bin:/bin`): the script ran whole with larmorx-nc's FLIRT (7 s) and with the clean rooms of FLIRT and BET (`--betmov`, 17 s), `tkregister2_cmdl` larmorx-nc's (it asks for
  `FREESURFER_HOME`, a folder that may be empty).
- `lta_convert`'s two streams share the log's pipe: its C++ lines are flushed one by one, its C lines wait (`LtaOut` in `src/bbregister/main.rs`); FreeSurfer's order in the log follows from that.
- Kept: `--initfslmat` turns `--initxfm` off, so the error for both needs `--initxfm` after it; `--niters` gives FLIRT two `-init` (the last counts); `$movvol`'s folder must be writable (the temporary folder stands in it).
