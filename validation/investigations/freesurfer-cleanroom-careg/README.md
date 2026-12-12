# freesurfer-cleanroom-careg: the candidate of `mri_ca_register`'s program-level clean room

`candidate/` is a small program over `crates/larmorx-fs-atlas` (larmorx's program-level clean room of FreeSurfer
8.2.0's `mri_ca_register`, written from `specs/freesurfer-mri-ca-register.md`), in its own workspace (never part of
larmorx's build). It takes recon-all's arguments after its own, as the open comparison tool
`validation/investigations/freesurfer-mri-ca-register-compare/` gives them (the spec's §6.5):

```sh
fs-careg-candidate [--upstream-defects fix|reproduce] [--n-threads N] [--stage initial|full] <mri_ca_register's arguments>
```

`--stage initial` writes the initial morph (the affine's placement, §4.3) without registering (for checking the
files' fixed fields); the thread count is `--n-threads`, else `-threads`, else `OMP_NUM_THREADS`.

## Build and run (on the reference machine)

```sh
source scripts/orchestration/env.sh      # or the relay's env.sh
cd validation/investigations/freesurfer-cleanroom-careg/candidate
cargo build --release --offline -j 8     # its own Cargo.lock; target in $CARGO_TARGET_DIR
cd -
T=validation/investigations/freesurfer-mri-ca-register-compare/compare.py
scripts/orchestration/boxed.sh 10 python -P $T cli --candidate "$CARGO_TARGET_DIR/release/fs-careg-candidate --upstream-defects reproduce"
scripts/orchestration/boxed.sh 10 python -P $T candidate --head ds000005-sub-01 \
  --candidate "$CARGO_TARGET_DIR/release/fs-careg-candidate" --threads 6 --tag <tag>
```

Every command that runs an original program or uses the oracle cache starts with
`export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64` (the cache's key holds it).

## Results

| Relay | What | Result |
|---|---|---|
| 27 | `cli` (23 cases), `reproduce` | 12 the same; 11 differ: the help's text (8 cases print FreeSurfer's 130-line help, not in the spec yet: the candidate prints its first 8 lines), FS-271 (`-dt`, `-T` alone: FreeSurfer crashes, the candidate ends with its message), FS-273 (101 `-ri`) |
| 27 | `cli`, `fix` | the same 12 apart from the 8 error cases, which differ by FS-01's NUL byte after the C-style error (corrected by default) |
| 27 | the initial morph (`--stage initial`) on ds000005-sub-01 | see the relay's NOTES (fixed fields, node coordinates, labels) |
| 27 | the whole program on ds000005-sub-01 | see the relay's NOTES (the measures against the band, the speed) |
