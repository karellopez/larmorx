// SPDX-License-Identifier: Apache-2.0
//! The log and the snapshots (`specs/mris_inflate.md` §7: `-w`).

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::sse::{add32, mul32, sqrt32, sub32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, columns};
use larmorx_fs_surf::{Hemisphere, Shape, Surface, names, values, write};

use super::inflation::Inflation;
use super::options::{Options, text};

/// What `-w` leaves.
pub(crate) struct Records {
    /// The base of every name.
    base: Vec<u8>,
    /// A snapshot after so many steps; none for 0 or less.
    every: i32,
    /// The surface as it was read, for its tags and faces.
    surface: Surface,
    /// The input's folder.
    folder: Vec<u8>,
    variable: bool,
    /// The log.
    file: Option<std::fs::File>,
}

impl Records {
    pub fn new(o: &Options, every: i32, surface: &Surface, input: &[u8], output: &[u8]) -> Records {
        let last = names::last_part(output);
        let base = match (&o.base, last.iter().position(|&c| c == b'.')) {
            (Some(name), _) => name.clone(),
            (None, Some(dot)) => last[dot + 1..].to_vec(),
            (None, None) => b"inflated".to_vec(),
        };
        Records {
            base,
            every,
            surface: surface.clone(),
            folder: names::folder(input).to_vec(),
            variable: o.variable,
            file: None,
        }
    }

    /// The same for a program that has the base of the names already.
    pub fn called(base: Vec<u8>, every: i32, surface: &Surface, input: &[u8]) -> Records {
        Records {
            base,
            every,
            surface: surface.clone(),
            folder: names::folder(input).to_vec(),
            variable: false,
            file: None,
        }
    }

    /// The log of the left or right hemisphere opened, when none is; whether it was. `anew`: what it held is gone.
    pub fn open(
        &mut self,
        p: &mut Process,
        anew: bool,
        who: &str,
        line: u32,
    ) -> Result<bool, Stop> {
        if self.file.is_some() {
            return Ok(false);
        }
        if let Err(name) = self.open_named(p, anew, who, line) {
            let at = format!("{BUILD_ROOT}/utils/mrisurf_metricProperties.cpp:8934");
            let t = format!("{at} Error opening parms.fp using filename ");
            p.put_err(&[t.as_bytes(), &name[..], b" mode w\n"].concat());
            return Err(Stop::Exit(1));
        }
        Ok(true)
    }

    /// That log opened with nothing said: its name when it cannot be.
    pub fn open_named(
        &mut self,
        p: &mut Process,
        anew: bool,
        who: &str,
        line: u32,
    ) -> Result<(), Vec<u8>> {
        let side: &[u8] = if self.surface.hemisphere == Hemisphere::Right {
            b"rh."
        } else {
            b"lh."
        };
        let name = names::cut(p, [side, &self.base[..], b".out"].concat(), who, line);
        let opened = std::fs::File::options()
            .write(true)
            .create(true)
            .truncate(anew)
            .append(!anew)
            .open(path_of(&name));
        self.file = Some(opened.map_err(|_| name)?);
        Ok(())
    }

    /// `<folder>/<hemi>.<base>`, which the names of the files beside the surface begin with.
    pub fn stem(&self) -> Vec<u8> {
        [
            &self.folder[..],
            b"/",
            side(self.surface.hemisphere),
            b".",
            &self.base[..],
        ]
        .concat()
    }

    /// The surface where the shape is, in a file.
    pub fn write_shape(&mut self, p: &mut Process, s: &Shape, name: &[u8]) -> Result<(), Stop> {
        place(&mut self.surface, s);
        write::mris_write(p, &self.surface, name)?;
        Ok(())
    }

    /// The log closed.
    pub fn close(&mut self) {
        self.file = None;
    }

    /// A line of the log, written at once: FreeSurfer's log has it too when its program crashes later.
    pub fn tell(&mut self, line: &str) {
        use std::io::Write;
        if let Some(f) = &mut self.file {
            // (a disk that is full: FreeSurfer says nothing either)
            let _ = f.write_all(line.as_bytes());
        }
    }
}

