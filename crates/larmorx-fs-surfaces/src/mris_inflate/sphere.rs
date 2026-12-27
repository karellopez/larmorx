// SPDX-License-Identifier: Apache-2.0
//! The inflation to a sphere (`specs/mris_inflate.md` §3b: `-sphere`).

use larmorx_fs_core::{Process, Stop};

use super::inflation::{Inflation, still};
use super::options::text;

impl Inflation {
    /// How far the vertices are from the sphere: the root of the mean of the squares, mm.
    fn off_sphere(&mut self) -> f64 {
        (self.shape.sphere_error(self.radius) / self.shape.vertices() as f64).sqrt()
    }

    pub fn make_sphere(&mut self, p: &mut Process) -> Result<(), Stop> {
        let radius = f64::from(self.radius);
        p.put_out(b"Entering MRISinflateToSphere()\n");
        if self.quadrangles {
            self.shape.remove_triangle_links(p);
        }
        if self.done == 0 {
            self.open_log(p, true)?;
        } else {
            self.tell_again(p);
        }
        self.shape.measure(p)?;
        self.shape.store();
        let mut off = self.off_sphere();
        let least = text("%2.2f", self.tolerance * radius / 100.0);
        p.put_out(format!("inflating to sphere (rms error < {least})\n").as_bytes());
        if self.done == 0 {
            self.snapshot(p, 0)?;
        }
        self.energy(p)?;
        let mut averages = self.averages;
        if let Some(r) = &mut self.records
            && self.done == 0
        {
            let off = text("%2.3f", off);
            r.tell(&format!(
                "000: dt: 0.0000, rms radial error={off}, avgs={averages}\n"
            ));
        }
        if self.done == 0 {
            let t = format!(
                "000: dt: 0.0000, rms radial error={}, avgs={averages}\n",
                text("%2.3f", f64::from(off as f32))
            );
            p.put_out(t.as_bytes());
            self.depth.fill(0.0);
        }
        let near = |off: f64, tolerance: f64| 100.0 * off / radius < tolerance;
        while averages >= 0 {
            let dt = f64::from((averages as f32).sqrt() + 1.0) * self.dt;
            let last = self.done.saturating_add(self.steps);
            for t in self.done..last {
                let mut d = still(&self.shape);
                let (s, w, watch) = (&mut self.shape, self.weights, &mut self.watch);
                s.pull_to_distances(&mut d, w.distance);
                watch.distances(p, s, &d, w.distance)?;
                s.pull_to_sphere(&mut d, w.sphere, self.radius);
                watch.sphere(p, s, &d, w.sphere, self.radius);
                if self.expansion.abs() >= f64::from(f32::EPSILON) {
                    s.push_outwards(&mut d, self.expansion);
                    watch.outwards(p, s, self.expansion);
                }
                s.push_hollows(&mut d, w.convexity);
                watch.hollow(p, s, w.convexity);
                s.tangential_springs(&mut d, w.tangential_spring);
                watch.averaged(p, s, &mut d, averages);
                s.springs(&mut d, w.spring);
                watch.springs(p, s, w.spring, false);
                s.normalized_springs(&mut d, w.normalized_spring);
                watch.springs(p, s, w.normalized_spring, true);
                let made = self.integrate(p, &d, dt)?;
                self.shape.add_along_normals(&mut self.depth, &d);
                self.shape.measure(p)?;
                self.energy(p)?;
                off = self.off_sphere();
                if (t + 1) % 5 == 0 {
                    let rest = format!(
                        ": dt: {}, rms radial error={}, avgs={averages}\n",
                        text("%2.4f", f64::from(made as f32)),
                        text("%2.3f", f64::from(off as f32))
                    );
                    p.put_out(format!("{:03}/{last}{rest}", t + 1).as_bytes());
                    if let Some(r) = &mut self.records {
                        r.tell(&format!("{:03}{rest}", t + 1));
                    }
                }
                self.snapshot(p, t + 1)?;
                if near(off, self.tolerance) {
                    break;
                }
            }
            self.done = self.done.saturating_add(self.steps.max(0));
            if averages == 0 || near(off, self.tolerance) {
                break;
            }
            averages /= 4;
            p.put_out(format!("reducing # of averages to {averages}\n").as_bytes());
        }
        p.put_out(b"\nspherical inflation complete.\n");
        Ok(())
    }
}
