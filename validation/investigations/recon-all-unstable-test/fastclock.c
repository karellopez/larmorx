/* SPDX-License-Identifier: Apache-2.0 */
/* fastclock.c: a preloaded library whose clocks run FASTCLOCK times faster than the machine's from the seventh second
   on (sleeps are not changed): what a program prints of the time it took is then what a very slow machine gives.
   gcc -O2 -shared -fPIC -o fastclock.so fastclock.c -ldl */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <time.h>
#include <sys/time.h>
#include <sys/syscall.h>
#include <unistd.h>
static double factor = 0; static struct timespec zero[16];
static int real(clockid_t c, struct timespec *t) { return (int)syscall(SYS_clock_gettime, c, t); }
__attribute__((constructor)) static void start(void) {
  const char *f = getenv("FASTCLOCK"); factor = f ? atof(f) : 1;
  for (int c = 0; c < 12; c++) real(c, &zero[c]);
}
int clock_gettime(clockid_t c, struct timespec *t) {
  int r = real(c, t);
  if (r == 0 && factor > 0 && (c == CLOCK_REALTIME || c == CLOCK_MONOTONIC)) {
    double d = (t->tv_sec - zero[c].tv_sec) + (t->tv_nsec - zero[c].tv_nsec) * 1e-9; if (d > 6) d = 6 + (d - 6) * factor;
    long long ns = zero[c].tv_nsec + (long long)((d - (long long)d) * 1e9); t->tv_sec = zero[c].tv_sec + (long long)d + ns / 1000000000; t->tv_nsec = ns % 1000000000;
  }
  return r;
}
time_t time(time_t *p) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); if (p) *p = t.tv_sec; return t.tv_sec; }
