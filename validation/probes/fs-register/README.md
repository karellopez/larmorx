# fs-register: `mris_register` against FreeSurfer 8.2.0

**Closed to FreeSurfer clean-room implementers** (the scripts run the replica and name FreeSurfer's functions).
Findings: `docs/findings/freesurfer-mris-register.md`; behaviour: `specs/mris_register.md`. Every run in a memory box
(`scripts/orchestration/boxed.sh`), never with a diagnostic level (`-v`, `-w`, `DIAG`) on the official program.

| Script | What it shows | How |
|---|---|---|
| `build.sh`, `fsregister.cpp` | builds a program that calls FreeSurfer's library function by function (map, blurs, samples, the correlation's error and gradient, the best rotation) against the unit oracle | `build.sh` |
| `pieces.py` | each of those arrays, FreeSurfer's and the port's (`examples/fs_register_pieces.rs` of larmorx-freesurfer-deform), byte for byte, on random spheres and recorded heads | `pieces.py --synthetic 20 --heads 1` |
| `prog.py` | the whole program on a subject of 162 vertices, through the oracle-output cache: the golden cases' official value, and one or two cases for every option | `prog.py --golden`; `prog.py --compare <larmorx-freesurfer> [--extra]` |
| `replay.py` | recon-all's 24 recorded calls: the registered sphere byte for byte, the messages against `recon-all.log` | `replay.py <larmorx-freesurfer> --jobs 4 --only classic` |
| `spread.py` | how far the result moves when the input moves by one last bit | `spread.py <larmorx-freesurfer> --run <run> --hemi rh --seeds 3` |

`prog.py --extra` ends with `COMPARE-FAIL 3`: `-vnum`, `-distances` and `-multi_scale` crash FreeSurfer on a small surface
(FS-1760).
