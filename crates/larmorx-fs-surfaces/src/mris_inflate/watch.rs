// SPDX-License-Identifier: Apache-2.0
//! The lines about one vertex (`specs/mris_inflate.md` §4, §7: `-v`), and those about a pair of neighbours that the environment names
//! (`VDIAG1`, `VDIAG2`).

use larmorx_core::defects::FS_1309;
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::sse::{add32, add64, div32, mul32, mul64, sqrt32, sub32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Shape;
use larmorx_fs_surf::shape::{Distances, Four, set};

use super::options::text;

/// The vertices somebody looks at.
#[derive(Clone, Debug, Default)]
pub(crate) struct Watch {
    vertex: Option<usize>,
    pair: [Option<usize>; 2],
    /// The files about the vertex's distances so far.
    files: u32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    add32(
        add32(mul32(a[0], b[0]), mul32(a[1], b[1])),
        mul32(a[2], b[2]),
    )
}

fn three(a: &Four) -> [f32; 3] {
    [a[0], a[1], a[2]]
}

/// `(x, y, z)` in one format.
fn point(format: &str, a: [f32; 3]) -> String {
    let [x, y, z] = a.map(|c| text(format, c.into()));
    format!("({x}, {y}, {z})")
}

impl Watch {
    pub fn new(p: &Process, vertices: usize) -> Watch {
        let there = |v: i32| usize::try_from(v).ok().filter(|&v| v < vertices);
        let named = |name: &str| p.env.get(name).and_then(|v| there(atoi(v)));
        Watch {
            vertex: there(p.gdiag_no),
            pair: [named("VDIAG1"), named("VDIAG2")],
            files: 0,
        }
    }

    /// The vertex, when it is there.
    pub fn of(&self, s: &Shape) -> Option<usize> {
        self.vertex.filter(|&v| !s.is_ripped(v))
    }

    fn nothing(&self) -> bool {
        self.vertex.is_none() && self.pair == [None; 2]
    }

    /// After the distance term.
    pub fn distances(
        &mut self,
        p: &mut Process,
        s: &Shape,
        d: &[Four],
        weight: f32,
    ) -> Result<(), Stop> {
        if self.nothing() || f64::from(weight).abs() < 1e-15 {
            return Ok(());
        }
        let scale = s.distance_scale();
        let of = |l: &Distances, v: usize, i: usize| match l.values() {
            Some(x) if l.has(v) => x[i],
            _ => 0.0,
        };
        let [first, second] = self.pair;
        let mut all: Vec<usize> = [self.vertex, first, second].into_iter().flatten().collect();
        all.sort_unstable();
        all.dedup();
        for v in all {
            let places = s.rings.places(v, s.rings.used(v));
            if s.is_ripped(v) || places.is_empty() {
                continue;
            }
            let mut file = String::new();
            let mut total = [0f32; 3];
            let near = s.rings.within(v, s.rings.used(v));
            for (j, (i, &w)) in places.zip(near).enumerate() {
                let w = w as usize;
                let (before, now) = (of(&s.original_distance, v, i), of(&s.distance, v, i));
                let scaled = div32(before, scale);
                let e = sub32(now, scaled);
                file += &format!(
                    "{j:03}: {w:05}, {}   {}   {}\n",
                    text("%f", before.into()),
                    text("%f", now.into()),
                    text("%f", e.into())
                );
                if !s.is_ripped(w) {
                    let y: [f32; 3] = std::array::from_fn(|k| sub32(s.at[w][k], s.at[v][k]));
                    let square = dot(y, y);
                    if f64::from(square).abs() >= 1e-15 {
                        let l = sqrt32(square);
                        let by = if l.abs() < f32::EPSILON {
                            1.0
                        } else {
                            div32(1.0, l)
                        };
                        for (t, y) in total.iter_mut().zip(y) {
                            *t = add32(mul32(mul32(y, by), e), *t);
                        }
                    }
                }
                let pair = (Some(v), Some(w));
                if pair == (first, second) || pair == (second, first) {
                    let to = three(&s.at[w]);
                    let y: [f32; 3] = std::array::from_fn(|k| sub32(to[k], s.at[v][k]));
                    let square = dot(y, y);
                    if s.is_ripped(w) || f64::from(square).abs() < 1e-15 {
                        continue;
                    }
                    let l = sqrt32(square);
                    let by = if l.abs() < f32::EPSILON {
                        1.0
                    } else {
                        div32(1.0, l)
                    };
                    let two = |v: f32| text("%2.2f", v.into());
                    let [a, b, c] = y.map(|c| text("%2.3f", mul32(mul32(c, by), e).into()));
                    let t = format!(
                        "nbr {j} ({w:06}) @ {}, d0 {}, dt {}, delta {}\n\ty={a}, {b}, {c})\n",
                        point("%2.2f", to),
                        two(scaled),
                        two(now),
                        text("%2.3f", e.into())
                    );
                    p.put_out(t.as_bytes());
                }
            }
            if self.vertex == Some(v) {
                let name = format!("v{v}_dist_{:04}.log", self.files);
                self.files += 1;
                lay(p, &name, &file)?;
            }
            if self.vertex == Some(v) || first == Some(v) {
                if p.gdiag & larmorx_fs_core::mri::geom::DIAG_SHOW != 0 {
                    let by = div32(1.0, s.mean_neighbours);
                    let t = point("%2.3f", total.map(|t| mul32(t, by)));
                    p.put_out(format!("total delta={t}\n").as_bytes());
                }
                let t = format!("v {v}, distance term: {}\n", point("%2.3f", three(&d[v])));
                p.put_out(t.as_bytes());
            }
        }
        Ok(())
    }

    /// The gradient averaged; the lines before and after.
    pub fn averaged(&self, p: &mut Process, s: &Shape, d: &mut Vec<Four>, passes: i32) {
        // (FreeSurfer reads the vertex's record whether it is there or not)
        let v = self.vertex.filter(|_| passes > 0);
        if let Some(v) = v {
            let c = dot(three(&d[v]), three(&s.normal[v]));
            let c = text("%2.2f", c.into());
            p.put_out(format!("before averaging {passes} times dot = {c} ").as_bytes());
        }
        s.average_steps(d, passes);
        if let Some(v) = v {
            let (d, n) = (three(&d[v]), three(&s.normal[v]));
            let t = format!(
                " after dot = {} D = {}, N = {}\n",
                text("%2.2f", dot(n, d).into()),
                point("%2.2f", d),
                point("%2.1f", n)
            );
            p.put_out(t.as_bytes());
        }
    }

    /// What the springs add to the vertex.
    pub fn springs(&self, p: &mut Process, s: &Shape, weight: f64, normalized: bool) {
        let Some(v) = self.of(s) else { return };
        if weight.abs() < f64::from(f32::EPSILON) || !normalized && s.border[v] && s.area[v] >= 0.0
        {
            return;
        }
        let (sum, n) = s.offsets_around(v);
        let k = s.spring_scale();
        let what = if normalized {
            if n == 0 {
                return;
            }
            let by = div32(k, n as f32);
            let part = sum.map(|c| mul64(weight, f64::from(mul32(c, by))) as f32);
            format!("spring norm term: {}", point("%2.3f", part))
        } else {
            let mean = if n > 0 {
                sum.map(|c| div32(mul32(k, c), n as f32))
            } else {
                sum
            };
            let part = mean.map(|c| mul64(f64::from(c), weight) as f32);
            format!("spring term:         {}", point("%2.3f", part))
        };
        p.put_out(format!("v {v} {what}\n").as_bytes());
    }

    /// After the pull to the sphere.
    pub fn sphere(&self, p: &mut Process, s: &Shape, d: &[Four], weight: f64, radius: f32) {
        let Some(v) = self.of(s) else { return };
        if weight.abs() < f64::from(f32::EPSILON) {
            return;
        }
        let b = &s.bounds;
        let x = std::array::from_fn(|k| sub32(s.at[v][k], div32(add32(b.low[k], b.high[k]), 2.0)));
        let r = sqrt32(dot(x, x));
        if r.abs() < f32::EPSILON {
            return;
        }
        let t = format!(
            "v {v} sphere    term: {}, r={}\n",
            point("%2.3f", three(&d[v])),
            text("%2.2f", div32(sub32(radius, r), radius).into())
        );
        p.put_out(t.as_bytes());
    }

    /// What pushes every vertex outwards (`specs/mris_sphere.md` §3).
    pub fn outwards(&self, p: &mut Process, s: &Shape, weight: f64) {
        let Some(v) = self.of(s) else { return };
        let part = three(&s.normal[v]).map(|n| mul64(weight, n.into()) as f32);
        let t = format!("v {v} expansion term: {}\n", point("%2.3f", part));
        p.put_out(t.as_bytes());
    }

    /// What pushes the vertex out of a hollow (`specs/mris_sphere.md` §3).
    pub fn hollow(&self, p: &mut Process, s: &Shape, weight: f64) {
        let Some(v) = self.of(s) else { return };
        if weight.abs() < f64::from(f32::EPSILON) {
            return;
        }
        let (sum, n) = s.offsets_around(v);
        let mean = if n > 0 {
            sum.map(|c| div32(c, n as f32))
        } else {
            sum
        };
        let normal = three(&s.normal[v]);
        let c = dot(mean, normal);
        let c = if c < 0.0 { 0.0 } else { c };
        let part = normal.map(|n| mul64(weight, f64::from(mul32(c, n))) as f32);
        let t = format!("v {v} convexity term: {}\n", point("%2.3f", part));
        p.put_out(t.as_bytes());
    }

    /// Where the vertex is when an integration begins, and its `value` (§5).
    pub fn begins(&self, p: &mut Process, s: &Shape, value: &[f32]) {
        let Some(v) = self.of(s) else { return };
        let [x, y, z] = three(&s.at[v]).map(|c| text("%2.3f", c.into()));
        let value = text("%2.5f", value[v].into());
        let t = format!("v {v} curvature = {value}, position = ({x},{y},{z})\n");
        p.put_out(t.as_bytes());
    }

    /// The height over the vertex of the surface that fits its neighbours; the points in a file, when wanted.
    fn fit(&self, p: &mut Process, s: &Shape, file: bool) -> Result<Option<(usize, f32)>, Stop> {
        let Some(v) = self.of(s) else {
            return Ok(None);
        };
        let points = s.heights_around(v);
        if file {
            let near = s.rings.within(v, s.rings.used(v)).iter();
            let line = |(w, a): (&u32, &[f32; 3])| {
                let [a, b, h] = a.map(|c| text("%f", c.into()));
                format!("{w} {a} {b} {h}\n")
            };
            lay(
                p,
                "qcurv.dat",
                &near.zip(&points).map(line).collect::<String>(),
            )?;
        }
        Ok(Shape::height_of_fit(p, &points)?.map(|e| (v, e)))
    }

    /// What the curvature term adds to the vertex.
    pub fn curvature(&self, p: &mut Process, s: &Shape, weight: f64) -> Result<(), Stop> {
        if weight.abs() < f64::from(f32::EPSILON) {
            return Ok(());
        }
        if let Some((v, e)) = self.fit(p, s, true)? {
            let e = mul64(f64::from(e), weight) as f32;
            let part = three(&s.normal[v]).map(|n| mul32(e, n));
            let t = format!(
                "v {v} curvature term:      {}, e={}\n",
                point("%2.3f", part),
                text("%2.1f", e.into())
            );
            p.put_out(t.as_bytes());
        }
        Ok(())
    }

    /// The curvature's part of the energy at the vertex.
    pub fn curvature_energy(&self, p: &mut Process, s: &Shape, weight: f64) -> Result<(), Stop> {
        if weight.abs() < 1e-15 {
            return Ok(());
        }
        if let Some((v, e)) = self.fit(p, s, false)? {
            let two = |v: f32| text("%2.2f", v.into());
            let t = format!("v {v}: e={}, curvature sse {}\n", two(e), two(mul32(e, e)));
            p.put_out(t.as_bytes());
        }
        Ok(())
    }

    /// The step the vertex is about to make.
    pub fn moving(
        &self,
        p: &mut Process,
        s: &Shape,
        d: &[Four],
        last: &[Four],
        time: f64,
        momentum: f32,
    ) {
        let Some(v) = self.of(s) else { return };
        let (at, n) = (three(&s.at[v]), three(&s.normal[v]));
        let mut o: [f32; 3] = std::array::from_fn(|k| {
            add64(
                mul64(time, d[v][k].into()),
                mul32(momentum, last[v][k]).into(),
            ) as f32
        });
        let length = f64::from(sqrt32(dot(o, o)));
        if length > 1.0 {
            o = o.map(|c| mul64(c.into(), 1.0 / length) as f32);
        }
        let first = s.kept(set::ORIGINAL).map_or([0.0; 3], |a| three(&a[v]));
        let far: [f32; 3] = std::array::from_fn(|k| sub32(at[k], first[k]));
        let [a, b, c] = n.map(|c| text("%2.1f", c.into()));
        let t = format!(
            "moving v {v} by {} dot={}-->{}\nn = ({a},{b},{c}), total dist={}, total dot = {}\n",
            point("%2.2f", o),
            text("%2.2f", dot(o, n).into()),
            point("%2.1f", at),
            text("%2.3f", sqrt32(dot(far, far)).into()),
            text("%2.3f", dot(far, n).into())
        );
        p.put_out(t.as_bytes());
    }
}

/// A file about the vertex, in the current folder (FS-1309: FreeSurfer crashes when it cannot be made).
fn lay(p: &mut Process, name: &str, content: &str) -> Result<(), Stop> {
    if std::fs::write(path_of(name.as_bytes()), content).is_ok() {
        return Ok(());
    }
    if p.mode().reproduce() {
        p.note(&FS_1309, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    p.note(&FS_1309, format!("{name} cannot be made and is left out"));
    Ok(())
}
