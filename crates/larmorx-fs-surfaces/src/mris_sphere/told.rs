// SPDX-License-Identifier: Apache-2.0
//! What `-debug` shows and the log of `-w` keeps of the unfolding (`specs/mris_sphere.md` §5 to §11).

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;

use super::literal::{Extra, Unfolding, first_settings, none};
use crate::mris_inflate::text;

impl Unfolding<'_> {
    pub(super) fn show(p: &Process) -> bool {
        p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0
    }

    /// A line of the log, when there is one.
    pub(super) fn log(&mut self, line: &str) {
        if let Some(r) = &mut self.run.records {
            r.tell(line);
        }
    }

    /// Whether anybody is told anything.
    pub(super) fn told(&self, p: &Process) -> bool {
        self.run.records.is_some() || Unfolding::show(p)
    }

    /// The first two lines about the settings as they are now.
    pub(super) fn now(&self, p: &Process) -> String {
        let mut o = self.o.clone();
        (o.tolerance, o.averages, o.dt) = (self.run.tolerance, self.run.averages, self.dt);
        let hops = self.run.shape.hops;
        first_settings(p, &o, &self.run.weights, hops, Extra::default())
    }

    /// The settings on standard error, and in the log when `log`.
    pub(super) fn tell_settings(&mut self, p: &mut Process, log: bool) {
        if !self.told(p) {
            return;
        }
        let t = self.now(p);
        if Unfolding::show(p) {
            p.put_err(t.as_bytes());
        }
        if log {
            self.log(&t);
        }
    }

    /// The log opened, when there is one and it is not open yet; the settings in it.
    pub(super) fn open(&mut self, p: &mut Process, who: &str, line: u32) -> Result<(), Stop> {
        let anew = self.run.done == 0;
        if let Some(mut r) = self.run.records.take() {
            r.open(p, anew, who, line)?;
            self.run.records = Some(r);
        }
        Ok(())
    }

    /// The rings neighbours are drawn from, on standard output and in the log.
    pub(super) fn tell_rings(&mut self, p: &mut Process, counts: &[i32]) {
        let of = |(r, n): (usize, &i32)| format!("{r}: {n} | ");
        let from = self.run.shape.hops as usize + 1;
        let t: String = counts.iter().enumerate().skip(from).map(of).collect();
        let t = t + "\n";
        if Unfolding::show(p) {
            p.put_out(t.as_bytes());
        }
        self.log(&t);
    }

    /// The weight of the folds against that of the distances.
    pub(super) fn tell_ratio(&mut self, p: &mut Process) {
        let w = &self.run.weights;
        if none(w.distance.into()) {
            return;
        }
        let all = [
            ("nlarea", f64::from(w.nonlinear_area)),
            ("area", w.area.into()),
            ("parea", w.parea.into()),
            ("spring", w.spring),
        ];
        let Some((name, l)) = all.into_iter().find(|&(_, l)| !none(l)) else {
            return;
        };
        let by = f64::from((l / f64::from(w.distance)) as f32);
        let t = format!("{name}/dist = {}\n", text("%2.3f", by));
        if Unfolding::show(p) {
            p.put_out(t.as_bytes());
        }
        self.log(&t);
    }

    /// How the surface stands after a step of the length `dt`; `energy` none at the end, when nothing is measured any more.
    pub(super) fn status(
        &mut self,
        p: &mut Process,
        dt: f64,
        energy: Option<f64>,
        averages: i32,
    ) -> Result<(), Stop> {
        if !Unfolding::show(p) {
            return Ok(());
        }
        let s = &self.run.shape;
        let (t, w) = (&s.totals, &self.run.weights);
        let share = |a: f64, b: f64| if b == 0.0 { 0.0 } else { 100.0 * a / b };
        let below = f64::from(t.negative_area);
        let below = share(below, below + f64::from(t.area));
        let was = share(t.negative_original_area.into(), t.original_area.into());
        let (below, was) = (text("%2.3f", below), text("%2.2f", was));
        let folded = s.faces_inside_out();
        let single = |v: f64| f64::from(v as f32);
        let (dt, e) = (single(dt), single(energy.unwrap_or(0.0)));
        let line = if none(w.tangential_spring) {
            let [area, angle, distance] = match energy {
                Some(_) => s.rms_errors(),
                None => [0.0; 3],
            };
            format!(
                "{:03}: dt: {}, sse: {} ({}, {}, {}), neg: {folded} (%{below}:%{was}), avgs: {averages}\n",
                self.run.done,
                text("%2.2f", dt),
                text("%2.1f", e),
                text("%2.3f", area.into()),
                text("%2.1f", angle.into()),
                text("%2.3f", distance.into())
            )
        } else {
            let there =
                |s: &Shape| s.distance.values().is_some() && s.original_distance.values().is_some();
            let e = if there(s) { e } else { 0.0 };
            let less = self.last.map_or(0.0, |last| 100.0 * (last - e) / last);
            let less = if less > 0.0 { less } else { 0.0 };
            self.last = Some(e);
            format!(
                "{:03}: dt: {}, sse: {}  neg: {folded} (%{below}:%{was}), avgs: {averages}, {}%\n",
                self.run.done,
                text("%2.4f", dt),
                text("%2.1f", e),
                text("%2.2f", less)
            )
        };
        p.put_err(line.as_bytes());
        self.log(&line);
        Ok(())
    }

    /// The unfolding's last lines, before and after the surface goes back onto its sphere.
    pub(super) fn tell_end(&mut self, p: &mut Process, error: &str) -> Result<(), Stop> {
        let hours = self.began.elapsed().as_secs_f64() / 3600.0;
        let took = format!("unfolding took {} hours\n", text("%2.2f", hours));
        if Unfolding::show(p) {
            p.put_out(b"optimization complete.\n");
            p.put_out(took.as_bytes());
        }
        self.log(&took);
        let averages = self.run.averages;
        self.status(p, 0.0, None, averages)?;
        self.log(&format!("final distance error %{error}\n"));
        Ok(())
    }
}
