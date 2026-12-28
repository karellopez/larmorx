// SPDX-License-Identifier: Apache-2.0
//! `--fill-ribbon`: the cortex' ribbon filled with the values of its nearest vertices (`MRIsurf2VolOpt`; spec §6.2).

use larmorx_core::defects::{FS_1268, FS_1269, FS_1270, FS_1271, FS_1272, FS_1273, FS_2023};
use larmorx_core::wide;
use larmorx_fs_core::fsenv::ColorTableReader;
use larmorx_fs_core::labels::label::LabelPoint;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{ColorTable, Lta, Mri, types};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;
use larmorx_fs_surf::{Hemisphere, Surface};
use larmorx_fs_volumes::formats::AnyFormat;

use super::onto::{Labels, Row, Rows, rows};
use super::{Run, by_region};
use crate::files;
use crate::nearest::{Cells, Search};
use crate::speech::{CRASHED, number, refuse, say, told};

/// The ribbon's parts: the cortex of the left and of the right hemisphere.
const LEFT: i32 = 3;
const RIGHT: i32 = 42;

/// The colour table of FreeSurfer's environment.
struct Colours;

impl ColorTableReader for Colours {
    type Table = ColorTable;
    fn read(&mut self, p: &mut Process, path: &[u8]) -> Option<ColorTable> {
        p.ctab_read_ascii(path)
    }
}

