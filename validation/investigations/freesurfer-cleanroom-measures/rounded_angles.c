/* SPDX-License-Identifier: Apache-2.0
 * The C library's single-precision angles from its double-precision ones, rounded once more: put before the correctly rounded
 * library (LD_PRELOAD="librounded_angles.so libcrmath.so") a program's atan2f, atanf, acosf and asinf are those of larmorx's default. */
#include <math.h>
float atan2f(float y, float x) { return (float)atan2((double)y, (double)x); }
float atanf(float x) { return (float)atan2((double)x, 1.0); }
float acosf(float x) { return (float)acos((double)x); }
float asinf(float x) { return (float)asin((double)x); }
