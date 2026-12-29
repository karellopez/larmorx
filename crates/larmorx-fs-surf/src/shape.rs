// SPDX-License-Identifier: Apache-2.0
//! A surface being worked on ([`Shape`]): its vertices' positions and what a program measures on them, step after step
//! (`specs/freesurfer-surfio.md` §171).
//!
//! **In memory.** A triple per vertex is four floats side by side, so that a neighbour is one load of one place in memory
//! (three columns are three); a face's unit normal has its area beside it. The neighbours to three hops are one flat list
//! ([`Rings`]), the distances to them lists of the same places. The numbering is any: a file's, or one along a curve in space
//! ([`crate::mesh::Order`], [`Shape::arranged`]), which keeps the neighbours of a vertex near it in memory; the few sums that
//! depend on the order of the vertices go through the file's.

use std::collections::BTreeMap;
use std::sync::Arc;

use larmorx_fs_core::process::{BUILD_ROOT, Process, Stop};

use crate::average::Partly;
use crate::columns::Columns;
use crate::mesh::{Mesh, Order};
use crate::rings::Rings;
use crate::surface::Surface;

/// Three numbers of a vertex, and one more place: a position, a normal, a step.
pub type Four = [f32; 4];

/// The kinds of surface (§4): what the positions are.
pub mod form {
    /// A surface as it is.
    pub const SURFACE: i32 = 0;
    pub const PATCH: i32 = 1;
    pub const PLANE: i32 = 2;
    pub const ELLIPSOID: i32 = 3;
    pub const SPHERE: i32 = 4;
    pub const PARAMETERIZED_SPHERE: i32 = 5;
    pub const RIGID_BODY: i32 = 6;
    pub const SPHERICAL_PATCH: i32 = 7;
    pub const UNORIENTED_SPHERE: i32 = 8;
    pub const PIAL_SURFACE: i32 = 9;
}

/// The sets of positions beside the current one (§3, §25).
pub mod set {
    pub const ORIGINAL: i32 = 0;
    pub const TEMPORARY: i32 = 2;
    pub const CANONICAL: i32 = 3;
    pub const CURRENT: i32 = 4;
    pub const INFLATED: i32 = 5;
    pub const FLATTENED: i32 = 6;
    pub const PIAL: i32 = 7;
    pub const SECOND_TEMPORARY: i32 = 8;
    pub const WHITE: i32 = 9;
    pub const TARGET: i32 = 10;
    pub const LAYER_IV: i32 = 11;
}

/// Lengths of a surface's edges, one per place of its [`Rings`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Distances {
    /// The values; none when no vertex has distances.
    pub(crate) values: Option<Vec<f32>>,
    /// The vertices that have none though others do (ripped when they were made).
    pub(crate) without: Option<Vec<bool>>,
    /// The hops they were computed for (0: none).
    pub hops: i32,
}

impl Distances {
    /// Whether vertex `v` has distances.
    pub fn has(&self, v: usize) -> bool {
        self.values.is_some() && !self.without.as_ref().is_some_and(|w| w[v])
    }

    /// Every distance, by the places of the rings.
    pub fn values(&self) -> Option<&[f32]> {
        self.values.as_deref()
    }
}

/// A surface's numbers as a whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    /// The faces' area, the positive part where faces have a sign (`total_area`), mm².
    pub area: f32,
    /// The area kept as the original one (`orig_area`).
    pub original_area: f32,
    /// The area of the faces turned inside out, and their original area.
    pub negative_area: f32,
    pub negative_original_area: f32,
    /// The mean area of a vertex, the mean distance between neighbours and its deviation.
    pub vertex_area: f64,
    pub distance: f64,
    pub distance_deviation: f64,
}

/// The box around the vertices.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box3 {
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub centre: [f32; 3],
}

