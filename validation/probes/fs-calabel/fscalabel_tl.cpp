// SPDX-License-Identifier: Apache-2.0
// fscalabel with one thing changed (track A relay 80), for the op `tl`: FreeSurfer 8.2.0's
// insert_thin_temporal_white_matter never allocates its samples' means and covariances, so
// `mri_ca_label -tl` always crashes (FS-1440). Here every GCA_SAMPLE array the file allocates gets them, and
// the function's own code runs to its end: what larmorx's corrected default is compared with.
// CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS, as fscalabel.cpp.
#include <cstdlib>
#include <cstring>

#include "gca.h"

// room for atlases of up to 4 inputs, one block for all the samples (a head has millions)
static void *probe_calloc(size_t n, size_t size)
{
  void *p = calloc(n, size);
  if (p && size == sizeof(GCA_SAMPLE)) {
    const size_t nm = 4, nc = 10;
    float *pool = (float *)calloc(n * (nm + nc) + 1, sizeof(float));
    GCA_SAMPLE *s = (GCA_SAMPLE *)p;
    for (size_t i = 0; i < n; i++) {
      s[i].means = pool + i * (nm + nc);
      s[i].covars = s[i].means + nm;
    }
  }
  return p;
}

#include "gcamorph.h"
#include "mri.h"
#include "mrisurf.h"
#include "ventfix.h"
#define calloc(n, size) probe_calloc(n, size)
#include "fscalabel.cpp"
