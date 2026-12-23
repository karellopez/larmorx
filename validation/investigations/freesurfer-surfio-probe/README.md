# FreeSurfer 8.2.0's surface files, as a black box

The probe behind the **(observed)** marks and the open validation plan (§170) of
[`specs/freesurfer-surfio.md`](../../../specs/freesurfer-surfio.md): a surface read (`MRISread`, `MRISfastRead`), its positions alone,
written (`MRISwrite`), and the type a name gives. **Open to the clean-room implementers of that spec**: the files here hold only calls of
FreeSurfer's functions by name, the reading and printing of their arguments, results and the structures' fields, and a
comparison loop; no FreeSurfer code, nothing written from its source. The implementer runs the prebuilt probe and the loop; building
the probe reads the unit oracle's build tree, which is closed to FreeSurfer's clean-room implementers, so they never build it.

| File | What it is |
|---|---|
| `fs_surfio_probe.cpp` | the commands below; the rest of the probe (the batch, the child processes, the encodings of numbers, strings, matrices and geometries) is the fs.volume probe's source, included whole ([`../freesurfer-volume-probe/`](../freesurfer-volume-probe/README.md)): its own commands work here too |
| `build.sh` | builds it with the fs.volume probe's build: `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step) |
| `compare.py` | the comparison loop: the cases of this module; the loop itself is the fs.volume probe's `compare.py`, imported from its folder; `list`, `refs`, `compare` |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe` (its build in that folder's `BUILD_INFO.txt`, for the
orchestrator's check); its guard runs use `guard_malloc.so` beside it. Run it from that path when checking the hashes the spec records.

## Running it

`fs_surfio_probe batch <file>`: the fs.volume probe's batch, prefixes (`@<seconds>`, `+gdiag=<hex>`, `+gdiagno=<n>`, `+env=<NAME>=<value>`) and
lines (`<result> | <standard output> <standard error>`, `EXIT`, `CRASH`, `TIMEOUT`; its README, "Running it"). Each command here runs with
1 GiB of address space. A candidate is a program that takes the same commands.

```sh
C=validation/investigations/freesurfer-surfio-probe/compare.py
P=<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_surfio_probe
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 4 python -P $C refs --probe $P --scratch <scratch>/surfio
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 4 python -P $C compare --probe $P --candidate <the candidate> \
  --scratch <scratch>/surfio --mode reproduce   # then --mode fix
```

One scratch folder per run (the probe writes files into its working folder). A pass takes about a minute. The group `sreal` reads the
recorded heads' surfaces (`<workspace>/oracles/freesurfer-8.2.0/runs/...-classic-1thread/`), copied into the scratch folder: never written there.

## Encodings

Numbers, strings (`x` and hexadecimal bytes), matrices and geometries (on input) are the fs.volume probe's. Added here:

| Kind | Form |
|---|---|
| FILES | `n`, then n times a path (a string) and its bytes (a string, or `@<path>`: a file of the machine). The folder `s` of the working folder is emptied and entered, each file written at its path, the folders on the way made; a path that ends in `/` makes a folder alone. Names in the command are relative to `s` |
| SURF, a surface to write | the kind (3 triangles, 0 quadrangles), the counts of vertices and faces, the coordinates (one string: little-endian floats x y z per vertex), the faces (one string: 32-bit little-endian integers, three per face), the real-RAS flag, a geometry, the group-average area (float), the count of command lines and each as a string, the Talairach matrix (`null` or a matrix), the hemisphere, the name |
| a surface (printed) | `null`, or: the kind, the counts, the hemisphere (0 left, 1 right, 2 none, 3 both), its name, the real-RAS flag, that flag as the file gave it, the geometry (valid, three extents, three voxel sizes, the nine direction cosines, the centre, the name), the group-average area, the count of command lines and each, the coordinates and the faces as SURF's strings |
| the files (printed) | `\|`, then, sorted by name, the name and bytes of each file of `s` that the call made or changed |
| `hash` | before a command's arguments: every array and file is printed as `h<bytes>:<FNV-1a, 64 bits>` |

## Commands

The spec's sections in brackets.

| Command | Calls | Prints |
|---|---|---|
| `snt x` | `MRISfileNameType(name)` [§79] | the type |
| `srd FILES x i` | `MRISread(name, dotkrRasConvert)` [§85, §86] | the last error's code (`Gerror`), the surface |
| `srf FILES x` | `MRISfastRead(name)` [§85] | the same |
| `svo FILES x` | `MRISreadVerticesOnly(name)` [§83] | the last error's code, `null` or the count and the positions (one string) |
| `spo FILES x x` | `MRISread` of the first name, then `MRISreadVertexPositions(surface, second name)` [§124.6] | its value, the last error's code, the surface |
| `swr FILES SURF x` | `MRISwrite(surface, name)` [§82, §76, §77] | its value, the last error's code, the files |
| `srw FILES x i x` | `srd`, then `MRISwrite` under the second name | `null`, or its value and the files |

## The licence check

FreeSurfer's licence check prints the licence file's lines at a diagnostic level above 0 once it finds the file. Of the commands here
`spo`, `srd`, `srf`, `srw` and `swr` can reach it (`licence_reach.py` of the fs.volume probe, after each build): every line passes it
by its own switch (`SURFER_SIDEDOOR`), and the loop refuses a level above 0 on them and any line that sets `FREESURFER_HOME`,
`FS_LICENSE` or `DIAG_NO`. LARMORX has no such check: the switch means nothing to a candidate.

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 44 (2026-12-23), the prebuilt probe from `91660c2a4` (`5c1500d9...`; a second build gave the same bytes): eight groups (1,335 calls,
  43 memory or crash lines, 92 exits) in five passes at seed 7 that agree on every group (the cache refreshed, twice from it, twice
  without it); seed 13 without the cache; the probe as its own candidate: every line identical in either mode (log
  `oracles/logs/fs-surfio-probe-r44-2026-12-23.log`; the spec's §170.2). A pass takes 80 to 95 seconds beside other jobs.
- `licence_reach.py` on this build: the list above.
