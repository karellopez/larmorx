/* SPDX-License-Identifier: Apache-2.0 */
/* errno set to 5 before the first local time of a process: kept or not (black box) */
#include <errno.h>
#include <stdio.h>
#include <time.h>
int main(void) {
  time_t t = 1766000000;
  errno = 5;
  localtime(&t);
  printf("%d\n", errno);
  return 0;
}
