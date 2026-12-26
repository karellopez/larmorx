// SPDX-License-Identifier: Apache-2.0
// specs/mri_ca_label.md §4.14, item 9: the x, y and z derivatives of a smoothed image. FreeSurfer's functions are called by name (their
// texts: specs/freesurfer-filter.md). CLOSED to the clean room (../README.md).
//   gradframes <image> <out.mgz>
#include "mri.h"
const char *Progname = "gradframes";
int main(int argc, char **argv) {
  if (argc != 3) return 2;
  MRI *v = MRIread(argv[1]); if (!v) return 3;
  MRI *s = MRIconvolveGaussian(v, NULL, MRIgaussian1d(1.0, 30)), *out = MRIallocSequence(v->width, v->height, v->depth, MRI_FLOAT, 3);
  MRIcopyHeader(v, out);
  MRI *g[3] = {MRIxSobel(s, NULL, 0), MRIySobel(s, NULL, 0), MRIzSobel(s, NULL, 0)};
  for (int i = 0; i < 3; i++) MRIcopyFrame(g[i], out, 0, i);
  return MRIwrite(out, argv[2]);
}
