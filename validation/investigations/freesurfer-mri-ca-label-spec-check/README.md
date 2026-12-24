# freesurfer-mri-ca-label-spec-check: a model of `mri_ca_label`'s text (CLOSED to the clean room)

**Closed to the clean room of `mri_ca_label`**: written by the spec writer (track E, relay 44, 2026-12-23), who has read FreeSurfer's
source. What the clean room may use is the spec, the open tool
[`../freesurfer-mri-ca-label-compare/`](../freesurfer-mri-ca-label-compare/README.md) and FreeSurfer's programs as black boxes.

- `model.cpp`: §4.2 to §4.11 of `specs/mri_ca_label.md` for recon-all's call, first written from the text alone, then corrected together with the
  text where FreeSurfer's own step volumes differed. Not a port: plain loops in double precision, whole volumes. The renormalisation itself
  (`specs/freesurfer-mri-ca-register.md` §4.9) is not modelled: its atlas comes from FreeSurfer's `-write_renorm`.
- `orders.py`: prepares a head, runs the model, compares it with FreeSurfer's labels, and keeps the labels of other random orders
  as the variants `o<k>` of the open tool.

What it showed: the text's five corrections (the spec's head), and with them FreeSurfer's labels bit for bit on all six recorded heads where the model draws
FreeSurfer's own random orders (seed -1); with other seeds, how much the order of the visits decides (the spec's §7.3). Results: the spec's §7.4.
