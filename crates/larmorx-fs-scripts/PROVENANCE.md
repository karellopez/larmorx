# Provenance: larmorx-fs-scripts

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of the shell and Python scripts of FreeSurfer 8.2.0 that recon-all starts, and of small programs that they and it run, each written from its behaviour spec in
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
| larmorx's own Apache-2.0 code: `larmorx_core::defects`; `larmorx-fs-core` (the process, times, the system's names, volumes, labels), `larmorx-fs-surf` (surfaces, the vertex nearest to a point) and the program crates whose programs the scripts run (`larmorx-fs-cortex`, `-fs-measures`, `-fs-surfaces`, `-fs-topology`, `-fs-volumes`), clean rooms too; `bbregister` in `larmorx-fs-cortex` as a model of a script in this way | the process, its messages and files; the steps |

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
| `pctsurfcon` (`pctsurfcon/`; its usage and help as the script prints them) | `specs/pctsurfcon.md`; black-box runs for the subject a registration names, the log's lines | 1, 4 |
| `frame.rs`, `shell.rs`, `steps.rs`: the head and the tail that each script says of itself, a `tee` that finds its log from another folder, names that a step is given whole and called as the script calls them (larmorx's own design), what the shell says of a word that is no number, `dirname`; `temporary.rs`: the temporary folder | `specs/mergeseg.md` §2, §3; `specs/fscalc.md` §3; `specs/freesurfer-classic-small.md` §3; black-box runs of `mergeseg` with some eighty words as a number | 2 |
| `fscalc` (`fscalc/`; its usage and help as the script prints them) | `specs/fscalc.md` | 2 |
| `mergeseg` (`mergeseg/`; the same) | `specs/mergeseg.md`; black-box runs for `--segid` after `--segid-only` | 2 |
| `seg2cc` (`seg2cc/`; the same): the steps in the folder the process is in (larmorx's own design) | `specs/seg2cc.md` | 2 |
| `defect2seg` (`defect2seg/`; the same) | `specs/defect2seg.md` | 2, 4 |
| `mri_relabel_hypointensities`: the cortex's voxels listed once and tested on all threads, those far from every vertex by a line through the surface (larmorx's own design) | `specs/mri_relabel_hypointensities.md`; `specs/freesurfer-surfio.md` §148 (the search's reach); black-box runs for labels that are no whole numbers and surfaces beside the volume | 2 |
| `mri_cor2label` (`mri_cor2label/`; its usage and help as the program prints them) | `specs/mri_cor2label.md`; `specs/freesurfer-surfio.md` §128.3, §132 (rings, patches and their table); black-box runs for the options of a surface together, a ring after an erosion, the overlay's header | 2 |
| `mri_volsynth` (`mri_volsynth/`; the same): the Fourier smoothing as three passes of its own transform (larmorx's own design) | `specs/mri_volsynth.md`; `specs/ranlux.md` §10.4 (the draws' order); black-box runs for the ratios of several frames, the rescaling's arithmetic, the names of formats | 2 |
| `UpdateNeeded`, `fsr-checkxopts`, `fs-check-os`, `fs-check-version` (`checks/`; the usages and helps as the scripts print them) | `specs/freesurfer-small-scripts.md` §8, §9, §12, §13; the open probe's calls; black-box runs of `fs-check-version --test` and of its log | 2 |
| `fsr-getxopts` (`experts.rs`) and how the scripts take a file's options | `specs/fsr-getxopts.md`; black-box runs for keys that are numbers | 3 |
| `fname2stem` (`names.rs`; its usage as the script prints it) | `specs/freesurfer-small-scripts.md` §7; black-box runs | 3 |
| `csvprint` (`csvprint.rs`; the same), `python.rs`: what Python says where it ends a script | `specs/freesurfer-small-scripts.md` §10, §14; Python's documentation of `csv` and `repr`; `larmorx_core::python` (a port of CPython's); black-box runs for rows that are too short | 3 |
| `rca-config`, `rca-config2csh` (`config/`): a reader of YAML 1.1 of larmorx's own, the arguments' rules, the usage's lines | `specs/freesurfer-small-scripts.md` §10, §11; the YAML 1.1 specification and its types (yaml.org); Python's documentation of `argparse`; black-box runs of files right and wrong for the words of the errors | 3 |
| `make_upright` (`make_upright.rs`; its usage as the script prints it) | `specs/freesurfer-small-scripts.md` §6 | 3 |
| `longmc`, `rca-base-init`, `rca-long-tp-init` (`longitudinal/`; their usages and helps as the scripts print them): the steps from the folder the process is in, no pause (larmorx's own design) | `specs/freesurfer-small-scripts.md` §1 to §4; the open probe's calls; black-box runs with stand-ins for what is said where a text cannot be written, variables that are no numbers, empty names | 3 |
| `vertexvol` (`vertexvol/`; its usage as the script prints it): the steps from the folder the process is in (larmorx's own design) | `specs/vertexvol.md`; black-box runs for the order of the checks, what is said of each name, what counts as made, GIFTI's names | 4 |
| `fs_temp_dir` (`temporary.rs`; its help as the program prints it, `fs_temp_dir.txt`), `extract_talairach_avi_QA.awk` (`talairach_qa.rs`) | `specs/freesurfer-classic-small.md` §3, §5; black-box runs of the script on logs of our own for its count of rows, words that are no numbers and files that are not there | 4 |
