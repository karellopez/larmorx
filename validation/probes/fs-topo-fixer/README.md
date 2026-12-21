# fs-topo-fixer: `mris_topo_fixer`, the official program against the port

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

`check.py` runs FreeSurfer 8.2.0's official `mris_topo_fixer` (through the oracle-output cache, one
thread) and the port (`larmorx-freesurfer --upstream-defects reproduce freesurfer mris_topo_fixer`)
on the same cases and compares the exit status, both streams and every file written (see the
module's text for the subjects it makes and the cases).

    python -P validation/probes/fs-topo-fixer/check.py <larmorx-freesurfer> [--only <case,...>]

Run it inside a memory box (`scripts/orchestration/boxed.sh 8 ...`). The inputs are made under
`<workspace>/oracles/inputs/fs-topo-fixer/cases/` (ds000005-sub-01-classic's recorded
`lh.orig.nofix`, `lh.qsphere.nofix`, `brain.mgz`, `wm.mgz`; fsaverage4's `lh.white`).

State (relay 74 of track D, part 1 of the port): the cases before the defects' identification are
compared in full; `recon` (recon-all's call) up to `identify defects...` and the `lh.input` surface.
Relay 74's result (the port at ce05787f): 14 cases, CHECK-PASS (`recon` the same up to the identification, its `lh.input` the same; FS-1541 and FS-1543 reproduced). FS-1542 (no subject or hemisphere: FreeSurfer reads the environment's first variable) has no case: the port names `(null)` by design.
