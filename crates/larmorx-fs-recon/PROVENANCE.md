# Provenance: larmorx-fs-recon

**Clean-room implementation. No FreeSurfer code was used.**

A clean room of FreeSurfer 8.2.0's `recon-all`, the script that makes a head's whole anatomical analysis, written from its behaviour spec
([`specs/recon-all.md`](../../specs/recon-all.md), its second part `specs/recon-all-steps.md`) and from black-box runs of the official script, by the eighth FreeSurfer clean-room chain (from
2026-12-29). The spec was written by the replica's author as the spec writer (`docs/porting-guide.md` §1): behaviour, conventions and messages, never
code. The script is a text file: the implementer ran it and never opened it, nor its own copies in the recordings (`recon-all.local-copy`), nor its
file of parameters (`recon-config.yaml`), which the program reads as data at run time. The implementer never opened FreeSurfer's source, the installed
package's scripts, Python or libraries, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the
documents and tools written from those sources, nor other agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| `specs/recon-all.md`, `specs/recon-all-steps.md`, and `specs/freesurfer-small-scripts.md`, `specs/fsr-getxopts.md`, `specs/freesurfer-classic-small.md` §5 for its helpers | the arguments, the checks, the records, the steps and their files, the defects |
| Black-box runs of the official `recon-all` with a stand-in in the place of every program (`validation/investigations/freesurfer-cleanroom-recon-all/`) | which flag turns on which step, every command line, every message, what stands in which record, what an existing file changes |
| The recorded runs' `recon-all.cmd`, `recon-all.log` and `recon-all-status.log` | the same on real heads |
| `recon-all -help`, the public help | the flags' names |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx-fs-core`, `larmorx-fs-scripts` (the helpers as functions) | |

## Pieces

| Piece | From | Relay |
|---|---|---|
| `options.rs`, `steps.rs`: the flags, the steps they turn on and off | spec §2; runs with `-dontrun` of each flag alone and after `-all` | 7 |
| `start.rs`, `texts.rs`: the checks, the folders, the expert options, the seed points | spec §3, §4; runs of each refusal | 7 |
| `records.rs`, `system.rs`: the texts in `scripts/`, the two ends, the system's small programs | spec §4, §6; `specs/seg2cc.md` §2 | 7 |
| `stage.rs`: a step told and run, hemispheres side by side (larmorx's own design) | spec §7; runs with `-parallel` | 7 |
| `volumes.rs`, `surfaces.rs`, `tables.rs`: the steps | spec §7 to §9; runs with stand-ins | 7 |
| `place.rs`: the surfaces placed and placed anew, the second image, `-conf2hires`, high myelin | steps spec §5 (29, 39 to 46); runs with stand-ins | 7 |
| `longitudinal.rs`: a base and a longitudinal subject | spec §9a, steps spec §6; runs with stand-ins | 7 |
| `usage.txt`, `help.txt` | what `recon-all` and `recon-all -help` print | 7 |
| `programs.rs`: what runs the programs is given to the script (larmorx's own design) | | 7 |
| `files.rs`: what each program reads, writes and takes (larmorx's own table) | larmorx's own programs under strace (`validation/investigations/freesurfer-cleanroom-recon-all/traces.py`), their times and memory | 8 |
| `engine.rs`: what runs side by side, the texts in the script's order (larmorx's own design) | | 8 |
