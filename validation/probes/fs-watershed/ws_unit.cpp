// SPDX-License-Identifier: Apache-2.0
// ws_unit.cpp: FreeSurfer 8.2.0's mri_watershed (the pinned tag's mri_watershed/mri_watershed.cpp,
// patched by build_unit.sh: its main renamed ws_orig_main, MRIstripSkull calling ws_unit_hook in
// place of Watershed) with a hook that prints the skull strip's state at fixed points as
// "UNIT <stage>" lines on standard output (digests: FNV-1a 64 of the bits), the program's own
// messages between them. The port's example fs_watershed_unit prints the same lines.
// ws_unit_surf prints the template deformation's state the same way ("UNIT S <stage>").
// Closed to FreeSurfer clean-room implementers (it holds FreeSurfer's calls in their order).
#include <cstdint>
#include <cstring>
#include <vector>
#include <algorithm>

#include "mri_watershed.patched.cpp"

namespace unit {
static uint64_t h;
// after PostAnalyze the basins' records are freed: their links are hashed without their contents
static bool shallow = false;
static void start() { h = 1469598103934665603ULL; }
static void bytes(const void *p, size_t n) {
  const unsigned char *b = (const unsigned char *)p;
  for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 1099511628211ULL; }
}
template <typename T> static void val(T v) { bytes(&v, sizeof(v)); }
static uint64_t dbits(double d) { uint64_t u; memcpy(&u, &d, 8); return u; }
static uint32_t fbits(float f) { uint32_t u; memcpy(&u, &f, 4); return u; }

static uint64_t vol_u8(MRI *m) {
  start();
  for (int z = 0; z < m->depth; z++)
    for (int y = 0; y < m->height; y++)
      for (int x = 0; x < m->width; x++) val((uint8_t)MRIvox(m, x, y, z));
  return h;
}
static uint64_t vol_f32(MRI *m) {
  start();
  for (int z = 0; z < m->depth; z++)
    for (int y = 0; y < m->height; y++)
      for (int x = 0; x < m->width; x++) val(fbits(MRIFvox(m, x, y, z)));
  return h;
}

struct Row { uintptr_t base; long k, j; };

// WS_QUIET set: the program's own output alone (golden.py)
static bool quiet() { return getenv("WS_QUIET") != NULL; }

