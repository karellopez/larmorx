// SPDX-License-Identifier: Apache-2.0
// Holds the clock ITK seeds its random numbers from (cc -shared -fPIC -o clock.so clock.c;
// LD_PRELOAD=clock.so).
#include <time.h>
time_t time(time_t *t) { if (t) *t = 1700000000; return 1700000000; }
clock_t clock(void) { return 4242; }
