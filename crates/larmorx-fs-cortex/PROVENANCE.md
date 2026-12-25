# Provenance: larmorx-fs-cortex

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's programs that carry values between images and the cortex, each written from its behaviour spec in
[`specs/`](../../specs/) and from black-box runs of the official program, by the sixth FreeSurfer clean-room chain (from relay 1,
2026-12-25), on the libraries of the other chains ([`larmorx-fs-core`](../larmorx-fs-core/PROVENANCE.md),
[`larmorx-fs-surf`](../larmorx-fs-surf/PROVENANCE.md)). The specs were written by the replicas' authors as spec writers
(`docs/porting-guide.md` §1): behaviour, conventions and messages, never code. The implementers never opened FreeSurfer's source
(`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository), the installed package's scripts, Python or
libraries, the unit oracle's build tree, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`,
`crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`,
`docs/completeness/freesurfer*`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers' models), nor other
agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs, through the open comparison tools (`validation/investigations/freesurfer-mri-segreg-probe/`: run, its README read) and beside the clean room | everything marked **(observed)** |
| larmorx's own Apache-2.0 code: `larmorx_core` (`defects`, `wide`, `math`), `larmorx-fs-core` and `larmorx-fs-surf` (clean rooms) | the process, its messages and files; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mri_segreg` (`mri_segreg/`) | `specs/mri_segreg.md` | 1 |
