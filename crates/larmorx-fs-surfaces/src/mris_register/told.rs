// SPDX-License-Identifier: Apache-2.0
//! What `-w` says and leaves (`specs/mris_register.md` §6a): a log, how the surface stands after every step, the features as they are
//! compared, the surface every so many steps.

use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::normalize;
use larmorx_fs_surf::map::sample;
use larmorx_fs_surf::shape::{Four, Shape, set};
use larmorx_fs_surf::values;

use super::literal::Registration;
use crate::mris_inflate::inflation::Part;
use crate::mris_inflate::text;
use crate::mris_sphere::literal::Unfolding;

/// `(%2.2f, %2.2f, %2.2f)` of three angles in degrees.
fn degrees(angles: [f32; 3]) -> String {
    let [a, b, g] = angles.map(|a| text("%2.2f", f64::from(a) * 180.0 / std::f64::consts::PI));
    format!("({a}, {b}, {g})")
}

/// A line on standard output and in the log, for whoever listens.
pub(super) fn both(p: &mut Process, u: &mut Unfolding, line: &str) {
    if Unfolding::show(p) {
        p.put_out(line.as_bytes());
    }
    u.log(line);
}

/// A line on standard output for whoever listens.
pub(super) fn aloud(p: &mut Process, line: &str) {
    if Unfolding::show(p) {
        p.put_out(line.as_bytes());
    }
}

