# `fsr-getxopts` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-35, a tcsh script). Written by the replica's author (track F, relay 4) as the spec writer, for the clean room, which works from this file, the specs of the programs it runs and black-box runs of the official script only. The shell's behaviours (names read again, `echo`, `-help` inside an argument, `tee`'s status) are `specs/seg2cc.md` section 2.

`fsr-getxopts <key> <file> [<file> ...]` gives the expert options of one program: recon-all's stream, `label-cortex` and `rca-surfreg` take what it prints as words of a command line.

1. Fewer than two arguments: nothing printed, status 0.
2. File by file: one that does not exist: prints `ERROR: cannot find <file>`, status 1 (nothing of the files before it is printed). A folder reports `cat: <file>: Is a directory` and counts as empty.
3. A line that holds `#` anywhere counts for nothing. Of the others, those whose first word (blanks: spaces, tabs) is the key: as numbers when both are numbers (`01` is `1.0`), else as text. The words of these lines are kept, line after line, file after file, **less the first word of each file's first one: of a file's further lines the key itself stays among the words** (`mri_fill -a 1` and later `mri_fill -d 2` in one file give `-a 1 mri_fill -d 2` **(observed)**; the earlier text said otherwise). Kept in both modes: a file with a key twice is what `fsr-checkxopts` refuses, and recon-all asks that first. A carriage return is part of its word.
4. Prints the words on one line, one blank between them (an empty line when there are none), status 0.

FreeSurfer's shell expands what it keeps: braces, a leading `~`, `=N` (FS-1277; an unknown user or an open brace ends the script with the shell's message, status 1), and backslash sequences in the printed line (FS-1278). The words are printed as **one** word, so an only option `-n` is taken for the printing command's own and `-n 3` is not: nothing is printed, not even a new line, so a script that takes the options from it runs its program without them (FS-1835; `-n` with other options is printed). larmorx gives the words as written.

Validation plan: `validation/investigations/freesurfer-small-scripts-probe/calls/fsr-getxopts.txt` (open): 23 calls with FreeSurfer's answers, `compare.py --program fsr-getxopts --candidate ...` asks another program the same; the golden cases (three files: comments, a line that starts with blanks, a key twice, options with quotes, patterns, braces, a last line without a new line); inside `label-cortex`'s and `rca-surfreg`'s recorded steps; an only `-n` and a backslash sequence, alone and in the command line `rca-surfreg -dontrun -expert <file>` prints (Linux).
