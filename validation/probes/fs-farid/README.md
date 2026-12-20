# fs-farid: Farid's linear alignment (MRIfaridAlignImages)

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS: it names FreeSurfer's functions and runs the replica.

Track A's relay 76 (`mri_ca_register -align`'s first piece): FreeSurfer 8.2.0's `MRIfaridAlignImages`
(`utils/mrimorph.cpp`, with `ComputeStepTransform` and `farid_align`) against the port's
(`larmorx-freesurfer-gca`'s `farid.rs`) on generated volume pairs.

- `fsfarid.cpp` -> `<workspace>/oracles/freesurfer-8.2.0-probes/fs-farid/fsfarid` (`build.sh [<workspace>]`,
  inside `scripts/orchestration/boxed.sh`; the unit oracle must be built first, as for fs-careg):
  `fsfarid <source> <target>`: the source's voxel-to-voxel transform to the target refined by
  `MRIfaridAlignImages`; FreeSurfer's lines, then `m <row> <col> <bits>` for the result's 16 elements.
- The port's side: `cargo build --release --example fs_farid_probe -p larmorx-freesurfer-gca`
  (`fs_farid_probe <source> <target> [fix|reproduce]`, the same lines).
- `check.py <fs_farid_probe> [--only a,b]`: six generated pairs (quadratic blobs, plain arithmetic: `shift`,
  `stretch`, `float`, `short`, `same`, `empty`) written to `<workspace>/oracles/inputs/fs-farid/<case>/`; the
  official probe through the oracle-output cache (one thread; `FREESURFER_HOME`, `FS_LICENSE`, no diagnostic
  level), the port in both modes; standard outputs and statuses compared.

      scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-farid/check.py <target>/release/examples/fs_farid_probe

- 2026-12-20 (relay 76): 6 cases, both modes: identical (the 16 elements' bits and the lines; `stretch` and
  `empty` converge with `final contrast scaling`, the others run the 30 iterations).
