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
| `mris_sphere` (`mris_sphere/`; its help, `help.txt`): the options (`options.rs`), the quick call's start (`blow.rs`), the descent (`descend.rs`), the last folds (`folds.rs`), on `larmorx_fs_surf::globe` | `specs/freesurfer-mris-sphere.md` (a program-level clean room: what is judged is the sphere), `specs/mris_sphere.md` (the command line and messages); black-box runs of FreeSurfer's program, its energies printed with `FREESURFER_logSSE`. The descent's search, the averages as polynomials, the layout of tangled groups (a planar layout by the mean of the neighbours, Tutte 1963) are larmorx's own design | 11 |
| `mris_place_surface` (`mris_place_surface/`; its help as the program prints it, `help.txt`), by the fifth FreeSurfer clean-room chain: recon-all's three placements and three maps; every loop is larmorx's own design, the arithmetic the specification's, operation by operation | `specs/freesurfer-mris-place-surface.md` (§8 above all), `specs/mris_place_surface.md`; `specs/freesurfer-surfio.md` §18, §40, §41, §88, §94, §97, §103, §115, §116, §118, §124.8, §136, §146.1, §154.6; `specs/freesurfer-volume.md` §15, §18, §28, §35, §59; `specs/freesurfer-maths.md` §8.8, §17; `specs/mris_autodet_gwstats.md` §7; black-box runs through `validation/investigations/freesurfer-mris-place-surface-compare/` and `freesurfer-cleanroom-place/` | 1 (of that chain) |
| its other options, by the same chain: the command line and the statistics' file (`options.rs`, `stats.rs`), the volume (`prepare.rs`), the vertices that stay (`freeze.rs`, `still.rs`), the targets by the first fall, a mask or another lowest intensity (`targets.rs`), a T2 or FLAIR volume (`contrast.rs`, `inside.rs`, `spread.rs`), the edges' forces and `--fit` (`edges.rs`, `fit.rs`), the step in which a vertex is turned away from its part (`moves/plain.rs`) | `specs/freesurfer-mris-place-surface.md` §9 to §13, `specs/mris_place_surface.md` §1 to §5, §10; `specs/freesurfer-filter.md` §6, §23, §33; `specs/freesurfer-maths.md` §5; `specs/freesurfer-surfio.md` §115; black-box runs on made heads (`validation/src/larmorx_validation/parity/freesurfer_place.py`) and on a real one (`freesurfer-cleanroom-place/real.py`) | 2 (of that chain) |
| the options no pipeline gives, by the same chain: a subject's files and the statistics detected (`mod.rs`), large triangles (`shrink.rs`), a segmentation to lie around and the darkest places (`cover.rs`), points to pass through and their files (`points.rs`), several volumes at once (`refine.rs`); the step's faces and vertices in the order they lie in (`moves/mod.rs`) | `specs/freesurfer-mris-place-surface.md` §11, §15, §16, `specs/mris_place_surface.md` §1, §10.3, §10.6; `specs/freesurfer-surfio.md` §41, §112's spacing, §124.1, §148; `specs/freesurfer-io.md` §81, §85; black-box runs as above (the TrackVis file's numbers from the files FreeSurfer writes) | 3 (of that chain) |
| `mris_autodet_gwstats` (`mris_autodet_gwstats/`; its usage from the specification, `help.txt`), by the same chain: the statistics (`detect.rs`), which `mris_place_surface` makes too, and the program | `specs/mris_autodet_gwstats.md`; black-box runs (`validation/src/larmorx_validation/parity/freesurfer_gwstats.py`) | 3 (of that chain) |
| `mris_curvature` (`mris_curvature/`; its help from the specification, `help.txt`), by the same chain: the neighbours fitted to, the draws from far rings made fast, larmorx's own design (`lists.rs`), the fits and the cuts (`fit.rs`), the command line and the maps | `specs/freesurfer-mris-curvature.md`, `specs/mris_curvature.md`; `specs/freesurfer-surfio.md` §22, §88, §94, §97, §102, §103, §116, §124.7, §140; black-box runs (`validation/src/larmorx_validation/parity/freesurfer_curvature.py`) | 4 (of that chain) |

Left out, with an error: `mris_curvature`'s patches (`-p`), `-param` and the `-curvs` family; `mris_inflate -explode` with snapshots (`-w` above 0), which needs the surface's curvatures; `mris_sphere`'s options that recon-all does not give and that change the numbers.

`mris_place_surface --debug-vertex` and `--tps-debug` do not print FreeSurfer's lines about a vertex or a mapping: FreeSurfer's program is never
run with such options here, since its licence check may then print the licence file, and their text is not in the specs in full.
