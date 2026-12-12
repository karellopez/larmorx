// SPDX-License-Identifier: Apache-2.0
// fssample: FreeSurfer 8.2.0's MRIsampleVolumeFrame timed on a seeded volume (relay 60 of track C:
// the port's general sampler and its VolumeSampler against it, sampler_bench.rs the port's side).
// Closed to FreeSurfer clean-room implementers (it names FreeSurfer's functions).
//
//   fssample <uchar|short|int|float> <n> <samples> <rounds> [random|grid]
//
// An n^3 volume of the type (voxels from a 64-bit linear congruential generator, integer
// arithmetic only); the points: <samples> points in [-1, n + 1)^3 from the same generator
// (random: every sample a cache miss), or every voxel of the grid moved by a small rotation about z
// and a shift (grid: a resampling's order; <samples> unused); then <rounds> rounds of
// MRIsampleVolumeFrame at every point (frame 0): one line per round with the seconds and the FNV-1a
// hash of the values' bits.
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>

#include "mri.h"

static uint64_t st;
static uint64_t next_u()
{
  st = st * 6364136223846793005ULL + 1442695040888963407ULL;
  return st >> 11;
}

int main(int argc, char **argv)
{
  if (argc != 5 && argc != 6) {
    fprintf(stderr, "usage: fssample <uchar|short|int|float> <n> <samples> <rounds> [random|grid]\n");
    return 2;
  }
  int type = MRI_FLOAT;
  if (!strcmp(argv[1], "uchar")) type = MRI_UCHAR;
  else if (!strcmp(argv[1], "short")) type = MRI_SHORT;
  else if (!strcmp(argv[1], "int")) type = MRI_INT;
  int n = atoi(argv[2]);
  long ns = atol(argv[3]);
  int rounds = atoi(argv[4]);
  MRI *m = MRIallocSequence(n, n, n, type, 1);
  st = 0x5a3e1;
  for (int z = 0; z < n; z++)
    for (int y = 0; y < n; y++)
      for (int x = 0; x < n; x++) {
        uint64_t r = next_u();
        switch (type) {
          case MRI_UCHAR: MRIvox(m, x, y, z) = (unsigned char)(r & 0xff); break;
          case MRI_SHORT: MRISvox(m, x, y, z) = (short)(int)(r % 65536 - 32768); break;
          case MRI_INT: MRIIvox(m, x, y, z) = (int)((int64_t)(r % 4294967296ULL) - 2147483648LL); break;
          default: MRIFvox(m, x, y, z) = (float)((r >> 20) % 100000) / 16.0f; break;
        }
      }
  int grid = argc == 6 && !strcmp(argv[5], "grid");
  if (grid) ns = (long)n * n * n;
  double *p = (double *)malloc(sizeof(double) * 3 * ns);
  st = 0x77;
  if (grid) {
    double c = 0.999, s = 0.0447101778122163;
    long i = 0;
    for (int z = 0; z < n; z++)
      for (int y = 0; y < n; y++)
        for (int x = 0; x < n; x++, i++) {
          p[3 * i] = c * x - s * y + 1.3;
          p[3 * i + 1] = s * x + c * y - 0.7;
          p[3 * i + 2] = z + 0.25;
        }
  }
  else
    for (long i = 0; i < 3 * ns; i++) p[i] = (double)(next_u() % 1000003) / 1000003.0 * (n + 2) - 1.0;
  for (int k = 0; k < rounds; k++) {
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    uint64_t h = 0xcbf29ce484222325ULL;
    for (long i = 0; i < ns; i++) {
      double v = 0;
      MRIsampleVolumeFrame(m, p[3 * i], p[3 * i + 1], p[3 * i + 2], 0, &v);
      uint64_t b;
      memcpy(&b, &v, 8);
      h = (h ^ b) * 0x100000001b3ULL;
    }
    clock_gettime(CLOCK_MONOTONIC, &t1);
    printf("fs %s %s round %d seconds %.4f hash %016llx\n", argv[1], grid ? "grid" : "random", k,
           (t1.tv_sec - t0.tv_sec) + 1e-9 * (t1.tv_nsec - t0.tv_nsec), (unsigned long long)h);
  }
  return 0;
}