/// A surface being worked on.
#[derive(Clone, Debug)]
pub struct Shape {
    pub mesh: Arc<Mesh>,
    pub rings: Arc<Rings>,
    /// The file's numbering, when the shape has another.
    pub(crate) order: Option<Arc<Order>>,
    /// What the positions are ([`form`]; `status`), and the original ones.
    pub kind: i32,
    pub original_kind: i32,
    /// Marked a patch, whatever the kind.
    pub patch: bool,
    /// Neighbours far away were chosen ([`crate::sample`]; `vtotalsMightBeTooBig`).
    pub sampled: bool,
    /// The file's faces are pairs that make quadrangles.
    pub quadrangles: bool,
    /// A sphere's radius, mm.
    pub radius: f64,
    /// The neighbours in use and known, in hops (`nsize`, `max_nsize`).
    pub hops: i32,
    pub hops_known: i32,
    /// The mean number of neighbours in use (`avg_nbrs`).
    pub mean_neighbours: f32,
    /// The vertices' positions.
    pub at: Vec<Four>,
    /// Their unit normals.
    pub normal: Vec<Four>,
    /// Their areas, a third of their faces', and the original ones (mm²).
    pub area: Vec<f32>,
    pub original_area: Vec<f32>,
    /// On the border of what was ripped; turned over, in a plane.
    pub border: Vec<bool>,
    pub inverted: Vec<bool>,
    /// The faces' unit normals and, beside them, their areas (below 0: inside out).
    pub face: Vec<Four>,
    pub face_original_area: Vec<f32>,
    /// The faces' angles and the original ones, when a program computed them (0 otherwise). They stay those of the place where
    /// [`Shape::measure_triangles`] was last asked for: other measures and moves leave them, a projection onto a sphere turns the
    /// signs of the faces it turns round.
    pub angle: Option<Vec<[f32; 3]>>,
    pub original_angle: Option<Vec<[f32; 3]>>,
    /// The distances to the neighbours, and the original ones.
    pub distance: Distances,
    pub original_distance: Distances,
    pub totals: Totals,
    pub bounds: Box3,
    /// The threads the measures may use; the results are the same for every count.
    pub threads: usize,
    /// The distances are those of the present places but nobody worked them out: an energy does so on its way ([`Shape::measure_for_look`]).
    pub(crate) pending: bool,
    /// A list of distances no longer wanted, for the next.
    pub(crate) spare: Option<Vec<f32>>,
    pub(crate) sets: BTreeMap<i32, Vec<Four>>,
    pub(crate) ripped: Option<Vec<bool>>,
    pub(crate) ripped_faces: Option<Vec<bool>>,
    /// How the averages go through the vertices that take part.
    pub(crate) partly: Partly,
}

/// The columns as fours.
pub fn fours(c: &Columns) -> Vec<Four> {
    c.triples().map(|[x, y, z]| [x, y, z, 0.0]).collect()
}

/// The fours as columns.
pub fn columns(f: &[Four]) -> Columns {
    Columns::from_triples(f.iter().map(|p| [p[0], p[1], p[2]]))
}

impl Shape {
    /// A shape of a mesh at these positions with nothing measured: the neighbours to three hops known, one in use.
    pub fn new(mesh: Arc<Mesh>, at: Vec<Four>, threads: usize) -> Shape {
        let rings = Rings::new(&mesh, threads);
        Shape::with(mesh, rings, at, threads)
    }

    /// A shape whose neighbours nobody will ask for: to be moved, scaled, measured by its box.
    pub fn bare(mesh: Arc<Mesh>, at: Vec<Four>) -> Shape {
        let rings = Rings::none(mesh.vertices());
        Shape::with(mesh, rings, at, 1)
    }

    /// The shape of a surface with nothing measured; what its file took out is ripped, and it is a patch then.
    pub fn of(s: &Surface, threads: usize) -> Shape {
        Shape::with_neighbours(s, 3, threads)
    }

