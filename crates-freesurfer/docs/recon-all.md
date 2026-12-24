# recon-all (FreeSurfer's whole stream for one subject)

`larmorx-freesurfer freesurfer recon-all` runs FreeSurfer 8.2.0's `recon-all` with larmorx's own programs: from a T1-weighted
image to the labelled volumes, the cortical surfaces and their tables. It takes the original's command line, writes the original's
files with the original's names, and keeps its records (`scripts/recon-all.log`, `recon-all.cmd`, `touch/`), so a run can be stopped,
resumed, or driven step by step as sMRIPrep does.

It is a **replica**, translated from FreeSurfer's script, in the package `larmorx-freesurfer` (FreeSurfer's licence), which is not
released yet. There is no clean room yet. What it does is described in [`specs/recon-all.md`](../../specs/recon-all.md), how it was compared
with FreeSurfer in [its record](../../docs/validation/freesurfer-recon-all.md).

```bash
export FREESURFER_HOME=/usr/local/freesurfer SUBJECTS_DIR=$PWD/subjects
larmorx-freesurfer freesurfer recon-all -s sub-01 -i sub-01_T1w.nii.gz -all -no-v8 -openmp 8
```

## What it needs

- **From FreeSurfer's installation** (`FREESURFER_HOME`): the atlases (`average/`), the colour tables and the average subject `fsaverage`. larmorx
  does not ship them.
- **The classic stream** (`-no-v8`, or the environment's `FS_V8_XOPTS=0`), the one fMRIPrep's FreeSurfer 7 runs, is larmorx's own from the first step to the
  last, and so is the longitudinal stream (`-base`, `-long`) built on it; that one has been compared with FreeSurfer's program by program and in its order of steps, not yet on a whole head. Two of its programs live in other packages for their licences: `talairach_avi` in the program `larmorx` (`LARMORX_BIN` names its file), `tkregister2_cmdl` (which `bbregister` runs for a T2 image) in `larmorx-nc-tkregister2`
  (`LARMORX_NC_TKREGISTER2_BIN`). recon-all looks for them there, then beside its own program, then on the `PATH`, then for FreeSurfer's own; without any it says so before it starts.
- **Programs larmorx has no port of.** FreeSurfer 8's own stream (the default) uses neural networks (`mri_synthstrip`, `mri_synthseg`, `mri_synthmorph`, ...); some flags ask for other programs (`-gcut`,
  `-deface`, `-samseg`, `-multistrip`, `-rmneck`). When **your own FreeSurfer** is on the `PATH`, recon-all runs its program at
  that place and says so in a line that starts with `larmorx:`. Without it recon-all names what is missing and stops before it writes anything.

## Flags

FreeSurfer's, all of them (`recon-all -help` prints FreeSurfer's help, then larmorx's own lines). larmorx's options stand before the family:

| larmorx | What it does |
|---|---|
| `--upstream-defects fix` (default) or `reproduce` | FreeSurfer's mistakes corrected, each with a line that says so, or reproduced ([the list](../../docs/api/upstream-defects.md)) |
| `--n-threads` | nothing here: `-openmp <n>` (else 4 with `-parallel`, else 1) sets the threads, as in FreeSurfer; the results do not depend on them |

## What is different from FreeSurfer's

- The programs run inside one process, except the ones above. A log grows as FreeSurfer's does.
- `scripts/recon-all.local-copy` holds one line, because there is no script to copy.
- `-all` with an expert-options file finishes (FreeSurfer 8.2.0 stops at `-surfreg`: FS-1834), and so do sMRIPrep's calls on images with voxels under 1 mm.
- A subject's name or a file's may hold a blank.
- `-base-affine`, `-base-invol` and `-long ... -conf2hires` work (FreeSurfer 8 takes them and does nothing: FS-1838).
- `-show-edits` counts the edits of the volumes also when one of the volumes it looks at is not there (FS-1823).
- The two profiling files of `SET_FS_CMD_TIMING` come from Linux's `/proc`; on macOS and Windows a line says that they are left out.
