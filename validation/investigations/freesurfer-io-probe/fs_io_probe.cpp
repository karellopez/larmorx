// SPDX-License-Identifier: Apache-2.0
// A black-box probe of FreeSurfer 8.2.0's file helpers (specs/freesurfer-io.md, part 1: the binary
// readers and writers of one number on C streams and znz files, the file-name helpers and file
// tests, the tab-separated tables, the byte swaps of a buffer, the zeroed allocation that ends the
// program; part 2: the tags, the matrix tags, the binary colour tables, a volume geometry's stored
// form, the tags of an .mgz and of FreeSurfer's NIfTI extension and their lengths; part 3: .npy
// volumes, two GIFTI helpers, the diffusion files and names; part 4: the volume formats' numbers and
// words, mri_identify and its tests, the stem helpers, Bruker's folders, the Signa and DICOM probes;
// part 5: mosaics and MATLAB .mat files; part 6: volumes read by name, MGH and MGZ, the .xfm and
// registration files; part 7: Bruker ParaVision studies; part 8: 2-D images; part 9: text colour tables
// and their lookups, tissue-type schemas, merging; part 10: the registration files' rest, labels,
// control points, annotation tables, point sets; parts 11 to 15: volumes written and read by name and type;
// part 16: ANALYZE (its two process-wide settings); parts 30 and 31: volumes read whole with their
// non-finite voxels removed, the conformed-size checks, the command lines; the CMA labels' names; parts 34, 36, 38 and
// 39: transforms read, sampled, applied, inverted, composed, written, GCA morphs written; parts 32 and 40: a volume's
// dimensions reordered, a label's overlap with another removed), linked against the unit oracle's
// libutils.a (GCC 8.4.0, FreeSurfer's flags). It holds
// only calls of FreeSurfer's functions (and of the C library's and zlib's) by name and the reading
// and printing of their arguments and results: no FreeSurfer code. The commands and encodings are in
// README.md beside this file; a candidate program takes the same ones.
//
//   fs_io_probe batch <file>   one call per line of <file>, each in a child process of its own with
//                              an alarm, in the fixture folder fx (made afresh beside the batch's
//                              working folder); one result line per call on standard output
#include <dirent.h>
#include <pwd.h>
#include <fcntl.h>
#include <ftw.h>
#include <signal.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cwchar>
#include <string>
#include <vector>

#include <zlib.h>

#include "MRIio_old.h"
#include "bfileio.h"
#include "colortab.h"
#include "diag.h"
#include "dti.h"
#include "error.h"
#include "fio.h"
#include "fscnpy.h"
#include "fstagsio.h"
#include "gifti_io.h"
#include "matrix.h"
#include "mri.h"
#include "mri_circulars.h"
#include "tags.h"
#include "mri_identify.h"
#include "DICOMRead.h"
#include "Bruker.h"
#include "signa.h"
#include "mosaic.h"
#include "matfile.h"
#include "registerio.h"
#include "image.h"
#include "utils.h"
#include "label.h"
#include "ctrpoints.h"
#include "annotation.h"
#include "pointset.h"
#include "mrisurf.h"
#include "cma.h"
#include "gcamorph.h"
#include "transform.h"

const char *Progname = "fs_io_probe";

// the guard allocator's switch (guard_malloc.c of the fs.maths probe), when it is preloaded
extern "C" void guard_malloc_enable(void) __attribute__((weak));

typedef std::vector<std::string> Toks;

static Toks T;
static size_t P;
static std::string R;  // the result line

[[noreturn]] static void bad(const char *what)
{
  fprintf(stderr, "probe: %s\n", what);
  _exit(3);
}

// ---- encodings (README.md, "Encodings") ------------------------------------------------------

static const std::string &tok()
{
  if (P >= T.size()) bad("missing argument");
  return T[P++];
}
static bool more() { return P < T.size(); }
static bool take(const char *s)
{
  if (P >= T.size() || T[P] != s) return false;
  P++;
  return true;
}
static long long geti() { return strtoll(tok().c_str(), NULL, 10); }
static unsigned long long getu() { return strtoull(tok().c_str(), NULL, 10); }
static std::string unhex(const char *p)
{
  std::string s;
  for (size_t i = 0; p[i] && p[i + 1]; i += 2) {
    char b[3] = {p[i], p[i + 1], 0};
    s.push_back((char)strtol(b, NULL, 16));
  }
  return s;
}
static std::string getx()
{
  const std::string &t = tok();
  if (t.empty() || t[0] != 'x') bad("a string must start with x");
  return unhex(t.c_str() + 1);
}
// a string or null
static bool getxn(std::string *s)
{
  if (take("null")) return false;
  *s = getx();
  return true;
}
static double getd()
{
  uint64_t u = (uint64_t)strtoull(tok().c_str(), NULL, 16);
  double d;
  memcpy(&d, &u, 8);
  return d;
}

static void out(const std::string &s)
{
  R += s;
  R += ' ';
}
static void puti(long long v) { out(std::to_string(v)); }
static std::string hexbytes(const char *p, size_t n)
{
  std::string o = "x";
  char b[3];
  for (size_t i = 0; i < n; i++) {
    snprintf(b, sizeof b, "%02x", (unsigned char)p[i]);
    o += b;
  }
  return o;
}
// the bits of a value of n bytes, most significant first (x86-64 memory is little-endian)
static void putbits(const void *v, size_t n)
{
  const unsigned char *b = (const unsigned char *)v;
  std::string o;
  char t[3];
  for (size_t i = n; i-- > 0;) {
    snprintf(t, sizeof t, "%02x", b[i]);
    o += t;
  }
  out(o);
}
static void putd(double d) { putbits(&d, 8); }
static void puts_(const char *s) { out(s ? hexbytes(s, strlen(s)) : "null"); }
static std::string slurp(const char *path, bool *found = NULL)
{
  std::string s;
  FILE *fp = fopen(path, "rb");
  if (found) *found = fp != NULL;
  if (!fp) return s;
  int c;
  while ((c = fgetc(fp)) != EOF) s.push_back((char)c);
  fclose(fp);
  return s;
}
static void spit(const char *path, const std::string &s)
{
  unlink(path);
  FILE *fp = fopen(path, "wb");
  if (!fp) bad("cannot write a data file");
  if (!s.empty() && fwrite(s.data(), 1, s.size(), fp) != s.size()) bad("cannot write a data file");
  fclose(fp);
}
// a file's bytes as zlib's gzread gives them (a plain file as it is)
static std::string gzslurp(const char *path, bool *found)
{
  std::string s;
  gzFile z = gzopen(path, "rb");
  *found = z != NULL;
  if (!z) return s;
  char buf[4096];
  int k;
  while ((k = gzread(z, buf, sizeof buf)) > 0) s.append(buf, (size_t)k);
  gzclose(z);
  return s;
}

// an operation token: <name> or <name>:<value>
static void split_op(const std::string &t, std::string *name, std::string *val)
{
  size_t c = t.find(':');
  *name = t.substr(0, c);
  *val = c == std::string::npos ? "" : t.substr(c + 1);
}
static uint64_t hexval(const std::string &v) { return (uint64_t)strtoull(v.c_str(), NULL, 16); }

// ---- the commands (README.md, "Commands") -------------------------------------------------------

