// SPDX-License-Identifier: Apache-2.0
//! `mri_label2vol` (`specs/mri_label2vol.md`): labels, an annotation or a segmentation put on a volume's grid.
//!
//! - labels and annotations: every point (or the points along its vertex' normal) falls in a voxel, and a voxel gets the label with
//!   the most points ([`hits`]);
//! - a segmentation: onto the grid by the most voxels ([`onto`]), or by the part of each voxel that each label fills ([`shares`]);
//! - `--fill-ribbon`: each voxel of the cortex' ribbon gets the value of its nearest vertex ([`ribbon`]);
//! - `--defects`: a surface's defects painted into a volume ([`defects`]).

mod defects;
mod hits;
mod onto;
mod options;
mod ribbon;
mod shares;

use std::cmp::Ordering;

use larmorx_core::defects::{FS_1254, FS_1255, FS_1258, FS_1261, FS_1262};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::label::{Label, coords};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::{Shape, Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::annotation;
use crate::files;
use crate::speech::{CRASHED, number, refuse, say, told};

use hits::{Depths, Grid, Hits, Point};
use options::{Along, Options, parse, possible};

const PROGRAM: &str = "mri_label2vol";

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let o = parse(p, argv)?;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    Run { p, o: &o, threads }.go()
}

/// The vertices of every region, a region after the other: where each begins (and the last ends), and the vertices in their order.
fn by_region(of: &[i32], many: usize) -> (Vec<usize>, Vec<usize>) {
    let mut vertices: Vec<usize> = (0..of.len()).filter(|&v| of[v] >= 0).collect();
    vertices.sort_by_key(|&v| of[v]);
    let begin = (0..=many as i32).map(|l| vertices.partition_point(|&v| of[v] < l));
    (begin.collect(), vertices)
}

/// The template and the way to it.
struct Ground {
    template: Mri,
    /// `R`, from a label's coordinates to the template's.
    registration: Matrix,
    grid: Grid,
    /// A voxel's volume.
    volume: f32,
    /// How many points a label needs in a voxel, and one more.
    least: f64,
    subject: Option<Vec<u8>>,
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    threads: usize,
}

