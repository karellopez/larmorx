// SPDX-License-Identifier: Apache-2.0
//! The inflation, term by term (`specs/mris_inflate.md` §2, §3): what every option asks for.

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::energy::{Energy, Weights};
use larmorx_fs_surf::shape::{Four, Shape};

use super::explode;
use super::log::Records;
use super::options::{Options, RADIUS, text};
use super::watch::Watch;

/// The lines about the height.
#[derive(Clone, Debug)]
pub(crate) struct Progress {
    target: String,
    pub text: String,
}

impl Progress {
    pub fn new(target: f64) -> Progress {
        Progress {
            target: Progress::digits(target),
            text: String::new(),
        }
    }

    /// A height as it is printed.
    pub fn digits(height: f64) -> String {
        text("%2.3f", height)
    }

    pub fn tell(&mut self, step: i32, height: f64) {
        self.text += &format!(
            "\rstep {step:03}: RMS={} (target={})   ",
            Progress::digits(height),
            self.target
        );
    }

    /// The lines since the last time, printed.
    fn print(&mut self, p: &mut Process) {
        p.put_out(self.text.as_bytes());
        p.flush();
        self.text.clear();
    }
}

/// A surface on its way.
pub(crate) struct Inflation {
    pub shape: Shape,
    /// How far each vertex moved along its normals: the sulcal depth.
    pub depth: Vec<f32>,
    /// The last step of each vertex.
    pub moving: Vec<Four>,
    pub weights: Weights,
    pub steps: i32,
    pub averages: i32,
    pub target: f64,
    pub tolerance: f64,
    pub dt: f64,
    pub momentum: f64,
    /// Steps by line minimization.
    pub line: bool,
    /// The radius of the sphere wanted, mm.
    pub radius: f32,
    /// The vertices go back onto their sphere after every move.
    pub project: bool,
    /// The energy as last worked out, when working it out again would say nothing.
    pub known: Option<f64>,
    smooth: i32,
    hops: i32,
    /// The steps made so far.
    pub done: i32,
    /// The environment asks for the energies' parts (`FREESURFER_logSSE`), and how often they were told.
    told: Option<i32>,
    /// The file's faces are pairs that make quadrangles.
    pub quadrangles: bool,
    /// The stress from which a vertex is torn (`-explode`).
    explode: Option<f64>,
    /// The lines about a vertex; the log and the snapshots.
    pub watch: Watch,
    pub records: Option<Records>,
}

/// A step's gradient: nothing yet.
pub(crate) fn still(s: &Shape) -> Vec<Four> {
    vec![[0.0; 4]; s.vertices()]
}

impl Inflation {
    pub fn new(p: &Process, shape: Shape, o: &Options, steps: i32) -> Inflation {
        Inflation {
            watch: Watch::new(p, shape.vertices()),
            records: None,
            depth: vec![0.0; shape.vertices()],
            moving: still(&shape),
            weights: o.weights,
            steps,
            averages: o.averages,
            target: o.target,
            tolerance: o.tolerance,
            dt: o.dt,
            momentum: o.momentum,
            line: o.line,
            radius: RADIUS,
            project: false,
            known: None,
            smooth: o.smooth,
            hops: o.hops,
            done: 0,
            told: None,
            explode: o.explode,
            quadrangles: false,
            shape,
        }
    }

    /// A surface on its way elsewhere: nothing set.
    pub fn on_the_way(p: &Process, shape: Shape) -> Inflation {
        let o = Options {
            weights: Weights::default(),
            ..Options::default()
        };
        Inflation::new(p, shape, &o, 0)
    }

    /// §2: the neighbours, the measures kept as the original ones, the surface as large as it was.
    pub fn prepare(&mut self, p: &mut Process) -> Result<(), Stop> {
        let s = &mut self.shape;
        s.set_hops(p, self.hops)?;
        s.measure_normals_alone(p);
        s.store();
        s.average_positions(self.smooth);
        s.scale_to_original_area(p)?;
        // (the curvatures FreeSurfer computes here are for its snapshots)
        s.patch |= self.explode.is_some();
        Ok(())
    }

    /// Whether an energy or a term reads the distances to the neighbours.
    pub fn needs_distances(&self) -> bool {
        let w = &self.weights;
        w.distance != 0.0 || w.nonlinear_distance != 0.0 || w.spring != 0.0 || !self.project
    }

    /// Whether the energy alone reads the distances, and nobody asks to be told them.
    pub fn only_distances_error(&self, p: &Process) -> bool {
        let w = &self.weights;
        let others = w.nonlinear_distance != 0.0 || w.spring != 0.0;
        self.project && w.distance != 0.0 && !others && !p.env.is_set("FREESURFER_logSSE")
    }

    /// The energy of the surface as it is: its value when a step needs it; what the environment asks to be told.
    pub fn energy(&mut self, p: &mut Process) -> Result<f64, Stop> {
        let e = self.shape.energy(p, &self.weights, self.radius)?;
        self.watch
            .curvature_energy(p, &self.shape, self.weights.curvature)?;
        let e_total = e.total(&self.weights);
        self.known = None;
        if self.told.is_some() || p.env.is_set("FREESURFER_logSSE") {
            let k = self.told.unwrap_or(0) + 1;
            self.told = Some(k);
            self.tell(p, k, &e);
        } else if self.project && !e.care && self.watch.of(&self.shape).is_none() {
            self.known = Some(e_total);
        }
        Ok(e_total)
    }

