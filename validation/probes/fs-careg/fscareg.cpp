// SPDX-License-Identifier: Apache-2.0
// mri_ca_register's probe (track A relay 64): FreeSurfer 8.2.0's GCA morph functions that
// mri_ca_register runs, called one at a time on the program's own inputs, linked with the unit
// oracle's libutils as the official programs are (build.sh). CLOSED TO FREESURFER CLEAN-ROOM
// IMPLEMENTERS: it names FreeSurfer's functions and follows mri_ca_register's main() step by step
// (running it is a black-box run of FreeSurfer's code).
//
//     fscareg <input> <mask|-> <gca> <transform|-> <op> ...
//
// The set-up is mri_ca_register's default path up to its first registration: the input read,
// masked where the mask is below MIN_WM_VAL (`-mask`), copied into a one-frame input volume;
// the atlas read and its Gibbs priors freed; the transform read (`-T`; `-` for none: the identity
// voxel transform) and inverted; the variances unified (`-novar`'s default); the morph allocated on
// the atlas's prior grid and initialised from the atlas (GCAMinit, no relabelling). Then each op in
// order (the parameters start as main()'s defaults; `parm` changes one):
//
//   dump <file>        every node's fields (the layout below) and the morph's header
//   hash               the header's FNV-1a 64 hash and one per node field over every node (`hash <name> <hex>`)
//   write <file>       GCAMwrite (an .m3z)
//   pos <morph>        the current positions (x, y, z) taken from a morph file (GCAMread; same grid)
//   jitter <k>         the probe's own: each node's position moved by ((i m + 13 k) mod 17 - 8) / 16 per
//                      axis (m = 7, 11, 5; i the node's index, x slowest): exact on both sides
//   lattice <s>        every node's current position its indices times s
//   set|nudge <x> <y> <z> <px> <py> <pz>   one node's current position set to (or moved by) the numbers
//   metric             gcamComputeMetricProperties; prints `neg <count>`
//   orig               GCAMcomputeOriginalProperties
//   store              GCAMstoreMetricProperties
//   reset              GCAMcopyNodePositions(CURRENT -> ORIGINAL) then GCAMstoreMetricProperties (-reset)
//   maxprior           GCAMcomputeMaxPriorLabels
//   labels             GCAMcomputeLabels on the input
//   energy             prints `ll`, `jac`, `smooth`, `label` (parms' label_dist) energies as bits
//   llscan             each node's own log-likelihood energy (`ll <i> <bits>`: every other node ignored)
//   sse                gcamComputeSSE (the parameters as they stand); prints its bits
//   rms                GCAMcomputeRMS; prints its bits
//   smooth <sigma>     the smoothed input for the gradient: MRIconvolveGaussian with MRIgaussian1d(sigma, 100)
//   clear              gcamClearGradient
//   apply | undo | nomomentum   gcamApplyGradient (parms' dt and momentum), gcamUndoGradient, gcamClearMomentum
//   tsmooth | tjac | tll | tlabel   one gradient term (l_smoothness; l_jacobian with ratio_thresh;
//                      l_log_likelihood on the smoothed input; l_label with label_dist), added to dx, dy, dz
//   grad               gcamComputeGradient (the parameters as they stand)
//   mlvs <label> <border>   GCAbuildMostLikelyVolumeForStructure into clones of the input (with the
//                      labels volume); prints `mlvs <label> <border> seg <hex> labels <hex>` (FNV-1a 64)
//   fots               gcamFindOptimalTimeStep on the gradient as it stands; prints `fots` (the step it
//                      returns) and `dt` (parms' time step after it) as bits
//   unfold             GCAMremoveNegativeNodes (relay 67: the folds smoothed away, then the Jacobian-only
//                      descent if any are left); prints `neg <count>` and `dt` (parms' time step) as bits
//   level              GCAMregisterLevel with the smoothed input (the parameters as they stand, no log);
//                      prints `start_t` and `dt` (bits) after it
//   register           GCAMregister (the parameters as they stand); prints `start_t` and `dt` (bits) after it
//   parm <name> <value> sets one parameter (the names in set_parm below; gcam_write_grad sets the
//                      library's global of that name)
//
// Doubles printed as their bits in hex. Both streams are the caller's (check.py keeps them).
//
// The dump (little-endian, x86-64): "FSCAREG1", then int32 width height depth spacing neg ninputs
// type status, double exp_k det, int32 has_affine and 16 floats (row-major, 0 when absent), then for
// mri_xind, mri_yind, mri_zind each int32 width height depth (0 when absent) and the FNV-1a 64 hash of
// its float voxels (x fastest, then y, then z); then every node, x slowest, z fastest:
//   int32 invalid label, double x y z origx origy origz saved_origx saved_origy saved_origz xs ys zs
//   xs2 ys2 zs2, int32 xn yn zn n, float prior, int32 gc_node gc_index (the atlas node, x slowest, and
//   the class's index in it; -1 -1 for none), float log_p dx dy dz odx ody odz jx jy jz area area1
//   area2 orig_area orig_area1 orig_area2, int32 status, float label_dist last_se predicted_val,
//   double sum_ci_vi_ui sum_ci_vi, float target_dist.

