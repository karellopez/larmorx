// SPDX-License-Identifier: Apache-2.0
//! The registration of two images (`specs/freesurfer-robust.md` §16): their common grid, the first guess, the
//! pyramids, the iterations in the space half-way between them, from the coarsest level to the finest, and
//! the search for the saturation.

use std::cell::Cell;

use larmorx_core::defects::{FS_1063, FS_1068, FS_1069, FS_1073, FS_1842, FS_1846};
use larmorx_core::math::{Libm, acos};
use larmorx_core::vnl_fixed::{det4, inverse3};
use larmorx_core::vnl_matrix::matlab_print_long;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;

use super::images::{background, covering, halved, kept_header as header, mapped, scale, scaled};
use super::matrices::{
    IDENTITY, M4, affine_distance_squared, applied, block, complain, end, fixed, half, inverse,
    long, of_matrix, polar, polar2, product, rigid_distance_squared, say, short, to_matrix, to_vnl,
};
use super::models::{Model, Shape};
use super::moments::{centroid, orientation};
use super::powell::Start;
use super::step::{Rest, Settings, step};

/// How the difference of two images is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    /// The robust one: iterations of [`step`].
    Robust,
    /// Plain least squares, by the same iterations.
    LeastSquares,
    /// One of those that Powell's method minimizes.
    Powell(super::powell::Measure),
}

/// What more than the transform is wanted of a registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Transform,
    /// How much of the image's middle its last step leaves out.
    Check,
    /// Each voxel's weight in it.
    Weights,
    Both,
}

/// How the numbers of standard output are printed: C++'s stream keeps what Powell's method has set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digits {
    /// Six digits.
    Six,
    Fourteen,
    /// Fourteen after the point.
    Fixed,
}

impl Digits {
    /// Fourteen digits from now on.
    pub fn fourteen(self) -> Digits {
        match self {
            Digits::Fixed => Digits::Fixed,
            _ => Digits::Fourteen,
        }
    }
}

/// The settings of a registration.
#[derive(Clone, Debug)]
pub struct Options {
    pub shape: Shape,
    /// The images' ratio is looked for too.
    pub intensity: bool,
    /// ... and nothing else.
    pub intensity_only: bool,
    pub symmetric: bool,
    pub double: bool,
    pub cost: Cost,
    pub saturation: f64,
    /// The share of the voxels that the search for the saturation lets go.
    pub limit: f64,
    pub subsample: i32,
    pub smallest: i32,
    pub largest: i32,
    /// The iterations at the finest level; below 0 as many as elsewhere.
    pub highest: i32,
    pub verbose: i32,
    /// The first guess: the centres of mass (or, with `axes`, the principal axes too), else the headers.
    pub centres: bool,
    pub axes: bool,
    pub sizes: bool,
    pub debug: Option<String>,
    pub threads: usize,
    /// Powell's tolerance.
    pub tolerance: f64,
    pub digits: Cell<Digits>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            shape: Shape::Rigid,
            intensity: false,
            intensity_only: false,
            symmetric: true,
            double: false,
            cost: Cost::Robust,
            saturation: -1.0,
            limit: 0.16,
            subsample: -1,
            smallest: -1,
            largest: -1,
            highest: -1,
            verbose: 1,
            centres: true,
            axes: false,
            sizes: false,
            debug: None,
            threads: 1,
            tolerance: 1e-5,
            digits: Cell::new(Digits::Six),
        }
    }
}

impl Options {
    /// A number as standard output shows it now.
    pub fn number(&self, v: f64) -> String {
        let format = match self.digits.get() {
            Digits::Six => return short(v),
            Digits::Fourteen => "%.14g",
            Digits::Fixed => "%.14f",
        };
        String::from_utf8_lossy(&crate::text::doubles(format, &[v])).into_owned()
    }

    pub(super) fn model(&self, flat: bool) -> Model {
        let second = matches!(self.cost, Cost::Powell(_));
        // (Powell's method knows no transform of nothing: it takes the affine one)
        let shape = match self.shape {
            Shape::Nothing if second => Shape::Affine,
            shape => shape,
        };
        Model {
            shape,
            flat,
            second,
        }
    }

    pub(super) fn settings(&self, flat: bool) -> Settings {
        Settings {
            model: self.model(flat),
            intensity: self.intensity,
            robust: self.cost == Cost::Robust,
            saturation: self.saturation,
            subsample: self.subsample,
            double: self.double,
            verbose: self.verbose,
            threads: self.threads,
        }
    }
}

/// The two images on their grid.
pub struct Images {
    pub source: Mri,
    pub target: Mri,
    /// From each image's voxels to those of the image it was made from.
    pub back: [M4; 2],
    /// One of the two was made anew.
    pub changed: bool,
    pub flat: bool,
    /// The levels below the finest one, for each image.
    levels: Option<Pyramid>,
    centres: Option<[[f64; 3]; 2]>,
    /// The last step of the search for the saturation, where no other follows it.
    searched: Option<Found>,
    /// Their principal axes are too far from each other to start from.
    unlike: bool,
}

struct Pyramid {
    /// The halvings before the finest level that is used.
    skipped: i32,
    /// From level 1 on (level 0 is the image itself where nothing is skipped).
    coarser: Vec<[Mri; 2]>,
}

/// What the iterations found.
pub struct Found {
    pub transform: M4,
    pub ratio: f64,
    pub converged: bool,
    /// The two maps into the space half-way between the images.
    pub halves: Option<[M4; 2]>,
    /// The weights of the last step, and the target's map of that step into their space.
    pub weights: Option<(Mri, M4)>,
    pub check: f64,
    /// The half-way space's grid of a registration by Powell's method.
    pub grid: Option<Mri>,
}

/// The new parameters of FreeSurfer's model from a list one longer than it takes (FS-1063, FS-1073).
pub(super) fn set_longer(p: &mut Process, q: &mut [f64], count: usize) {
    // (glibc's sizes of the two lists)
    let class = |n: usize| ((8 * n + 23) & !15).max(32);
    if class(count) != class(count + 1) || count < 2 {
        p.note(&FS_1063, "the parameters found");
        return;
    }
    if p.mode().reproduce() {
        p.note(&FS_1073, "FreeSurfer's: the first two parameters lost");
        q[0] = f64::from_bits(0x0000_5555_5555_5000);
        q[1] = 0.0;
    } else {
        p.note(&FS_1073, "the parameters found");
    }
}

