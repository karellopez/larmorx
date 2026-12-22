// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_watershed`'s state (`mri_watershed/mri_watershed.cpp` 129-405, 1407-1551): the
//! parameters the options set ([`StripParms`], `STRIP_PARMS`, `init_parms`), the variables of the
//! skull strip ([`MriVariables`], `MRI_variables`, `init_variables`) and the basin table's cells
//! ([`Cell`], [`BasinCell`]).
//!
//! The basin table (`Cell ***Basin`, one `Cell` per voxel: a type and an untyped `next` pointer
//! that points at another voxel's cell or at a `BasinCell`) is one flat vector of [`Cell`]s whose
//! `next` is a tagged index ([`Next`]): the voxel's index in the table or the index of a basin in
//! [`MriVariables::basins`]. FreeSurfer's `Coord` (three `unsigned short`) is `[u16; 3]`.

use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::transform::Transform;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::mris::Mris;

use super::validate::{Fields, Sphere};

/// `WM_CONST`: the white matter's value in a T1 volume.
pub const WM_CONST: i32 = 110;
/// `MAX_INT`: the percentage of the voxels below `Imax`.
pub const MAX_INT: f64 = 100.0;
/// `MAX_MASK_VOLUMES`: the most `-mask` volumes.
pub const MAX_MASK_VOLUMES: usize = 50;

/// A cell's `next`: nothing (`NULL`), another voxel's cell (its index in the table), a basin
/// (its index in [`MriVariables::basins`]) or an entry of `intbasin` (`intbasin + val`: the
/// value `val`, as `PostAnalyze` and its border search store it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Next {
    #[default]
    Null,
    Cell(u32),
    Basin(u32),
    Value(u8),
}

/// `Cell`: the voxel's type and `next`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub typ: u8,
    pub next: Next,
}

/// `BasinCell`: a basin's depth (`unsigned char`), size, ambiguous count and prior.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BasinCell {
    pub depth: u8,
    pub size: u64,
    pub ambiguous: u64,
    pub prior: f64,
}

/// `CreateBasinCell(val, size, ambiguous)`: the depth is `val` as `unsigned char`, the prior 0.
pub fn create_basin_cell(val: i32, size: u64, ambiguous: u64) -> BasinCell {
    BasinCell {
        depth: val as u8,
        size,
        ambiguous,
        prior: 0.0,
    }
}

/// `STRIP_PARMS`: what the options set (`init_parms`'s defaults in [`StripParms::new`]).
pub struct StripParms {
    pub template_deformation: i32,
    pub surf_dbg: i32,
    pub brainsurf: i32,
    pub surf: i32,
    pub label: i32,
    pub atlas: i32,
    pub seedprior: f32,
    pub preweight: f32,
    pub preweightemp: f32,
    pub basinprior: f32,
    pub tregion: i32,
    pub t1: i32,
    pub no_t1_analysis: i32,
    pub cx: i32,
    pub cy: i32,
    pub cz: i32,
    pub rb: i32,
    /// `surfname` (`None`: `NULL`).
    pub surfname: Option<String>,
    pub h_shk: i32,
    pub skull_type: i32,
    pub watershed_analyze: i32,
    pub threshold_analyze: i32,
    /// `seed_coord[30][4]`, kept growable: FreeSurfer's seeds found from the atlas are added past
    /// the user's (FS-1651 beyond 30).
    pub seed_coord: Vec<[i32; 4]>,
    pub nb_seed_points: i32,
    /// `hpf` (`unsigned char`).
    pub hpf: u8,
    pub manual_params: i32,
    pub manual_csf_max: i32,
    pub manual_transition_intensity: i32,
    pub manual_gm_intensity: i32,
    pub dark_iter: i32,
    pub use_sras: i32,
    pub keep_edits: i32,
    pub pre_edit_vol_name: Option<String>,
    pub post_edit_vol_name: Option<String>,
    pub new_with_keep_vol_name: Option<String>,
    pub mri_atlas_brain: Option<Mri>,
    pub mri_atlas_cerebellum: Option<Mri>,
    pub mri_atlas_cerebellumgw: Option<Mri>,
    pub gca: Option<Gca>,
    pub transform: Option<Transform>,
}

impl StripParms {
    /// `init_parms()`.
    pub fn new() -> StripParms {
        StripParms {
            template_deformation: 1,
            surf_dbg: 0,
            brainsurf: 0,
            surf: 0,
            label: 0,
            atlas: 0,
            seedprior: 0.0,
            preweight: 0.0,
            preweightemp: 0.0,
            basinprior: 0.0,
            tregion: 0,
            t1: 0,
            no_t1_analysis: 0,
            cx: -1,
            cy: 0,
            cz: 0,
            rb: -1,
            surfname: None,
            h_shk: 0,
            skull_type: 0,
            watershed_analyze: 1,
            threshold_analyze: 100,
            seed_coord: vec![[0; 4]; 30],
            nb_seed_points: 0,
            hpf: 25,
            manual_params: 0,
            manual_csf_max: 0,
            manual_transition_intensity: 0,
            manual_gm_intensity: 0,
            dark_iter: 10,
            use_sras: 0,
            keep_edits: 0,
            pre_edit_vol_name: None,
            post_edit_vol_name: None,
            new_with_keep_vol_name: None,
            mri_atlas_brain: None,
            mri_atlas_cerebellum: None,
            mri_atlas_cerebellumgw: None,
            gca: None,
            transform: None,
        }
    }