    /// `FREESURFER_logSSE`'s lines.
    fn tell(&self, p: &mut Process, call: i32, e: &Energy) {
        let s = &self.shape;
        let f = |v: f64| text("%f", v);
        let mut t = format!("logSSE:{call} \n");
        if self.weights.distance != 0.0 {
            let has = s.distance.has(s.in_file_order().next().unwrap_or(0));
            t += &format!(" dist_avail:{}\n", f(f64::from(u8::from(has))));
            let first = s.in_file_order().next().unwrap_or(0);
            for i in s.rings.places(first, s.rings.used(first)) {
                let of = |d: &larmorx_fs_surf::shape::Distances| match d.values() {
                    Some(v) if d.has(first) => f(v[i].into()),
                    _ => f(0.0),
                };
                t += &format!(
                    " dist_n:{}\n dist_orig_n:{}\n",
                    of(&s.distance),
                    of(&s.original_distance)
                );
            }
            for (what, v) in [
                ("patch", f64::from(u8::from(s.is_patch()))),
                ("status", s.kind.into()),
                ("orig_area", s.totals.original_area.into()),
                ("total_area", s.totals.area.into()),
                ("neg_area", s.totals.negative_area.into()),
            ] {
                t += &format!(" mris->{what}:{}\n", f(v));
            }
        }
        let names = [
            "sse_area",
            "sse_neg_area",
            "sse_nl_area",
            "sse_nl_dist",
            "sse_dist",
            "sse_spring",
            "sse_tspring",
            "sse_curv",
            "sse_sphere",
        ];
        for ((l, e), name) in e.parts(&self.weights).into_iter().zip(names) {
            if l * e != 0.0 {
                t += &format!("new {name} : {} \n", f(l * e));
            }
        }
        t += &format!("new sum = {} \n", f(e.total(&self.weights)));
        p.put_out(t.as_bytes());
    }

    /// One step along the gradient: its length in time.
    pub fn integrate(&mut self, p: &mut Process, gradient: &[Four], dt: f64) -> Result<f64, Stop> {
        if self.line {
            return self.line_step(p, gradient);
        }
        let (dt, momentum) = (dt as f32, self.momentum as f32);
        let (s, last) = (&mut self.shape, &mut self.moving);
        self.watch.moving(p, s, gradient, last, dt.into(), momentum);
        s.momentum_step(gradient, last, dt, momentum, 0);
        Ok(f64::from(dt))
    }

    /// §3: the inflation.
    pub fn inflate(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.quadrangles {
            self.shape.remove_triangle_links(p);
        }
        self.open_log(p, false)?;
        self.shape.measure(p)?;
        self.snapshot(p, 0)?;
        let s = &mut self.shape;
        s.set_original();
        s.measure_original_distances(p)?;
        self.energy(p)?;
        let mut height = self.shape.rms_height();
        let mut progress = Progress::new(self.target);
        progress.tell(0, height);
        progress.print(p);
        self.depth.fill(0.0);
        let given = self.weights.distance;
        let mut averages = self.averages;
        if let Some(r) = &mut self.records {
            let height = Progress::digits(height);
            r.tell(&format!(
                "000: dt: 0.0000, rms height={height}, avgs={averages}"
            ));
        }
        while averages >= 0 {
            self.weights.distance = (f64::from(given) * f64::from(averages).sqrt()) as f32;
            for t in self.done..self.done.saturating_add(self.steps) {
                if let Some(threshold) = self.explode {
                    return Err(explode::first_step(p, &self.shape, threshold));
                }
                let gradient = self.gradient(p, averages)?;
                let made = self.integrate(p, &gradient, self.dt)?;
                self.shape.add_along_normals(&mut self.depth, &self.moving);
                self.shape.measure(p)?;
                self.energy(p)?;
                height = self.shape.rms_height();
                if (t + 1) % 5 == 0 {
                    progress.tell(t + 1, height);
                    progress.print(p);
                    if let Some(r) = &mut self.records {
                        r.tell(&format!(
                            "{:03}: dt: {}, rms height={}, avgs={averages}, l_dist={}\n",
                            t + 1,
                            text("%2.4f", f64::from(made as f32)),
                            Progress::digits(height),
                            text("%2.2f", self.weights.distance.into())
                        ));
                    }
                }
                self.snapshot(p, t + 1)?;
                if height < self.target {
                    break;
                }
            }
            self.done = self.done.saturating_add(self.steps.max(0));
            if averages == 0 || height < self.target {
                break;
            }
            averages /= 2;
        }
        p.put_out(b"\ninflation complete.\n");
        Ok(())
    }

    /// §3's terms 3 to 6.
    fn gradient(&mut self, p: &mut Process, averages: i32) -> Result<Vec<Four>, Stop> {
        let mut d = still(&self.shape);
        let (s, w, watch) = (&self.shape, self.weights, &mut self.watch);
        s.pull_to_distances(&mut d, w.distance);
        watch.distances(p, s, &d, w.distance)?;
        watch.averaged(p, s, &mut d, averages);
        s.normal_springs(&mut d, w.normal_spring);
        s.tangential_springs(&mut d, w.tangential_spring);
        s.curvature_term(p, &mut d, w.curvature)?;
        watch.curvature(p, s, w.curvature)?;
        s.springs(&mut d, w.spring);
        watch.springs(p, s, w.spring, false);
        s.normalized_springs(&mut d, w.normalized_spring);
        watch.springs(p, s, w.normalized_spring, true);
        Ok(d)
    }
}
