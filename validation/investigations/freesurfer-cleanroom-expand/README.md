# `mris_expand`'s clean room beside FreeSurfer's program

The clean room (`crates/larmorx-fs-surfaces/src/mris_expand/`, written from `specs/mris_expand.md`) is not finished and in no command yet: a
surface moved by a distance in mm is FreeSurfer's to the last bit, but for `-norm`; a surface moved by a share of the thickness follows the
same rules but for the search over the sphere (§6).

* `golden.py <folder>`: the cases of `crates/larmorx-fs-surfaces/tests/expand.rs`, whose surface and results the test leaves in the folder with
  `FS_EXPAND_DUMP=<folder>`, beside FreeSurfer's official program (run, never opened): every position, byte for byte. It never gives the program
  an option that watches a vertex or writes snapshots.

The open probe of the specification, `../freesurfer-mris-expand-probe/`, runs every option on made surfaces.
