// SPDX-License-Identifier: Apache-2.0
// specs/mri_ca_label.md §4.14, items 1 and 2: the squared distance and the determinant of classes of several inputs. FreeSurfer's matrices
// are called by name (their text: specs/freesurfer-maths.md §8.8, §17.5, §8.1). CLOSED to the clean room (../README.md).
//   several <in> <out>: in = int32 n, int32 count, then for each: n means, the triangle row by row, n values (float32); out = distance, determinant (float64)
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "matrix.h"
const char *Progname = "several";
int main(int argc, char **argv) {
  if (argc != 3) return 2;
  FILE *f = fopen(argv[1], "rb"), *g = fopen(argv[2], "wb"); int h[2]; if (!f || !g || fread(h, 4, 2, f) != 2) return 3;
  const int n = h[0], tri = n * (n + 1) / 2, all = 2 * n + tri; std::vector<float> r(all); MATRIX *C = MatrixAlloc(n, n, MATRIX_REAL), *x = MatrixAlloc(n, 1, MATRIX_REAL);
  for (int k = 0; k < h[1]; k++) {
    if (fread(r.data(), 4, all, f) != (size_t)all) return 3;
    for (int i = 0, t = n; i < n; i++) for (int j = i; j < n; j++, t++) *MATRIX_RELT(C, i + 1, j + 1) = *MATRIX_RELT(C, j + 1, i + 1) = r[t];
    for (int i = 0; i < n; i++) *MATRIX_RELT(x, i + 1, 1) = r[i] - r[n + tri + i];
    MATRIX *plain = MatrixInverse(C, NULL); if (!plain) { fprintf(stderr, "singular\n"); return 4; }
    MATRIX *I = getenv("PLAIN") ? plain : MatrixSVDInverse(C, NULL), *y = MatrixMultiply(I, x, NULL); float d = 0; for (int i = 1; i <= n; i++) d += *MATRIX_RELT(x, i, 1) * *MATRIX_RELT(y, i, 1);
    const double out[2] = {d, MatrixDeterminant(C)}; fwrite(out, 8, 2, g); MatrixFree(&y); if (I != plain) MatrixFree(&I); MatrixFree(&plain);
  }
  fclose(f); fclose(g); return 0;
}
