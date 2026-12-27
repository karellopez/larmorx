// SPDX-License-Identifier: Apache-2.0
//! The simulations that a cluster's probability is counted in (spec §4): `mri_glmfit --sim`'s files read, put together, written.

use larmorx_core::cscan::{is_c_space, strtod, strtol10};
use larmorx_core::defects::{FS_2376, FS_2381, FS_2389};
use larmorx_core::math::{Libm, log10, log10_glibc};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::sse::{add32, div32, div64, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use super::chance;
use crate::speech::{CRASHED, fail, number, refuse, told};

/// How far the search spaces of files put together may be apart.
const SPACE: f64 = 0.01;

/// Files of simulations, put together.
#[derive(Clone, Debug, Default)]
pub struct Simulations {
    pub kind: Vec<u8>,
    pub subject: Vec<u8>,
    pub hemisphere: Vec<u8>,
    pub contrast: Vec<u8>,
    pub threshold: f64,
    pub sign: f64,
    pub null_fwhm: f64,
    pub variance_fwhm: f64,
    pub space: f64,
    pub seed: i64,
    pub group_area: i32,
    /// Of each simulation: how many clusters, the largest one's area, the largest significance and statistic.
    pub clusters: Vec<i32>,
    pub area: Vec<f64>,
    pub significance: Vec<f64>,
    pub statistic: Vec<f64>,
    /// The areas and the significances sorted, for counting.
    areas: Vec<f64>,
    significances: Vec<f64>,
}

/// The rest of a text, read as the C library's `fscanf` reads it.
struct Text<'a>(&'a [u8]);

impl Text<'_> {
    fn skip(&mut self) {
        let blank = self.0.iter().take_while(|&&c| is_c_space(c)).count();
        self.0 = &self.0[blank..];
    }

    fn word(&mut self) -> Option<Vec<u8>> {
        self.skip();
        let n = self.0.iter().take_while(|&&c| !is_c_space(c)).count();
        let (word, rest) = self.0.split_at(n);
        self.0 = rest;
        (n > 0).then(|| word.to_vec())
    }

    /// A number; what is none stays where it is.
    fn real(&mut self, to: &mut f64) {
        self.skip();
        let (v, n) = strtod(self.0);
        if n > 0 {
            *to = v;
            self.0 = &self.0[n..];
        }
    }

    fn whole(&mut self) -> Option<i64> {
        self.skip();
        let (v, n) = strtol10(self.0);
        self.0 = &self.0[n..];
        (n > 0).then_some(v)
    }

    fn line(&mut self) -> &[u8] {
        let n = self.0.iter().position(|&c| c == b'\n');
        let (line, rest) = self.0.split_at(n.map_or(self.0.len(), |n| n + 1));
        self.0 = rest;
        line
    }
}

