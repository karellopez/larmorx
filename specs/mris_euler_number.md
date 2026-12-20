# `mris_euler_number` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.4-25: the command line, the counts, `-o`, `-p` with its link removal, what it prints and
writes, every message, the exit statuses, the defects with their switches and the validation plan, §9). Written by the
replica's author (track C, relay 70) as the spec writer: behaviour, maths, conventions and messages, for the clean room,
which works from this file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read (§85), the Euler counts and the defect index (§144.1), the removal of
  a link (§144.2), the tangent planes (§94, "Tangent planes"), the patch written by its name (§124.1);
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, C's `atof`, the error messages and exit
  codes (`ErrorExit`), the diagnostic settings from the environment (§4).

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation in
the order written; C's `printf` conversions; C's integer division truncates towards 0). "Prints" is standard output;
"reports" is standard error. **(observed)** marks text taken from runs of the official program.

recon-all runs it twice per subject, after the topology fixer: `mris_euler_number ../surf/lh.orig.premesh` and the
same with `rh` (its text goes only into recon-all's log; it writes no file).

## 1. The command line

`mris_euler_number [options] <surface>`. First the version options (`specs/freesurfer-core.md` §13: `--version` or
`--all-info` as the only argument print and end with status 0; among other arguments they print and are removed, and
the run goes on). Then the diagnostic settings from the environment (core §4). Then, while the next argument starts
with `-`, one option: the text after the first dash is compared, without regard to case, with `-help`, `-usage` and
`-version`; when none matches, its first character (upper-cased) decides.

| Option | Values | Effect |
|---|---|---|
| `--help`, `--usage` | | the help (§10) on standard output, status 1 |
| `--version` | | the version line reported (core §13), status 1 (reached only when the version options left it) |
| first letter `P` | | the patch (§3) |
| first letter `T` | thresh | the link removal's threshold: C's `atof` (a word that is not a number gives 0), rounded to `float`; 2 by default |
| first letter `O` | file | the holes written to `file` (§2, §3); a later `-o` wins |
| first letter `?`, `H`, `U` | | the help, status 1 |
| anything else | | reports `unknown option <the argument as given>`, status 1 |

So `-patch`, `-p` and `-P` are the same option, `-help` (one dash) and `-u` give the help, `-version` (one dash) is an
unknown option (its first letter `V`), a lone `-` is an unknown option. An option's value is the next argument
whatever it starts with (`-o -t` writes to a file named `-t`).

**An option without its value.** `-o` as the last argument: no file is set, and no argument is left (the help, status
1). `-t` as the last argument: FS-1516: by default `mris_euler_number: option <the argument as given> needs a threshold`
reported, status 1; `reproduce`: a crash (status 139) at once.

**The arguments after the options.** None: the help, status 1. The first is the surface; anything after it is ignored.
The program's name in its messages is `argv[0]` as given (recon-all gives `mris_euler_number`).

## 2. The counts

The surface is read (`specs/freesurfer-surfio.md` §85; none: `<prog>: could not read surface file <name>` through
`ErrorExit` with `ERROR_NOFILE`, after the read's own messages, status 255). With `v`, `f`, `e` the counts of §144.1
(unripped vertices, unripped faces, edges between unripped vertices) and `x = v - e + f`, it prints:

```
euler # = v-e+f = 2g-2: <v> - <e> + <f> = <x> --> <1 - x / 2> holes
      F =2V-4:          <f> <m>= <2v>-4 (<2v - 4 - f>)
      2E=3F:            <2e> <m>= <3f> (<2e - 3f>)

total defect index = <d>
```

`x / 2` is C's integer division (towards 0: `x = -3` gives `1 - (-1) = 2`); `<m>` is empty where the equation holds and
`!` where it does not; `d` is §144.1's defect index `|2 - x| + |2e - 3f|`. The six spaces and the column of the second
and third lines are as shown **(observed)**: `"      F =2V-4:          "` and `"      2E=3F:            "`.

With `-o file` and no `-p`: the file is created (or emptied) and holds `1 - x / 2` as `%5d` and a newline (`    0`).
A file that cannot be opened: FS-1517 (by default `mris_euler_number: could not open <file> for writing: <the system's
reason>` reported, status 1, the printed counts kept; `reproduce`: a crash, status 139, standard output lost, §6).

Then the program ends with status 0 (without `-p`).

## 3. `-p`: the steep links removed, the patch

After §2's lines (the `-o` file is not written there with `-p`):

1. **The tangent planes** (`specs/freesurfer-surfio.md` §94): every vertex's `e1`, `e2` from its normal (the read's
   normals).
2. **The removal** (FreeSurfer's `MRISremoveTopologicalDefects(surface, thresh)`): for each vertex in number order whose
   rip flag is 0 (read once, before its neighbours), for each place `i` of its 1-hop neighbour list from 0 while `i` is
   below the list's length (read again at every step): a neighbour whose rip flag is set is passed; otherwise, in
   `float`, `d = (n.x - v.x, n.y - v.y, n.z - v.z)` (`n` the neighbour, `v` the vertex), `u = d.x e1.x + d.y e1.y + d.z
   e1.z`, `w = d.x e2.x + d.y e2.y + d.z e2.z` (each sum left to right), `r = u u + w w`, `z = d.x N.x + d.y N.y + d.z
   N.z` (`N` the vertex's normal). When `|r|` is not below `FLT_EPSILON` (2^-23) and `|z / r|` (a `float` quotient)
   is above `thresh`, the link between the vertex and that neighbour is removed (§144.2's `mrisRemoveLink`: the edge
   both ways, the faces of the vertex holding the neighbour ripped, a vertex left without an unripped face ripped), and
   the same place `i` is looked at again (the list is now shorter); else `i` goes on. A vertex ripped by a removal
   still has its remaining neighbours looked at. The tangent planes are not computed again.
3. Prints an empty line and `after editing:`, then the three lines of §2 with the new counts `v`, `e`, `f`, `x`, but
   with `2 - x` holes (not `1 - x / 2`: for a sphere cut open, the number of its boundary loops; kept, rule C), and
   `total defect index = <d>` (no empty line before it).
4. Prints `writing out patched surface to <surface>.edit` (the surface's name as given, `.edit` added) and writes the
   patch there (§124.1; the name's type decides the format: with `.edit` last, a binary patch: -1, the count of unripped
   vertices, then per unripped vertex its number plus 1 and its `x`, `y`, `z`, big-endian). A patch that cannot be
   written: the writer's messages (`error: <the system's reason>`, `error: MRISwritePatch: can't create file <name>`
   and a line holding one NUL byte, FS-01, reported **(observed)**), then FS-1518: FreeSurfer goes on and ends with status 0; by default
   status 1 after the rest of the run.
5. With `-o file`: the file holds `2 - x` (`%5d` and a newline); a file that cannot be opened: FS-1517 as in §2.

A surface name of 1,019 bytes or more (so that the patch's name with its `.edit` and the terminating NUL passes 1,024
bytes): FS-1519: FreeSurfer reports `*** buffer overflow detected ***: terminated` and aborts (status 134) after step
3's lines, which are lost (§6), and before the patch; by default the name is taken whole. (A name whose folder part is
992 bytes or more never gets here: the surface read aborts the same way first, `specs/freesurfer-surfio.md` §85's
Talairach look-up beside the surface; so FS-1519 needs a long last part, e.g. a folder of 821 bytes and a 197-byte file
name **(observed)**.)

## 4. Standard output and standard error

Standard error is written at once. Standard output is the C library's buffer (4,096 bytes to a pipe or a file): what
was not written out is lost when FreeSurfer crashes or aborts (FS-1516, FS-1517, FS-1519 with `reproduce`). Nothing is
printed with a time or a process number; the output is the same for every run.

## 5. Exit statuses

0 on success (and for the version options alone; and with `reproduce` for FS-1518); 1 for the help (every form),
`--version` among other arguments, an unknown option, and by default FS-1516, FS-1517 and FS-1518; 255 when the
surface cannot be read; the library's errors as `specs/freesurfer-core.md` gives them; `reproduce`'s crashes 139
(FS-1516, FS-1517) and abort 134 (FS-1519).

## 6. Threads

FreeSurfer runs the vertex normals of the read's metric properties on several threads (OpenMP); its results do not
depend on the count, and neither may the clean room's. Every other step is serial in FreeSurfer.

## 7. The defects (`larmorx_core::defects`)

FS-1516 to FS-1519 (the register's texts; their defaults and `reproduce` as above), with the library's FS-01 (an error
message's NUL byte), FS-362 (an unreadable file taken as an icosahedron), FS-989 and FS-990 (the link removal's counts
and kept links, §144.2). Kept as FreeSurfer (rule C): `-p`'s `2 - x` holes; `-t`'s `atof` (a word gives 0, which
removes every link with a height); `--help` ends with status 1; `-version` (one dash) is unknown.

## 8. What a run leaves

The `-o` file; with `-p` the patch `<surface>.edit`. Nothing else.

## 9. Validation plan (for the clean room)

- The 36 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres; the
  surface `?h.orig.premesh` each run left): the official program's text equals the text recon-all's log holds for the
  call **(observed: 36 of 36)**, and the clean room's must equal the official's.
  On every third run also `-p -o holes.txt` on the same surface and the counts and `-p` of the surface before the
  topology fix (`?h.orig.nofix`, Euler numbers -38 to -48 and more): the same text, patch bytes and holes file.
- Black-box cases against the official program (one thread, the oracle-output cache) on surfaces made with exact
  arithmetic, two triangles per unit square of the boundary of a set of unit voxels (coordinates in quarter steps): a
  6 x 6 x 6 cube (x = 2), a 6 x 6 x 2 slab with a 2 x 2 hole (x = 0), a 7 x 4 x 2 slab with two holes (x = -2), the
  cube without the two triangles of one square, the cube with its top face's centre 2.25 out; the counts of each; `-o`
  (twice); `-p` with the default threshold, `-t 0.25`, `-T 100`, `-t abc`, with `-o`; the help in its spellings,
  `-help`, no argument, `-o` alone, an unknown option, `-version`, `--version` alone and before a surface, a missing
  surface, extra arguments; `-t` without its value; `-o` into a missing folder with and without `-p`. Compare the exit
  status, both streams and each output's bytes. **(observed)** 28 of 28 identical for the replica with `reproduce`.
- Linux-only cases: `-p` where a folder has the patch's name (FS-1518), `-p` with names of 1,018 and 1,019 bytes whose
  last part is 196 and 197 bytes long (FS-1519 at 1,019 only).
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on recorded calls; memory
  against the official program's peak (`tests/parity/test_memory_peak.py`'s rule).

## 10. The help text **(observed)**

`--help` (and every help form) prints, on standard output (tabs as in the original; the line `				Help` first, two
empty lines last):

```
				Help

NAME
	mris_euler_number

SYNOPSIS
	mris_euler_number [<options>] insurf

DESCRIPTION
	This program computes EulerNumber for a cortical surface

POSITIONAL ARGUMENTS
	insurf
		input surface file

REQUIRED FLAGGED ARGUMENTS
	None

OPTIONAL FLAGGED ARGUMENTS
	-o outfile
		write number of holes to outfile

OUTPUTS
	eulernumber
		EulerNumber as text to stdout

EXAMPLE 1
	mris_euler_number surface

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>
```
