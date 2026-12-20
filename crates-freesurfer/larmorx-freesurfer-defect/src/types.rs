// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's structures and constants: `EDGE`, `FACE_DEFECT_LIST`, `DEFECT`,
//! `DEFECT_LIST` (`include/topo_parms.h`), `TOPOLOGY_PARMS` (`include/mrisurf.h` 1383-1410), the
//! vertex states and marks (`utils/mrisurf_defect.h` 29-30, `utils/mrisurf_defect.cpp` 402-436,
//! 7507, 9850-9851) and the search modes (`include/mrisurf.h` 1381-1383).

/// `GREEDY_SEARCH`: the default retessellation.
pub const GREEDY_SEARCH: i32 = 0;
/// `GENETIC_SEARCH` (`-ga`, `-optimize`, `-genetic`).
pub const GENETIC_SEARCH: i32 = 1;
/// `RANDOM_SEARCH` (`-random`).
pub const RANDOM_SEARCH: i32 = 2;

/// `KEEP_VERTEX`: a defect vertex the retessellation may use.
pub const KEEP_VERTEX: i8 = 0;
/// `DISCARD_VERTEX`: a defect vertex left out.
pub const DISCARD_VERTEX: i8 = 1;

/// `MARK_AMBIGUOUS_RETAIN` (= `MARK_RETAIN` = `MARK_AMBIGUOUS`).
pub const MARK_AMBIGUOUS: i32 = 1;
/// `MARK_AMBIGUOUS_DISCARD` (= `MARK_DISCARD`).
pub const MARK_DISCARD: i32 = 2;
/// `MARK_SEGMENTED`.
pub const MARK_SEGMENTED: i32 = 3;
/// `MARK_RETAIN`.
pub const MARK_RETAIN: i32 = MARK_AMBIGUOUS;

/// `AREA_THRESHOLD` (35, a `float`).
pub const AREA_THRESHOLD: f32 = 35.0;
/// `MIN_SPHERE_DIST` (`.01`, passed as a `float`).
pub const MIN_SPHERE_DIST: f32 = 0.01;
/// `MIN_ORIG_DIST` (`.75`, passed as a `float`).
pub const MIN_ORIG_DIST: f32 = 0.75;
/// `MAX_DEFECT_VERTICES`: the size of the segmentation's vertex list.
pub const MAX_DEFECT_VERTICES: usize = 900_000;
/// `MAX_DEFECTS`: the size of a `DEFECT_LIST`'s array.
pub const MAX_DEFECTS: usize = 25_000;
/// `MAX_INT_FACES`: the size of the ambiguous-face search's list.
pub const MAX_INT_FACES: usize = 100_000;

/// `EDGE`: two vertices, a length and a use count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edge {
    pub vno1: i32,
    pub vno2: i32,
    pub len: f32,
    pub used: i16,
}

/// `FACE_DEFECT_LIST`: for each face of the surface, the overlapping faces found with it (empty:
/// `nfaces` 0, no list).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceDefectList {
    pub faces: Vec<Vec<i32>>,
}

/// `DEFECT`: a defect's vertices (`nvertices` is `vertices.len()`; `status` as long, or empty where
/// FreeSurfer's pointer is `NULL`), its border, its convex hull, its edges and its statistics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Defect {
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
    pub cx: f32,
    pub cy: f32,
    pub cz: f32,
    pub area: f32,
    pub vertices: Vec<i32>,
    pub status: Vec<i8>,
    pub border: Vec<i32>,
    pub chull: Vec<i32>,
    pub edges: Vec<Edge>,
    pub vertex_trans: Vec<i32>,
    pub defect_number: i32,
    pub intersect: i32,
    pub optimal_mapping: i32,
    pub fitness: f32,
    pub white_mean: f32,
    pub white_sigma: f32,
    pub white_mean_ll: f32,
    pub gray_mean: f32,
    pub gray_sigma: f32,
    pub gray_mean_ll: f32,
    pub k1_mean: f32,
    pub k1_var: f32,
    pub k2_mean: f32,
    pub k2_var: f32,
    pub initial_face_ll: f32,
    pub initial_vertex_ll: f32,
    pub initial_curv_ll: f32,
    pub initial_qcurv_ll: f32,
    pub initial_mri_ll: f32,
    pub initial_unmri_ll: f32,
    pub final_face_ll: f32,
    pub final_vertex_ll: f32,
    pub final_curv_ll: f32,
    pub final_qcurv_ll: f32,
    pub final_mri_ll: f32,
    pub final_unmri_ll: f32,
}

