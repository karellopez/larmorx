# fs-register: `mris_register` against FreeSurfer 8.2.0

**Closed to FreeSurfer clean-room implementers** (the scripts run the replica and name FreeSurfer's functions).
Findings: `docs/findings/freesurfer-mris-register.md`; behaviour: `specs/mris_register.md`. Every run in a memory box
(`scripts/orchestration/boxed.sh`), never with a diagnostic level (`-v`, `DIAG`) on the official program; `-w` (which sets two
flags, no level) only through `prog.py --writes`, whose official runs are scanned for the licence file's lines before anything reads
them.

| Script | What it shows | How |
|---|---|---|
| `build.sh`, `fsregister.cpp` | builds a program that calls FreeSurfer's library function by function (map, blurs, samples, the correlation's error and gradient, the best rotation) against the unit oracle | `build.sh` |
| `pieces.py` | each of those arrays, FreeSurfer's and the port's (`examples/fs_register_pieces.rs` of larmorx-freesurfer-deform), byte for byte, on random spheres and recorded heads | `pieces.py --synthetic 20 --heads 1` |
| `prog.py` | the whole program on a subject of 162 vertices, through the oracle-output cache: the golden cases' official value, one or two cases for every option and variable, `-L`'s cases, and `-w`'s files | `prog.py --golden`; `prog.py --compare <larmorx-freesurfer> [--extra \| --held \| --writes]` |
| `replay.py` | recon-all's 24 recorded calls: the registered sphere byte for byte, the messages against `recon-all.log` | `replay.py <larmorx-freesurfer> --jobs 4 --only classic` |
| `default_distance.py` | how far the exactly rounded functions (`--rounding exact`; the default until 2026-12-23) lie from FreeSurfer's result on the six classic heads, beside FreeSurfer's own spread (one vertex, or 1 % of them, moved by one last bit), and how many `aparc` labels change; each C library function's part | `default_distance.py run <larmorx-freesurfer> --out d.jsonl --work <folder>`; `default_distance.py table d.jsonl` |
| `spread.py` | how far the result moves when the input moves by one last bit | `spread.py <larmorx-freesurfer> --run <run> --hemi rh --seeds 3` |

`prog.py --extra` ends with `COMPARE-FAIL 4`: `-vnum`, `-distances` and `-multi_scale` crash FreeSurfer on a small surface
(FS-1760), and `-vsmooth` makes it abort at its end (FS-1761; the surface it wrote first is the port's).

`default_distance.py`'s `libm-*` results need a build of its own (`--flip-build`), in which each function of
`larmorx_core::math::choice`'s `Libm` takes the other choice (correctly rounded for glibc's) when its name is in the variable
`LXFLIP`: `libm-flip.patch` on a copy of the sources (its head says how). The area error's exponential and logarithm are glibc's in
both modes (`areaterms.rs`), so they are no part of that distance.

| Other files | What |
|---|---|
| `record.py` | `docs/validation/freesurfer-mris-register.{json,md}` from the logs of the scripts above |
| `libm-flip.patch` | the build above |
