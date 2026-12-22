/* SPDX-License-Identifier: Apache-2.0 */
/* errno after the C library's local times (black box): for each call named on the command line,
   errno is set to 0, the call made, errno printed. */
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
int main(int argc, char **argv) {
  time_t t = 1766000000;
  struct tm tmb;
  char buf[128];
  for (int i = 1; i < argc; i++) {
    errno = 0;
    if (!strcmp(argv[i], "localtime")) localtime(&t);
    else if (!strcmp(argv[i], "localtime_r")) localtime_r(&t, &tmb);
    else if (!strcmp(argv[i], "gmtime")) gmtime(&t);
    else if (!strcmp(argv[i], "ctime")) ctime(&t);
    else if (!strcmp(argv[i], "mktime")) { memset(&tmb, 0, sizeof tmb); tmb.tm_year = 126; tmb.tm_mday = 3; mktime(&tmb); }
    else if (!strcmp(argv[i], "gmtime_r")) gmtime_r(&t, &tmb);
    else if (!strcmp(argv[i], "time")) time(NULL);
    else if (!strcmp(argv[i], "asctime")) { memset(&tmb, 0, sizeof tmb); tmb.tm_year = 126; tmb.tm_mday = 3; asctime(&tmb); }
    else if (!strcmp(argv[i], "strftimec")) { memset(&tmb, 0, sizeof tmb); tmb.tm_year = 126; tmb.tm_mday = 3; strftime(buf, sizeof buf, "%c", &tmb); }
    else if (!strcmp(argv[i], "strftime")) { memset(&tmb, 0, sizeof tmb); tmb.tm_year = 126; tmb.tm_mday = 3; strftime(buf, sizeof buf, "%c %Z", &tmb); }
    else if (!strcmp(argv[i], "tzset")) tzset();
    else if (!strncmp(argv[i], "setenv=", 7)) { setenv("TZ", argv[i] + 7, 1); }
    else if (!strcmp(argv[i], "unsetenv")) { unsetenv("TZ"); }
    printf("%s:%d ", argv[i], errno);
  }
  printf("\n");
  return 0;
}