/// `CSDread(file)` and the checks after it.
pub fn read(p: &mut Process, name: &[u8]) -> Result<Simulations, Stop> {
    let Ok(bytes) = std::fs::read(path_of(name)) else {
        return Err(refuse(p, &[b"ERROR: CSDread(): could not open ", name]));
    };
    let mut t = Text(&bytes);
    let mut s = Simulations::default();
    let mut on_surface = false;
    let mut count: Option<usize> = None;
    let mut row = 0;
    while let Some(word) = t.word() {
        if word != b"#" {
            // (a simulation: its number is not used)
            let clusters = t.whole().unwrap_or(0) as i32;
            let (mut area, mut significance) = (0.0, 0.0);
            t.real(&mut area);
            t.real(&mut significance);
            let statistic = larmorx_core::cscan::sscanf_f64(t.line());
            match count {
                None => {
                    if told(p, &FS_2389, "FreeSurfer's crash", "an error") {
                        return Err(CRASHED);
                    }
                    let text = b": a simulation before the count of simulations (nrepetitions)";
                    return Err(fail(p, &[b"ERROR: ", name, text]));
                }
                Some(n) if row >= n => {
                    let reproduced = "the simulations after those counted left out";
                    if !told(p, &FS_2389, reproduced, "an error") {
                        let text =
                            format!(": more simulations than its header says (nrepetitions {n})");
                        return Err(fail(p, &[b"ERROR: ", name, text.as_bytes()]));
                    }
                }
                Some(_) => {
                    s.clusters[row] = clusters;
                    s.area[row] = area;
                    s.significance[row] = significance;
                    s.statistic[row] = statistic.unwrap_or(0.0);
                }
            }
            row += 1;
            continue;
        }
        let Some(what) = t.word() else { break };
        match &what[..] {
            b"simtype" => s.kind = t.word().unwrap_or_default(),
            b"anattype" => {
                on_surface = t.word().as_deref() == Some(b"surface");
                if on_surface {
                    s.subject = t.word().unwrap_or_default();
                    s.hemisphere = t.word().unwrap_or_default();
                }
            }
            b"thresh" => t.real(&mut s.threshold),
            b"threshsign" => t.real(&mut s.sign),
            b"nullfwhm" => t.real(&mut s.null_fwhm),
            b"varfwhm" => t.real(&mut s.variance_fwhm),
            b"searchspace" => t.real(&mut s.space),
            b"seed" => s.seed = t.whole().unwrap_or(s.seed),
            b"contrast" => s.contrast = t.word().unwrap_or_default(),
            b"FixGroupSubjectArea" => s.group_area = t.whole().unwrap_or(0) as i32,
            b"nrepetitions" | b"nreps" => {
                let n = t.whole().unwrap_or(0);
                if what == b"nreps" && on_surface {
                    if n != -1 {
                        let text = b") is an older version and\nis incompatible with post-Dec08 versions of FreeSurfer";
                        return Err(refuse(p, &[b"ERROR: this CSD file (", name, text]));
                    }
                } else if what == b"nreps" || on_surface {
                    let n = usize::try_from(n).unwrap_or(0);
                    count = Some(n);
                    s.clusters = vec![0; n];
                    (s.area, s.significance, s.statistic) =
                        (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                }
            }
            _ => {
                t.line();
            }
        }
    }
    if !on_surface {
        return Err(refuse(p, &[b"ERROR: csd must have anattype of surface"]));
    }
    s.sorted();
    Ok(s)
}

/// How a line of the two written files is made up.
fn real(format: &[u8], v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format, v)).into_owned()
}

impl Simulations {
    pub fn count(&self) -> usize {
        self.area.len()
    }

    fn sorted(&mut self) {
        (self.areas, self.significances) = (self.area.clone(), self.significance.clone());
        self.areas.sort_by(f64::total_cmp);
        self.significances.sort_by(f64::total_cmp);
    }

    /// The simulations of another file put after these (`CSDmerge`).
    pub fn merge(&mut self, p: &mut Process, other: Simulations) -> Result<(), Stop> {
        let apart = |a: f64, b: f64| a != b;
        for (differs, what) in [
            (self.kind != other.kind, "sim types"),
            (
                self.group_area != other.group_area,
                "FixGroupSubjectArea flags",
            ),
            (self.contrast != other.contrast, "contrasts"),
            (apart(self.threshold, other.threshold), "thresholds"),
            (apart(self.sign, other.sign), "threshold signs"),
            ((self.space - other.space).abs() > SPACE, "search spaces"),
            (apart(self.null_fwhm, other.null_fwhm), "null fwhm"),
            (
                apart(self.variance_fwhm, other.variance_fwhm),
                "variance fwhm",
            ),
        ] {
            if !differs {
                continue;
            }
            let text = format!("ERROR: CSDmerge: CSDs have different {what}\n");
            p.put_out(text.as_bytes());
            if what == "search spaces" {
                let (a, b) = (number(self.space), number(other.space));
                let far = number(self.space - other.space);
                p.put_out(&[&a[..], b" ", &b, b"   ", &far, b"\n,"].concat());
            }
            return Err(Stop::Exit(1));
        }
        if self.seed == other.seed {
            return Err(refuse(p, &[b"ERROR: CSDmerge: CSDs have same seed"]));
        }
        self.clusters.extend(other.clusters);
        self.area.extend(other.area);
        self.significance.extend(other.significance);
        self.statistic.extend(other.statistic);
        self.sorted();
        Ok(())
    }

