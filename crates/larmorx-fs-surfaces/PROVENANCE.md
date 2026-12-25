# Provenance: larmorx-fs-surfaces

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's surface programs, each written from its behaviour spec in [`specs/`](../../specs/) and from black-box runs
of the official program, by the third FreeSurfer clean-room chain (from relay 10, 2026-12-23), which also wrote the library they stand on
([`larmorx-fs-core`](../larmorx-fs-core/PROVENANCE.md), [`larmorx-fs-surf`](../larmorx-fs-surf/PROVENANCE.md)). The specs were written by
the replicas' authors as spec writers (`docs/porting-guide.md` §1): behaviour, conventions and messages, never code. The implementers never
opened FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository), the installed package's
scripts, Python or libraries, the unit oracle's build tree, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`,
`crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`,
`docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers' models), nor other agents' scratch folders. The inputs
were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs through the open comparison tools (`validation/investigations/freesurfer-mris-inflate-compare/`) and the parity suites | which numbers are kept in single precision, the help's last lines, everything marked **(observed)** |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`, `larmorx_core::wide`; `larmorx-fs-core` and `larmorx-fs-surf` (the same clean room) | the process, its messages and files; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mris_inflate` (`mris_inflate/`; its help as the program prints it, `help.txt`): the inflation term by term (`inflation.rs`), the line minimization (`line.rs`), the sphere (`sphere.rs`), the exploding form (`explode.rs`); recon-all's calls made fast, larmorx's own design (`fast.rs`, on `larmorx_fs_surf::patches` and `around`) | `specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md`; `specs/mris_smooth.md` §5; `specs/freesurfer-surfio.md` §18 to §28, §38 to §45, §82, §104.1, §122.1, §144 | 10 |
| `mris_inflate`'s `watch.rs` (the lines about a vertex, `-v`) and `log.rs` (the log and the snapshots, `-w`) | `specs/mris_inflate.md` §4, §7, `specs/mris_smooth.md` §5 and `specs/freesurfer-surfio.md` §104.1 as of `eeba0e518` (2026-12-24); compared with a prebuilt program that makes the same calls of FreeSurfer's library, never with FreeSurfer's own program, whose licence check then prints the licence file | 11 |
| `mris_sphere`'s `literal.rs` (every option operation by operation), `through.rs` (the surface moved through a transform) | `specs/mris_sphere.md`, `specs/mris_inflate.md` §4, §4b, §5, `specs/freesurfer-surfio.md` §45, §104.1, §124.7, §140, §144, §152.2, §154, `specs/freesurfer-io.md` §162; black-box runs of FreeSurfer's program with `FREESURFER_logSSE`, energy by energy | 12 |
| `mris_sphere` (`mris_sphere/`; its help, `help.txt`): the options (`options.rs`), the quick call's start (`blow.rs`), the descent (`descend.rs`), the last folds (`folds.rs`), on `larmorx_fs_surf::globe` | `specs/freesurfer-mris-sphere.md` (a program-level clean room: what is judged is the sphere), `specs/mris_sphere.md` (the command line and messages); black-box runs of FreeSurfer's program, its energies printed with `FREESURFER_logSSE`. The descent's search, the averages as polynomials, the layout of tangled groups (a planar layout by the mean of the neighbours, Tutte 1963) are larmorx's own design | 11 |
| `mris_register`'s `literal.rs`, `turn.rs` and `subject.rs` (every option it has, operation by operation, and FreeSurfer's own search for the first rotation), its help and options (`help.txt`, `options.rs`) | `specs/mris_register.md` (with `specs/mrisp_paint.md` §3, `specs/mris_sphere.md` §5, §10, `specs/mris_inflate.md` §4b, §5, §7, `specs/freesurfer-surfio.md` §57, §58, §80, §88, §103, §122, §124.7, `specs/freesurfer-io.md` §148), as of `d6898aa12` (2026-12-24); black-box runs of FreeSurfer's program with `FREESURFER_logSSE`, energy by energy. The steps are `mris_sphere`'s `literal.rs` | 13 |
| `mris_register`'s `engine.rs` (recon-all's call), on `larmorx_fs_surf::globe` (its `chart.rs` and `flat.rs`) and `mris_sphere`'s `descend.rs` and `folds.rs` | `specs/freesurfer-mris-register.md` (a program-level clean room: what is judged is the registered sphere). The first rotation from every low point of a coarse grid, the blur by columns and rows, a map's fit sixteen vertices side by side and the arctangent's polynomial are larmorx's own design | 13 |
| `mris_sphere`'s `told.rs` (what `-debug` shows and `-w` keeps), the expansion of `literal.rs`, `mris_inflate`'s `log.rs` for both | `specs/mris_sphere.md` §3a, §5 to §11 as of `68e1c49f7` (2026-12-25); compared with a prebuilt program that makes the calls of FreeSurfer's library (`validation/investigations/freesurfer-mris-sphere-compare/sphere.py diagnostics`), never with FreeSurfer's own program, whose licence check then prints the licence file | 14 |
| `mris_register`'s `fields.rs` (several fields at once), `through.rs` (`-reg`), `turn.rs`'s older search | `specs/mris_register.md` §2, §3b, §3c, §4 as of `c93bea58a` (2026-12-25), `specs/freesurfer-surfio.md` §124.5, `specs/freesurfer-volume.md` §64; black-box runs of FreeSurfer's program with `FREESURFER_logSSE`, energy by energy | 14 |
| `mris_place_surface` (`mris_place_surface/`; its help as the program prints it, `help.txt`), by the fifth FreeSurfer clean-room chain: recon-all's three placements and three maps; every loop is larmorx's own design, the arithmetic the specification's, operation by operation | `specs/freesurfer-mris-place-surface.md` (§8 above all), `specs/mris_place_surface.md`; `specs/freesurfer-surfio.md` §18, §40, §41, §88, §94, §97, §103, §115, §116, §118, §124.8, §136, §146.1, §154.6; `specs/freesurfer-volume.md` §15, §18, §28, §35, §59; `specs/freesurfer-maths.md` §8.8, §17; `specs/mris_autodet_gwstats.md` §7; black-box runs through `validation/investigations/freesurfer-mris-place-surface-compare/` and `freesurfer-cleanroom-place/` | 1 (of that chain) |
| its other options, by the same chain: the command line and the statistics' file (`options.rs`, `stats.rs`), the volume (`prepare.rs`), the vertices that stay (`freeze.rs`, `still.rs`), the targets by the first fall, a mask or another lowest intensity (`targets.rs`), a T2 or FLAIR volume (`contrast.rs`, `inside.rs`, `spread.rs`), the edges' forces and `--fit` (`edges.rs`, `fit.rs`), the step in which a vertex is turned away from its part (`moves/plain.rs`) | `specs/freesurfer-mris-place-surface.md` §9 to §13, `specs/mris_place_surface.md` §1 to §5, §10; `specs/freesurfer-filter.md` §6, §23, §33; `specs/freesurfer-maths.md` §5; `specs/freesurfer-surfio.md` §115; black-box runs on made heads (`validation/src/larmorx_validation/parity/freesurfer_place.py`) and on a real one (`freesurfer-cleanroom-place/real.py`) | 2 (of that chain) |

Left out, with an error: `mris_inflate -explode` with snapshots (`-w` above 0); of `mris_register` `-L`, `-annot` and `-w` (each refused by its name).

`mris_place_surface`'s options that are not written yet are refused by name: `options.rs`, `LATER`. `--debug-vertex` stays among them:
FreeSurfer's program is never run with it here, since its licence check then prints the licence file.
