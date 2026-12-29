# The clean room of recon-all beside FreeSurfer's: whole heads

recon-all is a script: what it does by itself is to choose steps, give each its command line, folder and files, and keep records. **That work** is compared
by a suite, `python -m larmorx_validation parity freesurfer-recon-all-clean-room`, with the package `larmorx_validation.recon_all`: FreeSurfer's
official 8.2.0 script and larmorx's, both over small stand-ins in the place of every program, a whole run in seconds. The script's text is never read, nor
the copies of it in a subject's `scripts`.

```
python -m larmorx_validation.parity.freesurfer_recon_all "done -s sub -no-v8 -autorecon3 -hemi lh"     # one call (the scene, then recon-all's words)
python -m larmorx_validation.recon_all.draw <stand-in> <larmorx's recon-all, one program> --seed 1 --count 200 [--long]
```

Every such run has a folder and a `/tmp` of its own (bubblewrap): the official script's `-onlyversions` takes `/tmp` itself for the subject (FS-1815; found
on 2026-12-29, when `/tmp/mri`, `/tmp/surf`, ... changed what another test saw). And each has a memory limit of its own: a flag may start a real program that
has no stand-in (`-subfields` started the real segmentation scripts once; they have stand-ins since).

**Here** are the tools for real heads:

| File | What it does |
|---|---|
| `chain.py` | Two finished subjects compared: which files each has, how far the volumes, surfaces, labels and tables lie apart; `--against` a third for FreeSurfer's own spread. |
| `peak.py` | The most memory a whole run holds, all its processes together, seen from outside. |

**Left out on purpose** by larmorx's recon-all: FreeSurfer 8's own stream and its networks, `-restart`, `-sbatch` and `-mail` (each refused, or without its
effect, with a message), the lines of `program versions used` in the log (larmorx's programs are not FreeSurfer's builds), `recon-all.local-copy`, the
folders that `-onlyversions` makes in `/tmp`. **Open:** `-csurfdir <installation>` takes that installation for everything, in both modes (FS-1816).
