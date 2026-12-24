# larmorx-nc: the FSL replicas

This directory holds `larmorx-nc`, the package of **replicas** of FSL tools: Rust translations
of FSL's source code, written to give FSL's output bit for bit. They are derived works of FSL,
so they are distributed under the **FSL Licence** (`LICENSE`): **non-commercial use only**,
without financial return, with the licence's conditions passed on to every receiver, and with
all original and amended source code included. "nc" stands for non-commercial.

One crate here is not FSL's: `larmorx-nc-tkregister2`, FreeSurfer's `tkregister2_cmdl` under CorTechs'
non-commercial agreement, a program of its own ([below](#the-second-program-larmorx-nc-tkregister2)).

The rest of larmorx is Apache-2.0. Why this directory is separate, and how the two tracks
relate, is in [docs/licensing.md](../docs/licensing.md):

- A translation of FSL's source is a derived work of FSL, so it stays under the FSL Licence.
- The main `larmorx` package has a **clean-room original** of each tool, written without
  seeing FSL's source or this directory (Apache-2.0, `crates/`; for mcflirt `crates/larmorx-mri`,
  `lx.mri.hmc`). The replica gives FSL's bits; the original gives the same behaviour within
  the validated thresholds and can be used commercially.
- Licence families never mix in one binary. These crates may use the Apache crates
  (`larmorx-core`; Apache-2.0 code may be included, with its notices), but no Apache crate may
  depend on them, and they never link the GPL replicas (`crates-gpl/`): the FSL Licence's
  conditions and the GPL exclude each other. `larmorx` (its command line and its Python
  wrappers) and the validation package run the replica only as a separate program, and
  import nothing from it.
- FSL's original source of every replicated part is in `fsl-source/` (with `MANIFEST.tsv`):
  the licence requires it in every copy.

## Contents

| Crate | What |
|---|---|
| `larmorx-nc-core` | the FSL libraries the replicas share, each translated once: NIfTI I/O as FSL does it (NewNifti, znzlib, `FSLOUTPUTTYPE`), `volume<T>` (newimage, every element type it is instantiated with), interpolation (trilinear, sinc, splines), smoothing, FLIRT's cost functions (`costfns`), the optimiser (`optimise`), the transform algebra and `.mat` files (miscmaths), triangle meshes (meshclass: `mesh`), utils' option parser (`options`), what FSL's scripts run of avwutils and fslpy (`avwutils`), Armadillo's matrix rules as armawrap evaluates them (`arma`), x87 extended precision where FSL's NIfTI code uses `long double` (`x87`), SSE's NaN rules (`sse`), and the C and C++ libraries as FSL's Linux build calls them (glibc 2.35's `sinf`, `cosf`, `sincosf`, `logf`, `atan2f`, `tanh`, `pow`, `exp`: `glibc_float`, `fdlibm`, `glibc_double`; libstdc++'s formatted input, `std::sort`, `std::nth_element`: `istream`, `stdsort`). Its API: `larmorx-nc-core/PROVENANCE.md` |
| `larmorx-nc-mcflirt` | the `mcflirt` replica (head-motion correction): every option, message, exit status and output file of mcflirt 2111.0 (FSL 6.0.7.23; first made for 6.0.7.17). Provenance: `larmorx-nc-mcflirt/PROVENANCE.md` |
| `larmorx-nc-bet` | the BET replicas (brain extraction): `bet` (its variations `-R`, `-F`, `-Z`), `bet2` and `betsurf` of fsl-bet2 2111.9 (FSL 6.0.7.23; first made for 2111.8, FSL 6.0.7.17), every option, message, exit status and output file; with `-S`, `-B`, `-A`, `-A2` (FLIRT, standard_space_roi, FAST, fslmaths, fslstats and betsurf in its process). Provenance: `larmorx-nc-bet/PROVENANCE.md` |
| `larmorx-nc-fugue` | the PRELUDE replica (phase unwrapping): `prelude` of fsl-fugue 2603.0 (FSL 6.0.7.23), every option, message, exit status and output file, with newimage's complex reader in the core. Provenance: `larmorx-nc-fugue/PROVENANCE.md` |
| `larmorx-nc-cli` | the `larmorx-nc` command line: `larmorx-nc [--n-threads N] [--upstream-defects fix\|reproduce] [--implementation replica] fsl <program> <the original's arguments>` (`larmorx-nc --help` lists the programs; each option wins over the variable it replaces, `OMP_NUM_THREADS`, `LARMORX_UPSTREAM_DEFECTS`; topup's own `--nthr` wins when it is given) |
| `larmorx-nc-tkregister2` | FreeSurfer 8.2.0's `tkregister2_cmdl`, **a program of its own under its own terms** (`LicenseRef-FreeSurfer-CorTechs`): it links FreeSurfer's library crates (`../crates-freesurfer/`) and no FSL code, and no other crate here links it. Provenance: `larmorx-nc-tkregister2/PROVENANCE.md` |
| `larmorx-nc-core/tools/glibc-float-verify` | compares the glibc float functions (`sinf`, `cosf`, `sincosf`, `logf`, `atanf`; `atan2f` on seeded random pairs) with the platform's C library on all 2^32 inputs, and the C library with correctly rounded maths at mcflirt's arguments (Linux x86-64) |
| `larmorx-nc-core/tools/libm-verify` | compares glibc's `pow`, `exp` and `tanh` and the x87 `long double` operations of FSL's NIfTI layer with this machine's C library and x87 unit, on BET's arguments and random operands (Linux x86-64) |
| `larmorx-nc-core/tools/affine-trace-replay` | replays mcflirt's own `decompose_aff` calls, traced by `validation/probes/fsl-mcflirt-affine-trace`, through the replica, parameter by parameter |
| `fsl-source/` | FSL's original source of the replicated parts, unchanged (`MANIFEST.tsv`; `python scripts/fsl_source.py --check`) |
| `wheel-data/` | maturin's wheel data: `data/share/larmorx-nc/fsl-data/`, the three FSL standard images `bet -S`, `-B`, `-A`, `-A2` and `standard_space_roi` read (FSL 6.0.7.23's fsl-data_standard 2208.0, byte for byte; the user's decision of 2026-11-04, the one exception to no image data in git), with FSL's Licence, MNI's notice and `MANIFEST.tsv`, installed at `<prefix>/share/larmorx-nc/fsl-data` (its README; `larmorx-nc-cli/tests/fsl_data.rs`) |
| `pyproject.toml`, `NOTICE`, `LICENSES/` | the `larmorx-nc` wheel and the licences and notices it carries (below) |

The core crate grows with the FSL replicas (FLIRT, FAST and topup next): add what they need
to it, one translation of each FSL library, with the FSL files it comes from in `fsl-source/`
and `scripts/fsl_source.py`.

## The second program: `larmorx-nc-tkregister2`

FreeSurfer's `tkregister2_cmdl` reads, computes and converts the registration between two volumes
(fMRIPrep's `bbregister` runs it for its header registration and its last conversions). Its source file
is the only one FreeSurfer distributes under the FreeSurfer/CorTechs Software License Agreement, so
its port is a program apart, with its own licence and notices, and a package of its own on PyPI
(`larmorx-nc-tkregister2/pyproject.toml`, `PYPI.md`; the user, 2026-12-23), which `larmorx[all]` installs too:

```bash
larmorx-nc-tkregister2 freesurfer tkregister2_cmdl --s bert --mov f.nii.gz --regheader --reg register.dat
larmorx-nc-tkregister2 --license
```

The second command prints the agreement.

This product includes FreeSurfer developed by CorTechs Labs, Inc. and The General Hospital Corporation.
Its terms (`larmorx-nc-tkregister2/LICENSE`): use, reproduction, derivative works, display and distribution
for non-commercial internal research and educational purposes by not-for-profit entities only, not in
research sponsored by a commercial entity; no use in the evaluation or treatment of a patient; no
warranty. It links the FreeSurfer library crates (the FreeSurfer Software License), never FSL's code
(`larmorx-nc-tkregister2/tests/notices.rs` checks both programs' graphs in `Cargo.lock`). Every option and
message is the original's; its defects are corrected by default (FS-1770 to FS-1789) and reproduced
with `--upstream-defects reproduce`. Behaviour: `specs/tkregister2_cmdl.md`; validation:
`docs/validation/freesurfer-tkregister2.md`, `validation/probes/fs-tkregister2/`.

## Building and testing

This is its own Cargo workspace; the root workspace does not build it.

```bash
cd crates-nc
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The build writes the program `target/release/larmorx-nc`. `cargo test` includes the golden tests (`larmorx-nc-cli/tests/golden.rs`, a few tenths of a
second): every platform must reproduce the checksums of the replica's Linux x86_64 output in
`larmorx-nc-cli/tests/golden.tsv` (CLAUDE.md rule 10, `docs/validation/golden.md`), and
`larmorx-nc-cli/tests/notices.rs` checks the notices' copies and `fsl-source/`. To record the
golden checksums, on Linux x86_64 only, from a committed tree whose replica parity passes:

```bash
LARMORX_GOLDEN_RECORD=1 cargo test --locked -p larmorx-nc-cli --test golden
```

Parity with FSL's mcflirt and BET (needs FSL 6.0.7.23 at `~/fsl-6.0.7.23`, or 6.0.7.17 at `~/fsl` with
`--fsl-version 6.0.7.17`, never on the `PATH`, and
the test data):

```bash
python -m larmorx_validation parity fsl-mcflirt-replica --tier standard
python -m larmorx_validation parity fsl-bet --implementation replica --tier standard
```

The parity suites find the binary through `LARMORX_NC_BIN`, else `crates-nc/target/release`
(or `debug`), else `larmorx-nc` on the `PATH`. Results: `docs/validation/fsl-mcflirt-replica.md`,
`docs/validation/fsl-bet-replica.md`.

## Using it from larmorx

Installed, the replicas are used by `larmorx fsl <program> ...` and the Python wrappers
(`lx.mri.hmc(...)`, `lx.fsl.bet(...)`, ...) with `implementation="auto"` (the default) or
`"replica"`; `"clean-room"` (or `larmorx --implementation clean-room ...`,
`LARMORX_IMPLEMENTATION=clean-room`; `"original"` is the old spelling) runs the clean-room
original, which every one of these tools has in larmorx itself. The
program is found through `LARMORX_NC_BIN`, the Python environment's scripts directory, or the
`PATH` (`larmorx_cli::replica`).

## The wheel

`pyproject.toml` here builds the `larmorx-nc` wheel: the program only (maturin's `bin`
bindings), licence `LicenseRef-FSL`. It carries, as licence files (in its
`.dist-info/licenses/`): `LICENSE` (the FSL Licence), `NOTICE` (the FSL, Armadillo, fslpy,
fdlibm and Arm notices), `LICENSES/` (the Apache-2.0 text and `NOTICE` of the larmorx crate the program
includes, copies of the repository's `LICENSE` and `NOTICE` that `tests/notices.rs` keeps
current; the MIT licence of Arm's Optimized Routines), FSL's original source (`fsl-source/`)
and the amended source (the crates' Rust code, `Cargo.toml` and `Cargo.lock`), as the FSL
Licence requires.

On PyPI from 0.1.0rc1, with the same version as larmorx (its description there is `PYPI.md`).
It is installed by name, or with `pip install "larmorx[all]"`, so that its licence is accepted
knowingly:

```bash
pip install larmorx-nc
```

A local build: `maturin build --release --locked --out ../dist` in this directory, then
`pip install --find-links ../dist larmorx-nc`. Its source distribution is made from the repository
by `scripts/release/companion_sdist.py` (`maturin sdist` cannot make it here: this workspace uses the
root workspace's crates by path).
