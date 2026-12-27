# Which voxels lie inside a surface that the volume cuts (FS-1647)

`mri_relabel_hypointensities` means to make hypointensities of cortex voxels deep inside the white surface and never does (FS-1647, `specs/mri_relabel_hypointensities.md` §4). larmorx does it by default; the question was what "inside" is asked of: FreeSurfer's distance volume, whose interior is filled from outside within the volume, or the surface itself (a line from the voxel through it).

`inside.py` runs any number of programs on made balls of radius 25 and 30 mm in small volumes full of one cortex label, and counts the voxels made and those more than 3 mm inside that stay (some always do: the last step gives hypointensities beside cortex back to it). Open: it knows only the programs' command line.

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-hypointensities-inside/inside.py <scratch> \
        "FreeSurfer=<installation>/bin/mri_relabel_hypointensities" \
        "replica=larmorx-freesurfer freesurfer mri_relabel_hypointensities" \
        "clean-room=larmorx --implementation clean-room freesurfer mri_relabel_hypointensities"

**Result (2026-12-27)**: where the volume holds the ball, or cuts it on its sides, both ways give the same voxels. Where a corner of the volume lies inside the ball the distance volume loses its inside: the replica makes none of the deep voxels (3,754, 3,683 and 413 stay), the line makes them (337, 339 and 50 stay). A volume that lies inside the ball altogether ends FreeSurfer with FS-608's lines, status 1. Decided by rule A: the surface itself is asked. On ds005003's head, whole and cut through the hemisphere at five places, both ways gave the same labels (31,247 to 43,444 such voxels).
