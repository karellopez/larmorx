// SPDX-License-Identifier: Apache-2.0
// macpath.c: LD_PRELOAD library that makes Linux refuse what macOS refuses: a path of 1,024 bytes or more
// (macOS's PATH_MAX with its terminating zero) gives ENAMETOOLONG (Linux's is 4,096).
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <string.h>
#include <sys/stat.h>
#include <dirent.h>
#include <stdio.h>
struct statx;
// The name read through a volatile: newer C headers declare these functions' names as never NULL, and the compiler then drops the
// test for it; Rust's standard library asks statx with a NULL name whether it exists (2026-12-23: every test program crashed).
static int is_long(const char *name) { const char *volatile p = name; const char *q = p; return q && strlen(q) >= 1024; }
#define LONG(p) is_long(p)
#define NEXT(f) ((__typeof__(&f))dlsym(RTLD_NEXT, #f))
#define REFUSE(p, r) do { if (LONG(p)) { errno = ENAMETOOLONG; return r; } } while (0)
static mode_t mode_of(int flags, va_list a) { return (flags & (O_CREAT | O_TMPFILE)) ? va_arg(a, mode_t) : 0; }
int open(const char *p, int f, ...) { va_list a; va_start(a, f); mode_t m = mode_of(f, a); va_end(a); REFUSE(p, -1); return NEXT(open)(p, f, m); }
int open64(const char *p, int f, ...) { va_list a; va_start(a, f); mode_t m = mode_of(f, a); va_end(a); REFUSE(p, -1); return NEXT(open64)(p, f, m); }
int openat(int d, const char *p, int f, ...) { va_list a; va_start(a, f); mode_t m = mode_of(f, a); va_end(a); REFUSE(p, -1); return NEXT(openat)(d, p, f, m); }
int openat64(int d, const char *p, int f, ...) { va_list a; va_start(a, f); mode_t m = mode_of(f, a); va_end(a); REFUSE(p, -1); return NEXT(openat64)(d, p, f, m); }
int statx(int d, const char *restrict p, int f, unsigned int m, struct statx *restrict b) { REFUSE(p, -1); return NEXT(statx)(d, p, f, m, b); }
int stat64(const char *restrict p, struct stat64 *restrict b) { REFUSE(p, -1); return NEXT(stat64)(p, b); }
int lstat64(const char *restrict p, struct stat64 *restrict b) { REFUSE(p, -1); return NEXT(lstat64)(p, b); }
int mkdir(const char *p, mode_t m) { REFUSE(p, -1); return NEXT(mkdir)(p, m); }
int unlink(const char *p) { REFUSE(p, -1); return NEXT(unlink)(p); }
int rmdir(const char *p) { REFUSE(p, -1); return NEXT(rmdir)(p); }
int access(const char *p, int m) { REFUSE(p, -1); return NEXT(access)(p, m); }
int rename(const char *p, const char *q) { REFUSE(p, -1); REFUSE(q, -1); return NEXT(rename)(p, q); }
DIR *opendir(const char *p) { REFUSE(p, NULL); return NEXT(opendir)(p); }
// realpath has two versions; dlsym gives the old one, which refuses a NULL buffer
char *realpath(const char *restrict p, char *restrict r) { REFUSE(p, NULL); return ((__typeof__(&realpath))dlvsym(RTLD_NEXT, "realpath", "GLIBC_2.3"))(p, r); }
FILE *fopen64(const char *restrict p, const char *restrict m) { REFUSE(p, NULL); return NEXT(fopen64)(p, m); }
