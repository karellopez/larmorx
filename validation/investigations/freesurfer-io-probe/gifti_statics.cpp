// SPDX-License-Identifier: Apache-2.0
// The open fs.io probe's calls of two GIFTI helpers of FreeSurfer 8.2.0's library that the library
// does not export (specs/freesurfer-io.md §22): build.sh compiles this file with the library's GIFTI
// source file included and that file's own compile command, so the two can be called by name. It
// holds no FreeSurfer code: an include and the two calls.
#include "gifti.cpp"

giiDataArray *fs_io_probe_gifti_alloc_and_add_darray(gifti_image *image)
{
  return gifti_alloc_and_add_darray(image);
}

double fs_io_probe_gifti_get_DA_value_2D(giiDataArray *da, int row, int col)
{
  return gifti_get_DA_value_2D(da, row, col);
}
