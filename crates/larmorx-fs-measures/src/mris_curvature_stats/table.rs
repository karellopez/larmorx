// SPDX-License-Identifier: Apache-2.0
//! A map's part of the table (`specs/mris_curvature_stats.md` §5).

use larmorx_core::defects::{FS_1629, FS_1631};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::labels::LabelPoint;
use larmorx_fs_core::sse::{add32, add64, div32, div64, mul32, narrow, sqrt64, widen};
use larmorx_fs_core::{Process, Stop};

use super::options::columns;
use super::{Map, Run, fitting};

/// A number as C's `format`.
pub(super) fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

/// An integral over the vertices of one kind: the sum, the area, the number, and the means of both ways.
#[derive(Clone, Copy, Default)]
struct Integral {
    sum: f32,
    area: f32,
    count: i32,
    mean: f32,
    per_area: f32,
}

/// The four ways a number counts.
const WAYS: [&str; 4] = ["Natural", "Rectified", "Positive", "Negative"];

impl Run<'_> {
    /// A map's lines, and its four integrals.
    pub(super) fn told_of(
        &mut self,
        p: &mut Process,
        map: Map,
        name: &[u8],
    ) -> Result<[f64; 4], Stop> {
        let [short, suffix] = map.names();
        let found = self.o.extremes || self.o.bins.is_some();
        let (mean, deviation) = self.mean_and_deviation();
        self.means.push(mean);
        let mut head = [
            format!("\n{short} <mean> +- <std> (using '").as_bytes(),
            name,
            b"'):",
        ]
        .concat();
        head.resize(head.len().max(50), b' ');
        head.extend(
            format!(
                " {} +- {} {}\n",
                text("%12.5f", mean),
                text("%2.4f", deviation),
                map.unit()
            )
            .as_bytes(),
        );
        let mut extremes = None;
        if found {
            let e = self.searched(p);
            // (the Gaussian and the mean curvature have extremes of their own, which a weight does not change)
            let had = match map {
                Map::Gauss => self.bends.gauss_range,
                Map::Mean => self.bends.mean_range,
                _ => self.range,
            };
            for (k, what) in ["min", "max"].into_iter().enumerate() {
                self.warn(p, short, what, had[k], e[k]);
            }
            self.range = [e[0].0, e[1].0];
            for (what, (v, at)) in ["Min", "Max"].into_iter().zip(e) {
                let t = format!("{short:>10} {what}:");
                head.extend(
                    format!("{t:<50}{} at vertex {at:<8}\n", text("%12.5f", v.into())).as_bytes(),
                );
            }
            extremes = Some(e);
        }
        let integrals: [Integral; 4] = std::array::from_fn(|way| self.integral(p, way));
        if self.o.filter_label.is_some() && !self.told {
            self.told = true;
            self.write_counted(p)?;
        }
        if self.o.filters.any() {
            self.shape.measure(p)?;
            if self.walked {
                self.add_areas_in_turn();
            }
        }
        head.extend(self.lines(short, &integrals).as_bytes());
        self.out.log(p, &head);
        if let (Some(bins), Some(e)) = (self.o.bins, extremes) {
            self.histogram(p, bins, short, suffix, [e[0].0, e[1].0])?;
        }
        Ok(integrals.map(|i| i.sum.into()))
    }

    fn mean_and_deviation(&self) -> (f64, f64) {
        let (mut sum, mut squares, mut n) = (0.0, 0.0, 0.0);
        for v in self.there() {
            let c = widen(self.values[v]);
            squares = add64(squares, larmorx_fs_core::sse::mul64(c, c));
            sum = add64(sum, c);
            n += 1.0;
        }
        if n == 0.0 {
            return (0.0, 0.0);
        }
        let mean = div64(sum, n);
        let square = larmorx_fs_core::sse::mul64(mean, mean);
        let spread = larmorx_fs_core::sse::sub64(div64(squares, n), square);
        (mean, sqrt64(spread))
    }

    /// The extremes that the surface had beside those that were found.
    fn warn(&self, p: &mut Process, map: &str, what: &str, had: f32, (v, at): (f32, usize)) {
        if had == v {
            return;
        }
        let a = format!("WARN:{map:>5} lookup   {what}:");
        let b = format!("WARN:{map:>5} explicit {what}:");
        let t = format!(
            "\n{a:<50}{}\n{b:<50}{}\tvertex = {at}\n",
            text("%f", had.into()),
            text("%f", v.into())
        );
        p.put_err(t.as_bytes());
    }

    fn integral(&self, p: &mut Process, way: usize) -> Integral {
        let mut i = Integral::default();
        let mut sum = 0f64;
        for v in self.there() {
            let c = self.values[v];
            let c = match way {
                0 => c,
                1 => c.abs(),
                2 if c >= 0.0 => c,
                3 if c < 0.0 => c.abs(),
                _ => continue,
            };
            let area = self.shape.area[v];
            sum = add64(sum, widen(mul32(c, area)));
            i.area = add32(i.area, area);
            i.count += 1;
        }
        i.sum = narrow(sum);
        let one = i.count == 1;
        if one {
            let what = if p.mode().fix() { "the mean" } else { "0" };
            p.note(&FS_1629, what);
        }
        if i.count > 1 || one && p.mode().fix() {
            i.mean = mul32(narrow(div64(sum, i.count.into())), self.o.after);
            i.per_area = mul32(narrow(div64(sum, i.area.into())), self.o.after);
        }
        i
    }

    /// The vertices' areas added up from their faces' one beside the other: the order that FreeSurfer's discrete curvatures leave the faces
    /// of a vertex in, and a sum of floats depends on it.
    fn add_areas_in_turn(&mut self) {
        let mesh = self.s.mesh.clone();
        let faces = mesh.faces();
        let common = |f: u32, g: u32| {
            let other = &faces[g as usize];
            faces[f as usize]
                .iter()
                .filter(|v| other.contains(v))
                .count()
        };
        let mut turn: Vec<u32> = Vec::new();
        for v in 0..self.vertices() {
            if self.shape.is_ripped(v) {
                continue;
            }
            let own: Vec<u32> = mesh
                .corners()
                .of(v)
                .iter()
                .map(|c| c.face() as u32)
                .collect();
            let n = own.len();
            turn.clear();
            turn.extend(own.first());
            while turn.len() < n {
                let i = turn.len() - 1;
                let next = (0..n)
                    .map(|j| own[(i + j) % n])
                    .find(|f| !turn.contains(f) && common(turn[i], *f) == 2);
                match next {
                    Some(f) => turn.push(f),
                    None => break,
                }
            }
            let order = if turn.len() == n { &turn } else { &own };
            let sum = order
                .iter()
                .fold(0f32, |s, &f| add32(s, self.shape.face[f as usize][3].abs()));
            self.shape.area[v] = narrow(div64(widen(sum), 3.0));
        }
    }

    /// The label of the vertices that count (`--filterLabel`).
    fn write_counted(&mut self, p: &mut Process) -> Result<(), Stop> {
        let Some(name) = self.o.filter_label.clone() else {
            return Ok(());
        };
        fitting(p, &name)?;
        let places: Vec<LabelPoint> = self
            .there()
            .map(|v| {
                let [x, y, z] = self.s.position.at(v);
                LabelPoint {
                    vno: v as i32,
                    x,
                    y,
                    z,
                    ..LabelPoint::default()
                }
            })
            .collect();
        let n = places.len() as i32;
        let mut label = p.label_alloc(n, None, None)?;
        label.n_points = n;
        label.places = places;
        if p.label_write(&label, &name)? != 0 {
            p.note(&FS_1631, "told at the end");
            self.failed = true;
        }
        columns(p, "Label size", n.to_string().as_bytes());
        Ok(())
    }

    /// The lines of areas and integrals.
    fn lines(&self, map: &str, integrals: &[Integral; 4]) -> String {
        let mut t = String::new();
        let mut line = |what: &str, value: String| {
            t.push_str(&format!("{map:>10}{what:<40}{value}\n"));
        };
        let part = self.partial();
        let totals = &self.shape.totals;
        let n = self.vertices() as i32;
        let kind = if self.o.discrete {
            "discrete"
        } else {
            "2nd order form"
        };
        let mm2 = |v: f64| format!("{} mm^2", text("%12.5f", v));
        let whole = |v: i32| format!("{:>12}", format!("{v:05}"));
        line(" Curvature Calculation Type:", format!("{kind:>12}"));
        let of = if part { "ROI Surface" } else { "Whole Surface" };
        line(
            &format!(" Mean Vertex Separation ({of}):"),
            format!(
                "{} +- {} mm",
                text("%12.5f", totals.distance),
                text("%2.5f", totals.distance_deviation)
            ),
        );
        line(" Total Surface Area:", mm2(totals.area.into()));
        line(" Total Number of Vertices:", whole(n));
        line(
            " Average Vertex Area (Whole Surface):",
            mm2(totals.vertex_area),
        );
        let percent = |a: f32, b: f32| -> f64 { div32(mul32(100.0, a), b).into() };
        let natural = &integrals[0];
        if part {
            line(" ROI Surface Area:", mm2(natural.area.into()));
            line(" ROI Number of Vertices:", whole(natural.count));
            let share = |v: f64| format!("{}%", text("%12.2f", v));
            line(
                " ROI Surface Area Percentage:",
                share(percent(natural.area, totals.area)),
            );
            line(
                " ROI Surface Vertex Percentage:",
                share(percent(natural.count as f32, n as f32)),
            );
            line(
                " Average Vertex Area (ROI Surface):",
                mm2(div32(natural.area, natural.count as f32).into()),
            );
        }
        for (way, i) in WAYS.iter().zip(integrals) {
            line(
                &format!(" {way} Surface Integral:"),
                text("%12.5f", i.sum.into()),
            );
        }
        let (all, area) = if self.o.regional && part {
            (self.counted.0 as f32, self.counted.1)
        } else {
            (n as f32, totals.area)
        };
        for (way, i) in WAYS.iter().zip(integrals) {
            line(
                &format!(" Mean {way} Surface Integral:"),
                format!(
                    "{} across {} ({}%) vertices",
                    text("%12.5f", i.mean.into()),
                    i.count,
                    text("%05.2f", percent(i.count as f32, all))
                ),
            );
        }
        for (way, i) in WAYS.iter().zip(integrals) {
            line(
                &format!(" AreaNorm {way} Surface Integral:"),
                format!(
                    "{} across {} ({}%) mm^2",
                    text("%12.5f", i.per_area.into()),
                    text("%f", i.area.into()),
                    text("%05.2f", percent(i.area, area))
                ),
            );
        }
        t
    }
}