impl Defect {
    /// `nvertices`.
    pub fn nvertices(&self) -> usize {
        self.vertices.len()
    }

    /// `nborder`.
    pub fn nborder(&self) -> usize {
        self.border.len()
    }

    /// `nchull`.
    pub fn nchull(&self) -> usize {
        self.chull.len()
    }

    /// Vertex `i` of the list `vertices` then `border` (FreeSurfer's loops over `nvertices +
    /// nborder`).
    pub fn vertex_or_border(&self, i: usize) -> i32 {
        if i < self.vertices.len() {
            self.vertices[i]
        } else {
            self.border[i - self.vertices.len()]
        }
    }
}

/// `DEFECT_LIST`: the defects in the order they were found (`ndefects` is `defects.len()`).
/// FreeSurfer's array holds `MAX_DEFECTS`; the segmentation checks the count (FS-1524).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefectList {
    pub defects: Vec<Defect>,
}

impl DefectList {
    /// `ndefects`.
    pub fn ndefects(&self) -> usize {
        self.defects.len()
    }
}

/// `TOPOLOGY_PARMS`, with `mris_fix_topology`'s initial values (its `main`; the fields it never
/// sets are 0 or `NULL`, a static structure).
#[derive(Clone, Debug, PartialEq)]
pub struct TopologyParms {
    pub max_patches: i32,
    pub max_unchanged: i32,
    pub niters: i32,
    pub genetic: i32,
    pub search_mode: i32,
    pub retessellation_mode: i32,
    pub vertex_eliminate: i32,
    pub initial_selection: i32,
    pub l_mri: f64,
    pub l_curv: f64,
    pub l_qcurv: f64,
    pub l_unmri: f64,
    pub volume_resolution: i32,
    pub keep: i32,
    pub edge_table: i32,
    /// `save_fname` (`None` for `NULL`).
    pub save_fname: Option<String>,
    pub defect_number: i32,
    pub verbose: i32,
    pub smooth: i32,
    pub r#match: i32,
    pub movie: i32,
    pub correct_defect: i32,
    pub check_surface_intersection: i32,
    pub optimal_mapping: i32,
}

impl Default for TopologyParms {
    /// `mris_fix_topology`'s `main` (lines 108-148).
    fn default() -> Self {
        TopologyParms {
            max_patches: 10,
            max_unchanged: 10,
            niters: -1,
            genetic: 0,
            search_mode: GREEDY_SEARCH,
            retessellation_mode: 0,
            vertex_eliminate: 0,
            initial_selection: 0,
            l_mri: 1.0,
            l_curv: 1.0,
            l_qcurv: 1.0,
            l_unmri: 1.0,
            volume_resolution: -1,
            keep: 0,
            edge_table: 0,
            save_fname: None,
            defect_number: -1,
            verbose: 0,
            smooth: 0,
            r#match: 0,
            movie: 0,
            correct_defect: -1,
            check_surface_intersection: 0,
            optimal_mapping: 0,
        }
    }
}

/// `TESSELLATED_PATCH` (`TP`): a retessellation's vertices (the inside ones first), faces and
/// edges, with their counts (FreeSurfer's lists may be longer than the counts in use), and its
/// fitness terms (each the mean log-likelihood; the second set weighted by area).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tp {
    pub vertices: Vec<i32>,
    pub nvertices: i32,
    pub ninside: i32,
    pub ndiscarded: i32,
    pub faces: Vec<i32>,
    pub nfaces: i32,
    pub edges: Vec<i32>,
    pub nedges: i32,
    pub face_ll: f32,
    pub vertex_ll: f32,
    pub curv_ll: f32,
    pub qcurv_ll: f32,
    pub mri_ll: f32,
    pub unmri_ll: f32,
    pub fll: f32,
    pub vll: f32,
    pub cll: f32,
    pub qcll: f32,
    pub mrill: f32,
    pub unmrill: f32,
}
