// SPDX-License-Identifier: Apache-2.0
// A sampling profiler without administrator rights: LD_PRELOAD it, and the program's own CPU-time timer interrupts it
// about 250 times a second of CPU time (all threads together); the address each interrupted thread stood at is kept, and
// written at the end with the process's memory map to $SAMPLER_OUT. parts.py turns the addresses into shares.
// Build: gcc -O2 -shared -fPIC -o sampler.so sampler.c
#define _GNU_SOURCE
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/time.h>
#include <ucontext.h>

#define MOST (1 << 24)
static unsigned long *places;
static atomic_ulong count;

static void tick(int s, siginfo_t *i, void *c) {
  unsigned long n = atomic_fetch_add(&count, 1);
  if (n < MOST) places[n] = (unsigned long)((ucontext_t *)c)->uc_mcontext.gregs[REG_RIP];
}

__attribute__((constructor)) static void start(void) {
  if (!getenv("SAMPLER_OUT")) return;
  places = calloc(MOST, sizeof *places);
  struct sigaction a = {0};
  a.sa_sigaction = tick;
  a.sa_flags = SA_SIGINFO | SA_RESTART;
  sigaction(SIGPROF, &a, 0);
  struct itimerval t = {{0, 4000}, {0, 4000}};
  setitimer(ITIMER_PROF, &t, 0);
}

__attribute__((destructor)) static void stop(void) {
  const char *name = getenv("SAMPLER_OUT");
  if (!name || !places) return;
  struct itimerval t = {{0, 0}, {0, 0}};
  setitimer(ITIMER_PROF, &t, 0);
  FILE *f = fopen(name, "w"), *m = fopen("/proc/self/maps", "r");
  char line[4096];
  while (m && fgets(line, sizeof line, m)) fprintf(f, "M %s", line);
  unsigned long n = atomic_load(&count);
  for (unsigned long i = 0; i < n && i < MOST; i++) fprintf(f, "%lx\n", places[i]);
  fclose(f);
}
