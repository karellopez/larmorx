# Provenance: larmorx-fs-topology

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's programs that make the first surface of a cortex a sphere without holes, each written from its behaviour
spec in [`specs/`](../../specs/) and from black-box runs of the official program, by the seventh FreeSurfer clean-room chain (from
2026-12-25). The specs were written by the replicas' author and the spec writer (`docs/porting-guide.md` §1): behaviour, conventions and
messages, never code. The implementers never opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`,
GitHub's repository), the installed package's scripts, Python or libraries, the unit oracle's build tree, the replica crates
(`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the documents and tools written from those sources
(`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers'
models), nor other agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs through the oracle-output cache, the open comparison tool `validation/investigations/freesurfer-mris-fix-topology-compare/` and recon-all's recorded files | the lines and files each step is compared with; the help's text; everything marked **(observed)** |
| larmorx's own Apache-2.0 code: `larmorx_core` (`defects`, `glibc_qsort`, `math`, `wide`); `larmorx-fs-core` and `larmorx-fs-surf` (the same clean room, other chains) | the process, its messages, draws and files; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