#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <unordered_map>
#include <vector>

#include "diag.h"
#include "error.h"
#include "gca.h"
#include "gcamorph.h"
#include "matrix.h"
#include "mri.h"
#include "transform.h"

const char *Progname = "fscareg";

// gcamorph.cpp's own, not in its header
double gcamFindOptimalTimeStep(GCA_MORPH *gcam, GCA_MORPH_PARMS *parms, MRI *mri);
extern int gcam_write_grad;

namespace {

[[noreturn]] void fail(const char *what)
{
  fprintf(stderr, "fscareg: %s\n", what);
  exit(2);
}

uint64_t bits(double d)
{
  uint64_t u;
  memcpy(&u, &d, 8);
  return u;
}

void put(FILE *fp, const void *p, size_t n)
{
  if (fwrite(p, 1, n, fp) != n) fail("short write");
}

uint64_t fnv_mri(const MRI *mri)
{
  uint64_t h = 0xcbf29ce484222325ULL;
  for (int z = 0; z < mri->depth; z++)
    for (int y = 0; y < mri->height; y++)
      for (int x = 0; x < mri->width; x++) {
        float f = MRIgetVoxVal(mri, x, y, z, 0);
        unsigned char b[4];
        memcpy(b, &f, 4);
        for (int k = 0; k < 4; k++) {
          h ^= b[k];
          h *= 0x100000001b3ULL;
        }
      }
  return h;
}

std::unordered_map<const GC1D *, std::pair<int, int>> gc_index;

void index_gcs(const GCA *gca)
{
  for (int x = 0; x < gca->node_width; x++)
    for (int y = 0; y < gca->node_height; y++)
      for (int z = 0; z < gca->node_depth; z++) {
        const GCA_NODE *gcan = &gca->nodes[x][y][z];
        int lin = (x * gca->node_height + y) * gca->node_depth + z;
        for (int n = 0; n < gcan->nlabels; n++) gc_index[&gcan->gcs[n]] = std::make_pair(lin, n);
      }
}

// The node record's fields in the dump's order: name and size in bytes.
const struct {
  const char *name;
  int size;
} FIELDS[] = {{"invalid", 4}, {"label", 4}, {"x", 8}, {"y", 8}, {"z", 8}, {"origx", 8}, {"origy", 8},
              {"origz", 8}, {"saved_origx", 8}, {"saved_origy", 8}, {"saved_origz", 8}, {"xs", 8},
              {"ys", 8}, {"zs", 8}, {"xs2", 8}, {"ys2", 8}, {"zs2", 8}, {"xn", 4}, {"yn", 4}, {"zn", 4},
              {"n", 4}, {"prior", 4}, {"gc_node", 4}, {"gc_index", 4}, {"log_p", 4}, {"dx", 4},
              {"dy", 4}, {"dz", 4}, {"odx", 4}, {"ody", 4}, {"odz", 4}, {"jx", 4}, {"jy", 4},
              {"jz", 4}, {"area", 4}, {"area1", 4}, {"area2", 4}, {"orig_area", 4},
              {"orig_area1", 4}, {"orig_area2", 4}, {"status", 4}, {"label_dist", 4},
              {"last_se", 4}, {"predicted_val", 4}, {"sum_ci_vi_ui", 8}, {"sum_ci_vi", 8},
              {"target_dist", 4}};
const int NFIELDS = sizeof(FIELDS) / sizeof(FIELDS[0]);

struct Rec {
  unsigned char b[512];
  int n = 0;
  void i(int32_t v) { memcpy(b + n, &v, 4), n += 4; }
  void f(float v) { memcpy(b + n, &v, 4), n += 4; }
  void d(double v) { memcpy(b + n, &v, 8), n += 8; }
};

void node_record(const GCA_MORPH_NODE *n, Rec &r)
{
  r.n = 0;
  r.i(n->invalid);
  r.i(n->label);
  const double d1[] = {n->x, n->y, n->z, n->origx, n->origy, n->origz, n->saved_origx, n->saved_origy,
                       n->saved_origz, n->xs, n->ys, n->zs, n->xs2, n->ys2, n->zs2};
  for (double d : d1) r.d(d);
  r.i(n->xn);
  r.i(n->yn);
  r.i(n->zn);
  r.i(n->n);
  r.f(n->prior);
  int gn = -1, gi = -1;
  if (n->gc) {
    auto it = gc_index.find(n->gc);
    if (it == gc_index.end()) fail("a node's class is not one of the atlas's");
    gn = it->second.first;
    gi = it->second.second;
  }
  r.i(gn);
  r.i(gi);
  const float f1[] = {n->log_p, n->dx, n->dy, n->dz, n->odx, n->ody, n->odz, n->jx, n->jy, n->jz,
                      n->area, n->area1, n->area2, n->orig_area, n->orig_area1, n->orig_area2};
  for (float f : f1) r.f(f);
  r.i(n->status);
  r.f(n->label_dist);
  r.f(n->last_se);
  r.f(n->predicted_val);
  r.d(n->sum_ci_vi_ui);
  r.d(n->sum_ci_vi);
  r.f(n->target_dist);
}

void header_record(const GCA_MORPH *gcam, Rec &r)
{
  r.n = 0;
  memcpy(r.b, "FSCAREG1", 8);
  r.n = 8;
  r.i(gcam->width);
  r.i(gcam->height);
  r.i(gcam->depth);
  r.i(gcam->spacing);
  r.i(gcam->neg);
  r.i(gcam->ninputs);
  r.i(gcam->type);
  r.i(gcam->status);
  r.d(gcam->exp_k);
  r.d(gcam->det);
  r.i(gcam->m_affine ? 1 : 0);
  for (int row = 1; row <= 4; row++)
    for (int c = 1; c <= 4; c++) r.f(gcam->m_affine ? *MATRIX_RELT(gcam->m_affine, row, c) : 0.0f);
  const MRI *ind[3] = {gcam->mri_xind, gcam->mri_yind, gcam->mri_zind};
  for (int k = 0; k < 3; k++) {
    r.i(ind[k] ? ind[k]->width : 0);
    r.i(ind[k] ? ind[k]->height : 0);
    r.i(ind[k] ? ind[k]->depth : 0);
    uint64_t h = ind[k] ? fnv_mri(ind[k]) : 0;
    memcpy(r.b + r.n, &h, 8);
    r.n += 8;
  }
}

void fnv(uint64_t &h, const unsigned char *p, int n)
{
  for (int k = 0; k < n; k++) {
    h ^= p[k];
    h *= 0x100000001b3ULL;
  }
}

// `dump`: the header and every node's record to a file; `hash`: the header's FNV-1a 64 and one per
// field over every node (in the dump's order), printed as `hash <name> <hex>`.
void dump(const GCA_MORPH *gcam, const char *fname)
{
  FILE *fp = fname ? fopen(fname, "wb") : NULL;
  if (fname && !fp) fail("cannot open the dump");
  Rec r;
  header_record(gcam, r);
  uint64_t hh = 0xcbf29ce484222325ULL;
  fnv(hh, r.b, r.n);
  if (fp) put(fp, r.b, r.n);
  uint64_t h[NFIELDS];
  for (int k = 0; k < NFIELDS; k++) h[k] = 0xcbf29ce484222325ULL;
  for (int x = 0; x < gcam->width; x++)
    for (int y = 0; y < gcam->height; y++)
      for (int z = 0; z < gcam->depth; z++) {
        node_record(&gcam->nodes[x][y][z], r);
        if (fp)
          put(fp, r.b, r.n);
        else {
          int off = 0;
          for (int k = 0; k < NFIELDS; k++) {
            fnv(h[k], r.b + off, FIELDS[k].size);
            off += FIELDS[k].size;
          }
        }
      }
  if (fp) {
    if (fclose(fp)) fail("cannot close the dump");
    return;
  }
  printf("hash header %016" PRIx64 "\n", hh);
  for (int k = 0; k < NFIELDS; k++) printf("hash %s %016" PRIx64 "\n", FIELDS[k].name, h[k]);
}

GCA_MORPH_PARMS parms;

// main()'s defaults (mri_ca_register.cpp), the static structure's zeros for the rest.
void default_parms()
{
  memset(&parms, 0, sizeof(parms));
  parms.l_log_likelihood = 0.2f;
  parms.niterations = 500;
  parms.levels = 6;
  parms.scale_smoothness = 1;
  parms.uncompress = 0;
  parms.npasses = 1;
  parms.diag_write_snapshots = 1;
  parms.diag_sample_type = SAMPLE_TRILINEAR;
  parms.relabel_avgs = -1;
  parms.reset_avgs = 0;
  parms.dt = 0.05;
  parms.momentum = 0.9;
  parms.tol = .05;
  parms.l_jacobian = 1.0;
  parms.l_label = 1.0;
  parms.l_map = 0.0;
  parms.label_dist = 10.0;
  parms.l_smoothness = 2;
  parms.start_t = 0;
  parms.max_grad = .30000;
  parms.sigma = 2.0f;
  parms.exp_k = 20;
  parms.min_avgs = 0;
  parms.navgs = 256;
  parms.noneg = True;
  parms.log_fp = NULL;
  parms.ratio_thresh = 0.1;
  parms.nsmall = 1;
  parms.integration_type = GCAM_INTEGRATE_BOTH;
}

void set_parm(const char *name, const char *value)
{
  double v = atof(value);
  int i = atoi(value);
  if (!strcmp(name, "l_log_likelihood")) parms.l_log_likelihood = v;
  else if (!strcmp(name, "l_likelihood")) parms.l_likelihood = v;
  else if (!strcmp(name, "l_jacobian")) parms.l_jacobian = v;
  else if (!strcmp(name, "l_smoothness")) parms.l_smoothness = v;
  else if (!strcmp(name, "l_label")) parms.l_label = v;
  else if (!strcmp(name, "l_distance")) parms.l_distance = v;
  else if (!strcmp(name, "l_area")) parms.l_area = v;
  else if (!strcmp(name, "l_map")) parms.l_map = v;
  else if (!strcmp(name, "l_elastic")) parms.l_elastic = v;
  else if (!strcmp(name, "label_dist")) parms.label_dist = v;
  else if (!strcmp(name, "ratio_thresh")) parms.ratio_thresh = v;
  else if (!strcmp(name, "tol")) parms.tol = v;
  else if (!strcmp(name, "dt")) parms.dt = v;
  else if (!strcmp(name, "orig_dt")) parms.orig_dt = v;
  else if (!strcmp(name, "momentum")) parms.momentum = (float)v;
  else if (!strcmp(name, "exp_k")) parms.exp_k = v;
  else if (!strcmp(name, "sigma")) parms.sigma = v;
  else if (!strcmp(name, "max_grad")) parms.max_grad = (float)v;
  else if (!strcmp(name, "navgs")) parms.navgs = i;
  else if (!strcmp(name, "noneg")) parms.noneg = i;
  else if (!strcmp(name, "relabel")) parms.relabel = i;
  else if (!strcmp(name, "relabel_avgs")) parms.relabel_avgs = i;
  else if (!strcmp(name, "integration_type")) parms.integration_type = i;
  else if (!strcmp(name, "constrain_jacobian")) parms.constrain_jacobian = i;
  else if (!strcmp(name, "uncompress")) parms.uncompress = i;
  else if (!strcmp(name, "niterations")) parms.niterations = i;
  else if (!strcmp(name, "levels")) parms.levels = i;
  else if (!strcmp(name, "npasses")) parms.npasses = i;
  else if (!strcmp(name, "reset_avgs")) parms.reset_avgs = i;
  else if (!strcmp(name, "enable_zero_passes")) parms.enable_zero_passes = i;
  else if (!strcmp(name, "scale_smoothness")) parms.scale_smoothness = i;
  else if (!strcmp(name, "min_avgs")) parms.min_avgs = i;
  else if (!strcmp(name, "min_sigma")) parms.min_sigma = v;
  else if (!strcmp(name, "nsmall")) parms.nsmall = i;
  else if (!strcmp(name, "start_t")) parms.start_t = i;
  else if (!strcmp(name, "gcam_write_grad")) gcam_write_grad = i;
  else fail("unknown parameter");
}

void print_bits(const char *what, double d) { printf("%s %016" PRIx64 "\n", what, bits(d)); }

}  // namespace

