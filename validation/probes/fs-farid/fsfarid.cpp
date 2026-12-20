// SPDX-License-Identifier: Apache-2.0
// MRIfaridAlignImages' probe (track A relay 76): FreeSurfer 8.2.0's Farid alignment of two volumes,
// linked with the unit oracle's libutils as the official programs are (build.sh). CLOSED TO
// FREESURFER CLEAN-ROOM IMPLEMENTERS: it names FreeSurfer's functions (running it is a black-box run
// of FreeSurfer's code).
//
//     fsfarid <source> <target>
//
// The source's voxel-to-voxel transform to the target (MRIgetVoxelToVoxelXform) refined by
// MRIfaridAlignImages; FreeSurfer's own lines on standard output, then `m <row> <col> <bits>` for
// each element of the result (the float's bits in hex).
#include <cstdio>
#include <cstring>
#include "diag.h"
#include "error.h"
#include "matrix.h"
#include "mri.h"
#include "mrimorph.h"

const char *Progname = "fsfarid";

int main(int argc, char **argv)
{
  if (argc != 3) {
    fprintf(stderr, "usage: fsfarid <source> <target>\n");
    return 1;
  }
  MRI *src = MRIread(argv[1]);
  MRI *tgt = MRIread(argv[2]);
  if (!src || !tgt) {
    fprintf(stderr, "fsfarid: cannot read the volumes\n");
    return 1;
  }
  MATRIX *m = MRIgetVoxelToVoxelXform(src, tgt);
  m = MRIfaridAlignImages(src, tgt, m);
  fflush(stdout);
  for (int r = 1; r <= 4; r++)
    for (int c = 1; c <= 4; c++) {
      float v = m->rptr[r][c];
      unsigned int b;
      memcpy(&b, &v, sizeof b);
      printf("m %d %d %08x\n", r, c, b);
    }
  fflush(stdout);
  return 0;
}
