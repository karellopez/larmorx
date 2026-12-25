// SPDX-License-Identifier: Apache-2.0
//! The log and the snapshots (`specs/mris_inflate.md` §7: `-w`).

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::process::{BUILD_ROOT, codes};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::columns;
use larmorx_fs_surf::{Hemisphere, Shape, Surface, names, write};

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
        let Some(mut r) = self.records.take() else {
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
            ("angle", w.angle.into()),
            ("spring", w.spring),
            ("spring_norm", w.normalized_spring),
            ("tspring", w.tangential_spring),
            ("nspring", w.normal_spring),
            ("dist", w.distance.into()),
            ("sphere", w.sphere),
            ("curv", w.curvature),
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
        let six = |v: f64| text("%f", v);
        let flags = i32::from(r.variable);
        t += "complete_dist_mat 0\nrms 0\nsmooth_averages 0\nremove_neg 0\nico_order 0\nwhich_surface 0\n";
        t += "target_radius 0.000000\nnfields 0\nscale 0.000000\n";
        t += &format!("desired_rms_height {}\n", six(self.target));
        t += &format!("momentum {}\nnbhd_size 0\nmax_nbrs 0\n", six(self.momentum));
        t += &format!("niterations {}\nnsurfaces 0\nSURFACES 3\n", self.steps);
        t += &format!("flags {flags} ({flags})\nuse curv 0\nno sulc 0\nno rigid align 0\n");
        t += &format!(
            "mris->nsize {}\nmris->hemisphere {}\nrandomSeed {}\n\n",
            self.shape.hops,
            r.surface.hemisphere.code(),
            p.random_seed()
        );
        r.tell(&t);
        self.records = Some(r);
        Ok(())
    }

    /// The surface as it is after `t` steps, in a file.
    pub fn snapshot(&mut self, p: &mut Process, t: i32) -> Result<(), Stop> {
        let Some(r) = &mut self.records else {
            return Ok(());
        };
        if r.every <= 0 || t % r.every != 0 {
            return Ok(());
        }
        if self.shape.is_patch() {
            let t = b"mris_inflate: larmorx does not do the snapshots (-w) of the exploding form (-explode) yet";
            p.error_exit(codes::UNSUPPORTED, t)?;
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
        write::mris_write(p, &r.surface, &name)?;
        Ok(())
    }
}

/// The surface where the shape is.
fn place(surface: &mut Surface, shape: &Shape) {
    surface.position = columns(&shape.at);
    surface.centre = shape.bounds.centre;
}