fn side(h: Hemisphere) -> &'static [u8] {
    match h {
        Hemisphere::Left => b"lh",
        Hemisphere::Right => b"rh",
        Hemisphere::Both => b"both",
        Hemisphere::Neither => b"unknown",
    }
}

impl Inflation {
    /// The log opened, and what it says of the settings.
    pub fn open_log(&mut self, p: &mut Process, sphere: bool) -> Result<(), Stop> {
        let show = sphere && p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0;
        let Some(mut r) = self.records.take() else {
            if show {
                self.listed = true;
                let [first, rest] = self.settings(p, None);
                p.put_err((first + &rest).as_bytes());
            }
            return Ok(());
        };
        let mut name = [&r.base[..], b".out"].concat();
        if sphere {
            let side: &[u8] = if r.surface.hemisphere == Hemisphere::Right {
                b"rh."
            } else {
                b"lh."
            };
            name = names::cut(p, [side, &name[..]].concat(), "MRISinflateToSphere", 2980);
        }
        let Ok(file) = std::fs::File::create(path_of(&name)) else {
            let at = format!("{BUILD_ROOT}/utils/mrisurf_metricProperties.cpp:8934");
            let t = format!("{at} Error opening parms.fp using filename ");
            p.put_err(&[t.as_bytes(), &name[..], b" mode w\n"].concat());
            return Err(Stop::Exit(1));
        };
        r.file = Some(file);
        self.listed = true;
        let [first, rest] = self.settings(p, Some(&r));
        if show {
            p.put_err(first.as_bytes());
        }
        r.tell(&(first + &rest));
        self.records = Some(r);
        Ok(())
    }

    /// The settings told once more, the first lines alone.
    pub fn tell_again(&mut self, p: &mut Process) {
        let [first, _] = self.settings(p, None);
        if p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0 {
            p.put_err(first.as_bytes());
        }
        if let Some(r) = &mut self.records {
            r.tell(&first);
        }
    }

    /// Where every vertex would go, `by` mm along its normal: told of the vertex somebody looks at, and written when there is a log.
    pub fn write_targets(&mut self, p: &mut Process, by: f32) -> Result<(), Stop> {
        let s = &self.shape;
        let to = |v: usize| -> [f32; 3] {
            std::array::from_fn(|k| add32(s.at[v][k], mul32(s.normal[v][k], by)))
        };
        if let Some(v) = self.watch.of(s) {
            let [x, y, z] = to(v).map(|c| text("%2.1f", c.into()));
            let by = text("%2.2f", by.into());
            let t = format!("v {v}: moving outwards {by}mm\nv{v}, target - {x} {y} {z}\n");
            p.put_out(t.as_bytes());
        }
        let Some(r) = &mut self.records else {
            return Ok(());
        };
        let places: Vec<Four> = (0..s.vertices())
            .map(|v| {
                let [x, y, z] = to(v);
                [x, y, z, 0.0]
            })
            .collect();
        let far: Vec<f32> = (places.iter().zip(&s.at))
            .map(|(a, b)| {
                let d: [f32; 3] = std::array::from_fn(|k| sub32(a[k], b[k]));
                sqrt32(add32(
                    add32(mul32(d[0], d[0]), mul32(d[1], d[1])),
                    mul32(d[2], d[2]),
                ))
            })
            .collect();
        let name = [&r.base[..], b".target_dist.0.mgz"].concat();
        p.put_out(&[b"writing target surface distances to ", &name[..], b"\n"].concat());
        place(&mut r.surface, s);
        values::write_values(p, &r.surface, &far, &name)?;
        let name = [&r.base[..], b".targets.0"].concat();
        p.put_out(&[b"writing target surface to ", &name[..], b"\n"].concat());
        let mut there = r.surface.clone();
        there.position = columns(&places);
        write::mris_write(p, &there, &name)?;
        Ok(())
    }