int main(int argc, char *argv[])
{
  if (argc < 6) fail("usage: fscareg <input> <mask|-> <gca> <transform|-> <op> ...");
  DiagInit(NULL, NULL, NULL);
  ErrorInit(NULL, NULL, NULL);
  default_parms();

  MRI *mri_tmp = MRIread(argv[1]);
  if (!mri_tmp) fail("cannot read the input");
  if (strcmp(argv[2], "-")) {
    MRI *mri_mask = MRIread(argv[2]);
    if (!mri_mask) fail("cannot read the mask");
    for (int val = 0; val < MIN_WM_VAL; val++) MRImask(mri_tmp, mri_mask, mri_tmp, val, 0);
    MRIfree(&mri_mask);
  }
  MRI *mri_inputs = MRIallocSequence(mri_tmp->width, mri_tmp->height, mri_tmp->depth, mri_tmp->type, 1);
  MRIcopyHeader(mri_tmp, mri_inputs);
  MRIcopyFrame(mri_tmp, mri_inputs, 0, 0);
  MRIfree(&mri_tmp);

  GCA *gca = GCAread(argv[3]);
  if (!gca) fail("cannot read the atlas");
  GCAfreeGibbs(gca);
  TRANSFORM *transform;
  if (strcmp(argv[4], "-")) {
    transform = TransformRead(argv[4]);
    if (!transform) fail("cannot read the transform");
    TransformInvert(transform, mri_inputs);
  }
  else
    transform = TransformAlloc(LINEAR_VOX_TO_VOX, NULL);
  GCAunifyVariance(gca);
  GCA_MORPH *gcam = GCAMalloc(gca->prior_width, gca->prior_height, gca->prior_depth);
  GCAMinit(gcam, mri_inputs, gca, transform, parms.relabel_avgs >= parms.navgs);
  index_gcs(gca);
  parms.mri = mri_inputs;
  fflush(stdout);
  fflush(stderr);

  MRI *mri_smooth = NULL;
  for (int a = 5; a < argc; a++) {
    const char *op = argv[a];
    printf("op %s\n", op);
    if (!strcmp(op, "dump")) {
      if (++a >= argc) fail("dump needs a file");
      dump(gcam, argv[a]);
    }
    else if (!strcmp(op, "hash"))
      dump(gcam, NULL);
    else if (!strcmp(op, "write")) {
      if (++a >= argc) fail("write needs a file");
      printf("status %d\n", GCAMwrite(gcam, argv[a]));
    }
    else if (!strcmp(op, "pos")) {
      if (++a >= argc) fail("pos needs a morph");
      GCA_MORPH *src = GCAMread(argv[a]);
      if (!src) fail("cannot read the morph");
      if (src->width != gcam->width || src->height != gcam->height || src->depth != gcam->depth)
        fail("the morph's grid differs");
      for (int x = 0; x < gcam->width; x++)
        for (int y = 0; y < gcam->height; y++)
          for (int z = 0; z < gcam->depth; z++) {
            gcam->nodes[x][y][z].x = src->nodes[x][y][z].x;
            gcam->nodes[x][y][z].y = src->nodes[x][y][z].y;
            gcam->nodes[x][y][z].z = src->nodes[x][y][z].z;
          }
      GCAMfree(&src);
    }
    else if (!strcmp(op, "jitter")) {
      if (++a >= argc) fail("jitter needs a number");
      long long k = atoll(argv[a]), i = 0;
      for (int x = 0; x < gcam->width; x++)
        for (int y = 0; y < gcam->height; y++)
          for (int z = 0; z < gcam->depth; z++, i++) {
            gcam->nodes[x][y][z].x += (double)((i * 7 + k * 13) % 17 - 8) * 0.0625;
            gcam->nodes[x][y][z].y += (double)((i * 11 + k * 13) % 17 - 8) * 0.0625;
            gcam->nodes[x][y][z].z += (double)((i * 5 + k * 13) % 17 - 8) * 0.0625;
          }
    }
    else if (!strcmp(op, "lattice")) {
      // relay 67: every node's current position (s x, s y, s z), the node's indices times s (exact)
      if (++a >= argc) fail("lattice needs a spacing");
      double sp = strtod(argv[a], NULL);
      for (int x = 0; x < gcam->width; x++)
        for (int y = 0; y < gcam->height; y++)
          for (int z = 0; z < gcam->depth; z++) {
            gcam->nodes[x][y][z].x = sp * x;
            gcam->nodes[x][y][z].y = sp * y;
            gcam->nodes[x][y][z].z = sp * z;
          }
    }
    else if (!strcmp(op, "set") || !strcmp(op, "nudge")) {
      // relay 67: one node's current position set to (or moved by) three numbers (strtod: exact on both sides)
      if (a + 6 >= argc) fail("set and nudge need a node and three numbers");
      int x = atoi(argv[a + 1]), y = atoi(argv[a + 2]), z = atoi(argv[a + 3]);
      if (x < 0 || y < 0 || z < 0 || x >= gcam->width || y >= gcam->height || z >= gcam->depth)
        fail("the node is outside the morph");
      double v[3] = {strtod(argv[a + 4], NULL), strtod(argv[a + 5], NULL), strtod(argv[a + 6], NULL)};
      GCA_MORPH_NODE *n = &gcam->nodes[x][y][z];
      bool add = !strcmp(op, "nudge");
      n->x = add ? n->x + v[0] : v[0];
      n->y = add ? n->y + v[1] : v[1];
      n->z = add ? n->z + v[2] : v[2];
      a += 6;
    }
    else if (!strcmp(op, "metric")) {
      gcamComputeMetricProperties(gcam);
      printf("neg %d\n", gcam->neg);
    }
    else if (!strcmp(op, "orig"))
      GCAMcomputeOriginalProperties(gcam);
    else if (!strcmp(op, "store"))
      GCAMstoreMetricProperties(gcam);
    else if (!strcmp(op, "reset")) {
      GCAMcopyNodePositions(gcam, CURRENT_POSITIONS, ORIGINAL_POSITIONS);
      GCAMstoreMetricProperties(gcam);
    }
    else if (!strcmp(op, "maxprior"))
      GCAMcomputeMaxPriorLabels(gcam);
    else if (!strcmp(op, "labels"))
      GCAMcomputeLabels(mri_inputs, gcam);
    else if (!strcmp(op, "energy")) {
      print_bits("ll", gcamLogLikelihoodEnergy(gcam, mri_inputs));
      print_bits("jac", gcamJacobianEnergy(gcam, mri_inputs));
      print_bits("smooth", gcamSmoothnessEnergy(gcam, mri_inputs));
      print_bits("label", gcamLabelEnergy(gcam, mri_inputs, parms.label_dist));
    }
    else if (!strcmp(op, "llscan")) {
      // each node's own log-likelihood term: every other node's status set to ignore the likelihood
      int n = gcam->width * gcam->height * gcam->depth;
      std::vector<int> saved(n);
      int i = 0;
      for (int x = 0; x < gcam->width; x++)
        for (int y = 0; y < gcam->height; y++)
          for (int z = 0; z < gcam->depth; z++) saved[i++] = gcam->nodes[x][y][z].status;
      for (int k = 0; k < n; k++) {
        i = 0;
        for (int x = 0; x < gcam->width; x++)
          for (int y = 0; y < gcam->height; y++)
            for (int z = 0; z < gcam->depth; z++, i++)
              gcam->nodes[x][y][z].status = i == k ? saved[i] : saved[i] | GCAM_IGNORE_LIKELIHOOD;
        printf("ll %d %016" PRIx64 "\n", k, bits(gcamLogLikelihoodEnergy(gcam, mri_inputs)));
      }
      i = 0;
      for (int x = 0; x < gcam->width; x++)
        for (int y = 0; y < gcam->height; y++)
          for (int z = 0; z < gcam->depth; z++) gcam->nodes[x][y][z].status = saved[i++];
    }
    else if (!strcmp(op, "sse"))
      print_bits("sse", gcamComputeSSE(gcam, mri_inputs, &parms));
    else if (!strcmp(op, "rms"))
      print_bits("rms", GCAMcomputeRMS(gcam, mri_inputs, &parms));
    else if (!strcmp(op, "smooth")) {
      if (++a >= argc) fail("smooth needs a sigma");
      MRI *kernel = MRIgaussian1d(atof(argv[a]), 100);
      mri_smooth = MRIconvolveGaussian(mri_inputs, mri_smooth, kernel);
      MRIfree(&kernel);
    }
    else if (!strcmp(op, "clear"))
      gcamClearGradient(gcam);
    else if (!strcmp(op, "apply"))
      gcamApplyGradient(gcam, &parms);
    else if (!strcmp(op, "undo"))
      gcamUndoGradient(gcam);
    else if (!strcmp(op, "nomomentum"))
      gcamClearMomentum(gcam);
    else if (!strcmp(op, "tsmooth"))
      gcamSmoothnessTerm(gcam, mri_inputs, parms.l_smoothness);
    else if (!strcmp(op, "tjac"))
      gcamJacobianTerm(gcam, mri_inputs, parms.l_jacobian, parms.ratio_thresh);
    else if (!strcmp(op, "tll")) {
      if (!mri_smooth) fail("tll needs smooth first");
      gcamLogLikelihoodTerm(gcam, mri_inputs, mri_smooth, parms.l_log_likelihood);
    }
    else if (!strcmp(op, "tlabel"))
      gcamLabelTerm(gcam, mri_inputs, parms.l_label, parms.label_dist, parms.mri_twm);
    else if (!strcmp(op, "grad")) {
      if (!mri_smooth) fail("grad needs smooth first");
      gcamComputeGradient(gcam, mri_inputs, mri_smooth, &parms);
    }
    else if (!strcmp(op, "fots")) {
      double dt = gcamFindOptimalTimeStep(gcam, &parms, mri_inputs);
      print_bits("fots", dt);
      print_bits("dt", parms.dt);
    }
    else if (!strcmp(op, "level")) {
      if (!mri_smooth) fail("level needs smooth first");
      GCAMregisterLevel(gcam, mri_inputs, mri_smooth, &parms);
      printf("start_t %d\n", parms.start_t);
      print_bits("dt", parms.dt);
    }
    else if (!strcmp(op, "register")) {
      GCAMregister(gcam, mri_inputs, &parms);
      printf("start_t %d\n", parms.start_t);
      print_bits("dt", parms.dt);
    }
    else if (!strcmp(op, "unfold")) {
      GCAMremoveNegativeNodes(gcam, mri_inputs, &parms);
      printf("neg %d\n", gcam->neg);
      print_bits("dt", parms.dt);
    }
    else if (!strcmp(op, "mlvs")) {
      // relay 76: GCAbuildMostLikelyVolumeForStructure into clones of the input (the volume and
      // its labels), as -align's renormalization calls it; prints both volumes' FNV-1a 64
      if (a + 2 >= argc) fail("mlvs needs a label and a border");
      int label = atoi(argv[a + 1]), border = atoi(argv[a + 2]);
      a += 2;
      MRI *seg = MRIclone(mri_inputs, NULL), *labs = MRIclone(mri_inputs, NULL);
      GCAbuildMostLikelyVolumeForStructure(gca, seg, label, border, transform, labs);
      printf("mlvs %d %d seg %016" PRIx64 " labels %016" PRIx64 "\n", label, border, fnv_mri(seg),
             fnv_mri(labs));
      MRIfree(&seg);
      MRIfree(&labs);
    }
    else if (!strcmp(op, "parm")) {
      if (a + 2 >= argc) fail("parm needs a name and a value");
      set_parm(argv[a + 1], argv[a + 2]);
      a += 2;
    }
    else
      fail("unknown op");
    fflush(stdout);
    fflush(stderr);
  }
  return 0;
}