impl Registration<'_> {
    /// The log of a registration opened (what an earlier one wrote stays), and the settings in it.
    pub(super) fn open_log(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        settings: &str,
    ) -> Result<(), Stop> {
        let anew = u.run.done == 0;
        let Some(r) = &mut u.run.records else {
            return Ok(());
        };
        if let Err(name) = r.open_named(p, anew, "MRISregister", 0) {
            let t = [b"mris_register: could not open log file ", &name[..]].concat();
            p.error_exit(codes::NO_FILE, &t)?;
            return Err(Stop::Exit(255));
        }
        r.tell(settings);
        Ok(())
    }

    /// Where a feature comes from.
    pub(super) fn tell_feature(&self, p: &mut Process, u: &mut Unfolding, k: usize) {
        if let Some(name) = &self.o.curvature[k] {
            let name = String::from_utf8_lossy(name);
            let side = String::from_utf8_lossy(self.surface.hemisphere.prefix());
            aloud(
                p,
                &format!("reading precomputed curvature from {side}{name}\n"),
            );
            u.log(&format!("using precomputed curvature from {side}{name}\n"));
        } else {
            let name = String::from_utf8_lossy(&self.o.original);
            both(p, u, &format!("calculating curvature of {name} surface\n"));
        }
    }

    /// Before a width's maps are made.
    pub(super) fn tell_width(&self, p: &mut Process, u: &mut Unfolding, sigma: f32) {
        let s = text("%2.2f", sigma.into());
        aloud(p, &format!("\nblurring surfaces with sigma={s}...\n"));
        u.log(&format!("\ncorrelating surfaces with with sigma={s}\n"));
    }

    /// The average brain's feature `k` as the vertices' canonical places read it off the file's own map.
    fn canonical(&self, p: &mut Process, s: &Shape, k: usize) -> (Shape, Vec<f32>) {
        let at: Vec<Four> = s.positions(set::CANONICAL).into_owned();
        let mut there = Shape::bare(s.mesh.clone(), at);
        there.threads = s.threads;
        let v = sample(p, &mut there, &self.atlas, 3 * k);
        (there, v)
    }

    /// A width's numbers in files: the average brain's (`first`: the normalized ones too), the surface's as they are compared.
    pub(super) fn write_width(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        k: usize,
        sigma: f32,
        first: bool,
    ) -> Result<(), Stop> {
        aloud(p, "done.\n");
        let Some(stem) = u.run.records.as_ref().map(|r| r.stem()) else {
            return Ok(());
        };
        let name = |end: String| [&stem[..], end.as_bytes()].concat();
        let (there, wanted) = self.canonical(p, &u.run.shape, k);
        if first {
            let [x, y, z, _] = there.at.first().copied().unwrap_or_default();
            let [x, y, z] = [x, y, z].map(|c| text("%2.1f", c.into()));
            u.log(&format!(
                "writing target curvature, i=0, start_t={}, sno={k}, v0=({x}, {y}, {z})\n",
                u.run.done
            ));
            let mut v = wanted.clone();
            normalize(p, &there, &mut v);
            values::write_values(p, self.surface, &v, &name(format!(".target{k}")))?;
        }
        let s = text("%2.2f", sigma.into());
        let file = name(format!(".sno{k}_target_blur{s}"));
        values::write_values(p, self.surface, &wanted, &file)?;
        let own = u.run.fitting.as_ref().map(|f| f.own.clone());
        let file = name(format!(".sno{k}_blur{s}"));
        values::write_values(p, self.surface, &own.unwrap_or_default(), &file)?;
        Ok(())
    }

    /// How the surface stands before the first rotation, and the surface as it is.
    pub(super) fn before_turn(&self, p: &mut Process, u: &mut Unfolding) -> Result<(), Stop> {
        if !u.told(p) {
            return Ok(());
        }
        u.run.shape.measure_for_steps(p, true)?;
        let e = u.run.energy(p)?;
        let averages = u.run.averages;
        let line = u.status_line(p, 0.0, Some(e), averages);
        both(p, u, &line);
        u.tell_parts(p);
        u.run.snapshot(p, 0)
    }

    /// The first rotation, once it is made.
    pub(super) fn tell_turn(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        k: usize,
        angles: [f32; 3],
        sum: f64,
    ) -> Result<(), Stop> {
        let line = format!(
            "rotating brain by {}, final sse: {}\n",
            degrees(angles),
            text("%2.2f", sum)
        );
        both(p, u, &line);
        if self.o.steps == 0 {
            return Ok(());
        }
        let Some(r) = &mut u.run.records else {
            return Ok(());
        };
        let name = [&r.stem()[..], format!(".sno{k}.rotated").as_bytes()].concat();
        if p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0 {
            p.put_out(&[b"writing rigid aligned surface to ", &name[..], b"\n"].concat());
        }
        r.write_shape(p, &u.run.shape, &name)
    }

    /// Before a round of integrations from `averages` averages down.
    pub(super) fn before_round(&self, p: &mut Process, u: &mut Unfolding, averages: i32) {
        if !u.told(p) {
            return;
        }
        let given = std::mem::replace(&mut u.run.averages, averages);
        let t = self.settings_now(p, u);
        u.run.averages = given;
        if Unfolding::show(p) {
            p.put_err(t.as_bytes());
        }
        u.log(&t);
        u.tell_ratio(p);
    }

    /// A registration's last line, and its log closed.
    pub(super) fn after(&self, p: &mut Process, u: &mut Unfolding, began: std::time::Instant) {
        let hours = text("%2.2f", began.elapsed().as_secs_f64() / 3600.0);
        both(p, u, &format!("registration took {hours} hours\n"));
        if let Some(r) = &mut u.run.records {
            r.close();
        }
    }

    /// Several fields' numbers of one width, in files of the current folder: `held`, what the surface holds from before (FreeSurfer's name
    /// for that file says something else: its target), and every field's own; at the `first` width `held` in a file beside the surface too.
    pub(super) fn write_fields(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        held: &[f32],
        sigma: f32,
        first: bool,
    ) -> Result<(), Stop> {
        let Some(stem) = u.run.records.as_ref().map(|r| r.stem()) else {
            return Ok(());
        };
        if first {
            values::write_values(p, self.surface, held, &[&stem[..], b".target"].concat())?;
        }
        let side: &[u8] = if self.surface.hemisphere.code() == 1 {
            b"rh"
        } else {
            b"lh"
        };
        let width = (2.0 * f64::from(sigma)) as i32;
        let name = |what: &str, i: usize| {
            let end = format!(".{what}_{i}_{width}");
            [b"./", side, end.as_bytes()].concat()
        };
        let parts = u.run.fitting.as_ref().map_or(&[][..], |f| &f.parts);
        let there: Vec<&Part> = parts.iter().filter(|q| q.weight + q.polar != 0.0).collect();
        // (all that were given at the first width, those that weigh something at the others)
        let n = if first {
            self.o.fields.len()
        } else {
            there.len()
        };
        p.put_err(format!("writing target curvature for field {n}\n").as_bytes());
        values::write_values(p, self.surface, held, &name("target", n))?;
        for (i, q) in there.iter().enumerate() {
            p.put_err(format!("writing source curvature for field {i}\n").as_bytes());
            values::write_values(p, self.surface, &q.own, &name("source", i))?;
        }
        Ok(())
    }
}

/// Before the search looks around by `d` radians: the least error so far.
pub(super) fn begins(p: &mut Process, d: f64, least: f64) {
    let d = text("%2.2f", d * 180.0 / std::f64::consts::PI);
    let least = text("%2.2f", least);
    aloud(p, &format!("scanning {d} degree nbhd, min sse = {least}\n"));
}

/// Where it looks, written over the line before.
pub(super) fn looks(p: &mut Process, here: [f32; 3], best: [f32; 3], least: f64) {
    if !Unfolding::show(p) {
        return;
    }
    let far = |a: f32| f64::from(a) * 180.0 / std::f64::consts::PI;
    let [a, b, g] = here.map(|a| text("%+2.2f", far(a)));
    let (best, least) = (degrees(best), text("%2.1f", least));
    p.put_out(format!("\r({a}, {b}, {g}), min @ {best} = {least}   ").as_bytes());
}

/// Where it turned the surface.
pub(super) fn turned(p: &mut Process, u: &mut Unfolding, best: [f32; 3], least: f64) {
    let (best, e) = (degrees(best), text("%2.2f", least));
    aloud(p, &format!("min sse = {e} at {best}\n"));
    u.log(&format!("rotating brain by {best}, sse: {e}\n"));
}