    /// The settings: the lines told every time, those told once.
    fn settings(&self, p: &Process, r: Option<&Records>) -> [String; 2] {
        let host = p.env.get("HOST").unwrap_or(b"unknown");
        let host = String::from_utf8_lossy(&host[..host.len().min(5)]).into_owned();
        let w = &self.weights;
        let mut t = format!(
            "tol={}, sigma=0.0, host={host:>5}, nav={}, nbrs={}",
            text("%2.1e", self.tolerance),
            self.averages,
            self.shape.hops
        );
        for (what, l) in [
            ("area", f64::from(w.area)),
            ("parea", w.parea.into()),
            ("nlarea", w.nonlinear_area.into()),
            ("nldist", w.nonlinear_distance.into()),
            ("angle", w.angle.into()),
            ("spring", w.spring),
            ("spring_norm", w.normalized_spring),
            ("tspring", w.tangential_spring),
            ("nspring", w.normal_spring),
            ("dist", w.distance.into()),
            ("sphere", w.sphere),
            ("expand", self.expansion),
            ("curv", w.curvature),
            ("convex", w.convexity),
        ] {
            if l.abs() >= f64::from(f32::EPSILON) {
                t += &format!(", l_{what}={}", text("%2.3f", l));
            }
        }
        t += "\n";
        t += &if self.line {
            "using quadratic fit line minimization\n".to_string()
        } else {
            format!(
                "mom={}, dt={}\n",
                text("%2.2f", self.momentum),
                text("%2.2f", self.dt)
            )
        };
        if self.target > 0.0 {
            t += &format!("desired rms height={}", text("%2.3f", self.target));
        }
        let first = std::mem::take(&mut t);
        let six = |v: f64| text("%f", v);
        let flags = i32::from(r.is_some_and(|r| r.variable));
        t += "complete_dist_mat 0\nrms 0\nsmooth_averages 0\nremove_neg 0\nico_order 0\nwhich_surface 0\n";
        t += "target_radius 0.000000\nnfields 0\nscale 0.000000\n";
        t += &format!("desired_rms_height {}\n", six(self.target));
        t += &format!("momentum {}\nnbhd_size 0\nmax_nbrs 0\n", six(self.momentum));
        t += &format!("niterations {}\nnsurfaces 0\nSURFACES 3\n", self.steps);
        t += &format!("flags {flags} ({flags})\nuse curv 0\nno sulc 0\nno rigid align 0\n");
        t += &format!(
            "mris->nsize {}\nmris->hemisphere {}\nrandomSeed {}\n\n",
            self.shape.hops,
            self.side.code(),
            p.random_seed()
        );
        [first, t]
    }

    /// The surface as it is after `t` steps, in a file.
    pub fn snapshot(&mut self, p: &mut Process, t: i32) -> Result<(), Stop> {
        let Some(r) = &mut self.records else {
            return Ok(());
        };
        if r.every <= 0 || t % r.every != 0 {
            return Ok(());
        }
        let geo = b".geo";
        let base = match r.base.windows(geo.len()).position(|w| w == geo) {
            Some(i) => [&r.base[..i], format!("{t:04}").as_bytes(), geo].concat(),
            None => [&r.base[..], format!("{t:04}").as_bytes()].concat(),
        };
        let name = [
            &r.folder[..],
            b"/",
            side(r.surface.hemisphere),
            b".",
            &base[..],
        ]
        .concat();
        // (FreeSurfer cuts a name at 1,023 bytes; its program ends at an input's name of 300 bytes already)
        place(&mut r.surface, &self.shape);
        let show = p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0;
        if show {
            p.put_out(&[b"writing ", &name[..]].concat());
        }
        write::mris_write(p, &r.surface, &name)?;
        if show {
            p.put_out(b"done.\n");
        }
        if self.shape.is_patch() {
            let file = [&name[..], b".patch"].concat();
            p.put_out(&[b"\nwriting patch to ", &file[..]].concat());
            write::write_binary_patch(p, &r.surface, &self.shape.border, &file)?;
            let file = [&name[..], b".curv"].concat();
            p.put_out(&[b"\nwriting curvature to ", &file[..]].concat());
            values::write_values(p, &r.surface, &self.bent, &file)?;
        }
        Ok(())
    }
}

/// The surface where the shape is.
fn place(surface: &mut Surface, shape: &Shape) {
    surface.position = columns(&shape.at);
    surface.mesh = shape.mesh.clone();
    surface.centre = shape.bounds.centre;
}
