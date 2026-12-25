// SPDX-License-Identifier: Apache-2.0
// specs/mri_ca_label.md §5.9, -surf: the signed distance of a surface on a label volume's grid. FreeSurfer's function is called by name
// (its text: specs/freesurfer-surfio.md §154.7). CLOSED to the clean room (../README.md).
//   surfdist <labels> <surface> <out.mgz>
#include "mri.h"
#include "mrisurf.h"
const char *Progname = "surfdist";
int main(int argc, char **argv) {
  if (argc != 4) return 2;
  MRI *l = MRIread(argv[1]); MRI_SURFACE *s = MRISread(argv[2]); if (!l || !s) return 3;
  MRI *d = MRIcloneDifferentType(l, MRI_FLOAT);
  MRIScomputeDistanceToSurface(s, d, l->xsize);
  return MRIwrite(d, argv[3]);
}