    /// The header that both written files have.
    fn header(&self) -> Vec<u8> {
        let words = |what: &str, v: &[u8]| [format!("# {what}").as_bytes(), v, b"\n"].concat();
        let mut t = Vec::new();
        t.extend(words("simtype ", &self.kind));
        let whose = [&b"surface  "[..], &self.subject, b" ", &self.hemisphere].concat();
        t.extend(words("anattype ", &whose));
        t.extend(
            format!(
                "# FixGroupSubjectArea {}\n# merged      0\n",
                self.group_area
            )
            .bytes(),
        );
        t.extend(words("contrast    ", &self.contrast));
        t.extend(format!("# seed        {}\n", self.seed).bytes());
        for (what, v) in [
            ("thresh      ", self.threshold),
            ("threshsign  ", self.sign),
            ("searchspace ", self.space),
            ("nullfwhm    ", self.null_fwhm),
            ("varfwhm     ", self.variance_fwhm),
        ] {
            t.extend(format!("# {what}{}\n", real(b"%lf", v)).bytes());
        }
        let n = self.count();
        t.extend(
            format!(
                "# nrepetitions {n}\n\
                 # NOTE: nreps and nrepetitions are both valid for volume data.\n\
                 # NOTE: nreps is invalid (-1) for surface data to assure.\n\
                 # NOTE:   backwards INcompatibility.\n\
                 # 8.2.0\n# nreps       -1\n# FixSurfClusterArea 1\n# 8.2.0\n"
            )
            .bytes(),
        );
        t
    }

    /// `--csd-out`'s file.
    pub fn text(&self) -> Vec<u8> {
        let mut t = self.header();
        t.extend(b"# LoopNo nClusters MaxClustSize        MaxSig    MaxStat\n");
        for k in 0..self.count() {
            let of = |v: &[f64]| real(b"%g", v[k]);
            let (area, sig, stat) = (of(&self.area), of(&self.significance), of(&self.statistic));
            let clusters = self.clusters[k];
            t.extend(
                format!("{k:7}       {clusters:3}      {area}          {sig}     {stat}\n").bytes(),
            );
        }
        t
    }

    /// `--csdpdf`'s: how the largest areas and significances are spread.
    pub fn distribution(&self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        let mut t = b"# CSD PDF/CDF\n".to_vec();
        t.extend(self.header());
        let bins = (((self.count() as f64).sqrt()) as i32).max(1);
        t.extend(format!("# nbins {bins}\n").bytes());
        t.extend(b"# BinNo  MaxClustBin MaxClustPDF MaxClustCDF GRFCDF    MaxSigBin MaxSigPDF MaxSigCDF\n");
        let area = self.spread(p, bins, &self.area, false)?;
        let significance = self.spread(p, bins, &self.significance, self.sign < 0.0)?;
        for (k, (a, s)) in area.into_iter().zip(significance).enumerate() {
            let [a, s] = [a, s].map(|v| v.map(|v| real(b"%f", v)));
            t.extend(
                format!(
                    "{k:4}      {}   {}     {}  1.000000     {}  {}  {} \n",
                    a[0], a[1], a[2], s[0], s[1], s[2]
                )
                .bytes(),
            );
        }
        Ok(t)
    }

    /// A histogram: each bin's place, its share, and what is beyond it (from the end when `down`).
    fn spread(
        &self,
        p: &mut Process,
        bins: i32,
        v: &[f64],
        down: bool,
    ) -> Result<Vec<[f64; 3]>, Stop> {
        let first = v.first().copied().unwrap_or(0.0);
        let least = v.iter().copied().fold(first, f64::min);
        let most = v.iter().copied().fold(first, f64::max);
        let mut h: Histogram = p.histo_bins(bins, widen(least as f32), widen(most as f32))?;
        p.histo_count(&mut h, v);
        // (in single precision, the sum too)
        let n = self.count() as f32;
        let share: Vec<f32> = (0..bins).map(|b| div32(h.count(b), n)).collect();
        let mut to: Vec<[f64; 3]> = (0..bins)
            .map(|b| [widen(h.bin(b)), widen(share[b as usize]), 0.0])
            .collect();
        let mut sum = 0f32;
        for k in 0..to.len() {
            let k = if down { to.len() - 1 - k } else { k };
            sum = add32(sum, share[k]);
            to[k][2] = sub64(1.0, widen(sum));
        }
        Ok(to)
    }

    /// How many of the largest areas are above `area`, and how many are at it or above.
    fn beyond(&self, area: f64) -> (usize, usize) {
        let n = self.areas.len();
        let above = n - self.areas.partition_point(|&a| a <= area);
        let from = n - self.areas.partition_point(|&a| a < area);
        (above, from)
    }