fn new(m: Returned<Matrix>) -> Result<Matrix, Stop> {
    match m {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

fn through(m: &[[f32; 4]; 3], x: [f32; 3]) -> [f32; 3] {
    m.map(|m| x[0] * m[0] + x[1] * m[1] + x[2] * m[2] + m[3])
}

/// A slice's voxels of the ribbon, by their numbers in the volume, and their nearest vertices.
type Near = Vec<(usize, u32)>;

/// The first voxel whose nearest vertex FreeSurfer's search does not reach, and that vertex.
type Beyond = Option<([usize; 3], u32)>;

/// The way between the ribbon and the output.
struct Way {
    /// The output's grid.
    out: Mri,
    /// From its voxels to the ribbon's, and to the surface's coordinates.
    voxel: Option<Rows>,
    place: [[f32; 4]; 3],
    /// The matrices as FreeSurfer shows them where a voxel has no vertex near: from the output's voxels to the ribbon's, `T`, `R`, `M`.
    shown: [Matrix; 4],
}

impl Run<'_> {
    /// `--fill-ribbon`.
    pub(super) fn filled(
        &mut self,
        surface: &Surface,
        regions: Option<&[i32]>,
        many: usize,
    ) -> Result<i32, Stop> {
        let o = self.o;
        let n = surface.position.len();
        self.environment()?;
        let ribbon = self.ribbon()?;
        let mut points = Vec::new();
        if let Some(of) = regions {
            let (begin, vertices) = by_region(of, many);
            let without = begin.windows(2).any(|b| b[0] == b[1]);
            self.p.put_out(b"Mapping\n");
            if without
                && told(
                    self.p,
                    &FS_1268,
                    "FreeSurfer's crash",
                    "a region without a vertex maps nothing",
                )
            {
                return Err(CRASHED);
            }
            points.extend(vertices.into_iter().map(|v| LabelPoint {
                vno: v as i32,
                ..LabelPoint::default()
            }));
        } else {
            for name in &o.labels {
                points.extend_from_slice(self.label(name)?.points());
            }
            self.p.put_out(b"Mapping\n");
        }
        if let Some(least) = o.least_stat {
            // (a number that is none is not below)
            points.retain(|x| {
                f64::from(x.stat).partial_cmp(&least) != Some(std::cmp::Ordering::Less)
            });
        }
        let vertex = |x: &LabelPoint| usize::try_from(x.vno).ok().filter(|&v| v < n);
        if let Some(k) = points.iter().position(|x| vertex(x).is_none())
            && !told(self.p, &FS_1269, "the point left out", "an error")
        {
            let text = format!(
                "ERROR: label point {k} is at vertex {}, not one of the surface's {n} vertices",
                points[k].vno
            );
            return Err(refuse(self.p, &[text.as_bytes()]));
        }
        let mut overlay = vec![0f32; n];
        let mut found = None;
        points
            .iter()
            .filter_map(vertex)
            .for_each(|v| overlay[v] = 1.0);
        let mut out = self.ribbon_filled(surface, &ribbon, &overlay, &mut found)?;
        self.p.mri_add_command_line(&mut out, &o.command);
        if ribbon.ct.is_some() {
            out.ct = self.p.ctab_deep_copy(ribbon.ct.as_ref());
        }
        let name = o.out.as_deref().unwrap_or_default();
        let status = self.p.write_named(&mut out, name)?;
        if status != 0 {
            return Ok(status & 0xff);
        }
        drop(out);
        let Some(name) = &o.stat else {
            return Ok(0);
        };
        self.p.put_out(b"Mapping stats\n");
        for x in &points {
            if let Some(v) = vertex(x) {
                overlay[v] = x.stat;
            }
        }
        let mut out = self.ribbon_filled(surface, &ribbon, &overlay, &mut found)?;
        Ok(self.p.write_named(&mut out, name)? & 0xff)
    }

    /// FreeSurfer's record of its environment, which the output holds.
    fn environment(&mut self) -> Result<(), Stop> {
        if self.p.env.get("FREESURFER_HOME").is_none() && self.p.mode().fix() {
            self.p
                .note(&FS_2023, "FreeSurfer's folder is not asked for");
            return Ok(());
        }
        if self.p.fsenv_getenv(&mut Colours).is_some() {
            return Ok(());
        }
        if told(self.p, &FS_1272, "FreeSurfer's crash", "status 1") {
            return Err(CRASHED);
        }
        Err(Stop::Exit(1))
    }

    /// The subject's ribbon.
    fn ribbon(&mut self) -> Result<Mri, Stop> {
        let o = self.o;
        let null = b"(null)".to_vec();
        let own = self.p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
        let mut folder = o.folder.clone();
        if own != folder
            && told(
                self.p,
                &FS_1273,
                "the environment's folder of subjects",
                "the program's folder of subjects",
            )
        {
            folder = own;
        }
        let folder = folder.unwrap_or(null);
        let subject = o.subject.as_deref().unwrap_or_default();
        let name = [&folder[..], b"/", subject, b"/mri/ribbon.mgz"].concat();
        say(self.p, &[b"Loading ", &name]);
        files::whole(self.p, &name)?.ok_or(Stop::Exit(1))
    }

    /// The transform's grid and matrices (§6.2.1's first two points).
    fn way(&mut self, ribbon: &Mri) -> Result<Way, Stop> {
        let mut lta = match &self.o.transform {
            None => self.p.transform_regdat2lta(ribbon, ribbon, None)?,
            Some(lta) => {
                let lta = lta.clone();
                if self.p.lta_mri_is_source(&lta, ribbon)? != 0 {
                    self.p.put_out(b"MRIsurf2VolOpt(): ribbon is source\n");
                    lta
                } else if self.p.lta_mri_is_target(&lta, ribbon)? != 0 {
                    self.p.put_out(b"MRIsurf2VolOpt(): inverting LTA\n");
                    let mut lta = lta;
                    match self.p.lta_invert(&mut lta, LtaInto::New)? {
                        Returned::New(l) => l,
                        _ => return Err(Stop::Exit(1)),
                    }
                } else {
                    let text = b"ERROR: MRIsurf2VolOpt(): ribbon is neither source nor target\n";
                    self.p.put_out(text);
                    if told(self.p, &FS_1270, "FreeSurfer's crash", "status 1") {
                        return Err(CRASHED);
                    }
                    return Err(Stop::Exit(1));
                }
            }
        };
        let g = lta.xforms.first().ok_or(Stop::Exit(1))?.dst.clone();
        let mut out = self
            .p
            .mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, 1)?;
        self.p.use_vol_geom(&g, &mut out)?;
        let r = self.registration(&lta)?;
        if lta.kind != lta_type::LINEAR_VOX_TO_VOX {
            self.p
                .lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
        }
        self.p.lta_fill_inverse(&mut lta)?;
        let back = lta.inv_xforms.first().and_then(|x| x.m_l.clone());
        let back = back.ok_or(Stop::Exit(1))?;
        // (inverted twice, as FreeSurfer does)
        let once = new(self.p.matrix_inverse(Some(&r), None)?)?;
        let twice = new(self.p.matrix_inverse(Some(&once), None)?)?;
        let t = self.p.vox2ras_tkreg(&out.geom)?;
        let m = new(self.p.matrix_multiply(Some(&twice), Some(&t), None)?)?;
        Ok(Way {
            out,
            voxel: rows(&back),
            place: std::array::from_fn(|r| {
                std::array::from_fn(|c| m.at(r as i32 + 1, c as i32 + 1))
            }),
            shown: [back, t, once, m],
        })
    }

    /// A transform as `register.dat`'s matrix (`TransformLTA2RegDat`).
    fn registration(&mut self, lta: &Lta) -> Result<Matrix, Stop> {
        let p = &mut *self.p;
        let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
        let own = t.m_l.clone().ok_or(Stop::Exit(1))?;
        let voxels = match lta.kind {
            lta_type::REGISTER_DAT => return Ok(own),
            lta_type::LINEAR_VOX_TO_VOX => own,
            _ => {
                let (src, dst) = (p.extract_i_to_r(&t.src)?, p.extract_i_to_r(&t.dst)?);
                let back = new(p.matrix_inverse(Some(&dst), None)?)?;
                let half = new(p.matrix_multiply(Some(&back), Some(&own), None)?)?;
                new(p.matrix_multiply(Some(&half), Some(&src), None)?)?
            }
        };
        let back = new(p.matrix_inverse(Some(&voxels), None)?)?;
        let (src, dst) = (p.vox2ras_tkreg(&t.src)?, p.vox2ras_tkreg(&t.dst)?);
        let half = new(p.matrix_multiply(Some(&src), Some(&back), None)?)?;
        let to = new(p.matrix_inverse(Some(&dst), None)?)?;
        new(p.matrix_multiply(Some(&half), Some(&to), None)?)
    }

    /// `MRIsurf2VolOpt`: each voxel of this hemisphere's ribbon gets its nearest vertex' value. `found`: the voxels and their vertices,
    /// once they are known.
    fn ribbon_filled(
        &mut self,
        surface: &Surface,
        ribbon: &Mri,
        overlay: &[f32],
        found: &mut Option<Vec<Near>>,
    ) -> Result<Mri, Stop> {
        let way = self.way(ribbon)?;
        let near = match found {
            Some(near) => &*near,
            None => {
                let near = self.nearest(surface, ribbon, &way)?;
                &*found.insert(near)
            }
        };
        let mut out = way.out;
        let to = out.voxels.as_mut().ok_or(Stop::Exit(1))?;
        let to = to.as_chunks_mut::<4>().0;
        for &(voxel, vertex) in near.iter().flatten() {
            to[voxel] = overlay[vertex as usize].to_le_bytes();
        }
        Ok(out)
    }

    /// FreeSurfer's last words of a voxel whose nearest vertex its search does not reach.
    fn no_match(&mut self, way: &Way, voxel: [usize; 3], vertex: u32) {
        let x = through(&way.place, voxel.map(|v| v as f32));
        let [c, r, s] = voxel;
        let [a, b, d] = x;
        let text = format!(
            "ERROR: MRIsurf2VolOpt(): No Match: {c:3} {r:3} {s:3}    {a:6.2} {b:6.2} {d:6.2}\n"
        );
        self.p.put_out(text.as_bytes());
        let [a, b, d] = x.map(|v| number(f64::from(v)));
        let head = format!("0    {c} {r} {s}     ");
        let end = format!("  {vertex:5}");
        let line: [&[u8]; 7] = [head.as_bytes(), &a, b" ", &b, b" ", &d, end.as_bytes()];
        say(self.p, &line);
        let titles = ["V -------------------------", "T = [", "R = [", "M = ["];
        for (title, m) in titles.iter().zip(&way.shown) {
            say(self.p, &[title.as_bytes()]);
            self.p.matrix_print(Some(false), Some(m), 5);
        }
        self.p.flush();
    }

    /// The output's voxels in this hemisphere's ribbon and the vertex nearest to each, slice by slice.
    fn nearest(&mut self, surface: &Surface, ribbon: &Mri, way: &Way) -> Result<Vec<Near>, Stop> {
        let part = match surface.hemisphere {
            Hemisphere::Left => [LEFT, LEFT],
            Hemisphere::Right => [RIGHT, RIGHT],
            _ => [LEFT, RIGHT],
        };
        let g = &ribbon.geom;
        let extent = [g.width, g.height, g.depth].map(|n| n.max(0) as u32);
        let labels = Labels::of(ribbon).ok_or(Stop::Exit(1))?;
        let cortex = labels.any_of(ribbon.vox_per_vol as usize, part, self.threads);
        let g = &way.out.geom;
        let [row, rows, slices] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
        let mut near: Vec<(Near, Beyond)> = vec![Default::default(); slices];
        // (a way that is no number leads nowhere)
        let (Some(voxel), Some(cells)) = (way.voxel, Cells::new(&surface.position)) else {
            return Ok(Vec::new());
        };
        let jobs = near.iter_mut().enumerate().collect();
        each(self.threads, jobs, |(s, (near, beyond))| {
            let mut from = vec![0u32; row];
            let mut last = None;
            for r in 0..rows {
                wide::run(Row {
                    m: &voxel,
                    first: 0,
                    rest: [r as f32, s as f32, 1.0],
                    extent,
                    to: &mut from,
                });
                for (c, &from) in from.iter().enumerate() {
                    if !cortex.get(from as usize).is_some_and(|&c| c) {
                        continue;
                    }
                    let x = through(&way.place, [c, r, s].map(|v| v as f32));
                    let Some(v) = cells.nearest_from(x, Search::Table, last) else {
                        continue;
                    };
                    last = Some(v);
                    if !cells.in_reach(v, x) && beyond.is_none_or(|b| [c, r] < [b.0[0], b.0[1]]) {
                        *beyond = Some(([c, r, s], v));
                    }
                    if cells.distance(v, x) < 1000.0 {
                        near.push((c + row * (r + rows * s), v));
                    }
                }
            }
        });
        // (FreeSurfer goes through the columns, their rows, their slices)
        let first = near.iter().filter_map(|n| n.1).min();
        if let Some((voxel, vertex)) = first
            && told(
                self.p,
                &FS_1271,
                "FreeSurfer's crash",
                "the nearest of all vertices taken",
            )
        {
            self.no_match(way, voxel, vertex);
            return Err(CRASHED);
        }
        Ok(near.into_iter().map(|n| n.0).collect())
    }
}
