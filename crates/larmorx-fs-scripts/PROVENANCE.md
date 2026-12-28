# Provenance: larmorx-fs-scripts

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of the shell and Python scripts of FreeSurfer 8.2.0 that recon-all starts, each written from its behaviour spec in
[`specs/`](../../specs/) and from black-box runs of the official script, by the ninth FreeSurfer clean-room chain (from 2026-12-27). The specs
were written by the replicas' authors as spec writers (`docs/porting-guide.md` §1): behaviour, conventions and messages, never code.
FreeSurfer's scripts are text files: the implementers ran them and never opened one, nor recon-all's own copies in the recordings. They
never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository), the installed package's
Python or libraries, the unit oracle's build tree, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`,
`crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`,
`docs/completeness/freesurfer*`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers' models), nor other
agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each script's command line, steps, messages, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's scripts, beside the clean room and alone | the usage's text as the script prints it, the order of its checks, which options have one dash, what is logged and what is only printed, how a step's two streams follow each other in a log |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`; `larmorx-fs-core` (the process, times, the system's names) and the program crates whose programs the scripts run (`larmorx-fs-cortex`, `-fs-measures`, `-fs-surfaces`, `-fs-volumes`), clean rooms too; `bbregister` in `larmorx-fs-cortex` as a model of a script in this way | the process, its messages and files; the steps |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `shell.rs`: the shell's `echo`, its numbers and its stack of folders, `date`, `uname -a`, `ls -l`, `UpdateNeeded`, `getfullpath`, `fs_time`, the run times' decimals | `specs/seg2cc.md` §2; `specs/getfullpath.md` §2; `specs/mergeseg.md` §2 (the shell's numbers); the manuals of tcsh and GNU coreutils | 1 |
| `experts.rs`: the expert options' files and their check | `specs/fsr-getxopts.md`; `specs/seg2cc.md` §6 | 1 |
| `frame.rs`: the log, its first and last lines, a step (larmorx's own design) | `specs/rca-surfreg.md` §4, §5, §7; black-box runs | 1 |
| `steps.rs`: FreeSurfer's programs as functions with streams of their own (larmorx's own design) | black-box runs for the order of the lines | 1 |
| `rca-surfreg` (`rca_surfreg/`; its usage as the script prints it, `usage.txt`) | `specs/rca-surfreg.md`; black-box runs for the order of the checks, the spellings of the options and the failures | 1 |
| `label-cortex` (`label_cortex/`; its usage and help as the script prints them, `help.txt`) | `specs/label-cortex.md`; black-box runs for the order of the checks, the names in the commands, what counts as made | 1 |
| `mri_mergelabels` (`mri_mergelabels.rs`; its usage as the script prints it, `mri_mergelabels.txt`): each file read once (larmorx's own design), the calculator's sums | `specs/mri_mergelabels.md`; black-box runs for the sums of what is no number, an output among the inputs | 1 |
| `pctsurfcon` (`pctsurfcon/`; its usage and help as the script prints them): not on the command line yet, as `mri_segstats --annot` is not written | `specs/pctsurfcon.md`; black-box runs for the subject a registration names, the log's lines | 1 |