    /// The probability of a cluster of this area with its limits; `from`: counted from the simulations at its area on
    /// (`FS_CSDPVALCLUSTSIZE_GTE`).
    pub fn chance(&self, p: &mut Process, area: f64, from: bool) -> [f64; 3] {
        let n = self.count();
        if n == 0 {
            // (FS-2376: the mathematical library's complaints of a probability of 1 / 0)
            let complaint = b"\n***\nCEPHES ERROR: bdtr (p > 1.0) domain error\n***\n";
            if from {
                return [1.0, f64::NEG_INFINITY, div64(0.0, 0.0)];
            }
            p.put_out(&complaint.repeat(3));
            return [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY];
        }
        let (above, at_least) = self.beyond(area);
        let chance = if from {
            (at_least + 1) as f64 / (n + 1) as f64
        } else {
            usize::midpoint(above, at_least).max(1) as f64 / n as f64
        };
        let (low, high) = chance::limits(n, chance);
        let of = |k: usize| k as f64 / n as f64;
        let low = match low {
            Some(k) => of(k),
            None if told(p, &FS_2381, "a limit below 0", "the upper limit") => -1.0 / n as f64,
            None => of(high),
        };
        [chance, low, of(high)]
    }

    /// The share of the simulations whose largest significance is beyond a value, by the simulations' sign.
    fn passed(&self, v: f64, sign: i32) -> f64 {
        let n = self.count();
        let above = |v: f64| n - self.significances.partition_point(|&s| s <= v);
        let below = |v: f64| self.significances.partition_point(|&s| s < v);
        let k = match sign {
            // (no comparison with what is no number tells it from the simulations)
            _ if v.is_nan() => n,
            0 => above(v.abs()) + below(-v.abs()),
            1 => above(v),
            _ => below(v),
        };
        div64(k as f64, n as f64)
    }

    /// `CSDpvalMaxSigMap`: each value's own significance among the simulations' largest, corrected for `spaces` when above 0, and the
    /// largest of them.
    pub fn significances(
        &self,
        p: &mut Process,
        values: &[f32],
        sign: i32,
        spaces: i32,
    ) -> (Vec<f32>, f64) {
        let mode = p.mode();
        let libm = Libm::quiet(mode);
        let mut most = 0.0f64;
        let mut there = 0;
        let mut apart = false;
        let mut of = |v: f32| {
            if v == 0.0 {
                return 0.0;
            }
            let mut chance = self.passed(f64::from(v), sign);
            if spaces > 0 {
                chance = 1.0 - libm.pow(1.0 - chance, f64::from(spaces));
            }
            if chance.is_nan() {
                return chance as f32;
            }
            let signed = |l: f64| if v > 0.0 { -l } else { l };
            let sure = signed(log10(chance));
            let glibc = signed(log10_glibc(chance));
            apart |= (sure as f32).to_bits() != (glibc as f32).to_bits();
            let l = if mode.reproduce() { glibc } else { sure };
            let larger = match sign {
                0 => l.abs() > most.abs(),
                1 => l > most,
                _ => l < most,
            };
            if larger {
                most = l;
            }
            there += i32::from(l.abs() > 0.0);
            l as f32
        };
        let map: Vec<f32> = values.iter().map(|&v| of(v)).collect();
        if apart {
            p.note_glibc07("log10");
        }
        let text = format!(
            "CSDpvalMaxSigMap(): found {there}/{} above 0, max=",
            values.len()
        );
        p.put_out(&[text.as_bytes(), &number(most), b"\n"].concat());
        (map, most)
    }

    /// Simulations there are none of: an error by default (FS-2376).
    pub fn counted(&self, p: &mut Process) -> Result<(), Stop> {
        if self.count() > 0 || told(p, &FS_2376, "probabilities that are no numbers", "an error") {
            return Ok(());
        }
        Err(fail(p, &[b"ERROR: no simulation in the files of --csd"]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(area: &[f64], significance: &[f64]) -> Simulations {
        let n = area.len();
        let mut s = Simulations {
            clusters: vec![1; n],
            area: area.to_vec(),
            significance: significance.to_vec(),
            statistic: vec![0.0; n],
            ..Simulations::default()
        };
        s.sorted();
        s
    }

    #[test]
    fn simulations_beyond_a_cluster() {
        let s = some(&[3.0, 1.0, 2.0, 2.0], &[-3.0, 2.0, 0.5, -1.0]);
        assert_eq!(s.beyond(2.0), (1, 3));
        assert_eq!(s.beyond(9.0), (0, 0));
        assert_eq!(s.passed(1.5, 0), 0.5);
        assert_eq!(s.passed(1.5, 1), 0.25);
        assert_eq!(s.passed(-1.0, -1), 0.25);
    }
}