/// A new matrix of the library's, or none.
fn made<T>(m: Returned<T>) -> Option<T> {
    match m {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// From the voxels of one image to those of another by their headers.
pub fn between(p: &mut Process, from: &Mri, to: &Mri) -> Result<M4, Stop> {
    match p.mri_get_voxel_to_voxel_xform(from, to)? {
        Some(m) => Ok(of_matrix(&m)),
        None => Err(Stop::Exit(1)),
    }
}

/// `setSourceAndTarget(S, T, keeptype)`: the two images on one grid of cubes, `guess` the transform that is
/// known already.
pub fn prepare(
    p: &mut Process,
    [source, target]: [&Mri; 2],
    keep: bool,
    guess: Option<&M4>,
    o: &Options,
) -> Result<Images, Stop> {
    let told = o.verbose >= 1;
    if told {
        let word = if keep { "TRUE" } else { "FALSE" };
        say(
            p,
            &format!("Registration::setSourceAndTarget(MRI s, MRI t, keeptype = {word} )"),
        );
    }
    let keep = keep && source.kind == target.kind;
    // (a plane may become a volume on the common grid; its transform stays one of the plane)
    let flat = source.geom.depth == 1 || target.geom.depth == 1;
    if told {
        let how = if keep {
            "keeping type "
        } else {
            "ensure both FLOAT (3)"
        };
        let (s, t) = (source.kind, target.kind);
        say(
            p,
            &format!("   Type Source : {s}  Type Target : {t}  {how}"),
        );
    }
    let mut back = [IDENTITY; 2];
    let mut changed = false;
    let v2v = match guess {
        Some(m) => *m,
        None => between(p, source, target)?,
    };
    let mut first = None;
    if let Some(order) = axes(p, &v2v)? {
        let [x, y, z] = order;
        say(
            p,
            &format!("   Reordering axes in mov to better fit dst... ( {x} {y} {z} )"),
        );
        let mut turned = made(p.mri_reorder(source, None, order)?).ok_or(Stop::Exit(1))?;
        if let Some(name) = &o.debug {
            say(
                p,
                &format!("   Writing reordered source as {name}-mriS-reorder.mgz"),
            );
            p.write_named(&mut turned, format!("{name}-mriS-reorder.mgz").as_bytes())?;
        }
        changed = true;
        back[0] = product(&back[0], &between(p, &turned, source)?);
        let now = match guess {
            Some(m) => product(&product(&inverse(&back[1]), m), &back[0]),
            None => between(p, &turned, target)?,
        };
        let det = det4(&now);
        say(p, &format!(" Determinant after swap : {}", short(det)));
        if o.symmetric && det < 0.0 {
            say(p, &format!("ERROR: vox2vox det: {} < 0", short(det)));
            p.put_out(matlab_print_long(&to_vnl(&now), "v2v").as_bytes());
            say(p, "       Symmetry does not work with flipped volumes.");
            say(p, "       Make sure volumes are in same voxel orientation.");
            say(p, "       Or run with --nosym flag.");
            return Err(Stop::Exit(1));
        }
        first = Some(turned);
    }
    let source = first.as_ref().unwrap_or(source);
    // the cubes of the coarser image's smallest side
    let smallest = |m: &Mri| {
        let g = &m.geom;
        let mut side = g.xsize.abs();
        for (n, other) in [(2, g.ysize), (g.depth, g.zsize)] {
            if n > 1 && other.abs() < side {
                side = other.abs();
            }
        }
        side
    };
    let (s, t) = (smallest(source), smallest(target));
    let size = if t > s { t } else { s };
    let mut extents = [covering(p, source, size), covering(p, target, size)];
    if o.symmetric {
        let [s, t] = extents;
        extents = [[0, 1, 2].map(|k| s[k].max(t[k])); 2];
    }
    if told {
        for (name, m) in [("Mov", source), ("Dst", target)] {
            let g = &m.geom;
            let [x, y, z] = [g.xsize, g.ysize, g.zsize].map(|v| short(f64::from(v)));
            let (w, h, d) = (g.width, g.height, g.depth);
            say(
                p,
                &format!("   {name}: ({x}, {y}, {z})mm  and dim ({w}, {h}, {d})"),
            );
        }
        let size = short(f64::from(size));
        say(p, &format!("   Asserting both images: {size}mm isotropic "));
    }
    let mut on_grid = Vec::with_capacity(2);
    for (k, (name, m)) in [("Mov", source), ("Dst", target)].into_iter().enumerate() {
        if !needs(m, keep, size, extents[k]) {
            if told {
                say(p, &format!("    - no {name} reslice necessary"));
            }
            on_grid.push(m.clone());
            continue;
        }
        if told {
            say(p, &format!("    - reslicing {name} ..."));
        }
        let (mut new, by) = resliced(p, m, keep, size, extents[k], o)?;
        changed |= by.is_some();
        let by = by.unwrap_or(IDENTITY);
        back[k] = product(&back[k], &by);
        if let Some(debug) = &o.debug {
            say(p, &format!("   Reslice {name} Matrix: "));
            for row in by {
                say(p, &row.map(short).join(" "));
            }
            let (long, letter) = [("source", 'S'), ("target", 'T')][k];
            let file = format!("{debug}-mri{letter}-resample.mgz");
            say(p, "");
            say(p, &format!("   Writing resampled {long} as {file}"));
            p.write_named(&mut new, file.as_bytes())?;
        }
        on_grid.push(new);
    }
    if p.mode().reproduce() {
        // (a copy of an image loses what says how it goes on outside)
        for new in &mut on_grid {
            new.outside_val = 0.0;
        }
    }
    let [source, target]: [Mri; 2] = on_grid.try_into().map_err(|_| Stop::Exit(1))?;
    for (m, short_name, option) in [(&source, "src", "mov"), (&target, "trg", "dst")] {
        let suspected = background(p, m, o.threads)?;
        if f64::from(suspected) != m.outside_val {
            let outside = short(m.outside_val);
            let suspected = short(f64::from(suspected));
            say(
                p,
                &format!(
                    "    - WARNING: {short_name} mri outside_val = {outside}  but suspected background: {suspected}"
                ),
            );
            say(
                p,
                &format!(
                    "               If background is black or darkgray, ignore this. If white, pass --whitebg{option}"
                ),
            );
        }
    }
    if o.shape == Shape::Nothing && !o.intensity {
        p.error_exit(
            codes::BAD_PARM,
            b"Registration::setTransformation please specify either --iscale or a transformation model\n",
        )?;
    }
    if o.verbose > 1 {
        say(p, " DONE setSourceAndTarget ");
    }
    Ok(Images {
        source,
        target,
        back,
        changed,
        flat,
        levels: None,
        centres: None,
        searched: None,
        unlike: false,
    })
}

/// Which axis of the target each axis of the source follows best (from 1, below 0 backwards).
fn axes(p: &mut Process, m: &M4) -> Result<Option<[i32; 3]>, Stop> {
    let signed = |r: usize, c: usize| {
        let place = r as i32 + 1;
        if m[r][c] < 0.0 { -place } else { place }
    };
    let mut to = [0, 1, 2].map(|c| {
        let v = [0, 1, 2].map(|r: usize| m[r][c].abs());
        let mut r = 0;
        if v[1] > v[0] {
            r = 1;
        }
        if v[2] > v[0] && v[2] > v[1] {
            r = 2;
        }
        signed(r, c)
    });
    let [x, y, z] = to.map(i32::abs);
    let clear = x * y * z == 6;
    if !clear {
        say(
            p,
            "  Registration::reorientSource: reorder not clear, solving conflict ...",
        );
        p.put_out(long(m, "v2v").as_bytes());
        let keep = |k: usize| signed(k, k);
        if x == 2 && y == 1 {
            to[2] = keep(2);
        } else if x == 3 && z == 1 {
            to[1] = keep(1);
        } else if y == 3 && z == 2 {
            to[0] = keep(0);
        } else {
            to = [0, 1, 2].map(keep);
        }
    }
    Ok((!clear || to != [1, 2, 3]).then_some(to))
}

/// Whether an image has to be made anew to be of floats (unless its type stays) and on the grid.
fn needs(m: &Mri, keep: bool, size: f32, extent: [i32; 3]) -> bool {
    let g = &m.geom;
    let flat = g.depth == 1;
    let sides = [g.xsize, g.ysize, if flat { g.ysize } else { g.zsize }];
    let near = |v: f32| f64::from((v - size).abs()) < 0.0001;
    let kept = keep || m.kind == types::FLOAT;
    !(kept && sides.into_iter().all(near) && [g.width, g.height, g.depth] == extent)
}

/// `makeConform`: the image with floats (unless its type stays) on a grid of cubes, and the way back to its
/// own voxels where that changed them.
fn resliced(
    p: &mut Process,
    m: &Mri,
    keep: bool,
    size: f32,
    extent: [i32; 3],
    o: &Options,
) -> Result<(Mri, Option<M4>), Stop> {
    let told = o.verbose > 1;
    if told {
        say(p, "     - will resample image or adjust type");
    }
    let least = covering(p, m, size);
    if told {
        let [w, h, d] = least;
        say(p, &format!("     - conform dim: {w} {h} {d}"));
    }
    for (k, axis) in ["xdim", "ydim", "zdim"].iter().enumerate() {
        if extent[k] < least[k] {
            let what =
                format!("Registration::makeConform specified {axis} too small to cover image");
            return Err(end(p, &what));
        }
    }
    let [w, h, d] = extent;
    let g = &m.geom;
    let flat = g.depth == 1;
    let mut grid = p.mri_alloc_header(w, h, d, types::FLOAT, 1)?;
    p.mri_copy_header(m, Some(&mut grid))?;
    (grid.geom.width, grid.geom.height, grid.geom.depth) = (w, h, d);
    (grid.imnr0, grid.imnr1) = (1, d);
    (grid.thick, grid.ps) = (size, size);
    (grid.geom.xsize, grid.geom.ysize) = (size, size);
    if !flat {
        grid.geom.zsize = size;
    }
    let ends = |n: i32| (-(n / 2) as f32, (n / 2) as f32);
    (grid.xstart, grid.xend) = ends(w);
    (grid.ystart, grid.yend) = ends(h);
    (grid.zstart, grid.zend) = ends(d);
    p.reinit_cache(&mut grid.geom)?;
    let mut from = m.clone();
    if m.kind != types::FLOAT && !keep {
        say(
            p,
            &format!(
                "       -- changing data type from {} to 3 (noscale = 0)...",
                m.kind
            ),
        );
        match p.mri_seq_change_type(&mut from, types::FLOAT, 0.0, 0.999, 0)? {
            Some(new) => from = new,
            None => {
                say(p, "ERROR: MRISeqchangeType");
                return Err(Stop::Exit(1));
            }
        }
    }
    let far = |a: f32, b: f32| f64::from((a - b).abs()) > 1e-5;
    let moved = far(g.xsize, grid.geom.xsize)
        || far(g.ysize, grid.geom.ysize)
        || far(g.zsize, grid.geom.zsize)
        || [g.width, g.height, g.depth] != extent;
    if !moved {
        complain(
            p,
            "makeIsotropic WARNING: not different enough, won't reslice!",
        );
        return Ok((from, None));
    }
    let by = p
        .mri_get_resample_matrix(&from, &grid)?
        .ok_or(Stop::Exit(1))?;
    for (name, v) in [("Original :", m), ("Resampled:", &grid)] {
        let g = &v.geom;
        let [x, y, z] = [g.xsize, g.ysize, g.zsize].map(|v| short(f64::from(v)));
        let (w, h, d) = (g.width, g.height, g.depth);
        say(
            p,
            &format!("       -- {name} ({x}, {y}, {z})mm and ({w}, {h}, {d}) voxels."),
        );
    }
    say(p, "       -- Reslicing using cubic bspline ");
    let Some(new) =
        crate::regrid::onto(p, &from, &grid, sample_type::CUBIC_BSPLINE, 0.0, o.threads)?
    else {
        return Err(end(p, "makeIsotropic: MRIresample did not return MRI"));
    };
    Ok((new, Some(of_matrix(&by))))
}

/// The first guess for two images that are on their grid.
pub(super) fn first_guess(
    p: &mut Process,
    [source, target]: [&Mri; 2],
    o: &Options,
) -> Result<M4, Stop> {
    let mut images = Images {
        source: source.clone(),
        target: target.clone(),
        back: [IDENTITY; 2],
        changed: false,
        flat: false,
        levels: None,
        centres: None,
        searched: None,
        unlike: false,
    };
    images.guess(p, None, o)
}

/// The smallest side of a level's images that is still registered.
const SMALLEST: i32 = 16;

impl Images {
    /// An image's transform, known in the voxels it was read with, on the grid.
    pub fn on_grid(&self, m: &M4) -> M4 {
        if self.changed {
            product(&product(&inverse(&self.back[1]), m), &self.back[0])
        } else {
            *m
        }
    }

    /// The first guess (§16.2).
    fn guess(&mut self, p: &mut Process, known: Option<&M4>, o: &Options) -> Result<M4, Stop> {
        if let Some(m) = known {
            return Ok(self.on_grid(m));
        }
        let told = o.verbose >= 1;
        if told {
            say(p, "   - computing centroids ");
        }
        let centres = match self.centres {
            Some(c) => c,
            None => [centroid(p, &self.source)?, centroid(p, &self.target)?],
        };
        self.centres = Some(centres);
        let [s, t] = centres;
        if o.verbose > 1 {
            for (name, [x, y, z]) in [("S", s), ("T", t)] {
                let [x, y, z] = [x, y, z].map(short);
                say(p, &format!("        Centroid {name}: {x}, {y}, {z}"));
            }
        }
        if !o.centres {
            if told {
                say(p, "   - initialize transform based on RAS");
            }
            let from = p.extract_i_to_r(&self.source.geom)?;
            let to = p.extract_i_to_r(&self.target.geom)?;
            return Ok(product(&inverse(&of_matrix(&to)), &of_matrix(&from)));
        }
        if told {
            say(p, "   - computing initial transform");
        }
        let mut m = IDENTITY;
        if o.sizes {
            if o.symmetric {
                say(
                    p,
                    " ERROR: initscaling only meaningful with --nosym (else image sizes will agree)!",
                );
                return Err(Stop::Exit(1));
            }
            let (a, b) = (&self.source.geom, &self.target.geom);
            let ratio = |b: i32, a: i32| f64::from(b) / f64::from(a);
            let (w, h) = (ratio(b.width, a.width), ratio(b.height, a.height));
            let deep = a.depth > 1 && b.depth > 1;
            let by = if deep {
                let d = ratio(b.depth, a.depth);
                Libm::quiet(p.mode()).pow(w * h * d, 1.0 / 3.0)
            } else {
                (w * h).sqrt()
            };
            say(
                p,
                &format!("     -- adjusting image sizes ( {} ) ", short(by)),
            );
            (0..if deep { 3 } else { 2 }).for_each(|k| m[k][k] = by);
            return Ok(m);
        }
        for k in 0..3 {
            m[k][3] = t[k] - s[k];
        }
        if o.axes && !self.unlike {
            if let Some(turned) = self.turned(p, m, o)? {
                return Ok(turned);
            }
            self.unlike = true;
        }
        if told {
            say(p, "     -- using translation info");
        }
        Ok(m)
    }

    /// The first guess with the images' principal axes on each other, where they are near already.
    fn turned(&self, p: &mut Process, mut m: M4, o: &Options) -> Result<Option<M4>, Stop> {
        let [s, t] = self.centres.unwrap_or_default();
        if o.verbose >= 1 {
            say(p, "     -- trying to use orientation info (--initorient) ");
        }
        let to = orientation(p, &self.target)?;
        let mut from = orientation(p, &self.source)?;
        if o.verbose > 1 {
            for (name, e) in [("evT", to), ("evS", from)] {
                let mut whole = larmorx_core::vnl_matrix::VnlMatrix::zeros(3, 3);
                for (r, row) in e.iter().enumerate() {
                    (0..3).for_each(|c| *whole.at_mut(r, c) = row[c]);
                }
                p.put_err(matlab_print_long(&whole, name).as_bytes());
                p.put_err(b"\n");
            }
        }
        for c in 0..3 {
            let near = (0..3).fold(0.0, |sum, r| sum + to[r][c] * from[r][c]);
            if near.abs() < 0.1 {
                let angle = 360.0 * acos(near.abs()) / std::f64::consts::PI;
                say(
                    p,
                    &format!(
                        "       WARNING: Over 84 degree difference ( {} ) in column {c}, skipping pre-orientation",
                        short(angle)
                    ),
                );
                return Ok(None);
            }
            if near < 0.0 {
                if o.verbose > 1 {
                    say(p, &format!("       --- flipping column {} ", c + 1));
                }
                from.iter_mut().for_each(|r| r[c] = -r[c]);
            }
        }
        if o.verbose >= 1 {
            say(p, "     -- using orientation info");
        }
        let four = |e: [[f64; 3]; 3]| {
            let mut m = IDENTITY;
            (0..3).for_each(|r| m[r][..3].copy_from_slice(&e[r]));
            m
        };
        for k in 0..3 {
            // (the translation is the target's centroid less the source's: the source's middle goes to 0)
            m[k][3] = -s[k];
            m[k][k] = 1.0;
        }
        let mut m = fixed(&fixed(&four(to), &four(inverse3(&from))), &m);
        for k in 0..3 {
            m[k][3] += t[k];
        }
        Ok(Some(m))
    }

    /// The levels' limits (§16.3): the halvings that are skipped, and those down to the coarsest level.
    fn limits(&self, p: &mut Process, o: &Options) -> Result<[i32; 2], Stop> {
        let (s, t) = (&self.source.geom, &self.target.geom);
        if o.verbose >= 1 {
            let (min, max) = (o.smallest.max(SMALLEST), o.largest);
            say(
                p,
                &format!("   - Get Gaussian Pyramid Limits ( min size: {min} max size: {max} ) "),
            );
        }
        let sides = [(s.width, t.width), (s.height, t.height), (s.depth, t.depth)];
        let sides = sides.map(|(a, b)| a.min(b));
        let flat = s.depth == 1 && t.depth == 1;
        let used = if flat { &sides[..2] } else { &sides[..] };
        let smallest = used.iter().copied().min().unwrap_or(0);
        let least = o.smallest.max(SMALLEST);
        if smallest < least {
            say(p, "");
            say(
                p,
                &format!(" Input image is smaller than min dimension: {smallest} < {least}"),
            );
            for (name, g) in [("MOV", s), ("DST", t)] {
                let (w, h, d) = (g.width, g.height, g.depth);
                say(
                    p,
                    &format!(" Input dimensions (after conformalizing) {name}: {w} {h} {d}"),
                );
            }
            say(p, " Specify larger minimum ...");
            return Err(Stop::Exit(1));
        }
        let mut most = 0;
        let mut side = smallest / 2;
        while side > least {
            side /= 2;
            most += 1;
        }
        let mut skipped = 0;
        if o.largest >= 0 {
            let mut side = used.iter().copied().max().unwrap_or(0);
            while side >= o.largest && skipped < most {
                side /= 2;
                skipped += 1;
            }
        }
        Ok([skipped, most])
    }

    /// The two pyramids, made once.
    fn build(&mut self, p: &mut Process, o: &Options) -> Result<(), Stop> {
        let [skipped, most] = self.limits(p, o)?;
        if self.levels.is_none() {
            let mut of: [Vec<Mri>; 2] = [Vec::new(), Vec::new()];
            for (m, levels) in [&mut self.source, &mut self.target]
                .into_iter()
                .zip(&mut of)
            {
                if o.verbose >= 1 {
                    say(
                        p,
                        &format!(
                            "   - Build Gaussian Pyramid ( Limits min steps: {skipped} max steps: {most} ) "
                        ),
                    );
                }
                if o.verbose > 1 {
                    let g = &m.geom;
                    let (w, h, d) = (g.width, g.height, g.depth);
                    say(p, &format!("        dim: {w} {h} {d}"));
                }
                let mut last: Option<Mri> = None;
                for step in 1..=most {
                    let next = halved(p, last.as_mut().unwrap_or(m), o.threads)?;
                    if let Some(last) = last.replace(next)
                        && step > skipped
                    {
                        levels.push(last);
                    }
                }
                levels.extend(last);
            }
            let [s, t] = of;
            self.levels = Some(Pyramid {
                skipped,
                coarser: s.into_iter().zip(t).map(|(s, t)| [s, t]).collect(),
            });
        }
        // the finest level's sides
        let least = o.smallest.max(SMALLEST);
        let [s, t] = self.extents(0);
        let below =
            |n: [i32; 3], least: i32| n[0] < least || n[1] < least || (n[2] < least && n[2] != 1);
        if below(t, least) || below(s, SMALLEST) {
            p.error_exit(codes::BAD_FILE, b"Input images must be larger than 16^3.\n")?;
        }
        Ok(())
    }

    /// How many levels there are.
    fn count(&self) -> usize {
        self.levels
            .as_ref()
            .map_or(1, |l| l.coarser.len() + usize::from(l.skipped == 0))
    }

    fn skipped(&self) -> i32 {
        self.levels.as_ref().map_or(0, |l| l.skipped)
    }

    /// The images of a level, the finest one 0.
    pub fn level(&mut self, r: usize) -> [&mut Mri; 2] {
        let whole = self.levels.as_ref().is_none_or(|l| l.skipped == 0);
        if whole && r == 0 {
            return [&mut self.source, &mut self.target];
        }
        let coarser = self.levels.as_mut().map(|l| &mut l.coarser[..]);
        let [s, t] = &mut coarser.unwrap_or_default()[r - usize::from(whole)];
        [s, t]
    }

    fn extents(&mut self, r: usize) -> [[i32; 3]; 2] {
        self.level(r).map(|m| {
            let g = &m.geom;
            [g.width, g.height, g.depth]
        })
    }
}

/// A transform on a level's grid from that of the level `steps` halvings below it.
fn grown(m: &M4, steps: i32) -> M4 {
    let mut m = *m;
    for _ in 0..steps {
        (0..3).for_each(|r| m[r][3] *= 2.0);
    }
    m
}

fn shrunk(m: &M4, steps: i32) -> M4 {
    let mut m = *m;
    for _ in 0..steps {
        (0..3).for_each(|r| m[r][3] *= 0.5);
    }
    m
}

/// `<m> then an empty line`, under a title.
fn show(p: &mut Process, title: &str, m: &M4, name: &str) {
    say(p, title);
    p.put_out(long(m, name).as_bytes());
}

/// How the images of every level are registered.
#[derive(Clone, Copy)]
pub struct Way<'a> {
    pub o: &'a Options,
    /// No transform was given: the square root of a rotation has to be a rotation.
    pub rigid: bool,
    /// One of the images is a plane.
    pub flat: bool,
}

/// One registration at a level (§16.4) by iterations of the linear step.
pub fn iterate(
    p: &mut Process,
    [source, target]: [&mut Mri; 2],
    (first, ratio): (&M4, f64),
    (most, tolerance): (i32, f64),
    way: Way,
    wanted: Wanted,
) -> Result<Found, Stop> {
    let Way { o, rigid, flat } = way;
    let libm = Libm::quiet(p.mode());
    let g = &source.geom;
    let extent = [g.width, g.height, g.depth];
    let settings = o.settings(flat);
    let threads = o.threads;
    let mut ratio = ratio;
    let mut log = libm.log(ratio);
    if o.verbose > 1 {
        say(p, &format!("   - initial iscale: {}", short(ratio)));
        show(p, "   - initial transform:", first, "Minit");
    }
    let mut m = *first;
    let (mut change, mut off) = (100.0, 0.0f64);
    let mut back = IDENTITY;
    let mut halves: [Option<Mri>; 2] = [None, None];
    let mut last: Option<Rest> = None;
    let mut i = 0;
    let mut converged = false;
    // images on two grids whose intensities alone are compared
    let mut apart = o.intensity_only && m != IDENTITY;
    if apart {
        let reproduce = p.mode().reproduce();
        let how = if reproduce {
            "voxel by voxel"
        } else {
            "the images where they lie"
        };
        p.note(&FS_1846, how);
        apart = !reproduce;
    }
    while !converged && i < most {
        i += 1;
        if o.verbose >= 1 {
            let letter = if o.double { 'd' } else { 'f' };
            p.put_out(format!(" Iteration({letter}): {i}").as_bytes());
            p.put_out(b"\n");
            if o.verbose == 1 && settings.subsamples(extent) {
                p.put_out(format!(" (subsample {}) ", o.subsample).as_bytes());
            }
        }
        if o.verbose > 1 {
            say(p, "");
            say(p, " Registration::mapToNewSpace ");
        }
        // both images in one space
        let mut by = IDENTITY;
        let [s, t] = std::mem::take(&mut halves);
        let [mut s, mut t] = if o.intensity_only && !apart {
            if o.verbose > 1 {
                say(
                    p,
                    &format!("   - adjusting only intensity ( {} ) ", short(ratio)),
                );
            }
            back = IDENTITY;
            [source.clone(), target.clone()]
        } else if o.symmetric {
            if o.verbose > 1 {
                say(p, "   - resampling MOV and DST (sqrt)");
            }
            by = half(p, &m)?;
            checked(p, &by, o, rigid)?;
            back = fixed(&by, &inverse(&m));
            // (the source's extent under the target's header)
            let grid = grid_of(p, source, target)?;
            let s = mapped(p, source, &grid, &by, s, threads)?;
            [s, mapped(p, target, &grid, &back, t, threads)?]
        } else {
            if o.verbose > 1 {
                say(p, "   - resampling MOV to DST ");
            }
            by = m;
            let grid = header(p, target)?;
            let s = mapped(p, source, &grid, &by, s, threads)?;
            let t = match t {
                Some(t) => t,
                None => target.clone(),
            };
            [s, t]
        };
        if o.intensity {
            if o.verbose > 1 && !o.intensity_only {
                say(
                    p,
                    &format!("   - adjusting intensity ( {} ) ", short(ratio)),
                );
            }
            if o.symmetric || (o.intensity_only && !apart) {
                let root = ratio.sqrt();
                let to = if o.intensity_only && !apart {
                    scaled
                } else {
                    |p: &mut Process, m: &mut Mri, s: f64, threads: usize| {
                        scale(p, m, s, 0.0, threads)
                    }
                };
                to(p, &mut s, root, threads)?;
                to(p, &mut t, 1.0 / root, threads)?;
            } else {
                scale(p, &mut s, ratio, 0.0, threads)?;
            }
        }
        same(p, &s, &t)?;
        if let Some(name) = &o.debug {
            debug_pair(p, name, [&mut s, &mut t])?;
        }
        if o.verbose > 1 {
            say(p, "   - compute new registration");
        }
        let found = step(p, [&s, &t], &settings)?;
        halves = [Some(s), Some(t)];
        let u = found.update;
        if o.verbose > 1 {
            show(p, "   - recieved matrix update ", &u, "Mupdate");
            show(p, "   - store old transform", &m, "Mold");
        }
        let old = m;
        m = if apart {
            old
        } else if o.symmetric {
            fixed(&fixed(&inverse(&back), &u), &by)
        } else {
            fixed(&u, &m)
        };
        if o.verbose > 1 {
            show(p, "   - updated full transform", &m, "Mnew");
        }
        if o.intensity {
            log -= found.intensity;
            ratio = libm.exp(log);
            off = found.intensity.abs();
            if o.verbose >= 1 {
                let end = if off <= 0.001 { " <= 0.001  :-)" } else { "" };
                let what = format!(
                    "     -- intensity log diff: abs({}) {end}",
                    short(found.intensity)
                );
                say(p, &what);
            }
        }
        let plain = if o.shape == Shape::Rigid {
            rigid_distance_squared(p, &m, Some(&old))?.sqrt()
        } else {
            to_vnl(&m).sub(&to_vnl(&old)).fro_norm()
        };
        if o.verbose > 1 {
            say(
                p,
                &format!("     -- old diff. to prev. transform: {}", short(plain)),
            );
        }
        change = affine_distance_squared(&m, &old, 100.0).sqrt();
        converged = change <= tolerance && off <= 0.001;
        if o.verbose >= 1 {
            let end = if change <= tolerance {
                format!("  <= {}   :-)", short(tolerance))
            } else if i == most {
                format!(" max it: {most} reached!")
            } else {
                String::new()
            };
            let change = short(change);
            say(
                p,
                &format!("     -- diff. to prev. transform: {change}{end}"),
            );
        }
        last = found.rest;
        if let (Some(name), Some(rest), Some(s)) = (&o.debug, &last, &halves[0]) {
            let mut w = rest.image(p, s)?;
            p.write_named(&mut w, format!("{name}-mriS-hw-weights.mgz").as_bytes())?;
            say(p, "Weights written for this iteration");
            p.put_out(b"Press a key to continue iterations: ");
            p.flush();
        }
    }
    if o.verbose > 1 {
        say(p, "     -- adjusting half-way maps ");
    }
    let root = half(p, &m)?;
    let maps = [root, product(&root, &inverse(&m))];
    let (mut check, mut weights) = (0.0, None);
    if let (Some(rest), Some(s)) = (&last, &halves[0]) {
        match wanted {
            Wanted::Transform => {}
            Wanted::Check => check = rest.checks(p)[0],
            Wanted::Weights => weights = Some((rest.image(p, s)?, back)),
            Wanted::Both => {
                check = rest.checks(p)[0];
                weights = Some((rest.image(p, s)?, back));
            }
        }
    }
    Ok(Found {
        transform: m,
        ratio,
        converged: change <= tolerance,
        halves: Some(maps),
        weights,
        check,
        grid: None,
    })
}

/// The mapped images as the debug output shows them.
fn debug_pair(p: &mut Process, name: &str, [s, t]: [&mut Mri; 2]) -> Result<(), Stop> {
    let names = ["S", "T"].map(|k| format!("{name}-mri{k}-hw.mgz"));
    p.write_named(s, names[0].as_bytes())?;
    p.write_named(t, names[1].as_bytes())?;
    say(p, "HW inputs written as");
    names.iter().for_each(|n| say(p, n));
    p.put_out(b"Press a key to run registration: ");
    p.flush();
    Ok(())
}

/// Two images that a step cannot take together (FS-1069).
fn same(p: &mut Process, s: &Mri, t: &Mri) -> Result<(), Stop> {
    let of = |m: &Mri| {
        let g = &m.geom;
        (g.width, g.height, g.depth, m.nframes, m.kind)
    };
    if of(s) == of(t) {
        return Ok(());
    }
    p.note(&FS_1069, "an error");
    let text = |m: &Mri| {
        let (w, h, d, n, kind) = of(m);
        format!("({w} x {h} x {d}, {n} frames, type {kind})")
    };
    let what = format!(
        "RegistrationStep::constructAb: the source {} and the target {} differ (FreeSurfer reads past one of them here)",
        text(s),
        text(t)
    );
    Err(end(p, &what))
}

/// The square root of a transform has to be one of its kind.
fn checked(p: &mut Process, m: &M4, o: &Options, rigid: bool) -> Result<(), Stop> {
    let a = block(m);
    let bad = if o.shape == Shape::Rigid && rigid {
        let (r, s) = polar(p, &a)?;
        let scaled = s
            .sub(&larmorx_core::vnl_matrix::VnlMatrix::identity(3))
            .fro_norm();
        if (0..3).any(|k| s.at(k, k) < 0.0) {
            Some("Internal Error: Matrix Sqrt produced reflection.")
        } else if scaled > 1e-6 {
            let text = [
                "Internal Error: ".to_string(),
                format!(
                    " Sqrt of Rotation should not scale ( fnorm(S-I) = {} )",
                    short(scaled)
                ),
                " Debug Info: ".to_string(),
                matlab_print_long(&a, "A"),
                matlab_print_long(&r, "R"),
                matlab_print_long(&s, "S"),
            ];
            complain(p, &text.join("\n"));
            Some("Internal Error: Sqrt of Rotation should not scale.")
        } else if a.sub(&r).fro_norm() > 1e-6 {
            Some("Internal Error: Sqrt should be a rotation.")
        } else {
            None
        }
    } else {
        let (_, _, scales) = polar2(p, &a)?;
        if scales.iter().any(|&s| s < 0.0) {
            Some("Internal Error: Matrix Sqrt produced reflection.")
        } else if scales.iter().any(|&s| s < 0.001) {
            Some("Internal Error: Matrix Sqrt produced near projection.")
        } else {
            None
        }
    };
    match bad {
        None => Ok(()),
        Some(what) => p.error_exit(codes::OUT_OF_BOUNDS, format!("{what}\n").as_bytes()),
    }
}

/// `computeMultiresRegistration(finest, most, tolerance)`.
pub fn multiresolution(
    p: &mut Process,
    images: &mut Images,
    known: (Option<&M4>, f64),
    (finest, most, tolerance): (usize, i32, f64),
    o: &Options,
    wanted: Wanted,
) -> Result<Found, Stop> {
    let told = o.verbose >= 1;
    if told {
        p.put_out(b"\n\n Registration::computeMultiresRegistration \n");
    }
    let first = images.guess(p, known.0, o)?;
    images.build(p, o)?;
    if told {
        show(p, "   - initial transform:", &first, "Ti");
        say(
            p,
            &format!("   - initial iscale:  Ii ={}", o.number(known.1)),
        );
    }
    let levels = images.count();
    let skipped = images.skipped();
    let mut now = shrunk(&first, levels as i32 - 1 + skipped);
    if o.verbose > 1 {
        show(p, "   - initial adjusted:", &now, "Tia");
    }
    if levels < finest + 1 {
        p.error_exit(
            codes::BAD_FILE,
            b"Input images have insufficient resoltuion.\n",
        )?;
    }
    let mut found = Found {
        transform: now,
        ratio: known.1,
        converged: true,
        halves: None,
        weights: None,
        check: 0.0,
        grid: None,
    };
    let mut at = levels as i32;
    let mut steps = most;
    let way = Way {
        o,
        rigid: known.0.is_none(),
        flat: images.flat,
    };
    for r in (finest..levels).rev() {
        at = r as i32;
        if told {
            let [[w, h, d], [u, v, x]] = images.extents(r);
            p.put_out(
                format!("\nResolution: {r}  S( {w} {h} {d} )  T( {u} {v} {x} )\n").as_bytes(),
            );
        }
        if o.verbose > 1 {
            say(p, "- compute new iterative registration");
        }
        if r == 0 && o.highest == 0 {
            say(p, "  skipping (highit == 0) ...");
            break;
        }
        let count = if r == 0 && o.highest > 0 {
            o.highest
        } else {
            most
        };
        steps = count;
        let last = r == finest || (r == 1 && o.highest == 0);
        let wanted = if last { wanted } else { Wanted::Transform };
        let start = (&now, found.ratio);
        found = level(p, images.level(r), start, (count, tolerance), way, wanted)?;
        let m = found.transform;
        if o.verbose > 1 {
            show(p, "\n current : Matrix: ", &m, "Tc");
            say(p, &format!(" intens:  Ic = {}", o.number(found.ratio)));
            let far = grown(&m, at);
            let [x, y, z] = [0, 1, 2].map(|k: usize| o.number(far[k][3]));
            say(p, &format!(" equiv trans on highres: {x} {y} {z}"));
        }
        now = if r > 0 { grown(&m, 1) } else { m };
        if o.verbose > 1 {
            show(p, "\n Matrix: ", &now, "Tcpost");
            say(p, &format!(" intens: Icpost = {}", o.number(found.ratio)));
        }
    }
    let _ = at;
    let more = if finest > 1 { finest as i32 - 1 } else { 0 };
    now = grown(&now, more + skipped);
    if o.verbose == 1 {
        show(p, "\n   - final transform: ", &now, "Tf");
        say(
            p,
            &format!("   - final iscale:  If = {}", o.number(found.ratio)),
        );
    }
    if !found.converged && told {
        let stars = "*".repeat(58);
        let text = [
            "",
            &stars,
            "*",
            &format!("* WARNING: Registration did not converge in {steps} steps! "),
            "*          Problem might be ill posed. ",
            "*          Please inspect output manually!",
            "*",
            &stars,
        ];
        say(p, &text.join("\n"));
    }
    found.transform = now;
    if found.halves.is_none()
        && let Some(last) = images.searched.take()
    {
        (found.halves, found.weights) = (last.halves, last.weights);
    }
    Ok(found)
}

/// One registration at a level by the way of its cost.
fn level(
    p: &mut Process,
    images: [&mut Mri; 2],
    start: (&M4, f64),
    count: (i32, f64),
    way: Way,
    wanted: Wanted,
) -> Result<Found, Stop> {
    match way.o.cost {
        Cost::Powell(measure) => {
            let start = (Start::Known(start.0), start.1);
            super::powell::register(p, images, start, measure, (way.o, way.flat))
        }
        _ => iterate(p, images, start, count, way, wanted),
    }
}

/// `computeIterativeRegistration(most, tolerance)`: on the whole images only.
pub fn single(
    p: &mut Process,
    images: &mut Images,
    known: (Option<&M4>, f64),
    count: (i32, f64),
    o: &Options,
    wanted: Wanted,
) -> Result<Found, Stop> {
    if let Cost::Powell(measure) = o.cost {
        let start = known
            .0
            .map_or(Start::Found, |m| Start::Given(images.on_grid(m)));
        let both = [&mut images.source, &mut images.target];
        let flat = images.flat;
        return super::powell::register(p, both, (start, known.1), measure, (o, flat));
    }
    let first = images.guess(p, known.0, o)?;
    let way = Way {
        o,
        rigid: known.0.is_none(),
        flat: images.flat,
    };
    let [s, t] = [&mut images.source, &mut images.target];
    level(p, [s, t], (&first, known.1), count, way, wanted)
}

/// `findSaturation()`: the saturation that leaves out no more of the images than the limit.
pub fn saturation(
    p: &mut Process,
    images: &mut Images,
    known: (Option<&M4>, f64),
    o: &Options,
) -> Result<f64, Stop> {
    let told = o.verbose >= 1;
    if told {
        p.put_out(b"\n\n Registration::findSaturation \n");
    }
    let first = images.guess(p, known.0, o)?;
    images.build(p, o)?;
    let levels = images.count();
    let mut finest = 0;
    for r in (0..levels).rev() {
        let [s, _] = images.extents(r);
        if s.iter().any(|&n| n >= 64) {
            finest = r;
            break;
        }
    }
    let [[w, h, d], [u, v, x]] = images.extents(finest);
    if w < 32 || h < 32 || d < 32 {
        let row = format!(" {}", "=".repeat(72));
        let text = [
            "",
            &row,
            " WARNING: image might be too small (or ill shaped) for --satit to work.",
            "          Try to manually specify --sat # if not satisfied with result! ",
            &row,
            "",
        ];
        say(p, &text.join("\n"));
    }
    let text = format!(
        "\n   - Max Resolution used: {finest}\n     -- gpS ( {w} , {h} , {d} )\n     -- gpT ( {u} , {v} , {x} )"
    );
    say(p, &text);
    if o.verbose > 1 {
        show(p, "   - initial transform:", &first, "Ti");
        say(
            p,
            &format!("   - initial iscale:   Ii = {}", short(known.1)),
        );
    }
    let start = shrunk(&first, levels as i32 - 1);
    if o.verbose > 1 {
        show(p, "   - initial adjusted:", &start, "Tia");
    }
    say(p, "   - running loop to estimate saturation parameter:");
    if o.limit < 0.0 {
        p.note(&FS_1842, "an error");
        let what = "Registration::findSaturation: a weight limit below 0 is met by no saturation (FreeSurfer never ends here)";
        return Err(end(p, what));
    }
    // (the finest level is skipped later on, and there is no other)
    let alone = levels == 1 && o.highest == 0;
    let mut quiet = o.clone();
    if quiet.verbose == 1 {
        quiet.verbose = 0;
    }
    // the largest saturation that leaves out too much, the smallest that does not
    let (mut low, mut high) = ((0.0f64, -1.0f64), (0.0f64, -1.0f64));
    let mut tries = 0;
    while low.0 == 0.0 || high.0 == 0.0 || high.0 - low.0 > 0.5 {
        let next = match (low.0 == 0.0, high.0 == 0.0) {
            (true, true) => 16.0,
            (true, false) => 0.5 * high.0,
            (false, true) => 2.0 * low.0,
            (false, false) => 0.5 * (high.0 + low.0),
        };
        if told {
            if tries > 0 {
                let numbers = [low.0, low.1, high.0, high.1, high.0 - low.0, o.limit].map(short);
                let [a, b, c, d, e, f] = numbers;
                say(
                    p,
                    &format!(
                        "         min sat: {a} ( {b} ), max sat: {c} ( {d} ), sat diff: {e}, (wlimit={f})"
                    ),
                );
            }
            say(
                p,
                &format!(
                    "     -- Iteration: {}  trying sat: {}",
                    tries + 1,
                    short(next)
                ),
            );
        }
        tries += 1;
        quiet.saturation = next;
        let (mut now, mut ratio) = (start, known.1);
        let mut check = 0.0;
        for r in (finest..levels).rev() {
            if o.verbose > 1 {
                let [[w, h, d], [u, v, x]] = images.extents(r);
                say(
                    p,
                    &format!(
                        "\nResolution: {r}\n gpS ( {w} , {h} , {d} )\n gpT ( {u} , {v} , {x} )"
                    ),
                );
            }
            let (count, wanted) = if r == finest {
                (1, if alone { Wanted::Both } else { Wanted::Check })
            } else {
                (3, Wanted::Transform)
            };
            let way = Way {
                o: &quiet,
                rigid: known.0.is_none(),
                flat: images.flat,
            };
            let found = iterate(
                p,
                images.level(r),
                (&now, ratio),
                (count, 0.05),
                way,
                wanted,
            )?;
            (now, ratio, check) = (found.transform, found.ratio, found.check);
            if alone {
                images.searched = Some(found);
            }
            if o.verbose > 1 {
                show(p, " current Matrix: ", &now, "Tc");
                say(p, &format!(" intens: Ic = {}", short(ratio)));
                let far = grown(&now, r as i32);
                let [x, y, z] = [0, 1, 2].map(|k: usize| short(far[k][3]));
                say(p, &format!(" equiv trans on highres: {x} {y} {z}"));
            }
            if r > 0 {
                now = grown(&now, 1);
            }
            if r == finest {
                for _ in 2..=r {
                    now = grown(&now, 2);
                }
            }
            if o.verbose > 1 {
                show(p, " Matrix: ", &now, "T");
                say(p, &format!(" Intensity:  I = {}", short(ratio)));
            }
        }
        if check > o.limit {
            low = (next, check);
        } else {
            high = (next, check);
        }
        if next < 6.0 && check < 0.04 {
            (low, high) = ((next, check), (next, check));
            break;
        }
    }
    let (found, check) = if high.1 <= o.limit { high } else { low };
    if told {
        let [found, check, limit] = [found, check, o.limit].map(short);
        say(
            p,
            &format!("   - final SAT: {found} ( it: {tries} , weight check {check} <= {limit} )"),
        );
    }
    if let Some(name) = &o.debug {
        let text = format!("{} {}\n", short(found), short(check));
        let file = format!("{name}-wcheck-est.txt");
        if let Err(e) = std::fs::write(larmorx_fs_core::files::path_of(file.as_bytes()), text) {
            p.errno = larmorx_fs_core::io::errno_of(&e);
        }
    }
    Ok(found)
}

impl Images {
    /// The transform found, between the voxels of the images as they were given.
    pub fn result(&self, p: &mut Process, m: &M4) -> M4 {
        if !self.changed {
            return *m;
        }
        say(
            p,
            "Adjusting final transform due to initial resampling (voxel or size changes) ...",
        );
        product(&product(&self.back[1], m), &inverse(&self.back[0]))
    }

    /// The maps of the images as they were given into the space half-way.
    pub fn half_way(&self, p: &mut Process, found: &Found) -> Result<[M4; 2], Stop> {
        let Some([s, t]) = found.halves else {
            p.note(&FS_1068, "an error");
            let what = "Registration::getHalfWayMaps: no half-way maps, the registration ran no iteration (FreeSurfer crashes here)";
            return Err(end(p, what));
        };
        if !self.changed {
            return Ok([s, t]);
        }
        Ok([
            product(&s, &inverse(&self.back[0])),
            product(&t, &inverse(&self.back[1])),
        ])
    }

    /// The images' centroids in their own voxels, and the source's where the transform (as
    /// [`Images::result`] gives it) puts it.
    pub fn centroids(&self, m: &M4) -> [[f64; 4]; 3] {
        let [s, t] = self.centres.unwrap_or_default();
        let from = |k: usize, [x, y, z]: [f64; 3]| {
            let v = [x, y, z, 1.0];
            self.back[k].map(|r| (0..4).fold(0.0, |sum, j| sum + r[j] * v[j]))
        };
        let (s, t) = (from(0, s), from(1, t));
        [s, t, applied(m, &s)]
    }
}

/// The weights of the half-way space on the target's grid.
pub fn weights_on_target(p: &mut Process, found: &Found, o: &Options) -> Result<Option<Mri>, Stop> {
    let Some((weights, back)) = &found.weights else {
        return Ok(None);
    };
    if !o.symmetric || o.intensity_only {
        return Ok(Some(weights.clone()));
    }
    // (that level's target has the grid of the space half-way)
    let g = &weights.geom;
    let mut to = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, 1)?;
    p.mri_copy_header(weights, Some(&mut to))?;
    to.kind = types::FLOAT;
    to.outside_val = 1.0;
    let mut from = weights.clone();
    // (what lies outside them counts nothing: observed)
    from.outside_val = 0.0;
    let by = to_matrix(&inverse(back));
    let done = crate::regrid::moved(
        p,
        &mut from,
        &mut to,
        Some(&by),
        sample_type::TRILINEAR,
        o.threads,
    )?;
    Ok((!matches!(done, VolOut::Nothing)).then_some(to))
}

/// The target's header with the source's extent.
fn grid_of(p: &mut Process, source: &Mri, target: &Mri) -> Result<Mri, Stop> {
    let mut to = header(p, target)?;
    let g = &source.geom;
    if [g.width, g.height, g.depth] != [to.geom.width, to.geom.height, to.geom.depth] {
        to = p.mri_alloc_header(g.width, g.height, g.depth, target.kind, 1)?;
        p.mri_copy_header(target, Some(&mut to))?;
    }
    Ok(to)
}