static void dump(const char *stage, int ret, STRIP_PARMS *p, MRI_variables *v) {
  if (quiet()) return;
  printf("\nUNIT %s ret=%d\n", stage, ret);
  printf("UNIT parms hpf=%d T1=%d noT1=%d seedprior=%08x preweight=%08x preweightemp=%08x basinprior=%08x "
         "Tregion=%d cx=%d cy=%d cz=%d rb=%d nseeds=%d\n",
         (int)p->hpf, p->T1, p->noT1analysis, fbits(p->seedprior), fbits(p->preweight),
         fbits(p->preweightemp), fbits(p->basinprior), p->Tregion, p->cx, p->cy, p->cz, p->rb,
         p->nb_seed_points);
  for (int n = 0; n < p->nb_seed_points && n < 30; n++)
    printf("UNIT seed %d %d %d %d %d\n", n, p->seed_coord[n][0], p->seed_coord[n][1],
           p->seed_coord[n][2], p->seed_coord[n][3]);
  if (p->transform) {
    LTA *lta = (LTA *)p->transform->xform;
    start();
    for (int i = 0; i < 16; i++) val(fbits(lta->xforms[0].m_L->data[i]));
    printf("UNIT lta type=%d m_L=%016llx\n", p->transform->type, (unsigned long long)h);
    Freesurfer::AffineMatrix<float> T, A, B, C;
    A.Set(p->gca->prior_r_to_i__);
    B.Set(p->gca->mri_tal__->i_to_r__);
    C.Set(lta->xforms[0].m_L);
    T = A * B * C;
    start();
    for (int i = 0; i < 16; i++) val(fbits(T.mat[i]));
    printf("UNIT myTrans=%016llx\n", (unsigned long long)h);
  }
  if (p->mri_atlas_brain)
    printf("UNIT atlas brain=%016llx cer=%016llx cergw=%016llx\n",
           (unsigned long long)vol_f32(p->mri_atlas_brain),
           (unsigned long long)vol_f32(p->mri_atlas_cerebellum),
           (unsigned long long)vol_f32(p->mri_atlas_cerebellumgw));
  printf("UNIT src=%016llx orig=%016llx dims=%d,%d,%d\n", (unsigned long long)vol_u8(v->mri_src),
         (unsigned long long)vol_u8(v->mri_orig), v->width, v->height, v->depth);
  printf("UNIT var CSF=%d Imax=%d WM=%d,%d,%d,%d,%d,%d decision=%d scale=%08x\n", v->CSF_intensity,
         (int)v->Imax, v->WM_intensity, v->WM_VARIANCE, v->WM_HALF_MAX, v->WM_HALF_MIN, v->WM_MAX,
         v->WM_MIN, v->decision, fbits(v->scale));
  printf("UNIT cog %016llx %016llx %016llx rad=%016llx est=%lu gmin=%d,%d,%d,%d T1nbr=%ld\n",
         (unsigned long long)dbits(v->xCOG), (unsigned long long)dbits(v->yCOG),
         (unsigned long long)dbits(v->zCOG), (unsigned long long)dbits(v->rad_Brain),
         v->estimated_size, v->i_global_min, v->j_global_min, v->k_global_min, v->int_global_min,
         v->T1nbr);
  start();
  for (int k = 0; k < 256; k++) {
    val((uint64_t)v->tabdim[k]);
    val((uint64_t)v->sqrdim[k]);
    val((uint64_t)v->count[k]);
    val((uint8_t)v->intbasin[k]);
    val((uint64_t)v->gmnumber[k]);
  }
  printf("UNIT tables=%016llx\n", (unsigned long long)h);
  if (v->T1Table) {
    start();
    for (long n = 0; n < v->T1nbr; n++) bytes(v->T1Table[n], 6);
    printf("UNIT T1Table=%016llx\n", (unsigned long long)h);
  }
  if (v->Basin) {
    std::vector<Row> rows;
    for (long k = 0; k < v->depth; k++)
      for (long j = 0; j < v->height; j++) rows.push_back({(uintptr_t)v->Basin[k][j], k, j});
    std::sort(rows.begin(), rows.end(), [](const Row &a, const Row &b) { return a.base < b.base; });
    long ntype[256] = {0};
    start();
    for (long k = 0; k < v->depth; k++)
      for (long j = 0; j < v->height; j++)
        for (long i = 0; i < v->width; i++) {
          Cell *c = &v->Basin[k][j][i];
          ntype[c->type]++;
          if (!c->type && !c->next) continue;
          val((uint64_t)(i + v->width * (j + v->height * k)));
          val((uint8_t)c->type);
          if (!c->next) { val((uint8_t)0); continue; }
          uintptr_t q = (uintptr_t)c->next;
          auto it = std::upper_bound(rows.begin(), rows.end(), q,
                                     [](uintptr_t a, const Row &r) { return a < r.base; });
          bool cell = false;
          if (it != rows.begin()) {
            --it;
            if (q < it->base + (uintptr_t)v->width * sizeof(Cell)) {
              long ci = (long)((q - it->base) / sizeof(Cell));
              val((uint8_t)1);
              val((uint64_t)(ci + v->width * (it->j + v->height * it->k)));
              cell = true;
            }
          }
          if (!cell && q >= (uintptr_t)&v->intbasin[0] && q < (uintptr_t)&v->intbasin[256]) {
            val((uint8_t)3);
            val((uint8_t)(q - (uintptr_t)&v->intbasin[0]));
            cell = true;
          }
          if (!cell && shallow) {
            val((uint8_t)2);
          } else if (!cell) {
            BasinCell *b = (BasinCell *)c->next;
            val((uint8_t)2);
            val((uint8_t)b->depth);
            val((uint64_t)b->size);
            val((uint64_t)b->ambiguous);
            val(dbits(b->prior));
          }
        }
    printf("UNIT basin=%016llx", (unsigned long long)h);
    for (int t = 0; t < 16; t++)
      if (ntype[t]) printf(" t%d=%ld", t, ntype[t]);
    printf("\n");
  }
  fflush(stdout);
}
}  // namespace unit

