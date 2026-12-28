# `vertexvol` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-32, a tcsh script). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the specs of the programs it runs and black-box runs of the official script only. The shell's behaviours (names read again, `echo`, `-help` inside an argument, `tee`'s status) are `specs/seg2cc.md` section 2.

`vertexvol --s <subject> --lh|--rh [options]` gives the cortex's volume at each vertex of a hemisphere; recon-all runs it with `--th3`.

1. No argument: the usage, status 1. The help test (the usage, `vertexvol 8.2.0`; there is no help text; status 1), the version test (status 0). `sources.csh` (`specs/mergeseg.md` §2).
2. Options: `--s <subject>`, `--lh`, `--rh`, `--o <file>` (`<h>.volume`), `--th3` (default), `--no-th3`; read without effect: `--log <file>`, `--nolog`, `--no-log`, `--tmp <folder>`, `--tmpdir <folder>`, `--cleanup`, `--nocleanup`; `--debug` (not reproduced).
   Printed, status 1: `ERROR: flag <flag> requires one argument`; `ERROR: Flag <flag> unrecognized.` and the arguments; `ERROR: must spec subject`; `ERROR: must spec hemi`; `ERROR: cannot find <subject>` (the order: the subject, the hemisphere, then `SUBJECTS_DIR`, tcsh's `SUBJECTS_DIR: Undefined variable.`, then the subject's folder; `--s ""` counts as given: `<SUBJECTS_DIR>//surf: No such file or directory.`). The usage, the help and the version come before `FREESURFER_HOME` is asked for. Of `--lh` and `--rh` the last counts. `FS_GII` (empty when not set) is added to the overlays' names.
3. Goes into `<SUBJECTS_DIR>/<subject>/surf` (the shell's message, status 1, when it cannot) and prints its physical name.
4. "Missing or older" is `UpdateNeeded`'s answer (`specs/freesurfer-small-scripts.md` §8: a source that is not there makes it say 1 too; the same time is not older). `<h>.area.mid` missing or older than `<h>.area` or `<h>.area.pial`: runs `mris_calc -o <h>.area.mid <h>.area add <h>.area.pial`, then `mris_calc -o <h>.area.mid <h>.area.mid div 2`. Each command is printed first.
5. `--th3`: the output missing or older than `<h>.white`, `<h>.pial` or `label/<h>.cortex.label`: runs `mris_convert --volume <subject> <h> <SUBJECTS_DIR>/<subject>/surf/<output>` (which puts `<h>.` before a name without it, so such an output is made at every run: kept). The output's name is taken as it stands behind the `surf` folder: `../stats/x` works, an absolute one does not (FS-2464). `FS_GII`'s ending is not looked at in the comparison with the surfaces and the label.
   `--no-th3`: runs `mris_calc -o <output> <h>.area.mid mul <h>.thickness`.
6. Prints a line of one blank and `vertexvol Done`, status 0. A command that fails: prints the date, `ERROR: vertexvol` and the command (standard output), status 1; what the shell says of a program that crashed (`Segmentation fault`) stands before them on standard error. A relative `FREESURFER_HOME` leads nowhere from the `surf` folder: `mris_convert --volume` then does not find `FreeSurferColorLUT.txt` and crashes. A map cut short: the values after its end are memory (FS-1120's kind).

The defects:

- FS-1976: a relative `SUBJECTS_DIR` does not lead to the subject from its `surf` folder: `mris_convert` fails; larmorx takes it from the folder the script starts in.
- FS-1977: `--no-th3` with `FS_GII` and no `--o`: the output is `<h>.volume.gii.gii`; larmorx `<h>.volume.gii`. The same with `--o lh.v.gii` (`lh.v.gii.gii`; relay 60, the ninth chain's question): the same defect, the ending added to a name that has it; by default (rule A) such a name stays as given.
- FS-2464: `--th3` with `--o` and an absolute name: `<surf folder>/<that name>` is asked of `mris_convert`, which cannot write it: `ERROR: vertexvol`, status 1 (`--no-th3` takes the name as it is). By default (rule A) the volume is written where the name says, and looked for there.
- FS-1274, FS-1277, FS-1278.

Validation plan: the open probe `validation/investigations/freesurfer-small-scripts-probe` (43 calls with FreeSurfer's answers, `calls/vertexvol.txt`: 35 with stand-ins or without a program, 4 with FreeSurfer's own on a made subject, whose numbers it holds; every option, what is made already, every age, every failure); the 36 recorded steps (`<h>.area.mid` and `<h>.volume` equal to the byte); the golden cases (every option, what is made already, the failures).