    /// `seed_coord[n]`, the table grown as needed.
    pub fn seed_mut(&mut self, n: usize) -> &mut [i32; 4] {
        if n >= self.seed_coord.len() {
            self.seed_coord.resize(n + 1, [0; 4]);
        }
        &mut self.seed_coord[n]
    }
}

impl Default for StripParms {
    fn default() -> Self {
        Self::new()
    }
}

/// `MRI_variables` (the fields the ported steps use; `init_variables`'s values in
/// [`MriVariables::new`]).
#[derive(Debug, Default)]
pub struct MriVariables {
    pub x_cog: f64,
    pub y_cog: f64,
    pub z_cog: f64,
    pub rad_brain: f64,
    pub xs_cog: f64,
    pub ys_cog: f64,
    pub zs_cog: f64,
    pub i_global_min: i32,
    pub j_global_min: i32,
    pub k_global_min: i32,
    pub int_global_min: i32,
    pub estimated_size: u64,
    pub main_basin_size: u64,
    pub brain_size: u64,
    pub basinnumber: u64,
    pub basinsize: u64,
    /// `mri_src`: the volume the watershed works on (the input's copy, weighted by the atlas).
    pub mri_src: Option<Mri>,
    /// `mri_dst`: the output's volume.
    pub mri_dst: Option<Mri>,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub imax: u8,
    pub wm_intensity: i32,
    pub wm_variance: i32,
    pub wm_half_max: i32,
    pub wm_half_min: i32,
    pub wm_max: i32,
    pub wm_min: i32,
    pub csf_intens: [i32; 6],
    pub csf_half_max: [i32; 6],
    pub csf_max: [i32; 6],
    pub csf_min: [i32; 6],
    pub gm_min: [i32; 6],
    pub gm_intensity: [i32; 6],
    pub transition_intensity: [i32; 6],
    pub csf_intensity: i32,
    pub gmnumber: Vec<u64>,
    /// `Basin[k][j][i]`: `i + width (j + height k)`; empty until `Allocation`.
    pub basin: Vec<Cell>,
    /// The `BasinCell`s `malloc`ed by `CreateBasinCell`, by the index a [`Next::Basin`] holds.
    pub basins: Vec<BasinCell>,
    pub intbasin: Vec<u8>,
    pub tabdim: Vec<u64>,
    pub sqrdim: Vec<u64>,
    pub count: Vec<u64>,
    /// `T1Table` (`None`: `NULL`).
    pub t1_table: Option<Vec<[u16; 3]>>,
    pub t1nbr: i64,
    pub decision: i32,
    pub scale: f32,
    pub atlas: i32,
    pub validation: i32,
    pub verbose_mode: i32,
    pub dark_iter: i32,
    /// `mris`: the surface.
    pub mris: Option<Mris>,
    /// `sphere`, `mris_curv`, `mris_var_curv`, `mris_dCOG`, `mris_var_dCOG` ([`Fields`]).
    pub sphere: Sphere,
    pub fields: Fields,
}

impl MriVariables {
    /// The surface (set by `read_geometry`).
    pub fn mris(&self) -> &Mris {
        self.mris.as_ref().expect("the surface")
    }

    /// The surface, to change.
    pub fn mris_mut(&mut self) -> &mut Mris {
        self.mris.as_mut().expect("the surface")
    }

    /// `init_variables(mri_with_skull)`: the input's dimensions, everything else 0 (`calloc`),
    /// `dark_iter` 10.
    pub fn new(mri_with_skull: &Mri) -> MriVariables {
        MriVariables {
            width: mri_with_skull.vg.width,
            height: mri_with_skull.vg.height,
            depth: mri_with_skull.vg.depth,
            gmnumber: vec![0; 256],
            intbasin: vec![0; 256],
            tabdim: vec![0; 256],
            sqrdim: vec![0; 256],
            count: vec![0; 256],
            dark_iter: 10,
            ..MriVariables::default()
        }
    }

    /// The basin table's index of voxel `(i, j, k)`.
    #[inline]
    pub fn cell_index(&self, i: i32, j: i32, k: i32) -> usize {
        (i as i64 + self.width as i64 * (j as i64 + self.height as i64 * k as i64)) as usize
    }

    /// The source volume (set from `MRIstripSkull` on).
    pub fn src(&self) -> &Mri {
        self.mri_src
            .as_ref()
            .expect("mri_src is set before the watershed")
    }

    /// The source volume, to change.
    pub fn src_mut(&mut self) -> &mut Mri {
        self.mri_src
            .as_mut()
            .expect("mri_src is set before the watershed")
    }
}
