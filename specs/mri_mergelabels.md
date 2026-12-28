# `mri_mergelabels` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-30, a tcsh script). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the specs of the programs it runs and black-box runs of the official script only. The shell's behaviours (names read again, `echo`, `-help` inside an argument, `tee`'s status) are `specs/seg2cc.md` section 2.

`mri_mergelabels -i <label> -i <label> ... -o <label>` puts label files one after the other; `label-cortex --fix-ga` runs it.

1. Where no folder of the `PATH` has a program `getpwdcmd`: reports `getpwdcmd: Command not found.` (FS-1972). FreeSurfer keeps it in `fsfast/bin`, which a whole set-up (recon-all's, `SetUpFreeSurfer`'s) puts on the `PATH`: nothing is said there. No argument: the usage, status 1. `$FREESURFER_HOME/sources.csh` read (as `specs/mergeseg.md` section 2).
2. Options in order: `-i <label>`; `-d <folder>` (every `*.label` of it, in the names' order; none reports `ls: No match.` and adds nothing); `-o <label>`; `-verbose`, `-echo`, `-debug` (the shell's trace: not reproduced); `-version` (printed, status 0).
   Printed, status 1: `ERROR: flag <flag> requires one argument`; `ERROR: <name> does not exist`; `ERROR: <flag> not recognized`; then `ERROR: not enough inputs specified` (fewer than two), `ERROR: no output specified`.
3. The output's folder made. The output: the first file's first line (its words, one blank between them); the sum of the files' second lines; each file from its third line on, as it is. Prints `Done`, status 0. An output that cannot be made: the shell's `<name>: <reason>.`, status 1.

A vertex two labels hold stays twice (kept: the help says so).

The defects:

- FS-1972: the message of step 1 where `$FREESURFER_HOME/fsfast/bin` is not on the `PATH`; its answer is not used. larmorx says nothing; `reproduce` says it under the same condition.
- FS-1973: a file whose last line has no new line: the next file's first vertex goes on that line; larmorx starts a line.
- FS-1974: a second line that is not a number of vertices (or a file of one line, a folder): the shell's calculator reports `(standard_in) 2: syntax error` where the count is empty, `(standard_in) 1: syntax error` where the sum already is, and the sum is empty (a file of one line: that line is its second line too; a folder: `head: error reading '<name>': Is a directory`, and `tail`'s), or it takes a word for 0 and a decimal as it is; status 0. larmorx prints `ERROR: <name> is not a label file: its second line is not a number of vertices`, status 1, nothing written.
- FS-1975: an output that is one of the inputs is emptied before it is read, its vertices lost and still counted. Where the output is a **later** input, what was written so far is read when that label's turn comes; when that is more than some 4,096 bytes **the script never ends**: `tail` reads what it writes, and the file grows until the disk is full (6 GB in a minute **(observed)**: never run it without a limit on the file's size). larmorx reads every input first; its `reproduce` ends too, after one copy.
- FS-1277, FS-1278: the first line and the names read again as shell words, printed through `echo`.

Validation plan: the golden cases (labels with and without a last new line, a count with blanks, files that are no labels, folders, an output among the inputs); inside `label-cortex`'s recorded v8 steps.