static void cread()
{
  // the data: x<hex> written to d.bin, or @<name> a name in the fixture as it is
  const std::string &src = tok();
  std::string name = "d.bin";
  if (!src.empty() && src[0] == '@')
    name = src.substr(1);
  else {
    P--;
    spit("d.bin", getx());
  }
  errno = 0;
  FILE *fp = fopen(name.c_str(), "rb");
  if (!fp) {
    // the operations are not made
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    if (op == "r1" || op == "r2" || op == "r3") {
      int x = 0x7e7e7e7e;
      int n = op == "r1" ? fread1(&x, fp) : op == "r2" ? fread2(&x, fp) : fread3(&x, fp);
      puti(n);
      puti(x);
    }
    else if (op == "r4") {
      float f = 7.0f;
      int n = fread4(&f, fp);
      puti(n);
      putbits(&f, 4);
    }
    else if (op == "ri")
      puti(freadInt(fp));
    else if (op == "rl")
      puti(freadLong(fp));
    else if (op == "rd")
      putd(freadDouble(fp));
    else if (op == "rf") {
      float f = freadFloat(fp);
      putbits(&f, 4);
    }
    else if (op == "rs")
      puti(freadShort(fp));
    else if (op == "gf") {
      float f = getf(fp);
      putbits(&f, 4);
    }
    else if (op == "xi") {
      int x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(freadIntEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "xf") {
      float x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(freadFloatEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "xd") {
      double x;
      uint64_t u = hexval(v);
      memcpy(&x, &u, 8);
      puti(freadDoubleEx(&x, fp));
      putbits(&x, 8);
    }
    else if (op == "xs") {
      short x;
      uint16_t u = (uint16_t)hexval(v);
      memcpy(&x, &u, 2);
      puti(freadShortEx(&x, fp));
      putbits(&x, 2);
    }
    else
      bad("unknown read operation");
    fflush(stdout);
  }
  out("|");
  puti(ftell(fp));
  puti(feof(fp) ? 1 : 0);
  puti(ferror(fp) ? 1 : 0);
  puti(errno);
  fclose(fp);
}

// the data file for a znz reader: mode 0 plain; 1 compressed by zlib's gzwrite (level 6), then cut by
// k bytes at its end (1c<k>) or with its k-th byte from the end inverted (1x<k>); 2 plain, opened as
// compressed
static znzFile znz_data(const std::string &mode, const std::string &data)
{
  int gz = 0;
  if (mode == "0")
    spit("d.bin", data);
  else if (mode == "2") {
    spit("d.bin", data);
    gz = 1;
  }
  else if (mode[0] == '1') {
    unlink("d.bin");
    gzFile w = gzopen("d.bin", "wb6");
    if (!w) bad("cannot compress the data file");
    if (!data.empty() && gzwrite(w, data.data(), (unsigned)data.size()) != (int)data.size()) bad("gzwrite");
    gzclose(w);
    if (mode.size() > 2) {
      long k = strtol(mode.c_str() + 2, NULL, 10);
      std::string c = slurp("d.bin");
      if (mode[1] == 'c')
        c.resize(c.size() > (size_t)k ? c.size() - (size_t)k : 0);
      else if (mode[1] == 'x' && k >= 1 && (size_t)k <= c.size())
        c[c.size() - (size_t)k] ^= (char)0xff;
      spit("d.bin", c);
    }
    gz = 1;
  }
  else
    bad("unknown znz mode");
  errno = 0;
  return znzopen("d.bin", "rb", gz);
}

static void zread()
{
  std::string mode = tok();
  std::string name = "d.bin";
  znzFile fp;
  const std::string &src = tok();
  if (!src.empty() && src[0] == '@') {
    errno = 0;
    fp = znzopen(src.c_str() + 1, "rb", mode != "0");
  }
  else {
    P--;
    fp = znz_data(mode, getx());
  }
  if (znz_isnull(fp)) {
    // the operations are not made
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    if (op == "z1" || op == "z2" || op == "z3") {
      int x = 0x7e7e7e7e;
      int n = op == "z1" ? znzread1(&x, fp) : op == "z2" ? znzread2(&x, fp) : znzread3(&x, fp);
      puti(n);
      puti(x);
    }
    else if (op == "z4") {
      float f = 7.0f;
      int n = znzread4(&f, fp);
      puti(n);
      putbits(&f, 4);
    }
    else if (op == "zs")
      puti(znzreadShort(fp));
    else if (op == "zi")
      puti(znzreadInt(fp));
    else if (op == "zl")
      puti(znzreadLong(fp));
    else if (op == "zd")
      putd(znzreadDouble(fp));
    else if (op == "zf") {
      float f = znzreadFloat(fp);
      putbits(&f, 4);
    }
    else if (op == "zxi") {
      int x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(znzreadIntEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "zxf") {
      float x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(znzreadFloatEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "zxd") {
      double x;
      uint64_t u = hexval(v);
      memcpy(&x, &u, 8);
      puti(znzreadDoubleEx(&x, fp));
      putbits(&x, 8);
    }
    else if (op == "zxs") {
      short x;
      uint16_t u = (uint16_t)hexval(v);
      memcpy(&x, &u, 2);
      puti(znzreadShortEx(&x, fp));
      putbits(&x, 2);
    }
    else
      bad("unknown znz read operation");
    fflush(stdout);
  }
  out("|");
  puti(znzeof(fp) ? 1 : 0);
  puti(errno);
  znzclose(fp);
}

static void cwrite()
{
  // 0: o.bin created for writing; 1: an empty o.bin opened for reading (every write fails)
  int mode = (int)geti();
  unlink("o.bin");
  FILE *fp;
  if (mode == 1) {
    spit("o.bin", "");
    fp = fopen("o.bin", "rb");
  }
  else
    fp = fopen("o.bin", "wb");
  if (!fp) bad("cannot open o.bin");
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    long long i = strtoll(v.c_str(), NULL, 10);
    int n;
    if (op == "w1")
      n = fwrite1((int)i, fp);
    else if (op == "w2")
      n = fwrite2((int)i, fp);
    else if (op == "w3")
      n = fwrite3((int)i, fp);
    else if (op == "w4")
      n = fwrite4((int)i, fp);
    else if (op == "wi")
      n = fwriteInt((int)i, fp);
    else if (op == "wl")
      n = fwriteLong(i, fp);
    else if (op == "ws")
      n = fwriteShort((short)i, fp);
    else if (op == "wf" || op == "pf") {
      uint32_t u = (uint32_t)hexval(v);
      float f;
      memcpy(&f, &u, 4);
      n = op == "wf" ? fwriteFloat(f, fp) : putf(f, fp);
    }
    else if (op == "wd") {
      uint64_t u = hexval(v);
      double d;
      memcpy(&d, &u, 8);
      n = fwriteDouble(d, fp);
    }
    else
      bad("unknown write operation");
    puti(n);
    fflush(stdout);
  }
  fclose(fp);
  out("|");
  std::string b = slurp("o.bin");
  out(hexbytes(b.data(), b.size()));
}

static void zwrite()
{
  int gz = (int)geti();
  unlink("o.bin");
  znzFile fp = znzopen("o.bin", "wb", gz);
  if (znz_isnull(fp)) bad("cannot open o.bin");
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    long long i = strtoll(v.c_str(), NULL, 10);
    int n;
    if (op == "zw1")
      n = znzwrite1((int)i, fp);
    else if (op == "zw2")
      n = znzwrite2((int)i, fp);
    else if (op == "zw3")
      n = znzwrite3((int)i, fp);
    else if (op == "zw4")
      n = znzwrite4((int)i, fp);
    else if (op == "zwi")
      n = znzwriteInt((int)i, fp);
    else if (op == "zwl")
      n = znzwriteLong(i, fp);
    else if (op == "zws")
      n = znzwriteShort((short)i, fp);
    else if (op == "zwu")
      n = znzwriteUShort((unsigned short)i, fp);
    else if (op == "zwf") {
      uint32_t u = (uint32_t)hexval(v);
      float f;
      memcpy(&f, &u, 4);
      n = znzwriteFloat(f, fp);
    }
    else if (op == "zwd") {
      uint64_t u = hexval(v);
      double d;
      memcpy(&d, &u, 8);
      n = znzwriteDouble(d, fp);
    }
    else
      bad("unknown znz write operation");
    puti(n);
    fflush(stdout);
  }
  znzclose(fp);
  out("|");
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// a table: <n> names, <r> rows of n doubles (their bits)
static void gettable(TSV *t)
{
  long long n = geti();
  for (long long i = 0; i < n; i++) t->headers.push_back(getx());
  long long r = geti();
  for (long long i = 0; i < r; i++) {
    std::vector<double> row;
    for (long long j = 0; j < n; j++) row.push_back(getd());
    t->data.push_back(row);
  }
}
static void puttable(TSV *t)
{
  puti(t->ncols());
  for (const std::string &h : t->headers) out(hexbytes(h.data(), h.size()));
  puti(t->nrows());
  for (const std::vector<double> &row : t->data) {
    puti((long long)row.size());
    for (double d : row) putd(d);
  }
}

// ---- part 2: structures (README.md, "Encodings of part 2") ------------------------------------

static std::vector<std::string> splitc(const std::string &s, char c)
{
  std::vector<std::string> v;
  size_t a = 0;
  for (;;) {
    size_t b = s.find(c, a);
    v.push_back(s.substr(a, b == std::string::npos ? std::string::npos : b - a));
    if (b == std::string::npos) break;
    a = b + 1;
  }
  return v;
}
static float fbits(const std::string &t)
{
  uint32_t u = (uint32_t)strtoul(t.c_str(), NULL, 16);
  float f;
  memcpy(&f, &u, 4);
  return f;
}
static double dbits(const std::string &t)
{
  uint64_t u = (uint64_t)strtoull(t.c_str(), NULL, 16);
  double d;
  memcpy(&d, &u, 8);
  return d;
}
static std::string xstr(const std::string &t)
{
  if (t.empty() || t[0] != 'x') bad("a string must start with x");
  return unhex(t.c_str() + 1);
}
static int ival(const std::string &t) { return (int)strtol(t.c_str(), NULL, 10); }

// a matrix: null, or m<rows>/<cols>/<element bits>... (floats, row by row)
static MATRIX *getmat(const std::string &t)
{
  if (t == "null") return NULL;
  if (t.empty() || t[0] != 'm') bad("a matrix must start with m");
  std::vector<std::string> p = splitc(t.substr(1), '/');
  if (p.size() < 2) bad("matrix size");
  int r = ival(p[0]), c = ival(p[1]);
  if (r < 0 || c < 1 || (long)p.size() != 2 + (long)r * c) bad("matrix elements");
  MATRIX *m = MatrixAlloc(r, c, MATRIX_REAL);
  for (int i = 0; i < r; i++)
    for (int j = 0; j < c; j++) m->rptr[i + 1][j + 1] = fbits(p[2 + (size_t)i * c + j]);
  return m;
}
// a matrix printed: null, or <rows> <cols> and its elements' bits row by row
static void putmat(MATRIX *m)
{
  if (!m) {
    out("null");
    return;
  }
  puti(m->rows);
  puti(m->cols);
  for (int i = 1; i <= m->rows; i++)
    for (int j = 1; j <= m->cols; j++) putbits(&m->rptr[i][j], 4);
}

// the bytes of a field of n bytes up to its last byte other than 0 (the rest are zeros)
static void putfield(const char *f, size_t n)
{
  while (n > 0 && f[n - 1] == 0) n--;
  out(hexbytes(f, n));
}

// a volume geometry: g<valid>,<width>,<height>,<depth>,<18 float bits: xsize ysize zsize x_r x_a
// x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s s_r s_a s_s>,<the name field's bytes x-hex (1,024 at
// most, zeros after them)>
static void getvg(const std::string &t, VOL_GEOM *v)
{
  if (t.empty() || t[0] != 'g') bad("a geometry must start with g");
  std::vector<std::string> p = splitc(t.substr(1), ',');
  if (p.size() != 23) bad("a geometry has 23 fields");
  v->valid = ival(p[0]);
  v->width = ival(p[1]);
  v->height = ival(p[2]);
  v->depth = ival(p[3]);
  float *f[18] = {&v->xsize, &v->ysize, &v->zsize, &v->x_r, &v->x_a, &v->x_s, &v->y_r, &v->y_a, &v->y_s,
                  &v->z_r,   &v->z_a,   &v->z_s,   &v->c_r, &v->c_a, &v->c_s, &v->s_r, &v->s_a, &v->s_s};
  for (int k = 0; k < 18; k++) *f[k] = fbits(p[4 + k]);
  std::string b = xstr(p[22]);
  if (b.size() > STRLEN) bad("a name field holds 1024 bytes");
  memset(v->fname, 0, STRLEN);
  memcpy(v->fname, b.data(), b.size());
}
static void putvg(VOL_GEOM *v)
{
  puti(v->valid);
  puti(v->width);
  puti(v->height);
  puti(v->depth);
  float *f[18] = {&v->xsize, &v->ysize, &v->zsize, &v->x_r, &v->x_a, &v->x_s, &v->y_r, &v->y_a, &v->y_s,
                  &v->z_r,   &v->z_a,   &v->z_s,   &v->c_r, &v->c_a, &v->c_s, &v->s_r, &v->s_a, &v->s_s};
  for (int k = 0; k < 18; k++) putbits(f[k], 4);
  putfield(v->fname, STRLEN);
}

// a colour table: null, or c<version>,<nentries>,<file name x-hex>[,<index>/<name x-hex>/<ri>/<gi>/
// <bi>/<ai>]... (the other places empty)
static COLOR_TABLE *getct(const std::string &t)
{
  if (t == "null") return NULL;
  if (t.empty() || t[0] != 'c') bad("a colour table must start with c");
  std::vector<std::string> p = splitc(t.substr(1), ',');
  if (p.size() < 3) bad("a colour table has a version, a count and a name");
  COLOR_TABLE *ct = (COLOR_TABLE *)calloc(1, sizeof(COLOR_TABLE));
  ct->version = ival(p[0]);
  ct->nentries = ival(p[1]);
  ct->entries = (CTE **)calloc(ct->nentries > 0 ? (size_t)ct->nentries : 1, sizeof(CTE *));
  std::string fn = xstr(p[2]);
  if (fn.size() >= STRLEN || fn.find('\0') != std::string::npos) bad("a table name of 1023 bytes at most, no NUL");
  memcpy(ct->fname, fn.data(), fn.size());
  for (size_t k = 3; k < p.size(); k++) {
    std::vector<std::string> q = splitc(p[k], '/');
    if (q.size() != 6) bad("an entry has 6 fields");
    int i = ival(q[0]);
    if (i < 0 || i >= ct->nentries || ct->entries[i]) bad("an entry's index");
    CTE *e = (CTE *)calloc(1, sizeof(CTE));
    std::string nm = xstr(q[1]);
    if (nm.size() >= STRLEN || nm.find('\0') != std::string::npos) bad("an entry name of 1023 bytes at most, no NUL");
    memcpy(e->name, nm.data(), nm.size());
    e->ri = ival(q[2]);
    e->gi = ival(q[3]);
    e->bi = ival(q[4]);
    e->ai = ival(q[5]);
    ct->entries[i] = e;
  }
  return ct;
}
// a table printed: null, or its version, entry count and file name (to its NUL), then each entry in
// place order, 64 at most (<index> <name> <ri> <gi> <bi> <ai> and the bits of rf gf bf af), then
// the count of entries and the FNV-1a 64-bit hash of all their printed forms, each followed by \n
static void putct(COLOR_TABLE *ct)
{
  if (!ct) {
    out("null");
    return;
  }
  puti(ct->version);
  puti(ct->nentries);
  out(hexbytes(ct->fname, strnlen(ct->fname, STRLEN)));
  uint64_t h = 1469598103934665603ULL;
  long n = 0;
  for (int i = 0; i < ct->nentries; i++) {
    CTE *e = ct->entries[i];
    if (!e) continue;
    std::string save = R;
    R.clear();
    puti(i);
    out(hexbytes(e->name, strnlen(e->name, STRLEN)));
    puti(e->ri);
    puti(e->gi);
    puti(e->bi);
    puti(e->ai);
    putbits(&e->rf, 4);
    putbits(&e->gf, 4);
    putbits(&e->bf, 4);
    putbits(&e->af, 4);
    std::string one = R;
    R = save;
    if (n < 64) R += one;
    one.back() = '\n';
    for (unsigned char ch : one) {
      h ^= ch;
      h *= 1099511628211ULL;
    }
    n++;
  }
  puti(n);
  char b[17];
  snprintf(b, sizeof b, "%016" PRIx64, h);
  out(b);
}

// a frame: f<type>,<TE>,<TR>,<flip>,<TI>,<TD> (float bits),<TM> (double bits),<sequence type>,
// <echo spacing>,<echo train length>,<read dir x3>,<pe dir x3>,<slice dir x3> (float bits),<label>,
// <name field x-hex>,<dof>,<matrix (/-separated, or null)>,<thresh> (float bits),<units>,<DX>,<DY>,
// <DZ>,<DR>,<DP>,<DS>,<bvalue> (double bits), then four times <ramp>,<flat> (64-bit),<amp> (double
// bits): 44 fields
static void getframe(const std::string &t, MRI_FRAME *fr)
{
  if (t.empty() || t[0] != 'f') bad("a frame must start with f");
  std::vector<std::string> p = splitc(t.substr(1), ',');
  if (p.size() != 44) bad("a frame has 44 fields");
  size_t k = 0;
  fr->type = ival(p[k++]);
  fr->TE = fbits(p[k++]);
  fr->TR = fbits(p[k++]);
  fr->flip = fbits(p[k++]);
  fr->TI = fbits(p[k++]);
  fr->TD = fbits(p[k++]);
  fr->TM = dbits(p[k++]);
  fr->sequence_type = ival(p[k++]);
  fr->echo_spacing = fbits(p[k++]);
  fr->echo_train_len = fbits(p[k++]);
  for (int i = 0; i < 3; i++) fr->read_dir[i] = fbits(p[k++]);
  for (int i = 0; i < 3; i++) fr->pe_dir[i] = fbits(p[k++]);
  for (int i = 0; i < 3; i++) fr->slice_dir[i] = fbits(p[k++]);
  fr->label = ival(p[k++]);
  std::string nm = xstr(p[k++]);
  if (nm.size() > STRLEN) bad("a name field holds 1024 bytes");
  memset(fr->name, 0, STRLEN);
  memcpy(fr->name, nm.data(), nm.size());
  fr->dof = ival(p[k++]);
  if (fr->m_ras2vox) MatrixFree(&fr->m_ras2vox);
  fr->m_ras2vox = getmat(p[k++]);
  fr->thresh = fbits(p[k++]);
  fr->units = ival(p[k++]);
  double *d[7] = {&fr->DX, &fr->DY, &fr->DZ, &fr->DR, &fr->DP, &fr->DS, &fr->bvalue};
  for (int i = 0; i < 7; i++) *d[i] = dbits(p[k++]);
  long *ramp[4] = {&fr->D1_ramp, &fr->D2_ramp, &fr->D3_ramp, &fr->D4_ramp};
  long *flat[4] = {&fr->D1_flat, &fr->D2_flat, &fr->D3_flat, &fr->D4_flat};
  double *amp[4] = {&fr->D1_amp, &fr->D2_amp, &fr->D3_amp, &fr->D4_amp};
  for (int i = 0; i < 4; i++) {
    *ramp[i] = strtol(p[k++].c_str(), NULL, 10);
    *flat[i] = strtol(p[k++].c_str(), NULL, 10);
    *amp[i] = dbits(p[k++]);
  }
}
// a frame printed: the same fields in the same order (the name field to its last byte other than 0,
// the matrix as putmat prints it)
static void putframe(MRI_FRAME *fr)
{
  puti(fr->type);
  putbits(&fr->TE, 4);
  putbits(&fr->TR, 4);
  putbits(&fr->flip, 4);
  putbits(&fr->TI, 4);
  putbits(&fr->TD, 4);
  putbits(&fr->TM, 8);
  puti(fr->sequence_type);
  putbits(&fr->echo_spacing, 4);
  putbits(&fr->echo_train_len, 4);
  for (int i = 0; i < 3; i++) putbits(&fr->read_dir[i], 4);
  for (int i = 0; i < 3; i++) putbits(&fr->pe_dir[i], 4);
  for (int i = 0; i < 3; i++) putbits(&fr->slice_dir[i], 4);
  puti(fr->label);
  putfield(fr->name, STRLEN);
  puti(fr->dof);
  putmat(fr->m_ras2vox);
  putbits(&fr->thresh, 4);
  puti(fr->units);
  double *d[7] = {&fr->DX, &fr->DY, &fr->DZ, &fr->DR, &fr->DP, &fr->DS, &fr->bvalue};
  for (int i = 0; i < 7; i++) putbits(d[i], 8);
  long *ramp[4] = {&fr->D1_ramp, &fr->D2_ramp, &fr->D3_ramp, &fr->D4_ramp};
  long *flat[4] = {&fr->D1_flat, &fr->D2_flat, &fr->D3_flat, &fr->D4_flat};
  double *amp[4] = {&fr->D1_amp, &fr->D2_amp, &fr->D3_amp, &fr->D4_amp};
  for (int i = 0; i < 4; i++) {
    puti(*ramp[i]);
    puti(*flat[i]);
    putbits(amp[i], 8);
  }
}

// labels x * y * z (each an int), z fastest
static int ***labels(int x, int y, int z, int fill)
{
  int ***l = (int ***)calloc(x > 0 ? (size_t)x : 1, sizeof(int **));
  for (int i = 0; i < x; i++) {
    l[i] = (int **)calloc(y > 0 ? (size_t)y : 1, sizeof(int *));
    for (int j = 0; j < y; j++) {
      l[i][j] = (int *)calloc(z > 0 ? (size_t)z : 1, sizeof(int));
      for (int k = 0; k < z; k++) l[i][j][k] = fill;
    }
  }
  return l;
}

// a buffer of max(n, the data's size, 1) bytes: the data, then zeros
static std::vector<char> padded(const std::string &data, long long n)
{
  size_t sz = data.size();
  if (n > 0 && (size_t)n > sz) sz = (size_t)n;
  std::vector<char> b(sz ? sz : 1, 0);
  memcpy(b.data(), data.data(), data.size());
  return b;
}

// the data file of a reader: x<hex> written to d.bin, or @<name> a fixture name as it is
static std::string cdata()
{
  const std::string &src = tok();
  if (!src.empty() && src[0] == '@') return src.substr(1);
  spit("d.bin", xstr(src));
  return "d.bin";
}

// ---- part 2: the commands ----------------------------------------------------------------------

// tagwc op...: the tag writers on a C stream (o.bin created)
static void tagwc()
{
  unlink("o.bin");
  FILE *fp = fopen("o.bin", "wb");
  if (!fp) bad("cannot open o.bin");
  errno = 0;  // the probe's own unlink may have left ENOENT
  while (more()) {
    std::string op = tok();
    out(op);
    fflush(stdout);
    if (op == "s") {
      int tag = (int)geti();
      long long len = geti(), here = -7777;
      puti(TAGwriteStart(fp, tag, &here, len));
      puti(here);
    }
    else if (op == "e")
      puti(TAGwriteEnd(fp, geti()));
    else if (op == "w") {
      int tag = (int)geti();
      long long len = geti();
      if (len < 0) bad("a writer's length is not negative");
      std::vector<char> b = padded(xstr(tok()), len);
      puti(TAGwrite(fp, tag, b.data(), len));
    }
    else if (op == "m") {
      int tag = (int)geti();
      MATRIX *m = getmat(tok());
      puti(TAGwriteMatrix(fp, m, tag));
    }
    else
      bad("unknown tag writer");
    fflush(stdout);
  }
  fclose(fp);
  out("|");
  std::string b = slurp("o.bin");
  out(hexbytes(b.data(), b.size()));
}

// tagwz g op...: the tag writers on a znz file (o.bin, g 1 compressed)
static void tagwz()
{
  int gz = (int)geti();
  unlink("o.bin");
  znzFile fp = znzopen("o.bin", "wb", gz);
  if (znz_isnull(fp)) bad("cannot open o.bin");
  errno = 0;  // the probe's own unlink may have left ENOENT
  while (more()) {
    std::string op = tok();
    out(op);
    fflush(stdout);
    if (op == "s") {
      int tag = (int)geti();
      long long len = geti(), here = -7777;
      puti(znzTAGwriteStart(fp, tag, &here, len));
      puti(here);
    }
    else if (op == "e")
      puti(znzTAGwriteEnd(fp, geti()));
    else if (op == "m") {
      int tag = (int)geti();
      MATRIX *m = getmat(tok());
      puti(znzWriteMatrix(fp, m, tag));
    }
    else
      bad("unknown znz tag writer");
    fflush(stdout);
  }
  znzclose(fp);
  out("|");
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// tagrc S op...: the tag readers on a C stream
static void tagrc()
{
  std::string name = cdata();
  struct stat st;
  long long fsize = stat(name.c_str(), &st) == 0 ? (long long)st.st_size : 0;
  errno = 0;
  FILE *fp = fopen(name.c_str(), "rb");
  if (!fp) {
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op = tok();
    out(op);
    fflush(stdout);
    if (op == "t") {
      long long len = -7777;
      puti(TAGreadStart(fp, &len));
      puti(len);
    }
    else if (op == "k") {
      int tag = (int)geti();
      long long len = geti();
      fflush(stdout);
      puti(TAGskip(fp, tag, len));
    }
    else if (op == "d") {
      long long len = geti();
      // room for the length or the whole file, whichever is larger
      long long n = len >= 0 ? len : fsize;
      std::vector<char> b((size_t)(n > fsize ? n : fsize) + 16, (char)0xee);
      puti(TAGread(fp, b.data(), len));
      out(hexbytes(b.data(), (size_t)n));
    }
    else if (op == "m") {
      errno = 0;
      MATRIX *m = TAGreadMatrix(fp);
      int e = errno;
      putmat(m);
      puti(e);
    }
    else
      bad("unknown tag reader");
    fflush(stdout);
  }
  out("|");
  puti(ftell(fp));
  puti(feof(fp) ? 1 : 0);
  puti(ferror(fp) ? 1 : 0);
  puti(errno);
  fclose(fp);
}

// tagrz m S op...: the tag readers on a znz file (m and S as zread's)
static znzFile zdata(long long *fsize)
{
  std::string mode = tok();
  const std::string &src = tok();
  znzFile fp;
  if (!src.empty() && src[0] == '@') {
    errno = 0;
    fp = znzopen(src.c_str() + 1, "rb", mode != "0");
    *fsize = 0;
  }
  else {
    std::string d = xstr(src);
    *fsize = (long long)d.size();
    fp = znz_data(mode, d);
  }
  return fp;
}
static void tagrz()
{
  long long fsize;
  znzFile fp = zdata(&fsize);
  if (znz_isnull(fp)) {
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op = tok();
    out(op);
    fflush(stdout);
    if (op == "t") {
      int zl = (int)geti();
      long long len = -7777;
      puti(znzTAGreadStart(fp, &len, zl));
      puti(len);
    }
    else if (op == "k") {
      int tag = (int)geti();
      long long len = geti();
      fflush(stdout);
      puti(znzTAGskip(fp, tag, len));
    }
    else if (op == "m") {
      errno = 0;
      MATRIX *m = znzReadMatrix(fp);
      int e = errno;
      putmat(m);
      puti(e);
    }
    else
      bad("unknown znz tag reader");
    fflush(stdout);
  }
  out("|");
  puti(znzeof(fp) ? 1 : 0);
  puti(znztell(fp));
  puti(errno);
  znzclose(fp);
}

// cmdl S...: TAGmakeCommandLineString of the arguments, into a buffer of 1 MiB
static void cmdl()
{
  std::vector<std::string> a;
  while (more()) a.push_back(xstr(tok()));
  std::vector<char *> argv;
  for (std::string &s : a) argv.push_back(&s[0]);
  argv.push_back(NULL);
  static char line[1 << 20];
  memset(line, 0x7e, sizeof line);
  puti(TAGmakeCommandLineString((int)a.size(), argv.data(), line));
  out(hexbytes(line, strnlen(line, sizeof line)));
}

// ctw s ct: a binary colour table written; s 0 a C stream, 0n none, 1 a plain znz file, 1n none, 2
// a compressed znz file
static void ctw()
{
  std::string s = tok();
  COLOR_TABLE *ct = getct(tok());
  unlink("o.bin");
  int r;
  fflush(stdout);
  if (s == "0" || s == "0n") {
    FILE *fp = s == "0" ? fopen("o.bin", "wb") : NULL;
    errno = 0;  // the probe's own unlink may have left ENOENT
    r = CTABwriteIntoBinary(ct, fp);
    if (fp) fclose(fp);
  }
  else if (s == "1" || s == "2" || s == "1n") {
    znzFile z = s == "1n" ? NULL : znzopen("o.bin", "wb", s == "2");
    errno = 0;
    r = znzCTABwriteIntoBinary(ct, z);
    if (!znz_isnull(z)) znzclose(z);
  }
  else
    bad("unknown stream");
  fflush(stdout);
  puti(r);
  out("|");
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// ctr 0 S | ctr 0n | ctr 1 m S: a binary colour table read from a C stream, none, or a znz file
static void ctr()
{
  std::string s = tok();
  fflush(stdout);
  if (s == "0n") {
    putct(CTABreadFromBinary(NULL));
    return;
  }
  if (s == "1n") {
    putct(znzCTABreadFromBinary(NULL));
    return;
  }
  if (s == "0") {
    std::string name = cdata();
    errno = 0;
    FILE *fp = fopen(name.c_str(), "rb");
    if (!fp) {
      out("nofile");
      puti(errno);
      return;
    }
    COLOR_TABLE *ct = CTABreadFromBinary(fp);
    fflush(stdout);
    putct(ct);
    out("|");
    puti(ftell(fp));
    puti(feof(fp) ? 1 : 0);
    puti(errno);
    fclose(fp);
    return;
  }
  if (s != "1") bad("unknown stream");
  long long fsize;
  znzFile fp = zdata(&fsize);
  if (znz_isnull(fp)) {
    out("nofile");
    puti(errno);
    return;
  }
  COLOR_TABLE *ct = znzCTABreadFromBinary(fp);
  fflush(stdout);
  putct(ct);
  out("|");
  puti(znzeof(fp) ? 1 : 0);
  puti(znztell(fp));
  puti(errno);
  znzclose(fp);
}

// vgw g nifti shearless geometry: VOL_GEOM::write
static void vgw()
{
  int gz = (int)geti(), nifti = (int)geti(), shearless = (int)geti();
  VOL_GEOM v;
  getvg(tok(), &v);
  unlink("o.bin");
  znzFile z = znzopen("o.bin", "wb", gz);
  if (znz_isnull(z)) bad("cannot open o.bin");
  errno = 0;  // the probe's own unlink may have left ENOENT
  v.write(z, nifti != 0, shearless != 0);
  znzclose(z);
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// vgr m S nifti shearless geometry: VOL_GEOM::read into the given geometry
static void vgr()
{
  long long fsize;
  znzFile fp = zdata(&fsize);
  int nifti = (int)geti(), shearless = (int)geti();
  VOL_GEOM v;
  getvg(tok(), &v);
  if (znz_isnull(fp)) {
    out("nofile");
    puti(errno);
    return;
  }
  fflush(stdout);
  v.read(fp, nifti != 0, shearless != 0);
  fflush(stdout);
  putvg(&v);
  out("|");
  puti(znzeof(fp) ? 1 : 0);
  puti(znztell(fp));
  puti(errno);
  znzclose(fp);
}

static MRI *frames_mri(int n) { return MRIallocHeader(1, 1, 1, MRI_UCHAR, n); }

// fsw g nifti writer...: FStagsIO's writers in a row on o.bin
static void fsw()
{
  int gz = (int)geti(), nifti = (int)geti();
  unlink("o.bin");
  znzFile z = znzopen("o.bin", "wb", gz);
  if (znz_isnull(z)) bad("cannot open o.bin");
  errno = 0;  // the probe's own unlink may have left ENOENT
  FStagsIO io(z, nifti != 0);
  while (more()) {
    std::string w = tok();
    out(w);
    fflush(stdout);
    int r;
    if (w == "tag") {
      int tag = (int)geti();
      long long len = geti();
      if (len < 0) bad("a writer's length is not negative");
      std::vector<char> b = padded(xstr(tok()), len);
      r = io.write_tag(tag, b.data(), len);
    }
    else if (w == "mat") {
      int tag = (int)geti();
      r = io.write_matrix(getmat(tok()), tag);
    }
    else if (w == "ctab")
      r = io.write_old_colortable(getct(tok()));
    else if (w == "frames") {
      int n = (int)geti();
      MRI *mri = frames_mri(n);
      for (int i = 0; i < n; i++) getframe(tok(), &mri->frames[i]);
      r = io.write_mri_frames(mri);
    }
    else if (w == "geom") {
      int sl = (int)geti();
      VOL_GEOM a, b;
      getvg(tok(), &a);
      getvg(tok(), &b);
      r = io.write_gcamorph_geom(&a, &b, sl != 0);
    }
    else if (w == "meta") {
      int a = (int)geti(), b = (int)geti();
      r = io.write_gcamorph_meta(a, b, dbits(tok()));
    }
    else if (w == "labels") {
      int x = (int)geti(), y = (int)geti(), zz = (int)geti();
      int ***l = labels(x, y, zz, 0);
      for (int i = 0; i < x; i++)
        for (int j = 0; j < y; j++)
          for (int k = 0; k < zz; k++) l[i][j][k] = (int)geti();
      r = io.write_gcamorph_labels(x, y, zz, l);
    }
    else if (w == "dof")
      r = io.write_dof((int)geti());
    else if (w == "scan") {
      MRI *mri = frames_mri(1);
      mri->te = fbits(tok());
      mri->ti = fbits(tok());
      mri->flip_angle = dbits(tok());
      mri->FieldStrength = fbits(tok());
      std::string pe;
      mri->pedir = getxn(&pe) ? strdup(pe.c_str()) : NULL;
      r = io.write_scan_parameters(mri);
    }
    else if (w == "ras" || w == "rasx") {
      VOL_GEOM v;
      getvg(tok(), &v);
      r = w == "ras" ? io.write_ras_xform(&v) : io.write_ras_xform_extra(&v);
    }
    else if (w == "end")
      r = io.write_endtag();
    else
      bad("unknown FStagsIO writer");
    fflush(stdout);
    puti(r);
  }
  znzclose(z);
  out("|");
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// fsr m S nifti op...: FStagsIO's readers in a row
static void fsr()
{
  long long fsize;
  znzFile z = zdata(&fsize);
  int nifti = (int)geti();
  if (znz_isnull(z)) {
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  FStagsIO io(z, nifti != 0);
  while (more()) {
    std::string op = tok();
    out(op);
    fflush(stdout);
    if (op == "t") {
      int zl = (int)geti();
      long long len = -7777;
      puti(io.read_tagid_len(&len, zl));
      puti(len);
    }
    else if (op == "d") {
      long long len = geti();
      if (len < 0) bad("a reader's length is not negative here");
      std::vector<char> b((size_t)(len > fsize ? len : fsize) + 16, (char)0xee);
      puti(io.read_data(b.data(), len));
      out(hexbytes(b.data(), (size_t)len));
    }
    else if (op == "m") {
      errno = 0;
      MATRIX *m = io.read_matrix();
      int e = errno;
      fflush(stdout);
      putmat(m);
      puti(e);
    }
    else if (op == "c") {
      COLOR_TABLE *ct = io.read_old_colortable();
      fflush(stdout);
      putct(ct);
    }
    else if (op == "f" || op == "F") {
      // F <n> <len> <first> <last>: only the fields first to last (0 to 43, the frame encoding's
      // order) of each frame printed, so a line shows one run of numbers
      int n = (int)geti();
      long long len = geti();
      int first = 0, last = 43;
      if (op == "F") {
        first = (int)geti();
        last = (int)geti();
      }
      MRI *mri = frames_mri(n);
      int r = io.read_mri_frames(mri, len);
      fflush(stdout);
      puti(r);
      for (int i = 0; i < n; i++) {
        if (op == "f") {
          putframe(&mri->frames[i]);
          continue;
        }
        // the frame's fields as putframe prints them, one entry per field
        std::string save = R;
        R.clear();
        putframe(&mri->frames[i]);
        std::string all = R;
        R = save;
        std::vector<std::string> t = splitc(all.substr(0, all.size() - 1), ' ');
        std::vector<std::string> f;
        size_t k = 0;
        for (int j = 0; j < 44 && k < t.size(); j++) {
          if (j == 22 && t[k] != "null") {
            // the matrix: rows, columns and its elements
            long rr = strtol(t[k].c_str(), NULL, 10), cc = strtol(t[k + 1].c_str(), NULL, 10);
            size_t m = 2 + (size_t)(rr * cc);
            std::string s;
            for (size_t q = 0; q < m; q++) s += (q ? " " : "") + t[k + q];
            f.push_back(s);
            k += m;
          }
          else
            f.push_back(t[k++]);
        }
        for (int j = first; j <= last && j < (int)f.size(); j++) out(f[(size_t)j]);
      }
    }
    else if (op == "g" || op == "G") {
      // G: both geometries read, the first one printed (the second's fields after a cut are
      // memory contents, which would hide the first's)
      int sl = (int)geti();
      VOL_GEOM a, b;
      getvg(tok(), &a);
      getvg(tok(), &b);
      puti(io.read_gcamorph_geom(&a, &b, sl != 0));
      putvg(&a);
      if (op == "g") putvg(&b);
    }
    else if (op == "e") {
      int a = -7777, b = -7777;
      double k = -7777;
      puti(io.read_gcamorph_meta(&a, &b, &k));
      puti(a);
      puti(b);
      putbits(&k, 8);
    }
    else if (op == "l") {
      int x = (int)geti(), y = (int)geti(), zz = (int)geti();
      int ***l = labels(x, y, zz, -7777);
      puti(io.read_gcamorph_labels(x, y, zz, l));
      for (int i = 0; i < x; i++)
        for (int j = 0; j < y; j++)
          for (int k = 0; k < zz; k++) puti(l[i][j][k]);
    }
    else if (op == "o") {
      int d = -7777;
      puti(io.read_dof(&d));
      puti(d);
    }
    else if (op == "s") {
      long long dlen = geti();
      MRI *mri = frames_mri(1);
      int r = io.read_scan_parameters(mri, dlen);
      fflush(stdout);
      puti(r);
      putbits(&mri->te, 4);
      putbits(&mri->ti, 4);
      putbits(&mri->flip_angle, 8);
      putbits(&mri->FieldStrength, 4);
      // the direction: its bytes to the first NUL within the dlen - 19 bytes made for it
      long long room = dlen - 19;
      if (!mri->pedir)
        out("null");
      else
        out(hexbytes(mri->pedir, room > 0 ? strnlen(mri->pedir, (size_t)room) : 0));
    }
    else if (op == "r" || op == "x") {
      VOL_GEOM v;
      getvg(tok(), &v);
      puti(op == "r" ? io.read_ras_xform(&v) : io.read_ras_xform_extra(&v));
      fflush(stdout);
      putvg(&v);
    }
    else if (op == "k") {
      int tag = (int)geti();
      long long len = geti();
      fflush(stdout);
      puti(io.skip_tag(tag, len));
    }
    else
      bad("unknown FStagsIO reader");
    fflush(stdout);
  }
  out("|");
  puti(znzeof(z) ? 1 : 0);
  puti(znztell(z));
  puti(errno);
  znzclose(z);
}

// fsl what ...: FStagsIO's tag lengths
static void fsl()
{
  std::string w = tok();
  long long r;
  if (w == "tag") {
    int tag = (int)geti();
    long long len = geti();
    int n = (int)geti(), a = (int)geti();
    r = FStagsIO::getlen_tag(tag, len, n != 0, a != 0);
  }
  else if (w == "mat") {
    int n = (int)geti(), a = (int)geti();
    r = FStagsIO::getlen_matrix(n != 0, a != 0);
  }
  else if (w == "ctab") {
    COLOR_TABLE *ct = getct(tok());
    int n = (int)geti(), a = (int)geti();
    r = FStagsIO::getlen_old_colortable(ct, n != 0, a != 0);
  }
  else if (w == "frames") {
    int k = (int)geti(), n = (int)geti(), a = (int)geti();
    MRI *mri = frames_mri(k);
    r = FStagsIO::getlen_mri_frames(mri, n != 0, a != 0);
  }
  else if (w == "geom") {
    std::string s = xstr(tok()), t = xstr(tok());
    int n = (int)geti(), a = (int)geti(), sl = (int)geti();
    r = FStagsIO::getlen_gcamorph_geom(s.c_str(), t.c_str(), n != 0, a != 0, sl != 0);
  }
  else if (w == "meta")
    r = FStagsIO::getlen_gcamorph_meta(geti() != 0);
  else if (w == "labels") {
    int x = (int)geti(), y = (int)geti(), zz = (int)geti(), l = (int)geti(), n = (int)geti(), a = (int)geti();
    r = FStagsIO::getlen_gcamorph_labels(x, y, zz, l, n != 0, a != 0);
  }
  else if (w == "dof") {
    int d = (int)geti();
    r = FStagsIO::getlen_dof(d, geti() != 0);
  }
  else if (w == "scan") {
    MRI *mri = frames_mri(1);
    std::string pe;
    mri->pedir = getxn(&pe) ? strdup(pe.c_str()) : NULL;
    r = FStagsIO::getlen_scan_parameters(mri, geti() != 0);
  }
  else if (w == "ras" || w == "rasx") {
    VOL_GEOM v;
    r = w == "ras" ? FStagsIO::getlen_ras_xform(&v, geti() != 0) : FStagsIO::getlen_ras_xform_extra(&v, geti() != 0);
  }
  else if (w == "end")
    r = FStagsIO::getlen_endtag(geti() != 0);
  else
    bad("unknown length");
  puti(r);
}

// ---- part 3: .npy volumes, two GIFTI helpers, the diffusion files and names -------------------

// the two GIFTI helpers that the library does not export: gifti_statics.cpp beside this file calls
// them by name (build.sh builds it with the library's GIFTI source file)
giiDataArray *fs_io_probe_gifti_alloc_and_add_darray(gifti_image *image);
double fs_io_probe_gifti_get_DA_value_2D(giiDataArray *da, int row, int col);

// a matrix of part 3: null, or m<rows>/<cols>/<element bits>... (floats, row by row; no columns
// allowed)
static MATRIX *getmat3(const std::string &t)
{
  if (t == "null") return NULL;
  if (t.empty() || t[0] != 'm') bad("a matrix must start with m");
  std::vector<std::string> p = splitc(t.substr(1), '/');
  if (p.size() < 2) bad("matrix size");
  int r = ival(p[0]), c = ival(p[1]);
  if (r < 0 || c < 0 || (long)p.size() != 2 + (long)r * c) bad("matrix elements");
  MATRIX *m = MatrixAlloc(r, c, MATRIX_REAL);
  for (int i = 0; i < r; i++)
    for (int j = 0; j < c; j++) m->rptr[i + 1][j + 1] = fbits(p[2 + (size_t)i * c + j]);
  return m;
}

// a volume: null, or width height depth nframes type, the bytes per voxel and the voxels (element
// c + r W + s W H + f W H D; novox for none)
static void putvol(MRI *m)
{
  if (!m) {
    out("null");
    return;
  }
  puti(m->width);
  puti(m->height);
  puti(m->depth);
  puti(m->nframes);
  puti(m->type);
  puti((long long)m->bytes_per_vox);
  if (!m->chunk || !m->ischunked) {
    out("novox");
    return;
  }
  out(hexbytes((const char *)m->chunk, m->bytes_total));
}

// npy S v: fscnpy's npy2mri of the file (S as cread's), verbose v (a new fscnpy, as MRIread makes)
static void npy()
{
  std::string name = cdata();
  int v = (int)geti();
  fscnpy *c = new fscnpy();
  MRI *m = c->npy2mri(name.c_str(), v != 0);
  putvol(m);
}

// gda v n k: gifticlib's verbosity v, no image (n 0) or a new image without arrays (n 1), then k
// additions of an empty array
static void gda()
{
  int v = (int)geti(), n = (int)geti(), k = (int)geti();
  gifti_set_verb(v);
  gifti_image *im = n ? (gifti_image *)calloc(1, sizeof(gifti_image)) : NULL;
  giiDataArray *da = NULL;
  for (int i = 0; i < k; i++) {
    da = fs_io_probe_gifti_alloc_and_add_darray(im);
    puti(da != NULL);
    if (im) {
      puti(im->numDA);
      puti(da != NULL && im->numDA > 0 && da == im->darray[im->numDA - 1]);
    }
  }
  if (!da) {
    out("null");
    return;
  }
  puti(da->intent);
  puti(da->datatype);
  puti(da->ind_ord);
  puti(da->num_dim);
  for (int i = 0; i < 6; i++) puti(da->dims[i]);
  puti(da->encoding);
  puti(da->endian);
  puts_(da->ext_fname);
  puti(da->ext_offset);
  puti(da->meta.length);
  puti(da->coordsys != NULL);
  puti(da->data != NULL);
  puti(da->nvals);
  puti(da->nbyper);
  puti(da->numCS);
  puti(da->ex_atrs.length);
}

// gdv a ord ndim d0 d1 type row col S: no array (a 0), an array without data (1) or with the
// string's bytes as its data (2; exactly those bytes, one byte for an empty string), its index order,
// dimension count, first two extents and data type; the value at (row, col)
static void gdv()
{
  int a = (int)geti(), ord = (int)geti(), ndim = (int)geti(), d0 = (int)geti(), d1 = (int)geti();
  int type = (int)geti(), row = (int)geti(), col = (int)geti();
  std::string s = getx();
  giiDataArray *da = a ? (giiDataArray *)calloc(1, sizeof(giiDataArray)) : NULL;
  if (da) {
    da->ind_ord = ord;
    da->num_dim = ndim;
    da->dims[0] = d0;
    da->dims[1] = d1;
    da->datatype = type;
    if (a == 2) {
      da->data = malloc(s.empty() ? 1 : s.size());
      memcpy(da->data, s.data(), s.size());
    }
  }
  fflush(stdout);
  double v = fs_io_probe_gifti_get_DA_value_2D(da, row, col);
  putd(v);
}

// bvw w M S: DTIwriteBValues (w v) or DTIwriteBVectors (w g) of the matrix into the file named S (a
// string; o.txt removed first)
static void bvw()
{
  std::string w = tok();
  MATRIX *m = getmat3(tok());
  std::string name = getx();
  unlink("o.txt");
  errno = 0;
  int r = w == "v" ? DTIwriteBValues(m, name.c_str()) : DTIwriteBVectors(m, name.c_str());
  puti(r);
  struct stat st;
  if (stat(name.c_str(), &st) != 0 || !S_ISREG(st.st_mode)) {
    out("nofile");
    return;
  }
  std::string b = slurp(name.c_str());
  out(hexbytes(b.data(), b.size()));
}

// psn S: DTIparsePulseSeqName of the string (b-value preset to the bits 7ff8deadbeef0001, the
// direction to -7777)
static void psn()
{
  std::string s = getx();
  uint64_t u = 0x7ff8deadbeef0001ull;
  double b;
  memcpy(&b, &u, 8);
  int n = -7777;
  int r = DTIparsePulseSeqName(s.c_str(), &b, &n);
  puti(r);
  putd(b);
  puti(n);
}

// bcs c d <9 float bits> M: DTIbvecChangeSpace of a header-only volume whose gradient space is c,
// direction cosines x_r x_a x_s y_r y_a y_s z_r z_a z_s and gradients M (null: none), to space d
static void bcs()
{
  int cur = (int)geti(), des = (int)geti();
  MRI *mri = MRIallocHeader(1, 1, 1, MRI_UCHAR, 1);
  float *f[] = {&mri->x_r, &mri->x_a, &mri->x_s, &mri->y_r, &mri->y_a, &mri->y_s, &mri->z_r, &mri->z_a, &mri->z_s};
  for (float *p : f) *p = fbits(tok());
  mri->bvec_space = cur;
  mri->bvecs = getmat3(tok());
  fflush(stdout);
  int r = DTIbvecChangeSpace(mri, des);
  puti(r);
  puti(mri->bvec_space);
  putmat(mri->bvecs);
}

// ---- part 4: the volume format probe (§25-32) ---------------------------------------------------

static int rm_entry(const char *p, const struct stat *, int flag, struct FTW *);

// the case's files: `-` none, or entries separated by commas, made in this order after the folder w
// (in fx) is emptied and made again: F<name>:<size>[+<offset>:<bytes>]... a file of <size> zero bytes
// with <bytes> written from <offset> on (bytes past <size> dropped); U<name>:... the same, then made
// unreadable (mode 0); D<name> a folder; L<name>:<target> a symbolic link. Names, targets and bytes
// as hex digits (no leading x), names relative to fx (w/... for the case's own files).
static void make_case(const std::string &spec)
{
  nftw("w", rm_entry, 16, FTW_DEPTH | FTW_PHYS);
  if (mkdir("w", 0700) != 0) bad("cannot make w");
  if (spec == "-") return;
  size_t p = 0;
  while (p < spec.size()) {
    size_t q = spec.find(',', p);
    if (q == std::string::npos) q = spec.size();
    std::string e = spec.substr(p, q - p);
    p = q + 1;
    if (e.empty()) continue;
    char k = e[0];
    size_t c = e.find(':');
    std::string name = unhex(e.substr(1, c == std::string::npos ? std::string::npos : c - 1).c_str());
    if (k == 'D') {
      if (mkdir(name.c_str(), 0700) != 0) bad("cannot make a case folder");
      continue;
    }
    if (c == std::string::npos) bad("a case entry needs :");
    if (k == 'L') {
      if (symlink(unhex(e.c_str() + c + 1).c_str(), name.c_str()) != 0) bad("cannot make a case link");
      continue;
    }
    if (k != 'F' && k != 'U' && k != 'G') bad("unknown case entry");
    // G<name>:<cut>:<size>...: the bytes written compressed (zlib's gzip stream, level 6), then the
    // stream's last <cut> bytes removed (part 6)
    long cut = 0;
    if (k == 'G') {
      size_t c3 = e.find(':', c + 1);
      if (c3 == std::string::npos) bad("a G entry needs <cut>:<size>");
      cut = strtol(e.substr(c + 1, c3 - c - 1).c_str(), NULL, 10);
      c = c3;
    }
    size_t plus = e.find('+', c);
    long size = strtol(e.substr(c + 1, plus == std::string::npos ? std::string::npos : plus - c - 1).c_str(), NULL, 10);
    std::string b((size_t)size, '\0');
    while (plus != std::string::npos) {
      size_t c2 = e.find(':', plus);
      if (c2 == std::string::npos) bad("a case write needs :");
      size_t nx = e.find('+', plus + 1);
      long off = strtol(e.substr(plus + 1, c2 - plus - 1).c_str(), NULL, 10);
      std::string h = unhex(e.substr(c2 + 1, nx == std::string::npos ? std::string::npos : nx - c2 - 1).c_str());
      for (size_t i = 0; i < h.size(); i++)
        if (off + (long)i < size) b[(size_t)off + i] = h[i];
      plus = nx;
    }
    if (k == 'G') {
      gzFile gz = gzopen(name.c_str(), "wb6");
      if (!gz) bad("cannot make a compressed case file");
      if (!b.empty() && gzwrite(gz, b.data(), (unsigned)b.size()) != (int)b.size()) bad("gzwrite");
      gzclose(gz);
      struct stat st;
      if (cut > 0 && stat(name.c_str(), &st) == 0)
        if (truncate(name.c_str(), cut < st.st_size ? st.st_size - cut : 0) != 0) bad("truncate");
      continue;
    }
    spit(name.c_str(), b);
    if (k == 'U') chmod(name.c_str(), 0);
  }
}

// isx T S files: the format test named T of the name S; its answer and errno
static void isx()
{
  std::string t = tok();
  std::string s = getx();
  make_case(tok());
  char *n = (char *)s.c_str();
  errno = 0;
  int r;
  if (t == "cor") r = is_cor(n);
  else if (t == "brik") r = is_brik(n);
  else if (t == "siemens") r = is_siemens(n);
  else if (t == "genesis") r = is_genesis(n);
  else if (t == "gelx") r = is_ge_lx(n);
  else if (t == "analyze") r = is_analyze(n);
  else if (t == "mnc") r = is_mnc(n);
  else if (t == "mgh") r = is_mgh(n);
  else if (t == "bshort") r = is_bshort(n);
  else if (t == "bfloat") r = is_bfloat(n);
  else if (t == "bhdr") r = is_bhdr(n);
  else if (t == "sdt") r = is_sdt(n);
  else if (t == "gdf") r = is_gdf(n);
  else if (t == "otl") r = is_otl(n);
  else if (t == "ximg") r = is_ximg(n);
  else if (t == "nifti1") r = is_nifti1(n);
  else if (t == "nii") r = is_nii(n);
  else if (t == "nrrd") r = is_nrrd(n);
  else if (t == "curv") r = IDisCurv(n);
  else if (t == "signa") r = is_signa(n);
  else if (t == "bruker") r = is_bruker(n);
  else bad("unknown format test");
  puti(r);
  puti(errno);
}

// idf H S files: the stem and name helper H of the string S; its answer and errno
static void idf()
{
  std::string h = tok();
  std::string s = getx();
  make_case(tok());
  char *n = (char *)s.c_str();
  errno = 0;
  if (h == "stem" || h == "ext" || h == "name" || h == "bstem" || h == "bfirst" || h == "bprecs") {
    char *r = h == "stem" ? IDstemFromName(n)
              : h == "ext" ? IDextensionFromName(n)
              : h == "name" ? IDnameFromStem(n)
              : h == "bstem" ? bhdr_stem(n)
              : h == "bfirst" ? bhdr_firstslicefname(n)
                              : bhdr_precisionstring(n);
    puts_(r);
    free(r);
  }
  else if (h == "type")
    puti(IDtypeFromStem(n));
  else if (h == "bprec")
    puti(bhdr_precision(n));
  else if (h == "bruk0" || h == "bruk1") {
    // five name buffers the call fills (zeroed first)
    static char f[5][4096];
    memset(f, 0, sizeof f);
    puti(checkBrukerFiles(n, f[0], f[1], f[2], f[3], f[4], h == "bruk1" ? 1 : 0));
    for (int k = 0; k < 5; k++) puts_(f[k]);
  }
  else
    bad("unknown stem helper");
  puti(errno);
}

// ---- part 5: mosaics and MATLAB files ----------------------------------------------------------

// FNV-1a (64 bits) of n bytes
static uint64_t fnv(const unsigned char *p, size_t n, uint64_t h = 1469598103934665603ULL)
{
  for (size_t i = 0; i < n; i++) {
    h ^= p[i];
    h *= 1099511628211ULL;
  }
  return h;
}

// a matrix of either kind printed: null, or <type> <rows> <cols> and its elements' bits row by row
// (a complex element as its real then its imaginary bits); more than 65,536 elements as
// fnv<FNV-1a 64 of those bits' bytes, little-endian, in the same order>
static void putanymat(MATRIX *m)
{
  if (!m) {
    out("null");
    return;
  }
  puti(m->type);
  puti(m->rows);
  puti(m->cols);
  long long n = (long long)m->rows * m->cols;
  bool cplx = m->type == MATRIX_COMPLEX;
  uint64_t h = 1469598103934665603ULL;
  for (int i = 1; i <= m->rows; i++)
    for (int j = 1; j <= m->cols; j++) {
      float v[2];
      int k = 1;
      if (cplx) {
        v[0] = MATRIX_CELT_REAL(m, i, j);
        v[1] = MATRIX_CELT_IMAG(m, i, j);
        k = 2;
      }
      else
        v[0] = *MATRIX_RELT(m, i, j);
      if (n > 65536)
        h = fnv((const unsigned char *)v, sizeof(float) * k, h);
      else
        for (int q = 0; q < k; q++) putbits(&v[q], 4);
    }
  if (n > 65536) {
    char b[24];
    snprintf(b, sizeof b, "%016llx", (unsigned long long)h);
    out(std::string("fnv") + b);
  }
}

// a matrix to write: m<rows>/<cols>/<element bits>... (real; getmat) or c<rows>/<cols>/<real
// bits>/<imaginary bits>... (complex, element by element, row by row)
static MATRIX *getanymat(const std::string &t)
{
  if (t.empty() || t[0] != 'c') return getmat(t);
  std::vector<std::string> p = splitc(t.substr(1), '/');
  if (p.size() < 2) bad("matrix size");
  int r = ival(p[0]), c = ival(p[1]);
  if (r < 1 || c < 1 || (long)p.size() != 2 + 2L * r * c) bad("matrix elements");
  MATRIX *m = MatrixAlloc(r, c, MATRIX_COMPLEX);
  size_t k = 2;
  for (int i = 1; i <= r; i++)
    for (int j = 1; j <= c; j++) {
      MATRIX_CELT_REAL(m, i, j) = fbits(p[k++]);
      MATRIX_CELT_IMAG(m, i, j) = fbits(p[k++]);
    }
  return m;
}

// a written file's bytes (nofile when it is not a regular file; a fixture file the call could not
// open shows what it holds, x for the unreadable one); o.mat is removed afterwards (the fixture's
// own files never are)
static void putwritten(const char *f)
{
  struct stat st;
  if (stat(f, &st) != 0 || !S_ISREG(st.st_mode)) {
    out("nofile");
    return;
  }
  std::string s = slurp(f);
  out(hexbytes(s.data(), s.size()));
  if (strcmp(f, "o.mat") == 0) unlink(f);
}

// mvm / mmv a b c d e f g k: VolSS2MosSS / MosSS2VolSS with seven numbers, the out-of-bounds flag's
// place given when k is 1; the return, the outputs (-7 where untouched; mvm has two) and the flag (7
// where untouched or not given)
static void mosaic(bool to_mosaic)
{
  int a[7];
  for (int &v : a) v = (int)geti();
  bool flag = geti() == 1;
  int x = -7, y = -7, z = -7, oob = 7;
  int r = to_mosaic ? VolSS2MosSS(a[0], a[1], a[2], a[3], a[4], a[5], a[6], &x, &y, flag ? &oob : NULL)
                    : MosSS2VolSS(a[0], a[1], a[2], a[3], a[4], a[5], a[6], &x, &y, &z, flag ? &oob : NULL);
  puti(r);
  puti(x);
  puti(y);
  if (!to_mosaic) puti(z);
  puti(oob);
}

static int probe_printf(const char *, ...) { return 0; }

static void call5(const std::string &c)
{
  if (c == "mvm" || c == "mmv")
    mosaic(c == "mvm");
  else if (c == "mck")
    puti(CheckMosaic());
  else if (c == "mip")
    puti(Matlab_Install_printf(probe_printf));
  else if (c == "mlw") {
    // mlw N M S: MatlabWrite(matrix M, name S, variable name N or NULL)
    std::string name;
    bool named = getxn(&name);
    MATRIX *m = getanymat(tok());
    std::string f = getx();
    if (f == "o.mat") unlink("o.mat");
    errno = 0;
    puti(MatlabWrite(m, f.c_str(), named ? name.c_str() : NULL));
    puti(errno);
    putwritten(f.c_str());
    MatrixFree(&m);
  }
  else if (c == "mfw") {
    // mfw N rows cols b... S: MatFileWrite(S, floats b, rows, cols, N); max(0, rows * cols) floats
    std::string name = getx();
    int rows = (int)geti(), cols = (int)geti();
    long long n = (long long)rows * cols;
    std::vector<float> d(n > 0 ? (size_t)n : 1, 0.0f);
    for (long long i = 0; i < n; i++) d[(size_t)i] = fbits(tok());
    std::string f = getx();
    if (f == "o.mat") unlink("o.mat");
    errno = 0;
    puti(MatFileWrite(f.c_str(), d.data(), rows, cols, name.c_str()));
    puti(errno);
    putwritten(f.c_str());
  }
  else if (c == "mlr") {
    // mlr k D: MatlabRead (k 1) or MatlabRead2 (k 2) of the data file D
    int k = (int)geti();
    std::string f = cdata();
    errno = 0;
    MATRIX *m = k == 1 ? MatlabRead(f.c_str()) : MatlabRead2(f.c_str());
    putanymat(m);
    puti(errno);
  }
  else if (c == "mfr") {
    // mfr t D: MatFileRead(D, t); null, or the structure's fields and its data (t 0: rows x cols
    // bytes, t 4: rows x cols floats; more than 65,536 bytes as fnv<FNV-1a 64>; null when none)
    int t = (int)geti();
    std::string f = cdata();
    errno = 0;
    MATFILE *mf = MatFileRead(f.c_str(), t);
    if (!mf)
      out("null");
    else {
      puti(mf->type);
      puti(mf->mrows);
      puti(mf->ncols);
      puti(mf->imagf);
      puti(mf->namlen);
      puti(mf->version);
      long long n = (long long)mf->mrows * mf->ncols * (t == MAT_FLOAT ? 4 : 1);
      if (!mf->data)
        out("null");
      else if (t != MAT_BYTE && t != MAT_FLOAT)
        out("data");
      else if (n <= 0)
        out("x");
      else if (n > 65536) {
        char b[24];
        snprintf(b, sizeof b, "%016llx", (unsigned long long)fnv((const unsigned char *)mf->data, (size_t)n));
        out(std::string("fnv") + b);
      }
      else
        out(hexbytes(mf->data, (size_t)n));
    }
    puti(errno);
  }
  else if (c == "mrc") {
    // mrc V D: ReadMatlabFileContents(D): null, or the count of variables, MLFCprint to standard
    // output and MLFCfree's return; then, when V is not null, ReadMatlabFileVariable(D, V)
    std::string var;
    bool named = getxn(&var);
    std::string f = cdata();
    errno = 0;
    MLFC *mc = ReadMatlabFileContents(f.c_str());
    if (!mc)
      out("null");
    else {
      puti(mc->nvars);
      puti(MLFCprint(stdout, mc));
      puti(MLFCfree(&mc));
    }
    if (named) putanymat(ReadMatlabFileVariable(f.c_str(), var.c_str()));
    puti(errno);
  }
  else
    bad("unknown command");
}

// ---- part 6 (spec writer's relay 33): reading volumes by name, MGH and MGZ, the tags after an MGH
// volume's data, the .xfm reader, registration files. The fixture's absolute folder is printed as
// <fx> (in the results and in the call's standard output and error), so the lines do not depend on
// where the loop runs.
// mri_read itself (MRIreadType would run FreeSurfer's licence check first: README.md, "The licence
// check"); FreeSurfer's library exports it without declaring it in a header
MRI *mri_read(const char *fname, int type, int volume_flag, int start_frame, int end_frame,
              std::vector<MRI *> *mrivector);
static std::string FXDIR;  // the fixture's absolute folder (set when the fixture is made)
static std::string maskfx(const std::string &s)
{
  if (FXDIR.empty()) return s;
  std::string t = s;
  for (size_t at; (at = t.find(FXDIR)) != std::string::npos;) t.replace(at, FXDIR.size(), "<fx>");
  return t;
}
static void putname6(const char *s) { out(s ? hexbytes(maskfx(s).data(), maskfx(s).size()) : "null"); }
static void putxf(const Transform *t)
{
  if (!t) {
    out("null");
    return;
  }
  for (int i = 0; i < 4; i++)
    for (int j = 0; j < 4; j++) putbits(&t->m[i][j], 8);
}
static void putbytes6(const unsigned char *p, size_t n)
{
  if (n > 65536) {
    char b[40];
    snprintf(b, sizeof b, "fnv%016" PRIx64, fnv(p, n));
    out(b);
  } else
    out(hexbytes((const char *)p, n));
}
// a volume as part 6 prints it (README.md, "Commands of part 6")
static void putmri6(MRI *m)
{
  if (!m) {
    out("null");
    return;
  }
  puti(m->width);
  puti(m->height);
  puti(m->depth);
  puti(m->nframes);
  puti(m->type);
  puti(m->imnr0);
  puti(m->imnr1);
  float f[] = {m->xsize, m->ysize, m->zsize, m->x_r, m->x_a, m->x_s, m->y_r, m->y_a,
               m->y_s,   m->z_r,   m->z_a,   m->z_s, m->c_r, m->c_a, m->c_s};
  for (float &x : f) putbits(&x, 4);
  puti(m->ras_good_flag);
  float g[] = {m->xstart, m->xend, m->ystart, m->yend, m->zstart, m->zend, m->fov, m->thick, m->ps,
               m->tr,     m->te,   m->ti};
  for (float &x : g) putbits(&x, 4);
  putbits(&m->flip_angle, 8);
  putbits(&m->FieldStrength, 4);
  puti(m->dof);
  puti(m->version);
  puti(m->intent);
  puti(m->ncmds);
  for (int i = 0; i < m->ncmds && i < MAX_CMDS; i++) putname6(m->cmdlines[i]);
  putname6(m->transform_fname);
  puti(m->free_transform);
  putxf(m->linear_transform);
  putxf(m->inverse_linear_transform);
  putname6(m->pedir);
  putmat(m->AutoAlign);
  putmat(m->origRas2Vox);
  puti(m->warpFieldFormat);
  puti(m->gcamorphSpacing);
  putbits(&m->gcamorphExp_k, 8);
  // the morph's geometries without their four integers (valid, width, height, depth), which a volume
  // keeps unset unless its file holds a morph geometry (memory never written)
  for (VOL_GEOM *v : {&m->gcamorph_image_vg, &m->gcamorph_atlas_vg}) {
    float *f[18] = {&v->xsize, &v->ysize, &v->zsize, &v->x_r, &v->x_a, &v->x_s, &v->y_r, &v->y_a, &v->y_s,
                    &v->z_r,   &v->z_a,   &v->z_s,   &v->c_r, &v->c_a, &v->c_s, &v->s_r, &v->s_a, &v->s_s};
    for (int k = 0; k < 18; k++) putbits(f[k], 4);
    putfield(v->fname, STRLEN);
  }
  putmat(m->gcamorphAffine);
  if (!m->gcamorphLabel)
    out("null");
  else {
    std::vector<unsigned char> b;
    for (int c = 0; c < m->width; c++)
      for (int r = 0; r < m->height; r++)
        for (int k = 0; k < m->depth; k++) {
          int v = m->gcamorphLabel[c][r][k];
          unsigned char t[4];
          memcpy(t, &v, 4);
          b.insert(b.end(), t, t + 4);
        }
    putbytes6(b.data(), b.size());
  }
  if (!m->frames)
    out("null");
  else
    for (int i = 0; i < m->nframes; i++) putframe(&m->frames[i]);
  putct(m->ct);
  putname6(m->fname);
  if (!m->i_to_r__)
    out("null");
  else
    for (int i = 0; i < 16; i++) putbits(&m->i_to_r__->mat[i], 4);
  putmat(m->r_to_i__);
  if (!m->chunk || !m->ischunked)
    out("novox");
  else
    putbytes6((const unsigned char *)m->chunk, m->bytes_total);
}
// a General_transform: its type (7: untouched), its inverse flag, and by type: linear, the
// matrix and its inverse; concatenated, the count and each part (at most 8) the same way
static void putgt(const General_transform *g, int depth)
{
  puti((int)g->type);
  puti(g->inverse_flag ? 1 : 0);
  if (g->type == LINEAR) {
    putxf(g->linear_transform);
    putxf(g->inverse_linear_transform);
  } else if (g->type == CONCATENATED_TRANSFORM) {
    puti(g->n_transforms);
    for (int i = 0; i < g->n_transforms && i < 8 && g->transforms && depth < 2; i++)
      putgt(&g->transforms[i], depth + 1);
  }
}
static void call6(const std::string &c)
{
  if (c == "mrh" || c == "mri" || c == "mrd") {
    int t = c == "mri" ? -1 : (int)geti();
    MRIIO_Strip_Pound = (int)geti();
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    errno = 0;
    MRI *m = c == "mrh" ? MRIreadHeader(s.c_str(), t) : c == "mri" ? MRIreadInfo(s.c_str()) : mri_read(s.c_str(), t, TRUE, -1, -1, NULL);
    putmri6(m);
    puti(errno);
    return;
  }
  if (c == "mgr") {
    int v = (int)geti(), fr = (int)geti();
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    errno = 0;
    putmri6(mghRead(s.c_str(), v, fr));
    puti(errno);
    return;
  }
  if (c == "xfm") {
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    General_transform g;
    memset(&g, 0, sizeof g);
    g.type = (Transform_types)7;
    errno = 0;
    puti((int)input_transform_file(s.c_str(), &g));
    putgt(&g, 0);
    puti(errno);
    return;
  }
  if (c == "rrr") {
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    char *subject = NULL;
    float ip = -7, bp = -7, in = -7;
    MATRIX *R = NULL;
    int f2i = -7;
    errno = 0;
    puti(regio_read_register(s.c_str(), &subject, &ip, &bp, &in, &R, &f2i));
    putname6(subject);
    putbits(&ip, 4);
    putbits(&bp, 4);
    putbits(&in, 4);
    putmat(R);
    puti(f2i);
    puti(errno);
    return;
  }
  bad("unknown command");
}

// ---- part 7: Bruker ParaVision studies (README.md, "Commands of part 7") ----------------------------

// exported by the library, not declared in its header
int splitParameterValue(char *sWholeLine, char *sParameter, char *sValue);

// a reconstruction record with every field set to a mark first: integers -7, doubles -7.0
static void markbt(BrukerTransform *t)
{
  t->transposition = -7;
  for (int i = 0; i < 3; i++) {
    t->fov[i] = -7.0;
    t->size[i] = -7;
    t->ft_size[i] = -7;
    t->vox_size[i] = -7.0;
    t->offset[i] = -7.0;
  }
  t->read_offset = t->phase1_offset = t->slice_offset = -7.0;
  for (double &g : t->grad_matrix) g = -7.0;
  t->type = -7;
  t->dim = -7;
}
// its fields in order: transposition, fov x3 (double bits), size x3, ft_size x3, vox_size x3, offset
// x3, read_offset, phase1_offset, slice_offset, grad_matrix x9 (double bits), type, dim
static void putbt(const BrukerTransform *t)
{
  puti(t->transposition);
  for (int i = 0; i < 3; i++) putbits(&t->fov[i], 8);
  for (int i = 0; i < 3; i++) puti(t->size[i]);
  for (int i = 0; i < 3; i++) puti(t->ft_size[i]);
  for (int i = 0; i < 3; i++) putbits(&t->vox_size[i], 8);
  for (int i = 0; i < 3; i++) putbits(&t->offset[i], 8);
  putbits(&t->read_offset, 8);
  putbits(&t->phase1_offset, 8);
  putbits(&t->slice_offset, 8);
  for (int i = 0; i < 9; i++) putbits(&t->grad_matrix[i], 8);
  puti(t->type);
  puti(t->dim);
}
// a reconstruction record given as one token: <transposition>,<dim>,<vox_size x3>,<offset x3>,
// <read_offset>,<phase1_offset>,<slice_offset>,<grad_matrix x9> (doubles as their bits); the other
// fields keep the marks of markbt
static void getbt(const std::string &tk, BrukerTransform *t)
{
  std::vector<std::string> v = splitc(tk, ',');
  if (v.size() != 20) bad("a reconstruction record needs 20 fields");
  markbt(t);
  t->transposition = ival(v[0]);
  t->dim = ival(v[1]);
  for (int i = 0; i < 3; i++) t->vox_size[i] = dbits(v[2 + i]);
  for (int i = 0; i < 3; i++) t->offset[i] = dbits(v[5 + i]);
  t->read_offset = dbits(v[8]);
  t->phase1_offset = dbits(v[9]);
  t->slice_offset = dbits(v[10]);
  for (int i = 0; i < 9; i++) t->grad_matrix[i] = dbits(v[11 + i]);
}
static void call7(const std::string &c)
{
  if (c == "bsp") {
    // the line in a buffer of its bytes and a NUL; the name and value buffers of 4,096 bytes each
    // holding the string "?" first
    std::string s = getx();
    if (P != T.size()) bad("extra arguments");
    if (s.size() > 4000) bad("a line of at most 4,000 bytes");
    std::vector<char> line(s.begin(), s.end());
    line.push_back('\0');
    std::vector<char> name(4096, '\0'), value(4096, '\0');
    name[0] = value[0] = '?';
    errno = 0;
    puti(splitParameterValue(line.data(), name.data(), value.data()));
    puts_(name.data());
    puts_(value.data());
    puts_(line.data());
    return;
  }
  if (c == "bd3" || c == "brc" || c == "bacq") {
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    std::vector<char> nm(s.begin(), s.end());
    nm.push_back('\0');
    errno = 0;
    if (c == "bd3") {
      int w = -7, h = -7, d = -7, ty = -7, nf = -7;
      puti(readBrukerD3proc(nm.data(), &w, &h, &d, &ty, &nf));
      for (int v : {w, h, d, ty, nf}) puti(v);
    } else if (c == "brc") {
      BrukerTransform t;
      markbt(&t);
      puti(readBrukerReco(nm.data(), &t));
      putbt(&t);
    } else {
      BrukerTransform t;
      markbt(&t);
      double tr = -7.0, te = -7.0, ti = -7.0, flip = -7.0;
      puti(readBrukerAcqp(nm.data(), &tr, &te, &ti, &flip, &t));
      for (double v : {tr, te, ti, flip}) putbits(&v, 8);
      putbt(&t);
    }
    puti(errno);
    return;
  }
  if (c == "bvx") {
    int w = (int)geti(), h = (int)geti(), d = (int)geti();
    BrukerTransform t;
    getbt(tok(), &t);
    if (P != T.size()) bad("extra arguments");
    MRI *m = MRIallocHeader(w, h, d, MRI_UCHAR, 1);
    errno = 0;
    puti(buildVoxToRASTransform(m, &t));
    float f[] = {m->c_r, m->c_a, m->c_s, m->x_r, m->x_a, m->x_s, m->y_r, m->y_a,
                 m->y_s, m->z_r, m->z_a, m->z_s, m->xsize, m->ysize, m->zsize};
    for (float &x : f) putbits(&x, 4);
    puti(m->ras_good_flag);
    return;
  }
  if (c == "bkr") {
    int v = (int)geti();
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    std::vector<char> nm(s.begin(), s.end());
    nm.push_back('\0');
    errno = 0;
    putmri6(brukerRead(nm.data(), v));
    puti(errno);
    return;
  }
  if (c == "brv") {
    // brv null S F (no volume) or brv <type> <width> <height> <depth> S F: a volume of that type and
    // those extents (MRIalloc: zeros), then readBrukerVolume(volume, S); the volume printed when the
    // result is 1 (on 0 the call has freed it)
    MRI *m = NULL;
    if (!take("null")) {
      int ty = (int)geti(), w = (int)geti(), h = (int)geti(), d = (int)geti();
      m = MRIalloc(w, h, d, ty);
    }
    std::string s = getx();
    std::string F = tok();
    if (P != T.size()) bad("extra arguments");
    make_case(F);
    std::vector<char> nm(s.begin(), s.end());
    nm.push_back('\0');
    errno = 0;
    int r = readBrukerVolume(m, nm.data());
    puti(r);
    if (r == 1)
      putmri6(m);
    else
      out("-");
    puti(errno);
    return;
  }
  bad("unknown command");
}

// ---- part 8: 2-D images (README.md, "Commands of part 8") ------------------------------------

// the images the probe made and the bytes their pixels have (a buffer given shorter than the
// frames: only those are printed); an image the call will free is forgotten first (its address may
// come back for a new image)
static std::vector<std::pair<IMAGE *, unsigned long long>> imgs8;
static void forget8(IMAGE *I)
{
  for (auto &e : imgs8)
    if (e.first == I) e.first = NULL;
}
// N, or <rows>,<cols>,<format>,<frames>,<bufsize>,<rows in use>,<cols in use>,<xsize bits>,<ysize
// bits>,x<bytes>: ImageAlloc(rows, cols, format, frames, bufsize), the extents in use set when not
// -7, the pixel sizes set, the bytes copied into the pixels from their start (at most their length)
static IMAGE *getimg(const std::string &t)
{
  if (t == "N") return NULL;
  std::vector<std::string> v = splitc(t, ',');
  if (v.size() != 10) bad("an image has 10 fields");
  unsigned long long bs = strtoull(v[4].c_str(), NULL, 10);
  IMAGE *I = ImageAlloc(ival(v[0]), ival(v[1]), ival(v[2]), ival(v[3]), (unsigned long)bs);
  unsigned long long len = 0;
  if (I->image) len = bs ? bs : (unsigned long long)I->sizeimage * (unsigned long long)(long long)I->num_frame;
  if (ival(v[5]) != -7) I->rows = ival(v[5]);
  if (ival(v[6]) != -7) I->cols = ival(v[6]);
  I->xsize = fbits(v[7]);
  I->ysize = fbits(v[8]);
  std::string b = xstr(v[9]);
  if (I->image && !b.empty()) memcpy(I->image, b.data(), b.size() < len ? b.size() : len);
  imgs8.push_back({I, len});
  return I;
}
// N, or the fields: frames, stored rows and columns, rows and columns in use, first row and column,
// format, numcolor, numpix, sizepix, sizeimage, imdealloc, the first pixel's offset (N: none), the
// two pixel sizes' bits; then B- (no pixels), or the pixels' bytes (sizeimage x frames, at most the
// bytes the probe gave): as a string up to 128 bytes, else fnv<FNV-1a 64 of them>
static void putimg(IMAGE *I)
{
  if (!I) {
    out("N");
    return;
  }
  for (long long v : {(long long)I->num_frame, (long long)I->orows, (long long)I->ocols, (long long)I->rows,
                      (long long)I->cols, (long long)I->frow, (long long)I->fcol, (long long)I->pixel_format,
                      (long long)I->numcolor, (long long)I->numpix, (long long)I->sizepix,
                      (long long)I->sizeimage, (long long)I->imdealloc})
    puti(v);
  if (!I->firstpix)
    out("N");
  else
    puti((long long)(I->firstpix - I->image));
  putbits(&I->xsize, 4);
  putbits(&I->ysize, 4);
  if (!I->image) {
    out("B-");
    return;
  }
  unsigned long long n = (unsigned long long)I->sizeimage * (unsigned long long)(long long)I->num_frame;
  for (auto &e : imgs8)
    if (e.first == I && e.second < n) n = e.second;
  if (n <= 128) {
    out(hexbytes((const char *)I->image, n));
    return;
  }
  uint64_t h = 0xcbf29ce484222325ULL;
  for (unsigned long long i = 0; i < n; i++) {
    h ^= I->image[i];
    h *= 1099511628211ULL;
  }
  char t[24];
  snprintf(t, sizeof t, "fnv%016" PRIx64, h);
  out(t);
}
static void call8(const std::string &c)
{
  // every command: Gerror's value before the call first, printed last
  Gerror = (int)geti();
  if (c == "ial") {
    int rows = (int)geti(), cols = (int)geti(), fmt = (int)geti(), nf = (int)geti();
    unsigned long long bs = getu();
    if (P != T.size()) bad("extra arguments");
    IMAGE *I = ImageAlloc(rows, cols, fmt, nf, (unsigned long)bs);
    unsigned long long len = 0;
    if (I->image) len = bs ? bs : (unsigned long long)I->sizeimage * (unsigned long long)(long long)I->num_frame;
    imgs8.push_back({I, len});
    putimg(I);
  } else if (c == "ifr") {
    IMAGE *I = getimg(tok());
    if (P != T.size()) bad("extra arguments");
    forget8(I);
    puti(ImageFree(&I));
    out(I ? "set" : "null");
  } else if (c == "icp") {
    IMAGE *s = getimg(tok());
    IMAGE *d = getimg(tok());
    if (P != T.size()) bad("extra arguments");
    if (d && (d->numpix < s->numpix || d->num_frame < s->num_frame)) forget8(d);
    IMAGE *r = ImageCopy(s, d);
    putimg(s);
    putimg(r);
  } else if (c == "ica") {
    IMAGE *I = getimg(tok());
    int r0 = (int)geti(), c0 = (int)geti(), rows = (int)geti(), cols = (int)geti();
    float val = fbits(tok());
    int frame = (int)geti();
    if (P != T.size()) bad("extra arguments");
    puti(ImageClearArea(I, r0, c0, rows, cols, val, frame));
    putimg(I);
  } else if (c == "ick") {
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    int rows = (int)geti(), cols = (int)geti(), nf = (int)geti();
    if (P != T.size()) bad("extra arguments");
    puti(ImageCheckSize(a, b, rows, cols, nf));
  } else if (c == "iss") {
    IMAGE *I = getimg(tok());
    int rows = (int)geti(), cols = (int)geti();
    if (P != T.size()) bad("extra arguments");
    puti(ImageSetSize(I, rows, cols));
    putimg(I);
  } else if (c == "icf") {
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    int start = (int)geti(), n = (int)geti(), dst = (int)geti();
    if (P != T.size()) bad("extra arguments");
    puti(ImageCopyFrames(a, b, start, n, dst));
    putimg(b);
  } else if (c == "irs") {
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    float s = fbits(tok());
    if (P != T.size()) bad("extra arguments");
    IMAGE *r = ImageRescale(a, b, s);
    putimg(a);
    putimg(r);
  } else if (c == "isd" || c == "isu") {
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    float s = fbits(tok());
    if (P != T.size()) bad("extra arguments");
    puti(c == "isd" ? ImageScaleDown(a, b, s) : ImageScaleUp(a, b, s));
    putimg(a);
    putimg(b);
  } else if (c == "ird") {
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    if (P != T.size()) bad("extra arguments");
    if (b && !ImageCheckSize(a, b, a->rows / 2, a->cols / 2, 0)) forget8(b);
    putimg(ImageReduce(a, b));
  } else if (c == "ic1" || c == "ir1") {
    // ic1/ir1 G I J <axis> <kernel: its floats' bits, comma-separated>
    IMAGE *a = getimg(tok());
    IMAGE *b = getimg(tok());
    int axis = (int)geti();
    std::vector<std::string> kv = splitc(tok(), ',');
    if (P != T.size()) bad("extra arguments");
    std::vector<float> k;
    for (const std::string &x : kv) k.push_back(fbits(x));
    if (c == "ic1")
      ImageConvolve1d(a, b, k.data(), (int)k.size(), axis);
    else
      ImageReduce1d(a, b, k.data(), (int)k.size(), axis);
    putimg(b);
  } else {
    bad("unknown command");
  }
  puti(Gerror);
}

// ---- part 9: text colour tables and lookups (README.md, "Commands of part 9") -----------------

// a part-9 table: null, or k<version>,<nentries>,<idbase>,<file name x-hex>,<schema x-hex>[,<index>/
// <name x-hex>/<ri>/<gi>/<bi>/<ai>/<rf>/<gf>/<bf>/<af>/<tissue type>/<count>]... (the float colours
// as their bits; the other places empty; no tissue-type table)
static COLOR_TABLE *getct9(const std::string &t)
{
  if (t == "null") return NULL;
  if (t.empty() || t[0] != 'k') bad("a part-9 colour table must start with k");
  std::vector<std::string> p = splitc(t.substr(1), ',');
  if (p.size() < 5) bad("a part-9 colour table has a version, a count, an idbase, a name and a schema");
  COLOR_TABLE *ct = (COLOR_TABLE *)calloc(1, sizeof(COLOR_TABLE));
  ct->version = ival(p[0]);
  ct->nentries = ival(p[1]);
  ct->idbase = ival(p[2]);
  ct->entries = (CTE **)calloc(ct->nentries > 0 ? (size_t)ct->nentries : 1, sizeof(CTE *));
  std::string fn = xstr(p[3]), sc = xstr(p[4]);
  if (fn.size() >= STRLEN || sc.size() >= STRLEN || fn.find('\0') != std::string::npos ||
      sc.find('\0') != std::string::npos)
    bad("a table name or schema of 1023 bytes at most, no NUL");
  memcpy(ct->fname, fn.data(), fn.size());
  memcpy(ct->TissueTypeSchema, sc.data(), sc.size());
  for (size_t k = 5; k < p.size(); k++) {
    std::vector<std::string> q = splitc(p[k], '/');
    if (q.size() != 12) bad("a part-9 entry has 12 fields");
    int i = ival(q[0]);
    if (i < 0 || i >= ct->nentries || ct->entries[i]) bad("an entry's index");
    CTE *e = (CTE *)calloc(1, sizeof(CTE));
    std::string nm = xstr(q[1]);
    if (nm.size() >= STRLEN || nm.find('\0') != std::string::npos) bad("an entry name of 1023 bytes at most, no NUL");
    memcpy(e->name, nm.data(), nm.size());
    e->ri = ival(q[2]);
    e->gi = ival(q[3]);
    e->bi = ival(q[4]);
    e->ai = ival(q[5]);
    e->rf = fbits(q[6]);
    e->gf = fbits(q[7]);
    e->bf = fbits(q[8]);
    e->af = fbits(q[9]);
    e->TissueType = ival(q[10]);
    e->count = ival(q[11]);
    ct->entries[i] = e;
  }
  return ct;
}
// a table printed (part 9): null, or its version, nentries, idbase, file name (to its NUL; the
// fixture's absolute folder as <fx>) and schema; then each entry in place order, 64 at most, as
// <index> <name> <ri> <gi> <bi> <ai>, the bits of rf gf bf af and, unless `full` is false, <tissue
// type> <count>; then the count of entries and the FNV-1a 64 hash (offset basis cbf29ce484222325) of
// all their printed forms, each followed by \n; then `tt` and its tissue-type table the same way
// (`ttfull` for its entries' last two fields; its own tissue-type table as null or set)
static void putct9(COLOR_TABLE *ct, bool full, bool ttfull, int depth = 0)
{
  if (!ct) {
    out("null");
    return;
  }
  puti(ct->version);
  puti(ct->nentries);
  puti(ct->idbase);
  std::string fn = maskfx(std::string(ct->fname, strnlen(ct->fname, STRLEN)));
  out(hexbytes(fn.data(), fn.size()));
  out(hexbytes(ct->TissueTypeSchema, strnlen(ct->TissueTypeSchema, STRLEN)));
  uint64_t h = 0xcbf29ce484222325ULL;
  long n = 0;
  for (int i = 0; i < ct->nentries; i++) {
    CTE *e = ct->entries[i];
    if (!e) continue;
    std::string save = R;
    R.clear();
    puti(i);
    out(hexbytes(e->name, strnlen(e->name, STRLEN)));
    puti(e->ri);
    puti(e->gi);
    puti(e->bi);
    puti(e->ai);
    putbits(&e->rf, 4);
    putbits(&e->gf, 4);
    putbits(&e->bf, 4);
    putbits(&e->af, 4);
    if (full) {
      puti(e->TissueType);
      puti(e->count);
    }
    std::string one = R;
    R = save;
    if (n < 64) R += one;
    one.back() = '\n';
    h = fnv((const unsigned char *)one.data(), one.size(), h);
    n++;
  }
  puti(n);
  char b[17];
  snprintf(b, sizeof b, "%016" PRIx64, h);
  out(b);
  if (depth == 0) {
    out("tt");
    putct9(ct->ctabTissueType, ttfull, false, 1);
  } else
    out(ct->ctabTissueType ? "set" : "null");
}
// a text table's file: x<hex> written to `made` (in fx), or @<name> a name of the fixture as it is
static std::string ctfile9(const char *made)
{
  const std::string &src = tok();
  if (!src.empty() && src[0] == '@') return src.substr(1);
  P--;
  spit(made, getx());
  return made;
}
// the default table's environment: <C> the text of FreeSurferColorLUT.txt in the fixture's folder h
// (FREESURFER_HOME set to it; `-`: h without that file; null: FREESURFER_HOME not set), <sd>
// SUBJECTS_DIR set to the fixture's folder (1) or not (0), <bvec> FS_DESIRED_BVEC_SPACE (a string,
// null: not set). h holds nothing else: no licence file.
static void defaultenv9()
{
  remove("h/FreeSurferColorLUT.txt");
  const std::string &a = tok();
  if (a == "null")
    unsetenv("FREESURFER_HOME");
  else {
    mkdir("h", 0755);
    if (a != "-") {
      P--;
      spit("h/FreeSurferColorLUT.txt", getx());
    }
    setenv("FREESURFER_HOME", (FXDIR + "/h").c_str(), 1);
  }
  if (ival(tok()))
    setenv("SUBJECTS_DIR", FXDIR.c_str(), 1);
  else
    unsetenv("SUBJECTS_DIR");
  std::string bv;
  if (getxn(&bv))
    setenv("FS_DESIRED_BVEC_SPACE", bv.c_str(), 1);
  else
    unsetenv("FS_DESIRED_BVEC_SPACE");
}
// a seed: n (setRandomSeed not called), or the seed setRandomSeed is called with
static void seed9()
{
  const std::string &s = tok();
  if (s != "n") setRandomSeed((long)strtoll(s.c_str(), NULL, 10));
}
static void call9(const std::string &c)
{
  // every command: Gerror's value before the call first, printed last
  Gerror = (int)geti();
  if (c == "cra" || c == "crt") {
    std::string name = ctfile9("t.ctab");
    std::string k = c == "cra" ? tok() : "";
    ctabDuplicates = -7;
    errno = 0;
    COLOR_TABLE *ct = c == "crt" ? CTABreadASCIIttHeader(name.c_str())
                      : k == "a" ? CTABreadASCII(name.c_str())
                                 : CTABreadASCII2(name.c_str(), ival(k));
    int e = errno;
    putct9(ct, true, true);
    if (c == "cra") puti(ctabDuplicates);
    puti(e);
  } else if (c == "ctd" || c == "cts") {
    COLOR_TABLE *t = NULL;
    std::string schema;
    if (c == "cts") {
      seed9();
      t = getct9(tok());
      schema = getx();
    }
    defaultenv9();
    errno = 0;
    COLOR_TABLE *ct = c == "ctd" ? CTABreadDefault() : TissueTypeSchema(t, schema.c_str());
    // a schema's tissue-type table is CTABalloc's (its entries' last two fields never written)
    putct9(ct, true, c == "ctd");
    if (c == "cts") out(ct && ct == t ? "same" : "other");
  } else if (c == "cal") {
    seed9();
    int n = (int)geti();
    errno = 0;
    COLOR_TABLE *ct = CTABalloc(n);
    int e = errno;
    // CTABalloc's entries: their last two fields never written
    putct9(ct, false, false);
    puti(e);
  } else if (c == "cun" || c == "crn") {
    seed9();
    COLOR_TABLE *t = getct9(tok());
    int nmax = c == "cun" ? (int)geti() : 0;
    puti(c == "cun" ? CTABunique(t, nmax) : CTABrandom(t));
    putct9(t, true, true);
  } else if (c == "ccr") {
    COLOR_TABLE *t = getct9(tok());
    int stop = (int)geti();
    puti(CTABcountRepeats(t, stop));
  } else if (c == "cq") {
    COLOR_TABLE *t = getct9(tok());
    while (more()) {
      std::string op, v;
      split_op(tok(), &op, &v);
      std::vector<std::string> a = splitc(v, ':');
      out(op);
      int x = -7, y = -7, z = -7;
      if (op == "nv") {
        puti(CTABgetNumberOfValidEntries(t, &x));
        puti(x);
      } else if (op == "nt") {
        puti(CTABgetNumberOfTotalEntries(t, &x));
        puti(x);
      } else if (op == "iv") {
        puti(CTABisEntryValid(t, ival(a[0]), &x));
        puti(x);
      } else if (op == "he") {
        puti(CTABhasEntry(t, ival(a[0])) ? 1 : 0);
      } else if (op == "rgb") {
        puti(CTABrgbAtIndexi(t, ival(a[0]), &x, &y, &z));
        puti(x);
        puti(y);
        puti(z);
      } else if (op == "cn") {
        if (a.size() != 2) bad("cn:<index>:<length>");
        size_t len = (size_t)strtoul(a[1].c_str(), NULL, 10);
        if (len > 4096) bad("cn: a length of 4096 at most");
        std::vector<char> buf(len + 1, '~');
        puti(CTABcopyName(t, ival(a[0]), buf.data(), len));
        out(hexbytes(buf.data(), len));
      } else if (op == "ra") {
        if (a.size() != 3) bad("ra:<r>:<g>:<b>");
        puti(CTABrgb2Annotation(ival(a[0]), ival(a[1]), ival(a[2])));
      } else if (op == "ni") {
        puti(CTABentryNameToIndex(xstr(v).c_str(), t));
      } else if (op == "na") {
        puti(CTABentryNameToAnnotation(xstr(v).c_str(), t));
      } else if (op == "ai") {
        puti(CTABannotationAtIndex(t, ival(a[0]), &x));
        puti(x);
      } else if (op == "fa") {
        puti(CTABfindAnnotation(t, ival(a[0]), &x));
        puti(x);
      } else if (op == "fi") {
        puti(CTABfindIndexFromAnnotation(t, ival(a[0]), &x));
        puti(x);
      } else if (op == "fr") {
        if (a.size() != 3) bad("fr:<r>:<g>:<b>");
        puti(CTABfindRGBi(t, ival(a[0]), ival(a[1]), ival(a[2]), &x));
        puti(x);
      } else if (op == "fn") {
        puti(CTABfindName(t, xstr(v).c_str(), &x));
        puti(x);
      } else if (op == "fd") {
        fflush(stdout);
        puti(CTABfindDuplicateNames(t));
        fflush(stdout);
      } else
        bad("unknown cq operation");
      puti(Gerror);
    }
  } else if (c == "cpw") {
    COLOR_TABLE *t = getct9(tok());
    const std::string &w = tok();
    std::string name = w == "-" ? "o.ctab" : w[0] == '@' ? w.substr(1) : xstr(w);
    if (w == "-") remove("o.ctab");
    errno = 0;
    fflush(stdout);
    int r = CTABwriteFileASCII(t, name.c_str());
    fflush(stdout);
    int e = errno;
    puti(r);
    puti(e);
    if (w == "-") {
      putwritten("o.ctab");
      remove("o.ctab");
    }
  } else if (c == "cps") {
    COLOR_TABLE *t = getct9(tok());
    fflush(stdout);
    puti(CTABprintASCII(t, stdout));
    fflush(stdout);
  } else if (c == "cme") {
    COLOR_TABLE *t = getct9(tok());
    COLOR_TABLE *m = getct9(tok());
    puti(CTABmerge(t, m));
    putct9(t, true, true);
  } else
    bad("unknown command");
  puti(Gerror);
}

// ---- part 10: registration files' rest, labels, control points, annotation tables, point sets ----
// (README.md, "Commands of part 10")

// SUBJECTS_DIR for this call: null (not set), x<hex> (as given, relative to fx), or fx<hex> (the
// fixture's absolute folder, a slash, then the given text)
static void sdenv10()
{
  const std::string &t = tok();
  if (t == "null")
    unsetenv("SUBJECTS_DIR");
  else if (t.compare(0, 2, "fx") == 0)
    setenv("SUBJECTS_DIR", (FXDIR + "/" + unhex(t.c_str() + 2)).c_str(), 1);
  else
    setenv("SUBJECTS_DIR", xstr(t).c_str(), 1);
}
// a name: null (none), or x<hex>
static const char *name10(std::string *keep)
{
  if (take("null")) return NULL;
  *keep = getx();
  return keep->c_str();
}
// a 4 x 4 (or other) float matrix: as part 2's (m<rows>/<cols>/<bits>...), or null
// a label: null, or L<max_points>,<n_points>,<coords>,<name x>,<subject x>,<space x>,<avg_stat bits>,
// <vertex-index table: - or i<a>:<b>:... (max_points integers)>, then exactly max_points places, each
// <vno>/<x bits>/<y bits>/<z bits>/<xv>/<yv>/<zv>/<deleted>/<stat bits>. No transforms, no handles.
static int VLI_N = 0;  // the entries of a vertex-index table printed (its label's given count)
static LABEL *getlab10(const std::string &t)
{
  if (t == "null") return NULL;
  if (t.empty() || t[0] != 'L') bad("a label must start with L");
  std::vector<std::string> p = splitc(t.substr(1), ',');
  if (p.size() < 8) bad("a label has 8 fields before its places");
  int maxp = ival(p[0]);
  if (maxp < 0 || maxp > 100000 || (long)p.size() != 8 + (long)maxp) bad("a label's places");
  LABEL *l = (LABEL *)calloc(1, sizeof(LABEL));
  l->max_points = maxp;
  l->n_points = ival(p[1]);
  l->coords = ival(p[2]);
  std::string nm = xstr(p[3]), sj = xstr(p[4]), sp = xstr(p[5]);
  if (nm.size() >= STRLEN || sj.size() >= STRLEN || sp.size() >= 100) bad("a label's name, subject or space");
  memcpy(l->name, nm.data(), nm.size());
  memcpy(l->subject_name, sj.data(), sj.size());
  memcpy(l->space, sp.data(), sp.size());
  l->avg_stat = dbits(p[6]);
  if (p[7] != "-") {
    if (p[7][0] != 'i') bad("a vertex-index table is - or i...");
    std::vector<std::string> v = splitc(p[7].substr(1), ':');
    if ((long)v.size() != maxp) bad("a vertex-index table has max_points entries");
    l->vertex_label_ind = (int *)calloc(maxp > 0 ? (size_t)maxp : 1, sizeof(int));
    for (int i = 0; i < maxp; i++) l->vertex_label_ind[i] = ival(v[(size_t)i]);
    VLI_N = maxp;
  }
  l->lv = (LV *)calloc(maxp > 0 ? (size_t)maxp : 1, sizeof(LV));
  for (int i = 0; i < maxp; i++) {
    std::vector<std::string> q = splitc(p[8 + (size_t)i], '/');
    if (q.size() != 9) bad("a label place has 9 fields");
    LV *v = &l->lv[i];
    v->vno = ival(q[0]);
    v->x = fbits(q[1]);
    v->y = fbits(q[2]);
    v->z = fbits(q[3]);
    v->xv = ival(q[4]);
    v->yv = ival(q[5]);
    v->zv = ival(q[6]);
    v->deleted = (unsigned char)ival(q[7]);
    v->stat = fbits(q[8]);
  }
  return l;
}
// a label printed: null, or max_points, n_points, coords, name and subject (to their NUL, the
// fixture's folder as <fx>), space (to its NUL within its 100 bytes), avg_stat's bits, then its
// max_points places (each vno x y z xv yv zv deleted stat, the floats as bits) as one token when
// their text is 2,000 characters at most, else fnv<FNV-1a 64 of that text>; then the vertex-index
// table (- or its VLI_N entries), the forward and inverse transforms (null or 16 doubles' bits)
static void putlab10(LABEL *l)
{
  if (!l) {
    out("null");
    return;
  }
  puti(l->max_points);
  puti(l->n_points);
  puti(l->coords);
  putname6(std::string(l->name, strnlen(l->name, STRLEN)).c_str());
  putname6(std::string(l->subject_name, strnlen(l->subject_name, STRLEN)).c_str());
  out(hexbytes(l->space, strnlen(l->space, sizeof l->space)));
  putd(l->avg_stat);
  std::string pl;
  char b[160];
  for (int i = 0; i < l->max_points; i++) {
    LV *v = &l->lv[i];
    uint32_t x, y, z, s;
    memcpy(&x, &v->x, 4);
    memcpy(&y, &v->y, 4);
    memcpy(&z, &v->z, 4);
    memcpy(&s, &v->stat, 4);
    snprintf(b, sizeof b, "%s%d/%08x/%08x/%08x/%d/%d/%d/%d/%08x", i ? ";" : "", v->vno, x, y, z, v->xv, v->yv, v->zv,
             (int)v->deleted, s);
    pl += b;
  }
  if (pl.size() > 2000) {
    snprintf(b, sizeof b, "fnv%016" PRIx64, fnv((const unsigned char *)pl.data(), pl.size()));
    out(b);
  } else
    out(pl.empty() ? "-" : pl);
  if (!l->vertex_label_ind)
    out("-");
  else {
    std::string vi;
    for (int i = 0; i < VLI_N; i++) vi += (i ? ":" : "") + std::to_string(l->vertex_label_ind[i]);
    out(vi.empty() ? "i" : vi);
  }
  putxf(l->linear_transform);
  putxf(l->inverse_linear_transform);
}
// every entry under w, in name order: a folder as <path>/, a file as <path> and its bytes (65,536 at
// most, else fnv...), a link as <path>@ and its target
static void putdir10(const std::string &dir)
{
  DIR *d = opendir(dir.c_str());
  if (!d) {
    out("nodir");
    return;
  }
  std::vector<std::string> names;
  for (struct dirent *e; (e = readdir(d));)
    if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0) names.push_back(e->d_name);
  closedir(d);
  std::sort(names.begin(), names.end());
  for (const std::string &n : names) {
    std::string p = dir + "/" + n;
    struct stat st;
    if (lstat(p.c_str(), &st) != 0) continue;
    if (S_ISLNK(st.st_mode)) {
      char t[4096];
      ssize_t k = readlink(p.c_str(), t, sizeof t);
      out(hexbytes(p.data(), p.size()) + "@");
      out(hexbytes(t, k > 0 ? (size_t)k : 0));
    } else if (S_ISDIR(st.st_mode)) {
      out(hexbytes(p.data(), p.size()) + "/");
      putdir10(p);
    } else {
      out(hexbytes(p.data(), p.size()));
      std::string s = (st.st_mode & 0400) ? slurp(p.c_str()) : std::string("unreadable");
      putbytes6((const unsigned char *)s.data(), s.size());
    }
  }
  out(".");
}
// the effective user's name in a written control-point file shown as U
static std::string maskuser10(std::string s)
{
  struct passwd *pw = getpwuid(geteuid());
  if (pw && pw->pw_name && *pw->pw_name) {
    std::string u = std::string("written by ") + pw->pw_name + " on ";
    for (size_t at; (at = s.find(u)) != std::string::npos;) s.replace(at, u.size(), "written by U on ");
  }
  return s;
}
// points: - (none) or p<x bits>/<y bits>/<z bits>[;...] (doubles)
static std::vector<MPoint> getpts10(const std::string &t)
{
  std::vector<MPoint> v;
  if (t == "-") return v;
  if (t.empty() || t[0] != 'p') bad("points are - or p...");
  for (const std::string &e : splitc(t.substr(1), ';')) {
    std::vector<std::string> q = splitc(e, '/');
    if (q.size() != 3) bad("a point has three doubles");
    MPoint m;
    m.x = dbits(q[0]);
    m.y = dbits(q[1]);
    m.z = dbits(q[2]);
    v.push_back(m);
  }
  return v;
}
// the annotation tables' home: null (FREESURFER_HOME not set, no table file in fx), - (FREESURFER_HOME
// the fixture's folder h, without the file), hx<hex> (h holding Simple_surface_labels2009.txt with
// that text), cx<hex> (FREESURFER_HOME not set, that file in fx itself, the working folder)
static void athome10()
{
  remove("h/Simple_surface_labels2009.txt");
  remove("Simple_surface_labels2009.txt");
  const std::string &a = tok();
  if (a == "null")
    unsetenv("FREESURFER_HOME");
  else if (a == "-" || a[0] == 'h') {
    mkdir("h", 0755);
    if (a != "-") spit("h/Simple_surface_labels2009.txt", unhex(a.c_str() + 2));
    setenv("FREESURFER_HOME", (FXDIR + "/h").c_str(), 1);
  } else if (a[0] == 'c') {
    unsetenv("FREESURFER_HOME");
    spit("Simple_surface_labels2009.txt", unhex(a.c_str() + 2));
  } else
    bad("an annotation home is null, -, hx... or cx...");
}
static void putpt10(const fsPointSet::Point &p)
{
  putd(p.x);
  putd(p.y);
  putd(p.z);
  putd(p.value);
  puti(p.index);
  puti(p.count);
  out(hexbytes(p.labelname.data(), p.labelname.size()));
}
// every part-10 command prints Gerror last and takes no extra arguments
static void end10()
{
  puti(Gerror);
  if (P != T.size()) bad("extra arguments");
}
// one function per command, each dispatched by a block of its own in call() (so that licence_reach.py
// tells each command apart)
static void p10_rpr()
{
  std::string sk;
  const char *subject = name10(&sk);
  float ip = fbits(tok()), bp = fbits(tok()), in = fbits(tok());
  MATRIX *R = getmat(tok());
  int f2i = (int)geti();
  fflush(stdout);
  int r = regio_print_register(stdout, subject, ip, bp, in, R, f2i);
  fflush(stdout);
  puti(r);
}

static void p10_rwr()
{
  std::string nk, sk;
  const char *name = name10(&nk);
  const char *subject = name10(&sk);
  float ip = fbits(tok()), bp = fbits(tok()), in = fbits(tok());
  MATRIX *R = getmat(tok());
  int f2i = (int)geti();
  make_case(tok());
  errno = 0;
  fflush(stdout);
  int r = regio_write_register(name, subject, ip, bp, in, R, f2i);
  fflush(stdout);
  puti(r);
  puti(errno);
  putdir10("w");
}

static void p10_rrx()
{
  std::string nk;
  const char *name = name10(&nk);
  int want = (int)geti();
  make_case(tok());
  MATRIX *R = NULL;
  char *info = NULL;
  errno = 0;
  fflush(stdout);
  int r = regio_read_mincxfm(name, &R, want ? &info : NULL);
  fflush(stdout);
  puti(r);
  puti(errno);
  putmat(R);
  putname6(info);
}

static void p10_rwx()
{
  std::string nk, ik;
  const char *name = name10(&nk);
  MATRIX *R = getmat(tok());
  const char *info = name10(&ik);
  make_case(tok());
  // the creation time replaced (currentDateTime: specs/freesurfer-io.md §75)
  setenv("FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING", "D", 1);
  errno = 0;
  fflush(stdout);
  int r = regio_write_mincxfm(name, R, info);
  fflush(stdout);
  puti(r);
  puti(errno);
  putdir10("w");
}

static void p10_rrm()
{
  std::string nk;
  const char *name = name10(&nk);
  make_case(tok());
  errno = 0;
  fflush(stdout);
  MATRIX *R = regio_read_registermat(name);
  fflush(stdout);
  putmat(R);
  puti(errno);
}

static void p10_lrd()
{
  std::string sk, nk;
  const char *subject = name10(&sk);
  const char *name = name10(&nk);
  sdenv10();
  make_case(tok());
  errno = 0;
  fflush(stdout);
  LABEL *l = LabelRead(subject, name);
  fflush(stdout);
  int e = errno;
  putlab10(l);
  puti(e);
}

static void p10_lwr()
{
  LABEL *l = getlab10(tok());
  std::string nk;
  const char *name = name10(&nk);
  sdenv10();
  make_case(tok());
  errno = 0;
  fflush(stdout);
  int r = LabelWrite(l, name);
  fflush(stdout);
  puti(r);
  puti(errno);
  putdir10("w");
}

static void p10_lal()
{
  int n = (int)geti();
  std::string sk, nk;
  const char *subject = name10(&sk);
  const char *name = name10(&nk);
  sdenv10();
  errno = 0;
  fflush(stdout);
  LABEL *l = LabelAlloc(n, subject, name);
  fflush(stdout);
  int e = errno;
  VLI_N = 0;
  putlab10(l);
  puti(e);
}

static void p10_lre()
{
  LABEL *l = getlab10(tok());
  int n = (int)geti();
  errno = 0;
  fflush(stdout);
  LABEL *m = LabelRealloc(l, n);
  fflush(stdout);
  out(!m ? "none" : m == l ? "same" : "other");
  putlab10(m);
}

static void p10_lcp()
{
  LABEL *s = getlab10(tok());
  int vs = VLI_N;
  VLI_N = 0;
  LABEL *d = getlab10(tok());
  sdenv10();
  // the copy's table is the source's (of its max_points entries) when it has one, else the given one's
  if (s && s->vertex_label_ind) VLI_N = vs;
  errno = 0;
  fflush(stdout);
  LABEL *m = LabelCopy(s, d);
  fflush(stdout);
  out(!m ? "none" : m == d ? "same" : "other");
  putlab10(m);
}

static void p10_ldu()
{
  LABEL *l = getlab10(tok());
  fflush(stdout);
  puti(LabelRemoveDuplicates(l));
  fflush(stdout);
  putlab10(l);
}

static void p10_lhv()
{
  LABEL *l = getlab10(tok());
  while (more()) puti(LabelHasVertex((int)geti(), l));
}

static void p10_crd()
{
  std::string nk;
  const char *name = name10(&nk);
  make_case(tok());
  int count = -7, real = -7;
  errno = 0;
  fflush(stdout);
  MPoint *m = MRIreadControlPoints(name, &count, &real);
  fflush(stdout);
  int e = errno;
  if (!m)
    out("null");
  else {
    out("pts");
    for (int i = 0; i < count && i < 4096; i++) {
      putd(m[i].x);
      putd(m[i].y);
      putd(m[i].z);
    }
  }
  puti(count);
  puti(real);
  puti(e);
}

static void p10_cwr()
{
  std::vector<MPoint> v = getpts10(tok());
  int count = (int)geti();
  if (count > (int)v.size()) bad("cwr: a count of at most the points given");
  int real = (int)geti();
  std::string nk;
  const char *name = name10(&nk);
  make_case(tok());
  setenv("FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING", "D", 1);
  errno = 0;
  fflush(stdout);
  int r = MRIwriteControlPoints(v.empty() ? NULL : v.data(), count, real, name);
  fflush(stdout);
  puti(r);
  puti(errno);
  struct stat st;
  if (name && stat(name, &st) == 0 && S_ISREG(st.st_mode)) {
    std::string s = maskuser10(slurp(name));
    out(hexbytes(s.data(), s.size()));
  } else
    out("nofile");
}

static void p10_cfp()
{
  int w = (int)geti(), h = (int)geti(), d = (int)geti(), type = (int)geti(), seed = (int)geti();
  if (w < 1 || h < 1 || d < 1 || w * h * d > 4096) bad("cfp: a volume of 1 to 4096 voxels");
  MRI *m = MRIallocSequence(w, h, d, type, 1);
  unsigned char *bt = (unsigned char *)m->chunk;
  for (size_t i = 0; i < m->bytes_total; i++) bt[i] = (unsigned char)((seed + 101u * i) & 0xffu);
  m->xsize = fbits(tok());
  m->ysize = fbits(tok());
  m->zsize = fbits(tok());
  for (float *x : {&m->x_r, &m->x_a, &m->x_s, &m->y_r, &m->y_a, &m->y_s, &m->z_r, &m->z_a, &m->z_s, &m->c_r,
                   &m->c_a, &m->c_s})
    *x = fbits(tok());
  m->ras_good_flag = 1;
  MRIreInitCache(m);
  int fill = (int)geti(), np = (int)geti(), real = (int)geti();
  std::vector<MPoint> v = getpts10(tok());
  if (np > (int)v.size()) bad("cfp: a count of at most the points given");
  fflush(stdout);
  int r = MRIfillPoints(m, fill, np, real, v.empty() ? NULL : v.data());
  fflush(stdout);
  puti(r);
  out(hexbytes((const char *)m->chunk, m->bytes_total));
}

static void p10_atr()
{
  athome10();
  std::string tf;
  if (getxn(&tf)) annotation_table_file = strdup(tf.c_str());
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    int x = -7;
    fflush(stdout);
    if (op == "rd")
      puti(read_annotation_table());
    else if (op == "rn")
      puti(read_named_annotation_table(xstr(v).c_str()));
    else if (op == "ai")
      puti(annotation_to_index(ival(v)));
    else if (op == "ia")
      puti(index_to_annotation(ival(v)));
    else if (op == "in")
      puts_(index_to_name(ival(v)));
    else if (op == "an") {
      puts_(annotation_to_name(ival(v), &x));
      puti(x);
    } else if (op == "pt")
      puti(print_annotation_table(stdout));
    else if (op == "pc")
      puti(print_annotation_colortable(stdout));
    else if (op == "sc")
      puti(set_atable_from_ctable(getct9(v)));
    else
      bad("unknown atr operation");
    fflush(stdout);
    puti(Gerror);
  }
}

static void p10_pss()
{
  fsPointSet ps;
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    std::vector<std::string> a = splitc(v, ':');
    out(op);
    fflush(stdout);
    if (op == "ad") {
      if (a.size() != 4) bad("ad:<x>:<y>:<z>:<value>");
      puti(ps.add(dbits(a[0]), dbits(a[1]), dbits(a[2]), dbits(a[3])));
    } else if (op == "ap" || op == "sp") {
      size_t o = op == "sp" ? 1 : 0;
      if (a.size() != 7 + o) bad("ap:<x>:<y>:<z>:<value>:<index>:<count>:<name x>, sp:<i>:...");
      fsPointSet::Point p(dbits(a[o]), dbits(a[o + 1]), dbits(a[o + 2]), dbits(a[o + 3]));
      p.index = ival(a[o + 4]);
      p.count = ival(a[o + 5]);
      p.labelname = xstr(a[o + 6]);
      puti(op == "ap" ? ps.add(p) : ps.set(ival(a[0]), p));
    } else if (op == "st") {
      if (a.size() != 5) bad("st:<i>:<x>:<y>:<z>:<value>");
      puti(ps.set(ival(a[0]), dbits(a[1]), dbits(a[2]), dbits(a[3]), dbits(a[4])));
    } else if (op == "gt")
      putpt10(ps.get(ival(v)));
    else if (op == "np")
      puti(ps.npoints());
    else if (op == "cl")
      ps.clear();
    else if (op == "rm")
      ps.remove(ival(v));
    else if (op == "zc")
      ps.IncludeZeroCount = ival(v);
    else if (op == "zi")
      ps.IncludeZeroIndex = ival(v);
    else if (op == "vs")
      ps.vox2ras = xstr(v);
    else if (op == "pr")
      puti(ps.print(stdout));
    else if (op == "pc")
      puti(ps.printCoords(stdout));
    else if (op == "sv" || op == "sc" || op == "wc" || op == "wt") {
      // the file: w/o.txt (made afresh), or the name given after the colon (x<hex>); wt also takes
      // the transform's name (x<hex>)
      std::string f = a.size() >= 1 && !a[0].empty() ? xstr(a[0]) : std::string("w/o.txt");
      mkdir("w", 0700);
      remove("w/o.txt");
      if (op == "sv")
        puti(ps.save(f) ? 1 : 0);
      else if (op == "sc")
        puti(ps.save_as_ctrlpoint(f) ? 1 : 0);
      else if (op == "wc")
        puti(ps.writeCoords(f));
      else {
        if (a.size() != 2) bad("wt:<file x or empty>:<lta x>");
        puti(ps.writeCentroidTable(f, xstr(a[1])) ? 1 : 0);
      }
      fflush(stdout);
      putwritten(f.c_str());
    } else
      bad("unknown pss operation");
    fflush(stdout);
  }
}

// ---- part 11: volumes written by name and by type, point sets read (README.md, "Commands of part 11")

// a volume given: V<w>/<h>/<d>/<frames>/<type>/<seed>/<suffix>/<b-values>: MRIallocSequence's volume
// (4,096 voxels at most, frames included), its bytes (seed + 101 i) mod 256; its file-name suffix `-`
// (none: the length 0) or x<hex> (the text, the length 256, as the multi-echo reader sets them); its
// b-values `-` (none) or <space>:<n>: n b-values ((seed + i) mod 4) * 500 and n gradient rows
// (((seed + 3 i + j) mod 9) - 4) / 8, the gradient space <space>
static MRI *getvol11(const std::string &t)
{
  if (t.empty() || t[0] != 'V') bad("a volume must start with V");
  std::vector<std::string> p = splitc(t.substr(1), '/');
  if (p.size() != 8) bad("a volume has 8 fields");
  int w = ival(p[0]), h = ival(p[1]), d = ival(p[2]), nf = ival(p[3]), type = ival(p[4]), seed = ival(p[5]);
  if (w < 1 || h < 1 || d < 1 || nf < 1 || (long)w * h * d * nf > 4096) bad("a volume of 1 to 4096 voxels");
  MRI *m = MRIallocSequence(w, h, d, type, nf);
  if (!m) bad("MRIallocSequence");
  unsigned char *bt = (unsigned char *)m->chunk;
  for (size_t i = 0; i < m->bytes_total; i++) bt[i] = (unsigned char)((seed + 101u * i) & 0xffu);
  memset(m->fnamePostFixes, 0, sizeof m->fnamePostFixes);
  if (p[6] == "-")
    m->len_fnamePostFixes = 0;
  else {
    std::string s = xstr(p[6]);
    if (s.size() >= sizeof m->fnamePostFixes) bad("a suffix of at most 1,023 bytes");
    memcpy(m->fnamePostFixes, s.data(), s.size());
    m->len_fnamePostFixes = 256;
  }
  if (p[7] != "-") {
    std::vector<std::string> b = splitc(p[7], ':');
    if (b.size() != 2) bad("b-values: <space>:<n>");
    int sp = ival(b[0]), n = ival(b[1]);
    if (n < 1 || n > 64) bad("1 to 64 b-values");
    m->bvec_space = sp;
    m->bvals = MatrixAlloc(n, 1, MATRIX_REAL);
    m->bvecs = MatrixAlloc(n, 3, MATRIX_REAL);
    for (int i = 0; i < n; i++) {
      m->bvals->rptr[i + 1][1] = (float)(((seed + i) % 4) * 500);
      for (int j = 0; j < 3; j++) m->bvecs->rptr[i + 1][j + 1] = (float)(((seed + 3 * i + j) % 9) - 4) / 8.0f;
    }
  }
  return m;
}
// the folder listed as part 10's putdir10, a gzip file (its first two bytes 1f 8b) as `gz` and the
// bytes zlib's gzread gives (the compressed bytes themselves are not compared)
static void putdir11(const std::string &dir)
{
  DIR *d = opendir(dir.c_str());
  if (!d) {
    out("nodir");
    return;
  }
  std::vector<std::string> names;
  for (struct dirent *e; (e = readdir(d));)
    if (strcmp(e->d_name, ".") != 0 && strcmp(e->d_name, "..") != 0) names.push_back(e->d_name);
  closedir(d);
  std::sort(names.begin(), names.end());
  for (const std::string &n : names) {
    std::string p = dir + "/" + n;
    struct stat st;
    if (lstat(p.c_str(), &st) != 0) continue;
    if (S_ISLNK(st.st_mode)) {
      char t[4096];
      ssize_t k = readlink(p.c_str(), t, sizeof t);
      out(hexbytes(p.data(), p.size()) + "@");
      out(hexbytes(t, k > 0 ? (size_t)k : 0));
    } else if (S_ISDIR(st.st_mode)) {
      out(hexbytes(p.data(), p.size()) + "/");
      putdir11(p);
    } else {
      out(hexbytes(p.data(), p.size()));
      if (!(st.st_mode & 0400)) {
        out("unreadable");
        continue;
      }
      std::string s = slurp(p.c_str());
      if (s.size() >= 2 && (unsigned char)s[0] == 0x1f && (unsigned char)s[1] == 0x8b) {
        bool found;
        s = gzslurp(p.c_str(), &found);
        out("gz");
      }
      putbytes6((const unsigned char *)s.data(), s.size());
    }
  }
  out(".");
}
// mwr k i N F V...: the case F, then MRIwrite(V1, N, k ? &<the volumes given> : NULL, i), FreeSurfer's
// licence check passed by its own variable SURFER_SIDEDOOR (set for the call; no file is read)
static void p11_mwr()
{
  int k = (int)geti(), intent = (int)geti();
  std::string name = getx();
  make_case(tok());
  std::vector<MRI *> v;
  while (more()) v.push_back(getvol11(tok()));
  if (v.empty()) bad("mwr: at least one volume");
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  fflush(stdout);
  int r = MRIwrite(v[0], name.c_str(), k ? &v : NULL, intent);
  int e = errno;
  fflush(stdout);
  puti(r);
  puti(e);
  putdir11("w");
}
// mwt t i N F V: the case F, then MRIwriteType(V, N, t, i)
static void p11_mwt()
{
  int type = (int)geti(), intent = (int)geti();
  std::string name = getx();
  make_case(tok());
  MRI *m = getvol11(tok());
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  fflush(stdout);
  int r = MRIwriteType(m, name.c_str(), type, intent);
  int e = errno;
  fflush(stdout);
  puti(r);
  puti(e);
  putdir11("w");
}
// lps N F: the case F, then loadfsPointSet(N): the space text, the count, each point (part 10's
// form), the two flags, errno
static void p11_lps()
{
  std::string name = getx();
  make_case(tok());
  errno = 0;
  fflush(stdout);
  fsPointSet ps = loadfsPointSet(name);
  int e = errno;
  fflush(stdout);
  out(hexbytes(ps.vox2ras.data(), ps.vox2ras.size()));
  puti(ps.npoints());
  for (int i = 0; i < ps.npoints(); i++) putpt10(ps.get(i));
  puti(ps.IncludeZeroCount);
  puti(ps.IncludeZeroIndex);
  puti(e);
}

// ---- part 12: a label's coordinates converted, one frame of a volume written (README.md, "Commands of
// part 12")

// lcv f L D sd w h d t xs ys zs xr xa xs yr ya ys zr za zs cr ca cs S: SUBJECTS_DIR as part 10's; a volume
// of w x h x d voxels (4,096 at most) of type t and one frame, its voxel sizes, direction cosines and
// centre given (float bits), ras_good_flag 1, its cache made again (MRIreInitCache); the label given L,
// whose surface is S (null: none; a geometry g...: a surface of no vertices with that volume geometry);
// then f: s LabelToScannerRAS(L, volume, D), t LabelToSurfaceRAS, v LabelToVoxel, x
// LabelVoxelToSurfaceRAS, D being new (none), same (L itself) or a label given
static void p12_lcv()
{
  std::string f = tok();
  LABEL *L = getlab10(tok());
  if (!L) bad("lcv: a label");
  int vs = VLI_N;
  VLI_N = 0;
  std::string dt = tok();
  LABEL *D = dt == "new" ? NULL : dt == "same" ? L : getlab10(dt);
  int vd = VLI_N;
  sdenv10();
  int w = (int)geti(), h = (int)geti(), d = (int)geti(), type = (int)geti();
  if (w < 1 || h < 1 || d < 1 || (long)w * h * d > 4096) bad("lcv: a volume of 1 to 4096 voxels");
  MRI *m = MRIallocSequence(w, h, d, type, 1);
  if (!m) bad("MRIallocSequence");
  m->xsize = fbits(tok());
  m->ysize = fbits(tok());
  m->zsize = fbits(tok());
  for (float *x : {&m->x_r, &m->x_a, &m->x_s, &m->y_r, &m->y_a, &m->y_s, &m->z_r, &m->z_a, &m->z_s, &m->c_r,
                   &m->c_a, &m->c_s})
    *x = fbits(tok());
  m->ras_good_flag = 1;
  MRIreInitCache(m);
  const std::string &st = tok();
  if (st != "null") {
    MRIS *s = MRISalloc(0, 0);
    if (!s) bad("MRISalloc");
    getvg(st, &s->vg);
    L->mris = s;
  }
  // the converted label's vertex-index table is the source's (copied) when it has one, else D's
  VLI_N = L->vertex_label_ind ? vs : vd;
  errno = 0;
  fflush(stdout);
  LABEL *r = f == "s"   ? LabelToScannerRAS(L, m, D)
             : f == "t" ? LabelToSurfaceRAS(L, m, D)
             : f == "v" ? LabelToVoxel(L, m, D)
             : f == "x" ? LabelVoxelToSurfaceRAS(L, m, D)
                        : (bad("lcv: s, t, v or x"), (LABEL *)NULL);
  fflush(stdout);
  out(!r ? "none" : r == L ? "same" : (D && r == D) ? "given" : "other");
  putlab10(r);
}
// mwf k N F V: the case F, then MRIwriteFrame(V, N, k), the licence check passed as mwr's
static void p12_mwf()
{
  int fr = (int)geti();
  std::string name = getx();
  make_case(tok());
  MRI *m = getvol11(tok());
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  fflush(stdout);
  int r = MRIwriteFrame(m, name.c_str(), fr);
  int e = errno;
  fflush(stdout);
  puti(r);
  puti(e);
  putdir11("w");
}

// ---- part 13: volumes written with every field given (README.md, "Commands of part 13") ------------------

// a volume given with its fields: V... as part 11's, or H... the same without voxels (MRIallocHeader),
// extents of 0 and every type allowed, 700,000 voxels at most; then any of these tokens, each once
// unless said, applied in order: geo:<15 float bits: xsize ysize zsize x_r x_a x_s y_r y_a y_s z_r z_a
// z_s c_r c_a c_s, comma-separated> (then MRIreInitCache), ras:<ras_good_flag>, scn:<TR>,<flip angle
// (double bits)>,<TE>,<TI>,<FOV>, dof:<n>, fld:<field strength>, xfm:<transform name S>, ped:<direction
// S>, cmd:<command line S> (many), ver:<version>, itn:<intent>, frm:<i>:<frame> (many), aal:<matrix>,
// orv:<matrix>, ctb:<colour table>, wrp:<format>,<spacing>,<exp_k (double bits)>, ivg:<geometry>,
// avg:<geometry>, aff:<matrix>, lbl:<seed> (labels (seed + 7 i) mod 1000 - 500, z fastest),
// vox:<offset>:<bytes S> (many), typ:<type> (the type changed after the allocation)
static MRI *getvol13()
{
  std::string t = tok();
  if (t.empty() || (t[0] != 'V' && t[0] != 'H')) bad("a volume must start with V or H");
  std::vector<std::string> p = splitc(t.substr(1), '/');
  if (p.size() != 8) bad("a volume has 8 fields");
  int w = ival(p[0]), h = ival(p[1]), d = ival(p[2]), nf = ival(p[3]), type = ival(p[4]), seed = ival(p[5]);
  if (w < 0 || h < 0 || d < 0 || nf < 0 || (long)w * h * d * nf > 700000) bad("a volume of 0 to 700000 voxels");
  bool vox = t[0] == 'V';
  MRI *m = vox ? MRIallocSequence(w, h, d, type, nf) : MRIallocHeader(w, h, d, type, nf);
  if (!m) bad("the allocation");
  if (vox) {
    unsigned char *bt = (unsigned char *)m->chunk;
    for (size_t i = 0; i < m->bytes_total; i++) bt[i] = (unsigned char)((seed + 101u * i) & 0xffu);
  }
  memset(m->fnamePostFixes, 0, sizeof m->fnamePostFixes);
  m->len_fnamePostFixes = 0;
  if (p[6] != "-") bad("no suffix here");
  if (p[7] != "-") {
    std::vector<std::string> b = splitc(p[7], ':');
    if (b.size() != 2) bad("b-values: <space>:<n>");
    int n = ival(b[1]);
    if (n < 1 || n > 64) bad("1 to 64 b-values");
    m->bvec_space = ival(b[0]);
    m->bvals = MatrixAlloc(n, 1, MATRIX_REAL);
    m->bvecs = MatrixAlloc(n, 3, MATRIX_REAL);
    for (int i = 0; i < n; i++) {
      m->bvals->rptr[i + 1][1] = (float)(((seed + i) % 4) * 500);
      for (int j = 0; j < 3; j++) m->bvecs->rptr[i + 1][j + 1] = (float)(((seed + 3 * i + j) % 9) - 4) / 8.0f;
    }
  }
  while (more()) {
    std::string f = tok();
    if (f.size() < 4 || f[3] != ':') bad("a field is <name>:<value>");
    std::string k = f.substr(0, 3), v = f.substr(4);
    std::vector<std::string> q = splitc(v, ',');
    if (k == "geo") {
      if (q.size() != 15) bad("geo: 15 floats");
      float *g[15] = {&m->xsize, &m->ysize, &m->zsize, &m->x_r, &m->x_a, &m->x_s, &m->y_r, &m->y_a,
                      &m->y_s,   &m->z_r,   &m->z_a,   &m->z_s, &m->c_r, &m->c_a, &m->c_s};
      for (int i = 0; i < 15; i++) *g[i] = fbits(q[i]);
      MRIreInitCache(m);
    } else if (k == "ras")
      m->ras_good_flag = ival(v);
    else if (k == "scn") {
      if (q.size() != 5) bad("scn: 5 numbers");
      m->tr = fbits(q[0]);
      m->flip_angle = dbits(q[1]);
      m->te = fbits(q[2]);
      m->ti = fbits(q[3]);
      m->fov = fbits(q[4]);
    } else if (k == "dof")
      m->dof = ival(v);
    else if (k == "fld")
      m->FieldStrength = fbits(v);
    else if (k == "xfm") {
      std::string s = xstr(v);
      if (s.size() >= sizeof m->transform_fname) bad("a transform's name of 1,023 bytes at most");
      memset(m->transform_fname, 0, sizeof m->transform_fname);
      memcpy(m->transform_fname, s.data(), s.size());
    } else if (k == "ped")
      m->pedir = strdup(xstr(v).c_str());
    else if (k == "cmd")
      m->cmdlines[m->ncmds++] = strdup(xstr(v).c_str());
    else if (k == "ver")
      m->version = ival(v);
    else if (k == "itn")
      m->intent = ival(v);
    else if (k == "frm") {
      size_t c = v.find(':');
      int i = ival(v);
      if (c == std::string::npos || i < 0 || i >= m->nframes) bad("frm:<i>:<frame>");
      getframe(v.substr(c + 1), &m->frames[i]);
    } else if (k == "aal")
      m->AutoAlign = getmat(v);
    else if (k == "orv")
      m->origRas2Vox = getmat(v);
    else if (k == "ctb")
      m->ct = getct(v);
    else if (k == "wrp") {
      if (q.size() != 3) bad("wrp: 3 numbers");
      m->warpFieldFormat = ival(q[0]);
      m->gcamorphSpacing = ival(q[1]);
      m->gcamorphExp_k = dbits(q[2]);
    } else if (k == "ivg")
      getvg(v, &m->gcamorph_image_vg);
    else if (k == "avg")
      getvg(v, &m->gcamorph_atlas_vg);
    else if (k == "aff")
      m->gcamorphAffine = getmat(v);
    else if (k == "lbl") {
      m->initGCAMorphLabel();
      int n = ival(v);
      for (int x = 0; x < w; x++)
        for (int y = 0; y < h; y++)
          for (int z = 0; z < d; z++, n += 7) m->gcamorphLabel[x][y][z] = n % 1000 - 500;
    } else if (k == "vox") {
      size_t c = v.find(':'), o = (size_t)strtoull(v.c_str(), NULL, 10);
      if (c == std::string::npos || !vox) bad("vox:<offset>:<bytes>");
      std::string s = xstr(v.substr(c + 1));
      if (o + s.size() > m->bytes_total) bad("vox: beyond the voxels");
      memcpy((unsigned char *)m->chunk + o, s.data(), s.size());
    } else if (k == "typ")
      m->type = ival(v);
    else if (k == "nam") {
      std::string s = xstr(v);
      if (s.size() >= sizeof m->fname) bad("a volume's name of 1,023 bytes at most");
      memset(m->fname, 0, sizeof m->fname);
      memcpy(m->fname, s.data(), s.size());
    }
    else
      bad("an unknown field");
  }
  return m;
}
// what a writer left: the result, errno, the volume's intent and version, its voxels as they are after the
// call (novox: made without), the folder w listed
static void putwrote13(int r, int e, MRI *m, bool vox)
{
  puti(r);
  puti(e);
  puti(m->intent);
  puti(m->version);
  if (!vox)
    out("novox");
  else
    putbytes6((const unsigned char *)m->chunk, m->bytes_total);
  putdir11("w");
}
// mgw k i N F V field...: the case F, then mghWrite(V, N, k, i); every open stream flushed after it, as
// a program's end does
static void p13_mgw()
{
  int frame = (int)geti(), intent = (int)geti();
  std::string name = getx();
  make_case(tok());
  bool vox = P < T.size() && T[P][0] == 'V';
  MRI *m = getvol13();
  errno = 0;
  fflush(stdout);
  int r = mghWrite(m, name.c_str(), frame, intent);
  int e = errno;
  fflush(NULL);
  putwrote13(r, e, m, vox);
}
// mtw g n V field...: MRITAGwrite(V, <o.bin opened by znzopen(..., "wb", g)>, n)
static void p13_mtw()
{
  int g = (int)geti(), nifti = (int)geti();
  MRI *m = getvol13();
  unlink("o.bin");
  znzFile fp = znzopen("o.bin", "wb", g);
  if (znz_isnull(fp)) bad("cannot open o.bin");
  errno = 0;
  fflush(stdout);
  MRITAGwrite(m, fp, nifti != 0);
  int e = errno;
  fflush(stdout);
  znzclose(fp);
  puti(e);
  bool found;
  std::string s = g ? gzslurp("o.bin", &found) : slurp("o.bin", &found);
  putbytes6((const unsigned char *)s.data(), s.size());
  unlink("o.bin");
}
// mwx t i N F V field...: the case F, then MRIwriteType(V, N, t, i), the licence check passed as mwr's
static void p13_mwx()
{
  int type = (int)geti(), intent = (int)geti();
  std::string name = getx();
  make_case(tok());
  bool vox = P < T.size() && T[P][0] == 'V';
  MRI *m = getvol13();
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  fflush(stdout);
  int r = MRIwriteType(m, name.c_str(), type, intent);
  int e = errno;
  fflush(NULL);
  putwrote13(r, e, m, vox);
}

// ---- parts 30 and 31, the CMA labels' names (README.md, "Commands of parts 16, 30 and 31") ----------------

// mrr k n S1 ... Sn F: the switch to k, the case F, then MRIread of each name in turn in this one process (1 to
// 4 names), the licence check passed as mwr's: each volume (part 6's form) and errno (0 before each)
static void p30_mrr()
{
  MRIIO_Strip_Pound = (int)geti();
  int n = (int)geti();
  if (n < 1 || n > 4) bad("mrr: 1 to 4 names");
  std::vector<std::string> v;
  for (int i = 0; i < n; i++) v.push_back(getx());
  std::string F = tok();
  if (P != T.size()) bad("extra arguments");
  make_case(F);
  setenv("SURFER_SIDEDOOR", "1", 1);
  for (const std::string &s : v) {
    errno = 0;
    MRI *m = MRIread(s.c_str());
    int e = errno;
    putmri6(m);
    puti(e);
  }
}
// mrx k f S F: the same with MRIreadEx(S, f)
static void p30_mrx()
{
  MRIIO_Strip_Pound = (int)geti();
  int f = (int)geti();
  std::string s = getx(), F = tok();
  if (P != T.size()) bad("extra arguments");
  make_case(F);
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  MRI *m = MRIreadEx(s.c_str(), f);
  int e = errno;
  putmri6(m);
  puti(e);
}
// rnn d V field...: MRIremoveNaNs(V, d ? NULL : V): whether V itself came back, the volume returned (part 6's
// form), V's own voxels after the call, errno
static void p30_rnn()
{
  int d = (int)geti();
  MRI *m = getvol13();
  errno = 0;
  MRI *r = MRIremoveNaNs(m, d ? NULL : m);
  int e = errno;
  puti(r == m ? 1 : 0);
  putmri6(r);
  putbytes6((const unsigned char *)m->chunk, m->bytes_total);
  puti(e);
}
// cnf w h d ras <12 floats: xsize ysize zsize x_r x_a x_s y_r y_a y_s z_r z_a z_s> size: a geometry of
// these numbers: mriConformed; MRIfindMinSize's value (bits) and width; MRIfindRightSize(geometry, size); errno
static void p31_cnf()
{
  VOL_GEOM g;
  g.valid = 1;
  g.width = (int)geti();
  g.height = (int)geti();
  g.depth = (int)geti();
  g.ras_good_flag = (int)geti();
  float *f[12] = {&g.xsize, &g.ysize, &g.zsize, &g.x_r, &g.x_a, &g.x_s,
                  &g.y_r,   &g.y_a,   &g.y_s,   &g.z_r, &g.z_a, &g.z_s};
  for (float *x : f) *x = fbits(tok());
  float size = fbits(tok());
  errno = 0;
  puti(mriConformed(&g));
  int w = -7;
  float m = MRIfindMinSize(&g, &w);
  putbits(&m, 4);
  puti(w);
  puti(MRIfindRightSize(&g, size));
  puti(errno);
}
// acl n S1 [S2]: a new 1 x 1 x 1 volume; n times MRIaddCommandLine(V, S1 followed by the call's number from 0, then
// S2): the sum of the values returned, the volume's count, its first and last lines (of 1 to 1,000)
static void p31_acl()
{
  int n = (int)geti();
  std::string a = getx(), b = more() ? getx() : std::string();
  MRI *m = MRIalloc(1, 1, 1, MRI_UCHAR);
  if (!m) bad("MRIalloc");
  long sum = 0;
  errno = 0;
  for (int i = 0; i < n; i++) sum += MRIaddCommandLine(m, a + std::to_string(i) + b);
  int e = errno;
  puti(sum);
  puti(m->ncmds);
  if (m->ncmds >= 1 && m->ncmds <= MAX_CMDS) {
    puts_(m->cmdlines[0]);
    puts_(m->cmdlines[m->ncmds - 1]);
  }
  puti(e);
}
// cma a b: cma_label_to_name of each label from a to b (4,096 at most), a string each
static void cma_names()
{
  long long a = geti(), b = geti();
  if (b < a || b - a > 4095) bad("cma: 1 to 4096 labels");
  for (long long i = a; i <= b; i++) puts_(cma_label_to_name((int)i));
}

// ---- parts 34, 36, 38 and 39: transforms (README.md, "Commands of parts 34, 36, 38 and 39") ------------------

// a volume of an operation: V... as part 11's, or R<w>/<h>/<d>/<frames>/<type>: 4,096 voxels at most, voxel
// (x, y, z) of frame f set by MRIsetVoxVal to (x + 3 y + 7 z + 11 f) / 2; then, both, /g<geometry> at the end
// (part 2's form, `;` for its commas) set by MRIcopyVolGeomToMRI
static MRI *getvol34(std::string t)
{
  size_t g = t.find("/g");
  std::string geo = g == std::string::npos ? "" : t.substr(g + 1);
  if (g != std::string::npos) t = t.substr(0, g);
  MRI *m;
  if (t[0] == 'R') {
    std::vector<std::string> p = splitc(t.substr(1), '/');
    if (p.size() != 5) bad("a ramp volume has 5 fields");
    int w = ival(p[0]), h = ival(p[1]), d = ival(p[2]), nf = ival(p[3]);
    if (w < 1 || h < 1 || d < 1 || nf < 1 || (long)w * h * d * nf > 4096) bad("a volume of 1 to 4096 voxels");
    m = MRIallocSequence(w, h, d, ival(p[4]), nf);
    if (!m) bad("MRIallocSequence");
    for (int f = 0; f < nf; f++)
      for (int z = 0; z < d; z++)
        for (int y = 0; y < h; y++)
          for (int x = 0; x < w; x++) MRIsetVoxVal(m, x, y, z, f, (float)(x + 3 * y + 7 * z + 11 * f) * 0.5f);
  } else
    m = getvol11(t);
  if (!geo.empty()) {
    std::replace(geo.begin(), geo.end(), ';', ',');
    VOL_GEOM v;
    getvg(geo, &v);
    MRIcopyVolGeomToMRI(m, &v);
  }
  return m;
}
// a header volume (bytes, no voxels) of a geometry
static MRI *header34(const VOL_GEOM *v)
{
  MRI *m = MRIallocHeader(v->width, v->height, v->depth, MRI_UCHAR, 1);
  if (!m) bad("MRIallocHeader");
  MRIcopyVolGeomToMRI(m, v);
  return m;
}
// a header volume: - (null), s or d (the transform's source or destination geometry), or w/h/d (these extents,
// every other field the allocation's)
static MRI *gethead34(TRANSFORM *t, const std::string &a)
{
  if (a == "-") return NULL;
  if (a == "s" || a == "d") {
    VOL_GEOM v;
    if (a == "s")
      TransformGetSrcVolGeom(t, &v);
    else
      TransformGetDstVolGeom(t, &v);
    return header34(&v);
  }
  std::vector<std::string> p = splitc(a, '/');
  if (p.size() != 3) bad("a header: -, s, d or w/h/d");
  MRI *m = MRIallocHeader(ival(p[0]), ival(p[1]), ival(p[2]), MRI_UCHAR, 1);
  if (!m) bad("MRIallocHeader");
  return m;
}
// a volume's extent, type, frames, geometry and voxels
static void putvol34(MRI *m)
{
  if (!m) {
    out("null");
    return;
  }
  puti(m->width);
  puti(m->height);
  puti(m->depth);
  puti(m->type);
  puti(m->nframes);
  float *f[15] = {&m->xsize, &m->ysize, &m->zsize, &m->x_r, &m->x_a, &m->x_s, &m->y_r, &m->y_a,
                  &m->y_s,   &m->z_r,   &m->z_a,   &m->z_s, &m->c_r, &m->c_a, &m->c_s};
  for (float *x : f) putbits(x, 4);
  puti(m->ras_good_flag);
  if (m->chunk)
    putbytes6((const unsigned char *)m->chunk, m->bytes_total);
  else
    out("novox");
}
// a transform printed: null, or its type and whether it holds volumes of its own (0 or 1); an array: its type, its
// count, each transform's matrix, inverse matrix, centre, sigma and two geometries, its subject and fscale; a morph: the grid, spacing, type,
// exp_k and det (bits), its nodes (at most 200: each node's x y z origx origy origz as double bits, xn yn zn label
// invalid; more: the FNV-1a 64 of those texts), the inverse index volumes (null, or part 34's volume), the affine,
// the two geometries
static void puttrans34(TRANSFORM *t)
{
  if (!t) {
    out("null");
    return;
  }
  puti(t->type);
  puti(t->mri_xn || t->mri_yn || t->mri_zn ? 1 : 0);
  if (t->type == MORPH_3D_TYPE) {
    GCA_MORPH *g = (GCA_MORPH *)t->xform;
    puti(g->width);
    puti(g->height);
    puti(g->depth);
    puti(g->spacing);
    puti(g->type);
    putd(g->exp_k);
    putd(g->det);
    std::string keep = R;
    R.clear();
    long n = 0;
    for (int x = 0; x < g->width; x++)
      for (int y = 0; y < g->height; y++)
        for (int z = 0; z < g->depth; z++, n++) {
          GCA_MORPH_NODE *k = &g->nodes[x][y][z];
          for (double v : {k->x, k->y, k->z, k->origx, k->origy, k->origz}) putd(v);
          for (int v : {k->xn, k->yn, k->zn, k->label, (int)k->invalid}) puti(v);
        }
    std::string nodes = R;
    R = keep;
    if (n > 200) {
      char b[40];
      snprintf(b, sizeof b, "fnv%016" PRIx64, fnv((const unsigned char *)nodes.data(), nodes.size()));
      out(b);
    } else
      R += nodes;
    for (MRI *m : {g->mri_xind, g->mri_yind, g->mri_zind}) putvol34(m);
    putmat(g->m_affine);
    putvg(&g->image);
    putvg(&g->atlas);
    return;
  }
  LTA *l = (LTA *)t->xform;
  puti(l->type);
  puti(l->num_xforms);
  for (int i = 0; i < l->num_xforms; i++) {
    LINEAR_TRANSFORM *x = &l->xforms[i];
    putmat(x->m_L);
    putmat(l->inv_xforms ? l->inv_xforms[i].m_L : NULL);
    for (float *v : {&x->x0, &x->y0, &x->z0, &x->sigma}) putbits(v, 4);
    putvg(&x->src);
    putvg(&x->dst);
  }
  puts_(l->subject);
  putbits(&l->fscale, 4);
}
static std::vector<float> floats34(const std::string &a, size_t n)
{
  std::vector<std::string> p = splitc(a, ',');
  if (p.size() != n) bad("an operation's count of numbers");
  std::vector<float> v;
  for (const std::string &x : p) v.push_back(fbits(x));
  return v;
}
static std::vector<int> ints34(const std::string &a, size_t n)
{
  std::vector<std::string> p = splitc(a, ',');
  if (n && p.size() != n) bad("an operation's count of numbers");
  std::vector<int> v;
  for (const std::string &x : p) v.push_back(ival(x));
  return v;
}
// trn n S1 ... Sn F op...: the case F; FreeSurfer's licence check passed by its own SURFER_SIDEDOOR, USER `u` and the
// date `Tue Dec 22 12:00:00 2026` for the writers; TransformRead of each name in turn (1 to 3): each type (or null),
// errno, Gerror; then the operations in turn on the first one (README.md), each printing its name first; at the end TransformFree
static void p34_trn()
{
  int n = (int)geti();
  if (n < 1 || n > 3) bad("trn: 1 to 3 names");
  std::vector<std::string> names;
  for (int i = 0; i < n; i++) names.push_back(getx());
  make_case(tok());
  setenv("SURFER_SIDEDOOR", "1", 1);
  setenv("USER", "u", 1);
  setenv("FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING", "Tue Dec 22 12:00:00 2026", 1);
  std::vector<TRANSFORM *> all;
  bool ok = true;
  for (const std::string &s : names) {
    errno = 0;
    TRANSFORM *t = TransformRead(s.c_str());
    int e = errno;
    if (t)
      puti(t->type);
    else
      out("null");
    puti(e);
    puti(Gerror);
    all.push_back(t);
    ok = ok && t;
  }
  if (!ok) {
    P = T.size();
    return;
  }
  TRANSFORM *t = all[0];
  while (more()) {
    std::string k, a;
    split_op(tok(), &k, &a);
    out(k);
    float x = -7, y = -7, z = -7;
    errno = 0;
    if (k == "inv") {
      MRI *m = gethead34(t, a);
      puti(TransformInvert(t, m));
    } else if (k == "swp")
      puti(TransformSwapInverse(t));
    else if (k == "smp" || k == "smr" || k == "sm2" || k == "smf") {
      std::vector<float> v = floats34(a, 3);
      int r = k == "smp"   ? TransformSample(t, v[0], v[1], v[2], &x, &y, &z)
              : k == "smr" ? TransformSampleReal(t, v[0], v[1], v[2], &x, &y, &z)
              : k == "sm2" ? TransformSampleReal2(t, v[0], v[1], v[2], &x, &y, &z)
                           : TransformSampleInverseFloat(t, v[0], v[1], v[2], &x, &y, &z);
      puti(r);
      for (float *p : {&x, &y, &z}) putbits(p, 4);
    } else if (k == "smi") {
      std::vector<int> v = ints34(a, 3);
      puti(TransformSampleInverse(t, v[0], v[1], v[2], &x, &y, &z));
      for (float *p : {&x, &y, &z}) putbits(p, 4);
    } else if (k == "smv") {
      std::vector<int> v = ints34(a, 6);
      int i = -7, j = -7, l = -7;
      puti(TransformSampleInverseVoxel(t, v[0], v[1], v[2], v[3], v[4], v[5], &i, &j, &l));
      puti(i);
      puti(j);
      puti(l);
    } else if (k == "dir") {
      std::vector<float> v = floats34(a, 6);
      puti(TransformSampleDirection(t, v[0], v[1], v[2], v[3], v[4], v[5], &x, &y, &z));
      for (float *p : {&x, &y, &z}) putbits(p, 4);
    } else if (k == "s2a") {
      std::vector<int> v = ints34(a, 3);
      double dx = -7, dy = -7, dz = -7;
      puti(TransformSourceVoxelToAtlas(t, NULL, v[0], v[1], v[2], &dx, &dy, &dz));
      putd(dx);
      putd(dy);
      putd(dz);
    } else if (k == "geo") {
      VOL_GEOM s, d;
      puti(TransformGetSrcVolGeom(t, &s));
      puti(TransformGetDstVolGeom(t, &d));
      putvg(&s);
      putvg(&d);
    } else if (k == "mgs" || k == "mgd" || k == "mgc") {
      MRI *m = MRIallocHeader(2, 2, 2, MRI_UCHAR, 1);
      puti(k == "mgs" ? TransformSetMRIVolGeomToSrc(t, m) : k == "mgd" ? TransformSetMRIVolGeomToDst(t, m) : TransformCopyVolGeomToMRI(t, m));
      putvol34(m);
    } else if (k == "wrt") {
      int r = TransformWrite(t, xstr(a).c_str());
      int e = errno;
      fflush(NULL);
      puti(r);
      puti(e);
      putdir11("w");
    } else if (k == "cpy") {
      TRANSFORM *c = TransformCopy(t, NULL);
      TransformFree(&t);
      t = c;
      puttrans34(t);
    } else if (k == "apl" || k == "den" || k == "apb") {
      MRI *m = getvol34(a);
      putvol34(k == "apl"   ? TransformApply(t, m, NULL)
               : k == "den" ? TransformCreateDensityMap(t, m, NULL)
                            : TransformApplyInverse(t, m, NULL));
    } else if (k == "apt" || k == "api") {
      // <interpolation>:<volume>[:<given destination volume>]
      std::vector<std::string> p = splitc(a, ':');
      if (p.size() < 2 || p.size() > 3) bad("apt, api: an interpolation, a volume, a destination");
      MRI *m = getvol34(p[1]), *d = p.size() == 3 ? getvol34(p[2]) : NULL;
      MRI *r = k == "apt" ? TransformApplyType(t, m, d, ival(p[0])) : TransformApplyInverseType(t, m, d, ival(p[0]));
      puti(d && r == d ? 1 : 0);
      putvol34(r);
    } else if (k == "v2r" || k == "r2v") {
      // <source header>:<destination header>
      std::vector<std::string> p = splitc(a, ':');
      if (p.size() != 2) bad("v2r, r2v: two headers");
      MRI *s = gethead34(t, p[0]), *d = gethead34(t, p[1]);
      puti(k == "v2r" ? TransformVox2Ras(t, s, d) : TransformRas2Vox(t, s, d));
      puttrans34(t);
    } else if (k == "cmp") {
      // <into itself 0|1>:<left matrix>:<right matrix>
      std::vector<std::string> p = splitc(a, ':');
      if (p.size() != 3) bad("cmp: into, left, right");
      TRANSFORM *c = TransformCompose(t, getmat(p[1]), getmat(p[2]), ival(p[0]) ? t : NULL);
      puttrans34(c);
      puttrans34(t);
    } else if (k == "cct") {
      // the places of the transforms read, comma-separated
      std::vector<TRANSFORM *> v;
      for (int i : ints34(a, 0)) {
        if (i < 0 || i >= n) bad("cct: a transform's place");
        v.push_back(i == 0 ? t : all[i]);
      }
      TRANSFORM *c = TransformConcat(v.data(), (unsigned)v.size());
      puttrans34(c);
      for (TRANSFORM *u : v) puttrans34(u);
    } else if (k == "ivr") {
      MRI *m = gethead34(t, a);
      TransformInvertReplace(t, m);
      puttrans34(t);
    } else if (k == "prt")
      puttrans34(t);
    else if (k == "gxy") {
      std::vector<int> v = ints34(a, 3);
      Gx = v[0];
      Gy = v[1];
      Gz = v[2];
    } else
      bad("trn: unknown operation");
    fflush(stdout);
  }
  errno = 0;
  puti(TransformFree(&t));
  out(t ? "kept" : "null");
}
// tal t V: TransformAlloc(t, V or null)
static void p34_tal()
{
  int type = (int)geti();
  std::string v = tok();
  TRANSFORM *t = TransformAlloc(type, v == "null" ? NULL : getvol34(v));
  puttrans34(t);
}
// gcw k S1 S2 F: the case F, then GCAMread(S1) and GCAMwrite of it as S2 in the warp format k; the licence check
// passed as trn's; the folder w listed
static void p34_gcw()
{
  int fmt = (int)geti();
  std::string from = getx(), to = getx();
  make_case(tok());
  setenv("SURFER_SIDEDOOR", "1", 1);
  errno = 0;
  GCA_MORPH *g = GCAMread(from.c_str());
  if (!g) {
    out("null");
    puti(errno);
    return;
  }
  errno = 0;
  fflush(stdout);
  int r = GCAMwrite(g, to.c_str(), fmt);
  int e = errno;
  fflush(NULL);
  puti(r);
  puti(e);
  putdir11("w");
}

// ---- parts 32 and 40: a volume's dimensions reordered, a label's overlap removed (README.md, "Commands of parts 32 and 40")

// reo k x y z V D: Gdiag set to k (hex), MRIreorder(V, D, x, y, z), D null or a destination given: whether D came back,
// the volume returned, D as it is after the call (null), errno
static void p32_reo()
{
  Gdiag = strtoul(tok().c_str(), NULL, 16);
  int x = (int)geti(), y = (int)geti(), z = (int)geti();
  MRI *v = getvol34(tok());
  std::string t = tok();
  MRI *d = t == "null" ? NULL : getvol34(t);
  errno = 0;
  MRI *r = MRIreorder(v, d, x, y, z);
  int e = errno;
  puti(d && r == d ? 1 : 0);
  putvol34(r);
  if (d && r != d) putvol34(d);
  puti(e);
}
// ro4 a b c d V: MRIreorder4(V, {a, b, c, d}): the volume, errno
static void p40_ro4()
{
  int o[4];
  for (int &x : o) x = (int)geti();
  MRI *v = getvol34(tok());
  errno = 0;
  MRI *r = MRIreorder4(v, o);
  int e = errno;
  putvol34(r);
  puti(e);
}
// lro L L: LabelRemoveOverlap of two labels (part 10's form): the value, the first label after it
static void p32_lro()
{
  LABEL *a = getlab10(tok());
  LABEL *b = getlab10(tok());
  puti(LabelRemoveOverlap(a, b));
  putlab10(a);
}

static void call(const std::string &c)
{
  if (c == "reo") {
    p32_reo();
    end10();
    return;
  }
  if (c == "ro4") {
    p40_ro4();
    end10();
    return;
  }
  if (c == "lro") {
    p32_lro();
    end10();
    return;
  }
  if (c == "trn") {
    p34_trn();
    end10();
    return;
  }
  if (c == "tal") {
    p34_tal();
    end10();
    return;
  }
  if (c == "gcw") {
    p34_gcw();
    end10();
    return;
  }
  if (c == "mrr") {
    p30_mrr();
    end10();
    return;
  }
  if (c == "mrx") {
    p30_mrx();
    end10();
    return;
  }
  if (c == "rnn") {
    p30_rnn();
    end10();
    return;
  }
  if (c == "cnf") {
    p31_cnf();
    end10();
    return;
  }
  if (c == "acl") {
    p31_acl();
    end10();
    return;
  }
  if (c == "cma") {
    cma_names();
    end10();
    return;
  }
  if (c == "mgw") {
    p13_mgw();
    end10();
    return;
  }
  if (c == "mtw") {
    p13_mtw();
    end10();
    return;
  }
  if (c == "mwx") {
    p13_mwx();
    end10();
    return;
  }
  if (c == "rpr") {
    p10_rpr();
    end10();
    return;
  }
  if (c == "rwr") {
    p10_rwr();
    end10();
    return;
  }
  if (c == "rrx") {
    p10_rrx();
    end10();
    return;
  }
  if (c == "rwx") {
    p10_rwx();
    end10();
    return;
  }
  if (c == "rrm") {
    p10_rrm();
    end10();
    return;
  }
  if (c == "lrd") {
    p10_lrd();
    end10();
    return;
  }
  if (c == "lwr") {
    p10_lwr();
    end10();
    return;
  }
  if (c == "lal") {
    p10_lal();
    end10();
    return;
  }
  if (c == "lre") {
    p10_lre();
    end10();
    return;
  }
  if (c == "lcp") {
    p10_lcp();
    end10();
    return;
  }
  if (c == "ldu") {
    p10_ldu();
    end10();
    return;
  }
  if (c == "lhv") {
    p10_lhv();
    end10();
    return;
  }
  if (c == "crd") {
    p10_crd();
    end10();
    return;
  }
  if (c == "cwr") {
    p10_cwr();
    end10();
    return;
  }
  if (c == "cfp") {
    p10_cfp();
    end10();
    return;
  }
  if (c == "atr") {
    p10_atr();
    end10();
    return;
  }
  if (c == "pss") {
    p10_pss();
    end10();
    return;
  }
  if (c == "mwr") {
    p11_mwr();
    end10();
    return;
  }
  if (c == "mwt") {
    p11_mwt();
    end10();
    return;
  }
  if (c == "lps") {
    p11_lps();
    end10();
    return;
  }
  if (c == "lcv") {
    p12_lcv();
    end10();
    return;
  }
  if (c == "mwf") {
    p12_mwf();
    end10();
    return;
  }
  if (c == "cra" || c == "crt" || c == "ctd" || c == "cts" || c == "cal" || c == "cun" || c == "crn" ||
      c == "ccr" || c == "cq" || c == "cpw" || c == "cps" || c == "cme") {
    call9(c);
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "ial" || c == "ifr" || c == "icp" || c == "ica" || c == "ick" || c == "iss" || c == "icf" ||
      c == "irs" || c == "isd" || c == "isu" || c == "ird" || c == "ic1" || c == "ir1") {
    call8(c);
    return;
  }
  if (c == "bsp" || c == "bd3" || c == "brc" || c == "bacq" || c == "bvx" || c == "bkr" || c == "brv") {
    call7(c);
    return;
  }
  if (c == "mrh" || c == "mri" || c == "mrd" || c == "mgr" || c == "xfm" || c == "rrr") {
    call6(c);
    return;
  }
  if (c == "mvm" || c == "mmv" || c == "mck" || c == "mip" || c == "mlw" || c == "mfw" || c == "mlr" ||
      c == "mfr" || c == "mrc") {
    call5(c);
    return;
  }
  if (c == "sty") {
    std::string s = getx();
    puti(string_to_type(s.c_str()));
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "tts") {
    char *r = type_to_string((int)geti());
    puts_(r);
    free(r);
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "mgvn") {
    MRIIO_Strip_Pound = (int)geti();
    std::string s = getx();
    static char buf[1 << 16];
    MRIgetVolumeName(s.c_str(), buf);
    puts_(buf);
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "mid") {
    std::string s = getx();
    make_case(tok());
    errno = 0;
    puti(mri_identify(s.c_str()));
    puti(errno);
    fflush(stdout);
    COND_DumpConditions();
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "dcm") {
    // Q: the calls in order, one letter each: d IsDICOM, s IsSiemensDICOM, m mri_identify
    std::string q = tok();
    std::string s = getx();
    make_case(tok());
    for (char k : q) {
      errno = 0;
      int r = k == 'd' ? IsDICOM(s.c_str()) : k == 's' ? IsSiemensDICOM(s.c_str()) : k == 'm' ? mri_identify(s.c_str()) : -99;
      if (r == -99) bad("unknown dcm call");
      puti(r);
      puti(errno);
    }
    fflush(stdout);
    COND_DumpConditions();
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "isx" || c == "idf") {
    if (c == "isx")
      isx();
    else
      idf();
    if (P != T.size()) bad("extra arguments");
    return;
  }
  if (c == "tagwc")
    tagwc();
  else if (c == "tagwz")
    tagwz();
  else if (c == "tagrc")
    tagrc();
  else if (c == "tagrz")
    tagrz();
  else if (c == "cmdl")
    cmdl();
  else if (c == "ctw")
    ctw();
  else if (c == "ctr")
    ctr();
  else if (c == "vgw")
    vgw();
  else if (c == "vgr")
    vgr();
  else if (c == "fsw")
    fsw();
  else if (c == "fsr")
    fsr();
  else if (c == "fsl")
    fsl();
  else if (c == "npy")
    npy();
  else if (c == "gda")
    gda();
  else if (c == "gdv")
    gdv();
  else if (c == "bvw")
    bvw();
  else if (c == "psn")
    psn();
  else if (c == "bcs")
    bcs();
  else if (c == "cread")
    cread();
  else if (c == "zread")
    zread();
  else if (c == "cwrite")
    cwrite();
  else if (c == "zwrite")
    zwrite();
  else if (c == "dirname" || c == "extension") {
    std::string s;
    bool given = getxn(&s);
    char *r = c == "dirname" ? fio_dirname(given ? s.c_str() : NULL) : fio_extension(given ? s.c_str() : NULL);
    puts_(r);
  }
  else if (c == "basename") {
    std::string s, e;
    bool gs = getxn(&s), ge = getxn(&e);
    puts_(fio_basename(gs ? s.c_str() : NULL, ge ? e.c_str() : NULL));
  }
  else if (c == "exists" || c == "isdir") {
    std::string s = getx();
    errno = 0;
    int r = c == "exists" ? fio_FileExistsReadable(s.c_str()) : fio_IsDirectory(s.c_str());
    puti(r);
    puti(errno);
  }
  else if (c == "dirwritable") {
    std::string s = getx();
    int f = (int)geti();
    // the name the call makes and removes, for the check after it
    std::string junk = s + (f ? "" : "/") + ".junk.54_-_sdfklj";
    errno = 0;
    int r = fio_DirIsWritable(s.c_str(), f);
    int e = errno;
    puti(r);
    puti(e);
    struct stat st;
    puti(lstat(junk.c_str(), &st) == 0 ? 1 : 0);
  }
  else if (c == "tsvread") {
    std::string name = getx();
    std::string content;
    if (getxn(&content)) spit(name.c_str(), content);
    int debug = (int)geti();
    TSV t;
    t.debug = debug;
    fflush(stdout);
    errno = 0;
    int r = t.read(name.c_str());
    int e = errno;
    fflush(stdout);
    puti(r);
    puti(e);
    puttable(&t);
  }
  else if (c == "tsvprint") {
    TSV t;
    gettable(&t);
    std::string fmt = getx();
    fflush(stdout);
    int r = t.print(stdout, fmt);
    fflush(stdout);
    puti(r);
  }
  else if (c == "tsvwrite") {
    std::string name = getx();
    TSV t;
    gettable(&t);
    std::string fmt = getx();
    struct stat st;
    if (lstat(name.c_str(), &st) == 0 && S_ISREG(st.st_mode)) unlink(name.c_str());
    fflush(stdout);
    errno = 0;
    int r = t.write(name, fmt);
    int e = errno;
    fflush(stdout);
    puti(r);
    puti(e);
    bool found;
    std::string b = slurp(name.c_str(), &found);
    out(found && lstat(name.c_str(), &st) == 0 && S_ISREG(st.st_mode) ? hexbytes(b.data(), b.size()) : "nofile");
  }
  else if (c == "bswap") {
    int k = (int)geti();
    long n = (long)geti();
    std::string b = getx();
    // the buffer of exactly its bytes (one byte for an empty one)
    char *buf = (char *)malloc(b.empty() ? 1 : b.size());
    if (!buf) bad("malloc");
    memcpy(buf, b.data(), b.size());
    int r = k == 2 ? byteswapbufshort(buf, n) : k == 4 ? byteswapbuffloat(buf, n) : k == 8 ? byteswapbufdouble(buf, n) : -99;
    if (r == -99) bad("unknown swap size");
    puti(r);
    out(hexbytes(buf, b.size()));
  }
  else if (c == "lcalloc") {
    unsigned long long a = getu(), b = getu();
    fflush(stdout);
    char *p = lcalloc((size_t)a, (size_t)b);
    fflush(stdout);
    if (!p) {
      out("null");
      return;
    }
    out("ok");
    // whether the first 64 MiB (at most) are zero
    size_t n = (size_t)a * (size_t)b, m = n < ((size_t)64 << 20) ? n : ((size_t)64 << 20);
    size_t i = 0;
    while (i < m && p[i] == 0) i++;
    puti(i == m ? 1 : 0);
  }
  else
    bad("unknown command");
  if (P != T.size()) bad("extra arguments");
}

// ---- the batch --------------------------------------------------------------------------------

__attribute__((noinline)) static void dirty_stack()
{
  const char *s = getenv("MALLOC_PERTURB_");
  if (!s || !*s) return;
  unsigned char f = (unsigned char)(strtol(s, NULL, 0) & 0xff);
  volatile unsigned char a[1 << 18];
  for (size_t i = 0; i < sizeof a; i++) a[i] = f;
}

static int rm_entry(const char *p, const struct stat *, int flag, struct FTW *)
{
  if (flag == FTW_DP || flag == FTW_D) {
    chmod(p, 0700);
    return rmdir(p) == 0 ? 0 : 0;
  }
  return unlink(p) == 0 ? 0 : 0;
}

// the fixture (README.md): f, d/i, nr (unreadable), ro (read-only, holding ro/x), ln -> f,
// dln -> d, bad -> nowhere
static void make_fixture()
{
  // a read-only folder left by an earlier batch: writable again first, so it can be removed
  chmod("fx/ro", 0700);
  nftw("fx", rm_entry, 16, FTW_DEPTH | FTW_PHYS);
  if (mkdir("fx", 0700) != 0) bad("cannot make fx");
  if (chdir("fx") != 0) bad("cannot enter fx");
  char cwd[8192];
  if (getcwd(cwd, sizeof cwd)) FXDIR = cwd;
  spit("f", "0123456789abcdef");
  if (mkdir("d", 0700) != 0) bad("mkdir d");
  spit("d/i", "i");
  spit("nr", "nr");
  chmod("nr", 0);
  if (mkdir("ro", 0700) != 0) bad("mkdir ro");
  spit("ro/x", "x");
  chmod("ro", 0500);
  if (symlink("f", "ln") != 0 || symlink("d", "dln") != 0 || symlink("nowhere", "bad") != 0) bad("symlink");
}

static std::string run_line(const Toks &line)
{
  unsigned seconds = 2;
  size_t first = 0;
  unsigned long gdiag = 0;
  long gdiag_no = -1;
  bool set_gdiag_no = false, zpi_set = false, zpo_set = false;
  long zpi = 0, zpo = 0;
  std::vector<std::string> envs;
  for (; first < line.size(); first++) {
    if (line[first][0] == '@')
      seconds = (unsigned)strtoul(line[first].c_str() + 1, NULL, 10);
    else if (line[first].compare(0, 7, "+gdiag=") == 0)
      gdiag = strtoul(line[first].c_str() + 7, NULL, 16);
    else if (line[first].compare(0, 9, "+gdiagno=") == 0) {
      gdiag_no = strtol(line[first].c_str() + 9, NULL, 10);
      set_gdiag_no = true;
    }
    else if (line[first].compare(0, 5, "+env=") == 0)
      envs.push_back(line[first].substr(5));
    else if (line[first].compare(0, 5, "+zpi=") == 0) {
      zpi = strtol(line[first].c_str() + 5, NULL, 10);
      zpi_set = true;
    }
    else if (line[first].compare(0, 5, "+zpo=") == 0) {
      zpo = strtol(line[first].c_str() + 5, NULL, 10);
      zpo_set = true;
    }
    else
      break;
  }
  // outside the fixture: no call can see them
  const char *fo = "../.fs-io-probe.out", *fe = "../.fs-io-probe.err";
  int fd[2];
  if (pipe(fd) != 0) bad("pipe");
  fflush(stdout);
  fflush(stderr);
  pid_t pid = fork();
  if (pid < 0) bad("fork");
  if (pid == 0) {
    if (guard_malloc_enable) guard_malloc_enable();
    close(fd[0]);
    int o = open(fo, O_WRONLY | O_CREAT | O_TRUNC, 0600), e = open(fe, O_WRONLY | O_CREAT | O_TRUNC, 0600);
    dup2(o, 1);
    dup2(e, 2);
    close(o);
    close(e);
    // standard error byte-oriented, as in a program that has written to it
    fwide(stderr, -1);
    // 1 GiB of address space: a call that reads for ever ends when its memory runs out; files of
    // 64 MiB at most: a call that prints for ever ends at that size (signal 25, SIGXFSZ)
    struct rlimit rl = {(rlim_t)1 << 30, (rlim_t)1 << 30};
    setrlimit(RLIMIT_AS, &rl);
    struct rlimit rf = {(rlim_t)64 << 20, (rlim_t)64 << 20};
    setrlimit(RLIMIT_FSIZE, &rf);
    alarm(seconds);
    T.assign(line.begin() + (long)first, line.end());
    P = 0;
    R.clear();
    Gerror = NO_ERROR;
    Gdiag = gdiag;
    if (set_gdiag_no) {
      // as a program's diagnostic set-up leaves them: the level, and the diagnostic stream
      Gdiag_no = (int)gdiag_no;
      Gstdout = stdout;
    }
    // +env=NAME=VALUE sets a variable for this call (NAME= sets it empty)
    for (const std::string &e : envs) {
      size_t eq = e.find('=');
      if (eq == std::string::npos) bad("+env= needs NAME=VALUE");
      setenv(e.substr(0, eq).c_str(), e.substr(eq + 1).c_str(), 1);
    }
    // +zpi=<n>, +zpo=<n>: the numbers' padding of an ANALYZE series' names, read and written (part 16)
    if (zpi_set) N_Zero_Pad_Input = (int)zpi;
    if (zpo_set) N_Zero_Pad_Output = (int)zpo;
    errno = 0;
    dirty_stack();
    call(tok());
    if (zpo_set) puti(N_Zero_Pad_Output);
    fflush(stdout);
    fflush(stderr);
    size_t off = 0;
    while (off < R.size()) {
      ssize_t w = write(fd[1], R.data() + off, R.size() - off);
      if (w <= 0) break;
      off += (size_t)w;
    }
    close(fd[1]);
    _exit(0);
  }
  close(fd[1]);
  std::string got;
  char buf[65536];
  ssize_t k;
  while ((k = read(fd[0], buf, sizeof buf)) > 0) got.append(buf, (size_t)k);
  close(fd[0]);
  int status = 0;
  waitpid(pid, &status, 0);
  std::string res;
  if (WIFSIGNALED(status))
    res = WTERMSIG(status) == SIGALRM ? "TIMEOUT" : "CRASH " + std::to_string(WTERMSIG(status));
  else if (WEXITSTATUS(status) != 0 || got.empty())
    // a call that ended the program (with status 0 too: every finished call prints a result)
    res = "EXIT " + std::to_string(WEXITSTATUS(status));
  else {
    res = got;
    if (!res.empty() && res.back() == ' ') res.pop_back();
  }
  // a text of more than 1 MiB is shown by its size alone (bigtext<bytes>); part 6's lines with the
  // fixture's absolute folder as <fx>
  const std::string &cmd = line[first < line.size() ? first : 0];
  bool p6 = cmd == "mrh" || cmd == "mri" || cmd == "mrd" || cmd == "mgr" || cmd == "xfm" || cmd == "rrr" ||
            cmd == "bd3" || cmd == "brc" || cmd == "bacq" || cmd == "bkr" || cmd == "brv" || cmd == "ctd" ||
            cmd == "cts" || cmd == "rwr" || cmd == "rrx" || cmd == "rwx" || cmd == "rrm" || cmd == "lrd" ||
            cmd == "lwr" || cmd == "lal" || cmd == "lcp" || cmd == "crd" || cmd == "cwr" || cmd == "atr" ||
            cmd == "mwx" || cmd == "mrr" || cmd == "mrx" || cmd == "trn" || cmd == "gcw";
  std::string text[2];
  const char *fs[2] = {fo, fe};
  for (int i = 0; i < 2; i++) {
    struct stat st;
    if (stat(fs[i], &st) == 0 && st.st_size > (1 << 20))
      text[i] = "bigtext" + std::to_string((long long)st.st_size);
    else {
      std::string s = slurp(fs[i]);
      if (p6) s = maskfx(s);
      text[i] = hexbytes(s.data(), s.size());
    }
    remove(fs[i]);
  }
  return res + " | " + text[0] + " " + text[1];
}

int main(int argc, char **argv)
{
  if (argc != 3 || strcmp(argv[1], "batch") != 0) {
    fprintf(stderr, "usage: fs_io_probe batch <file> (README.md)\n");
    return 2;
  }
  // every line read before the first child runs: a child ended by exit() flushes the stdio streams
  // it inherited, which would move the shared file offset of an open input stream
  FILE *fp = strcmp(argv[2], "-") == 0 ? stdin : fopen(argv[2], "r");
  if (!fp) {
    fprintf(stderr, "probe: cannot open %s\n", argv[2]);
    return 2;
  }
  std::vector<Toks> lines;
  std::string cur;
  int ch;
  while ((ch = fgetc(fp)) != EOF) {
    if (ch == '\n') {
      Toks t;
      size_t i = 0;
      while (i < cur.size()) {
        while (i < cur.size() && (cur[i] == ' ' || cur[i] == '\t')) i++;
        size_t j = i;
        while (j < cur.size() && cur[j] != ' ' && cur[j] != '\t') j++;
        if (j > i) t.push_back(cur.substr(i, j - i));
        i = j;
      }
      lines.push_back(t);
      cur.clear();
    }
    else
      cur.push_back((char)ch);
  }
  if (fp != stdin) fclose(fp);
  make_fixture();
  for (const Toks &t : lines) {
    if (t.empty()) {
      printf("\n");
      continue;
    }
    printf("%s\n", run_line(t).c_str());
    fflush(stdout);
  }
  // the fixture removed after the last call (its unreadable file and read-only folder included): the
  // working folder is left as it was found
  if (chdir("..") != 0) bad("cannot leave fx");
  chmod("fx/ro", 0700);
  nftw("fx", rm_entry, 16, FTW_DEPTH | FTW_PHYS);
  return 0;
}