/// A library's matrix, or none (what FreeSurfer goes on with too: the next step's error ends the program).
fn new(m: Returned<Matrix>) -> Option<Matrix> {
    match m {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// A new volume of many frames that hold little: its memory is there only where something is written, as FreeSurfer's (in larmorx's
/// large pages every frame would be there whole).
fn thin(p: &mut Process, [w, h, d]: [i32; 3], kind: i32, frames: i32) -> Result<Mri, Stop> {
    // (what no memory holds is the library's to refuse)
    const HELD: u64 = 1 << 38;
    let mut m = p.mri_alloc_header(w, h, d, kind, frames)?;
    if m.bytes_total == 0 || m.bytes_total > HELD {
        return p.mri_alloc_sequence(w, h, d, kind, frames);
    }
    m.voxels = Some(vec![0; m.bytes_total as usize]);
    Ok(m)
}

impl Run<'_> {
    fn go(&mut self) -> Result<i32, Stop> {
        possible(self.p, self.o)?;
        let ground = match &self.o.template {
            Some(t) => Some(self.ground(t)?),
            None => None,
        };
        let o = self.o;
        let surface = if o.needs_surface() {
            Some(self.surface()?)
        } else {
            None
        };
        let regions = match (&o.annotation, &surface) {
            (Some(name), Some((s, _))) => Some(self.regions(s, name)?),
            _ => None,
        };
        if o.segments() {
            return self.segmented(ground);
        }
        let many = regions.as_ref().map_or(o.labels.len(), |r| r.1);
        say(self.p, &[format!("nlabels = {many}").as_bytes()]);
        let regions = regions.map(|r| r.0);
        if o.ribbon {
            let (surface, _) = surface.ok_or(Stop::Exit(1))?;
            return self.filled(&surface, regions.as_deref(), many);
        }
        self.counted(
            ground.ok_or(Stop::Exit(1))?,
            surface,
            regions.as_deref(),
            many,
        )
    }

    /// A matrix, written out at once.
    fn show(&mut self, title: &str, m: Option<&Matrix>) {
        self.p.put_out(format!("{title}: --------\n").as_bytes());
        self.p.matrix_print(Some(false), m, 5);
        self.p.flush();
    }

    /// The template's header, the registration and the matrix from a label's coordinates to the template's voxels (§2).
    fn ground(&mut self, name: &[u8]) -> Result<Ground, Stop> {
        let o = self.o;
        let Some(template) = self.p.read_header(name, ftype::UNKNOWN)? else {
            return Err(refuse(self.p, &[b"ERROR: reading ", name, b" header"]));
        };
        let g = &template.geom;
        let to_ras = if o.scanner {
            self.p.vox2ras_scanner(g, 0, false)?
        } else {
            self.p.vox2ras_tkreg(g)?
        };
        let to_voxel = new(self.p.matrix_inverse(Some(&to_ras), None)?);
        self.show("Template RAS-to-Vox", to_voxel.as_ref());
        let volume = g.xsize * g.ysize * g.zsize;
        let least = o.threshold * f64::from(volume) / o.point_volume;
        let text = [number(f64::from(volume)), number(least)];
        say(self.p, &[b"Template Voxel Volume: ", &text[0]]);
        say(self.p, &[b"nHits Thresh: ", &text[1]]);
        let mut subject = None;
        let mut r = if let Some(file) = &o.register {
            say(self.p, &[b"Loading registration from ", file]);
            let mut got = RegisterRead::default();
            if self.p.read_register(file, &mut got)? != 0 {
                return Err(Stop::Exit(1));
            }
            subject = got.subject;
            got.matrix
        } else if let Some(file) = &o.from_header {
            self.p.put_out(b"Computing registration based on header\n");
            let Some(own) = self.p.read_header(file, ftype::UNKNOWN)? else {
                return Err(refuse(self.p, &[b"ERROR: reading ", file]));
            };
            self.p.tkreg_from_native(&own.geom, g, None)?
        } else {
            self.p.put_out(b"Using Identity Matrix\n");
            new(self.p.matrix_identity(4, None)?)
        };
        self.show("RegMat", r.as_ref());
        if o.invert {
            self.p.put_out(b"Inverting matrix\n");
            r = new(self.p.matrix_inverse(r.as_ref(), None)?);
            self.show("RegMat", r.as_ref());
        }
        let m = self
            .p
            .matrix_multiply(to_voxel.as_ref(), r.as_ref(), None)?;
        let (m, r) = new(m).zip(r).ok_or(Stop::Exit(1))?;
        self.show("Label RAS-to-Vox", Some(&m));
        let rows =
            std::array::from_fn(|i| std::array::from_fn(|k| m.at(i as i32 + 1, k as i32 + 1)));
        let grid = Grid {
            rows,
            extent: [g.width, g.height, g.depth],
        };
        Ok(Ground {
            template,
            registration: r,
            grid,
            volume,
            least,
            subject,
        })
    }

    /// `<subjects>/<subject>/<folder>/<name>`.
    fn path(&self, folder: &str, name: &[&[u8]]) -> Vec<u8> {
        let o = self.o;
        let null = b"(null)".to_vec();
        let subjects = o.folder.as_ref().unwrap_or(&null);
        let subject = o.subject.as_ref().unwrap_or(&null);
        [
            subjects,
            &b"/"[..],
            subject,
            b"/",
            folder.as_bytes(),
            b"/",
            &name.concat(),
        ]
        .concat()
    }

    /// The surface, and its vertices' thickness (0 without a file of it).
    fn surface(&mut self) -> Result<(Surface, Vec<f32>), Stop> {
        let o = self.o;
        let side = o.hemisphere.as_deref().unwrap_or_default();
        let file = self.path("surf", &[side, b".", &o.surface]);
        say(self.p, &[b"  INFO: loading surface  ", &file]);
        self.p.flush();
        let Some(surface) = read::mris_read(self.p, &file, true)? else {
            let text = b"ERROR: could not load registration surface";
            return Err(refuse(self.p, &[text]));
        };
        let n = surface.position.len();
        say(self.p, &[format!("nvertices = {n}").as_bytes()]);
        let file = self.path("surf", &[side, b".thickness"]);
        say(self.p, &[b"Reading thickness ", &file]);
        // (FreeSurfer's program writes out here what it has said: a crash after it leaves these lines)
        self.p.flush();
        let thickness = files::values(self.p, &file, n)?;
        Ok((surface, thickness.unwrap_or_else(|| vec![0.0; n])))
    }

    /// The region of each vertex of the annotation, and how many regions there are: the largest and one more.
    fn regions(&mut self, surface: &Surface, name: &[u8]) -> Result<(Vec<i32>, usize), Stop> {
        say(self.p, &[b"Loading annotations from ", name]);
        let Some(a) = annotation::read(self.p, surface, name)? else {
            return Err(refuse(self.p, &[b"ERROR: could not load ", name]));
        };
        let of: Vec<i32> = annotation::numbers(self.p, &a)
            .iter()
            .map(|&v| v as i32)
            .collect();
        let many = of.iter().copied().max().unwrap_or(-1) + 1;
        say(self.p, &[format!("annotidmax = {many}").as_bytes()]);
        if many <= 0 {
            return Err(refuse(self.p, &[b"ERROR: load annot file ", name]));
        }
        Ok((of, many as usize))
    }

    /// A label's file, its places in the surface's coordinates.
    fn label(&mut self, name: &[u8]) -> Result<Label, Stop> {
        say(self.p, &[b"Loading ", name]);
        let Some(label) = files::label(self.p, None, name)? else {
            return Err(refuse(self.p, &[b"ERROR reading ", name]));
        };
        if label.coords == coords::TKREG_RAS {
            return Ok(label);
        }
        let Some(volume) = &self.o.coordinates else {
            let text = b"ERROR: label is not in tkreg coords so you need to specify atemplate with --tkr-template MRI. The MRI should be the volumethat the label was created on";
            return Err(refuse(self.p, &[text]));
        };
        if self.o.ribbon {
            self.p.put_out(b"  Converting to TkRegister RAS\n");
            if told(
                self.p,
                &FS_1261,
                "FreeSurfer's crash",
                "the label converted and mapped",
            ) {
                return Err(CRASHED);
            }
        } else {
            self.p
                .put_out(b"  Converting label coords to TkRegister RAS\n");
        }
        self.p
            .label_to_surface_ras(&label, &mut volume.clone(), None)
    }

    /// Labels and annotations by the points that fall in each voxel (§3).
    fn counted(
        &mut self,
        ground: Ground,
        surface: Option<(Surface, Vec<f32>)>,
        regions: Option<&[i32]>,
        many: usize,
    ) -> Result<i32, Stop> {
        let o = self.o;
        let extent = ground.grid.extent.map(i64::from);
        let voxels = extent.iter().product::<i64>() * many as i64;
        let text = format!("Allocating Hit Volume ({voxels}) voxels");
        say(self.p, &[text.as_bytes()]);

        let shape = surface.map(|(s, thickness)| {
            let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
            shape.threads = self.threads;
            shape.measure_normals_alone(self.p);
            (shape, thickness)
        });
        let depths = o.projection.as_ref().map(|j| {
            let mut of = Vec::new();
            let mut d = j.start;
            while d <= j.stop {
                of.push(d as f32);
                if j.step == 0.0 {
                    break;
                }
                d += j.step;
            }
            Depths {
                of,
                fraction: j.along == Along::Thickness,
            }
        });
        let point = |v: usize| {
            let (s, thickness) = shape.as_ref()?;
            let at = s.at.get(v)?;
            let n = s.normal[v];
            Some(Point {
                at: [at[0], at[1], at[2]],
                normal: [n[0], n[1], n[2]],
                thickness: thickness[v],
                stat: 0.0,
                label: 0,
            })
        };
        let of_region = regions.map(|of| by_region(of, many));
        let mut points = Vec::new();
        for l in 0..many {
            if o.debug {
                self.p.put_out(format!("{l:2} ").as_bytes());
                if l > 0 && l % 20 == 0 {
                    self.p.put_out(b"\n");
                }
            }
            let first = points.len();
            if let Some((begin, vertices)) = &of_region {
                let own = &vertices[begin[l]..begin[l + 1]];
                points.extend(own.iter().filter_map(|&v| point(v)));
            } else {
                let name = &o.labels[l];
                let label = self.label(name)?;
                let along = depths.is_some();
                if along && label.points().iter().any(|x| x.vno == -1) {
                    let text: [&[u8]; 3] = [b"ERROR: label ", name, b" is not a surface label."];
                    return Err(refuse(self.p, &text));
                }
                for (k, x) in label.points().iter().enumerate() {
                    let own = Point {
                        at: [x.x, x.y, x.z],
                        normal: [0.0; 3],
                        thickness: 0.0,
                        stat: x.stat,
                        label: 0,
                    };
                    let to = if !along {
                        Some(own)
                    } else if let Some(there) = usize::try_from(x.vno).ok().and_then(point) {
                        Some(Point {
                            stat: x.stat,
                            ..there
                        })
                    } else {
                        self.outside(k, x.vno, &shape)?;
                        None
                    };
                    points.extend(to);
                }
            }
            for x in &mut points[first..] {
                x.label = l as u32;
            }
            if let Some(least) = o.least_stat {
                // (a number that is none is not below)
                let below =
                    |x: &Point| f64::from(x.stat).partial_cmp(&least) == Some(Ordering::Less);
                let own = points.split_off(first);
                points.extend(own.into_iter().filter(|x| !below(x)));
            }
            if o.debug {
                self.shown(&points[first..], &ground.grid, depths.as_ref());
            }
        }
        self.p.put_out(b"\n");
        if o.projection
            .as_ref()
            .is_some_and(|j| j.along == Along::Nothing)
        {
            // (FS-1256: the places FreeSurfer never sets)
            for x in &mut points {
                (x.at, x.normal) = ([0.0; 3], [0.0; 3]);
            }
        }
        self.written(&ground, &points, depths.as_ref(), many)
    }

    /// FS-1258: a point at a vertex that the surface does not have.
    fn outside(
        &mut self,
        k: usize,
        vertex: i32,
        shape: &Option<(Shape, Vec<f32>)>,
    ) -> Result<(), Stop> {
        if told(self.p, &FS_1258, "the point counted nowhere", "an error") {
            return Ok(());
        }
        let n = shape.as_ref().map_or(0, |s| s.0.at.len());
        let text = format!(
            "ERROR: label point {k} is at vertex {vertex}, not one of the surface's {n} vertices"
        );
        Err(refuse(self.p, &[text.as_bytes()]))
    }

    /// `--debug`: where every point falls.
    fn shown(&mut self, points: &[Point], grid: &Grid, depths: Option<&Depths>) {
        let o = self.o;
        let mut text = Vec::new();
        for (k, x) in points.iter().enumerate() {
            text.extend_from_slice(format!("  nthpoint = {k}\n").as_bytes());
            let mut line = |head: Vec<u8>, at: [f32; 3], more: Vec<u8>| {
                let ([c, r, s], inside) = grid.voxel(at);
                let [a, b, d] = at.map(|v| number(f64::from(v)));
                let end = format!("  {c} {r} {s}   {}\n", i32::from(!inside));
                let line: [&[u8]; 9] =
                    [b"   ", &head, &a, b" ", &b, b" ", &d, &more, end.as_bytes()];
                text.extend_from_slice(&line.concat());
            };
            match (depths, &o.projection) {
                (Some(depths), Some(_)) => {
                    for &d in &depths.of {
                        let head = [b"ProjDepth ", &number(f64::from(d))[..], b"   "].concat();
                        let more = [b" (", &number(f64::from(x.thickness))[..], b")"].concat();
                        line(head, x.deep(d, depths.fraction), more);
                    }
                }
                _ => line(Vec::new(), x.at, b" ".to_vec()),
            }
        }
        self.p.put_out(&text);
    }

    /// A volume on the template's grid.
    fn like(&mut self, m: &Mri, kind: i32, frames: i32) -> Result<Mri, Stop> {
        let g = &m.geom;
        let mut to = self
            .p
            .mri_alloc_sequence(g.width, g.height, g.depth, kind, frames)?;
        self.p.mri_copy_header(m, Some(&mut to))?;
        Ok(to)
    }

    /// The same for many frames that hold little.
    fn thin(&mut self, m: &Mri, kind: i32, frames: i32) -> Result<Mri, Stop> {
        let g = &m.geom;
        let mut to = thin(self.p, [g.width, g.height, g.depth], kind, frames)?;
        self.p.mri_copy_header(m, Some(&mut to))?;
        Ok(to)
    }

    /// The points counted, and every volume made of the counts.
    fn written(
        &mut self,
        ground: &Ground,
        points: &[Point],
        depths: Option<&Depths>,
        many: usize,
    ) -> Result<i32, Stop> {
        let o = self.o;
        let template = &ground.template;
        let mut stat = match &o.stat {
            Some(_) => Some(self.like(template, types::FLOAT, 1)?),
            None => None,
        };
        let hits = {
            let mut keep = |n: u64, v: f32| {
                let to = stat.as_mut().and_then(|m| m.voxels.as_mut());
                if let Some(to) = to.and_then(|b| b.as_chunks_mut::<4>().0.get_mut(n as usize)) {
                    *to = v.to_le_bytes();
                }
            };
            let keep: Option<&mut dyn FnMut(u64, f32)> = match &o.stat {
                Some(_) => Some(&mut keep),
                None => None,
            };
            Hits::count(points, &ground.grid, depths, many, self.threads, keep)
        };
        let wrapped = hits.overflows()
            && told(
                self.p,
                &FS_1255,
                "counts past 32,767 wrapped",
                "counts stopped at 32,767",
            );
        if let (Some(m), Some(name)) = (&mut stat, &o.stat)
            && self.p.write_named(m, name)? != 0
        {
            return Ok(1);
        }
        drop(stat);
        let per_frame = template.vox_per_vol as usize;
        if let Some(name) = &o.hits {
            let mut m = self.thin(template, types::SHORT, many as i32)?;
            let to = m.voxels.as_mut().map(|v| v.as_chunks_mut::<2>().0);
            if let Some(to) = to {
                for (voxel, label, n) in hits.each(wrapped) {
                    to[voxel + label * per_frame] = n.to_le_bytes();
                }
            }
            self.p.write_named(&mut m, name)?;
        }
        let null = b"(null)".to_vec();
        say(self.p, &[b"PVF ", o.shares.as_ref().unwrap_or(&null)]);
        if let Some(name) = &o.shares {
            let v = number(f64::from(ground.volume));
            say(self.p, &[b"Computing PVF ", &v]);
            let mut m = self.thin(template, types::FLOAT, many as i32)?;
            let part = 1.0 / ground.volume;
            if let Some(to) = m.voxels.as_mut().map(|v| v.as_chunks_mut::<4>().0) {
                // (a volume that is infinite or no number makes a voxel without points something else than 0)
                if 0.0 * part != 0.0 {
                    to.fill((0.0 * part).to_le_bytes());
                }
                for (voxel, label, n) in hits.each(wrapped) {
                    to[voxel + label * per_frame] = (f32::from(n) * part).to_le_bytes();
                }
            }
            self.p.write_named(&mut m, name)?;
            if told(
                self.p,
                &FS_1254,
                "the output not written, status 1",
                "the output written too",
            ) {
                return Ok(1);
            }
        }
        self.p.put_out(b"Thesholding hit volume.\n");
        // a label's code: its number from 1 on, an annotation's region's from 0 on, and the offset
        let begin = i64::from(o.annotation.is_none()) + i64::from(o.offset);
        let last = begin + many as i64 - 1;
        if (i32::try_from(begin).is_err() || i32::try_from(last).is_err())
            && !told(self.p, &FS_1262, "codes that wrapped", "an error")
        {
            let text = format!(
                "ERROR: --offset {}: the label codes pass the range of an int",
                o.offset
            );
            return Err(refuse(self.p, &[text.as_bytes()]));
        }
        let mut out = self.like(template, types::INT, 1)?;
        let to = out.voxels.as_mut().map(|v| v.as_chunks_mut::<4>().0);
        if let Some(to) = to {
            let mut best = (usize::MAX, 0i16);
            for (voxel, label, n) in hits.each(wrapped) {
                if best.0 != voxel {
                    best = (voxel, 0);
                }
                // (a threshold that is no number keeps every count)
                let enough = f64::from(n).partial_cmp(&ground.least);
                let enough = !matches!(enough, Some(Ordering::Less | Ordering::Equal));
                if enough && n > best.1 {
                    best.1 = n;
                    to[voxel] = ((begin + label as i64) as i32).to_le_bytes();
                }
            }
        }
        drop(hits);
        self.p.mri_add_command_line(&mut out, &o.command);
        let name = o.out.as_deref().unwrap_or_default();
        if self.p.write_named(&mut out, name)? != 0 {
            return Ok(1);
        }
        self.p.put_out(b"mri_label2vol done \n");
        Ok(0)
    }

    /// `--seg`, `--aparc+aseg`: a segmentation onto the template's grid (§5, §6.1).
    fn segmented(&mut self, ground: Option<Ground>) -> Result<i32, Stop> {
        let o = self.o;
        let null = b"(null)".to_vec();
        let name = if o.own_segmentation {
            let from = ground.as_ref().and_then(|g| g.subject.as_ref());
            let subject = o.subject.as_ref().or(from).unwrap_or(&null);
            let folder = o.folder.as_ref().unwrap_or(&null);
            [folder, &b"/"[..], subject, b"/mri/aparc+aseg.mgz"].concat()
        } else {
            o.segmentation.clone().unwrap_or_default()
        };
        let Some(mut seg) = files::whole(self.p, &name)? else {
            return Err(refuse(self.p, &[b"ERROR: loading aseg ", &name]));
        };
        let Some(ground) = ground else {
            return Err(CRASHED);
        };
        let mut lta =
            self.p
                .transform_regdat2lta(&seg, &ground.template, Some(&ground.registration))?;
        let mut counts = None;
        let mut out = if o.newer {
            let tissue = o.tissue.as_ref();
            shares::shared(
                self.p,
                &seg,
                &mut lta,
                tissue,
                o.size,
                o.factor,
                self.threads,
            )?
        } else {
            let ct = o.tissue.as_ref();
            let made = onto::onto(
                self.p,
                &mut seg,
                &mut lta,
                o.threshold,
                o.factor,
                ct,
                self.threads,
            )?;
            let (out, hits) = made.ok_or(Stop::Exit(1))?;
            counts = Some(hits);
            out
        };
        self.p.mri_add_command_line(&mut out, &o.command);
        if seg.ct.is_some() {
            out.ct = self.p.ctab_deep_copy(seg.ct.as_ref());
        }
        drop(seg);
        if self
            .p
            .write_named(&mut out, o.out.as_deref().unwrap_or_default())?
            != 0
        {
            return Ok(1);
        }
        drop(out);
        if let Some(mut hits) = counts {
            if let Some(file) = &o.hits {
                self.p.mri_add_command_line(&mut hits, &o.command);
                self.p.write_named(&mut hits, file)?;
            }
            if let Some(file) = &o.shares {
                let v = number(f64::from(ground.volume));
                say(self.p, &[b"PVF ", file]);
                say(self.p, &[b"Computing PVF ", &v]);
                self.shares_of(&hits, ground.volume, file)?;
            }
        }
        self.p.put_out(b"mri_label2vol done\n");
        Ok(0)
    }

    /// The counts of a segmentation's voxels as parts of a voxel's volume.
    fn shares_of(&mut self, hits: &Mri, volume: f32, file: &[u8]) -> Result<(), Stop> {
        let mut m = self.like(hits, types::FLOAT, 1)?;
        let part = 1.0 / f64::from(volume);
        if let (Some(to), Some(from)) = (m.voxels.as_mut(), hits.voxels.as_ref()) {
            let from = from.as_chunks::<4>().0;
            for (to, n) in to.as_chunks_mut::<4>().0.iter_mut().zip(from) {
                let n = f64::from(i32::from_le_bytes(*n) as f32);
                *to = ((n * part) as f32).to_le_bytes();
            }
        }
        self.p.write_named(&mut m, file)?;
        Ok(())
    }
}