static int ws_unit_hook(STRIP_PARMS *parms, MRI_variables *MRI_var) {
  unit::dump("start", 0, parms, MRI_var);
  fflush(stdout);
  fprintf(stdout, "\n*************************WATERSHED**************************");
  fprintf(stdout, "\nSorting...");
  if (!parms->noT1analysis && !parms->preweight) AnalyzeT1Volume(parms, MRI_var);
  unit::dump("t1", 0, parms, MRI_var);
  Allocation(MRI_var);
  unit::dump("alloc", 0, parms, MRI_var);
  int ret = Pre_CharSorting(parms, MRI_var);
  unit::dump("presort", ret, parms, MRI_var);
  if (ret == -1) return -1;
  fprintf(stdout, "\n      preflooding height equal to %d percent", parms->hpf);
  CharSorting(MRI_var);
  fprintf(stdout, "\ndone.");
  fprintf(stdout, "\nAnalyze...\n");
  Analyze(parms, MRI_var);
  fprintf(stdout, "\ndone.");
  unit::dump("analyze", 0, parms, MRI_var);
  fprintf(stdout, "\nPostAnalyze...");
  PostAnalyze(parms, MRI_var);
  fprintf(stdout, "done.\n");
  fflush(stdout);
  unit::shallow = true;
  unit::dump("post", 0, parms, MRI_var);
  return 0;
}

// the template deformation's state at the stage `stage` (build_unit.sh inserts the calls)
static void ws_unit_surf(const char *stage, STRIP_PARMS *parms, MRI_variables *v) {
  using namespace unit;
  if (quiet()) return;
  MRIS *m = v->mris;
  printf("\nUNIT S %s nv=%d", stage, m->nvertices);
  start();
  for (int k = 0; k < m->nvertices; k++) {
    val(fbits(m->vertices[k].x)); val(fbits(m->vertices[k].y)); val(fbits(m->vertices[k].z));
  }
  printf(" xyz=%016llx", (unsigned long long)h);
  start();
  for (int k = 0; k < m->nvertices; k++) {
    val(fbits(m->vertices[k].nx)); val(fbits(m->vertices[k].ny)); val(fbits(m->vertices[k].nz));
  }
  printf(" n=%016llx", (unsigned long long)h);
  start();
  if (!strcmp(stage, "local") || !strcmp(stage, "fit2"))
    for (int k = 0; k < m->nvertices; k++) val((int32_t)m->vertices[k].annotation);
  printf(" annot=%016llx", (unsigned long long)h);
  printf(" src=%016llx\n", (unsigned long long)vol_u8(v->mri_src));
  printf("UNIT S cog %016llx %016llx %016llx rad=%016llx CSF=%d WM=%d,%d val=%d\n",
         (unsigned long long)dbits(v->xCOG), (unsigned long long)dbits(v->yCOG),
         (unsigned long long)dbits(v->zCOG), (unsigned long long)dbits(v->rad_Brain),
         v->CSF_intensity, v->WM_MIN, v->WM_MAX, v->validation);
  for (int j = 0; j < 6; j++)
    printf("UNIT S region %d %d %d %d %d %d %d %d\n", j, v->CSF_intens[j], v->CSF_HALF_MAX[j],
           v->CSF_MAX[j], v->CSF_MIN[j], v->GM_MIN[j], v->GM_intensity[j], v->TRANSITION_intensity[j]);
  start();
  for (int k = 0; k < 256; k++) val((uint64_t)v->gmnumber[k]);
  printf("UNIT S gmnumber=%016llx\n", (unsigned long long)h);
  if (v->sphere) {
    Sphere *s = v->sphere;
    start();
    for (int k = 0; k < s->nvertices; k++) { val(fbits(s->vertices[k].val)); val(fbits(s->vertices[k].curv)); }
    printf("UNIT S sphere=%016llx", (unsigned long long)h);
    start();
    for (int k = 0; k < s->nvertices; k++) {
      val((int32_t)s->vertices[k].marked);
      val(fbits(s->vertices[k].x)); val(fbits(s->vertices[k].y)); val(fbits(s->vertices[k].z));
      val(fbits(s->vertices[k].odx)); val(fbits(s->vertices[k].odz)); val(fbits(s->vertices[k].mean));
    }
    printf(" values=%016llx\n", (unsigned long long)h);
  }
  MRIS *f[4] = {v->mris_curv, v->mris_var_curv, v->mris_dCOG, v->mris_var_dCOG};
  if (f[0]) {
    printf("UNIT S fields");
    for (int n = 0; n < 4; n++) {
      start();
      for (int k = 0; k < f[n]->nvertices; k++) val(fbits(f[n]->vertices[k].curv));
      printf(" %016llx", (unsigned long long)h);
    }
    printf("\n");
  }
  fflush(stdout);
}

int main(int argc, char *argv[]) { return ws_orig_main(argc, argv); }