    /// The same with the neighbours to `hops` hops alone: for a program that measures no distances and asks for no farther ones.
    pub fn with_neighbours(s: &Surface, hops: u8, threads: usize) -> Shape {
        let rings = Rings::within_hops(&s.mesh, hops, threads);
        let mut shape = Shape::with(s.mesh.clone(), rings, fours(&s.position), threads);
        shape.quadrangles = s.kind == crate::kind::QUADRANGLE;
        if let Some(r) = &s.ripped {
            if r.cuts() {
                shape.patch = true;
                shape.kind = form::PLANE;
            }
            let flags = |r: &[i8]| Some(r.iter().map(|&r| r != 0).collect());
            shape.ripped = flags(&r.vertices);
            shape.ripped_faces = flags(&r.faces);
        }
        shape
    }

    /// The shape of a surface that was read, with all that FreeSurfer's reading computes.
    pub fn measured(p: &mut Process, s: &Surface, threads: usize) -> Result<Shape, Stop> {
        let mut shape = Shape::of(s, threads);
        shape.measure(p)?;
        shape.find_rings(p)?;
        Ok(shape)
    }

    /// Three hops known, one in use, as a read leaves a surface; a vertex that was taken out keeps it at one.
    pub(crate) fn find_rings(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.ripped.as_ref().is_some_and(|r| r.contains(&true)) {
            return Ok(());
        }
        self.set_hops(p, 3)?;
        self.reset_hops(p, 1)
    }

    fn with(mesh: Arc<Mesh>, rings: Rings, at: Vec<Four>, threads: usize) -> Shape {
        let rings = Arc::new(rings);
        let (n, f) = (mesh.vertices(), mesh.faces().len());
        assert_eq!(at.len(), n, "a position per vertex");
        let mut s = Shape {
            mesh,
            rings,
            order: None,
            kind: form::SURFACE,
            original_kind: 0,
            patch: false,
            sampled: false,
            quadrangles: false,
            radius: 0.0,
            hops: 1,
            hops_known: 1,
            mean_neighbours: 0.0,
            at,
            normal: vec![[0.0; 4]; n],
            area: vec![0.0; n],
            original_area: vec![-1.0; n],
            border: vec![false; n],
            inverted: vec![false; n],
            face: vec![[0.0; 4]; f],
            face_original_area: vec![0.0; f],
            angle: None,
            original_angle: None,
            distance: Distances::default(),
            original_distance: Distances::default(),
            totals: Totals::default(),
            bounds: Box3::default(),
            threads: threads.max(1),
            pending: false,
            spare: None,
            sets: BTreeMap::new(),
            ripped: None,
            ripped_faces: None,
            partly: Partly::default(),
        };
        s.count_neighbours();
        s
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.at.len()
    }

    /// Whether any vertex was taken out.
    pub fn any_ripped(&self) -> bool {
        self.ripped.as_ref().is_some_and(|r| r.contains(&true))
    }

    /// Whether vertex `v` was taken out.
    #[inline(always)]
    pub fn is_ripped(&self, v: usize) -> bool {
        self.ripped.as_ref().is_some_and(|r| r[v])
    }

    /// Whether face `f` was taken out.
    #[inline(always)]
    pub fn is_face_ripped(&self, f: usize) -> bool {
        self.ripped_faces.as_ref().is_some_and(|r| r[f])
    }

    /// Takes vertex `v` out.
    pub fn rip(&mut self, v: usize) {
        let n = self.vertices();
        self.ripped.get_or_insert_with(|| vec![false; n])[v] = true;
    }

    /// Takes face `f` out.
    pub fn rip_face(&mut self, f: usize) {
        let n = self.face.len();
        self.ripped_faces.get_or_insert_with(|| vec![false; n])[f] = true;
    }

