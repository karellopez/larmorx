// SPDX-License-Identifier: Apache-2.0
// glibc 2.35 measured as a black box (no glibc code): which arguments of exp() set errno.
// gcc -O2 -o exp_errno exp_errno.c -lm && ./exp_errno   (Ubuntu 22.04: only a result of 0 sets ERANGE)
#include <stdio.h>
#include <math.h>
#include <errno.h>
#include <stdlib.h>
int main(int argc, char **argv) {
  double xs[] = {-700, -708.39, -708.4, -709, -720, -740, -745.1, -745.2, -746, -1000, -1e300};
  for (unsigned i = 0; i < sizeof xs / sizeof xs[0]; i++) {
    errno = 0; volatile double x = xs[i]; double y = exp(x);
    printf("%g -> %a errno %d\n", xs[i], y, errno);
  }
  return 0;
}