    /// The vertices in the file's order.
    pub fn in_file_order(&self) -> impl Iterator<Item = usize> + '_ {
        let new = self.order.as_ref().map(|o| o.new_of());
        (0..self.vertices()).map(move |v| new.map_or(v, |n| n[v] as usize))
    }

    /// Where the file's vertex `v` stands.
    pub fn place_of(&self, v: usize) -> usize {
        self.order.as_ref().map_or(v, |o| o.new_of()[v] as usize)
    }

    /// Vertex `v`'s number in the file.
    pub(crate) fn file_number(&self, v: usize) -> u32 {
        self.order.as_ref().map_or(v as u32, |o| o.old_of()[v])
    }

    /// A set of positions beside the current one ([`set`]), zeros before it was saved.
    pub fn positions(&self, which: i32) -> std::borrow::Cow<'_, [Four]> {
        match self.sets.get(&which) {
            Some(s) => s.into(),
            None => vec![[0.0; 4]; self.vertices()].into(),
        }
    }

    /// The shape with its vertices numbered by `order` (of the file's numbering), every number the same.
    #[must_use]
    pub fn arranged(&self, order: Arc<Order>) -> Shape {
        assert!(self.order.is_none(), "the shape is in the file's order");
        let mut s = self.clone();
        s.mesh = Arc::new(self.mesh.renumbered(&order));
        s.rings = Arc::new(self.rings.renumbered(&order));
        s.permute(&|c| order.arranged(c), &|c| order.arranged(c), &|c| {
            order.arranged(c)
        });
        let rings = (&*self.rings, &*s.rings);
        s.spare = None;
        s.distance = self.distance.moved(rings.0, rings.1, order.old_of());
        s.original_distance = self
            .original_distance
            .moved(rings.0, rings.1, order.old_of());
        s.order = Some(order);
        s
    }

    /// The shape in the file's order again.
    #[must_use]
    pub fn restored(&self) -> Shape {
        let Some(order) = self.order.clone() else {
            return self.clone();
        };
        let back = order.inverse();
        let mut s = self.clone();
        s.mesh = Arc::new(self.mesh.renumbered(&back));
        s.rings = Arc::new(self.rings.renumbered(&back));
        s.permute(&|c| order.restored(c), &|c| order.restored(c), &|c| {
            order.restored(c)
        });
        s.distance = self.distance.moved(&self.rings, &s.rings, back.old_of());
        s.original_distance = self
            .original_distance
            .moved(&self.rings, &s.rings, back.old_of());
        s.order = None;
        s
    }

    fn permute(
        &mut self,
        fours: &dyn Fn(&[Four]) -> Vec<Four>,
        floats: &dyn Fn(&[f32]) -> Vec<f32>,
        flags: &dyn Fn(&[bool]) -> Vec<bool>,
    ) {
        for v in [&mut self.at, &mut self.normal]
            .into_iter()
            .chain(self.sets.values_mut())
        {
            *v = fours(v);
        }
        for v in [&mut self.area, &mut self.original_area] {
            *v = floats(v);
        }
        for v in [&mut self.border, &mut self.inverted]
            .into_iter()
            .chain(self.ripped.as_mut())
        {
            *v = flags(v);
        }
    }
}

impl Distances {
    /// The lists in another numbering's places.
    fn moved(&self, from: &Rings, to: &Rings, old_of: &[u32]) -> Distances {
        let values = self.values.as_ref().map(|v| {
            let mut out = Vec::with_capacity(v.len());
            for &old in old_of {
                let old = old as usize;
                out.extend_from_slice(&v[from.start[old] as usize..from.start[old + 1] as usize]);
            }
            debug_assert_eq!(out.len(), to.items.len());
            out
        });
        Distances {
            values,
            without: self
                .without
                .as_ref()
                .map(|w| old_of.iter().map(|&v| w[v as usize]).collect()),
            hops: self.hops,
        }
    }
}

/// FreeSurfer's failed assertion at `line` of `file`.
pub(crate) fn failed(p: &mut Process, file: &str, line: i32, test: &str) -> Stop {
    p.assert_failed(
        format!("{BUILD_ROOT}/utils/{file}").as_bytes(),
        line,
        test.as_bytes(),
    )
}
