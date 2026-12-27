// SPDX-License-Identifier: Apache-2.0
//! The values of a selective average (`specs/freesurfer-io.md` §139): a volume with a header of its own beside it, whose frames are each
//! condition's averages, then their standard deviations. A deviation is squared on the way, so that variances are averaged.

use std::fmt::Write as _;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::math::pow;
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;

/// A number of the header, as it is written again.
#[derive(Clone, Debug)]
enum Value {
    Real(f32),
    Whole(i32),
}

/// The header's numbers one by one: their names, and whether they are whole.
const FIRST: [(&str, bool); 5] = [
    ("TR        ", false),
    ("TimeWindow", false),
    ("TPreStim  ", false),
    ("nCond     ", true),
    ("Nh        ", true),
];
const MORE: [(&str, bool); 2] = [("TER", false), ("DOF", false)];
const THEN: [(&str, bool); 11] = [
    ("nruns", true),
    ("ntp", true),
    ("nrows", true),
    ("ncols", true),
    ("nskip", true),
    ("DTOrder", true),
    ("RescaleFactor", false),
    ("HanningRadius", false),
    ("nNoiseAC", true),
    ("BrainAirSeg", true),
    ("GammaFit", true),
];

/// A selective average's header.
#[derive(Clone, Debug, Default)]
pub(super) struct Averages {
    pub conditions: i32,
    pub estimates: i32,
    text: String,
}

/// The words of a file, one after the other.
struct Words<'a>(std::vec::IntoIter<&'a [u8]>);

impl Words<'_> {
    fn whole(&mut self) -> i32 {
        self.0.next().and_then(sscanf_i32).unwrap_or(0)
    }

    fn real(&mut self) -> f32 {
        self.0.next().and_then(sscanf_f64).unwrap_or(0.0) as f32
    }

    /// `<name> <number>`.
    fn named(&mut self, whole: bool) -> Value {
        self.0.next();
        match whole {
            true => Value::Whole(self.whole()),
            false => Value::Real(self.real()),
        }
    }
}

fn shown(v: f32) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%f", f64::from(v))).into_owned()
}

/// The file beside a volume: its name's stem and `.dat`.
pub(super) fn beside(p: &mut Process, volume: &[u8]) -> Vec<u8> {
    let stem = p.id_stem_from_name(volume);
    let stem = stem.unwrap_or_else(|| volume.to_vec());
    [&stem[..], b".dat"].concat()
}

impl Averages {
    /// The header in a file; none where the file is not there. What it lacks is 0.
    pub fn read(file: &[u8]) -> Option<Averages> {
        let bytes = std::fs::read(path_of(file)).ok()?;
        let words: Vec<&[u8]> = bytes
            .split(u8::is_ascii_whitespace)
            .filter(|w| !w.is_empty())
            .collect();
        let mut w = Words(words.into_iter());
        let mut a = Averages::default();
        let line = |a: &mut Averages, name: &str, v: Value| {
            let _ = match v {
                Value::Whole(n) => writeln!(a.text, "{name} {n}"),
                Value::Real(x) => writeln!(a.text, "{name} {}", shown(x)),
            };
            if let Value::Whole(n) = v { n } else { 0 }
        };
        for (name, whole) in FIRST {
            let v = w.named(whole);
            let n = line(&mut a, name, v);
            match name.trim_end() {
                "nCond" => a.conditions = n,
                "Nh" => a.estimates = n,
                _ => {}
            }
        }
        let version = w.named(true);
        if matches!(version, Value::Whole(0)) {
            return Some(a);
        }
        let version = line(&mut a, "version", version);
        for (name, whole) in MORE {
            let v = w.named(whole);
            line(&mut a, name, v);
        }
        w.0.next();
        a.text.push_str("NPerCond ");
        for _ in 0..a.conditions {
            let _ = write!(a.text, "{} ", w.whole());
        }
        a.text.push('\n');
        let mut gammas = 0;
        for (name, whole) in THEN {
            let v = w.named(whole);
            gammas = line(&mut a, name, v);
        }
        for name in ["gfDelta", "gfTau"].iter().filter(|_| gammas > 0) {
            w.0.next();
            let _ = write!(a.text, "{name} ");
            for _ in 0..gammas {
                let _ = write!(a.text, "{} ", shown(w.real()));
            }
            a.text.push('\n');
        }
        let v = w.named(true);
        line(&mut a, "NullCondId", v);
        let side = a
            .estimates
            .wrapping_mul(a.conditions.wrapping_sub(1))
            .max(0);
        let matrices: &[&str] = if version == 1 {
            &["SumXtX"]
        } else {
            &["SumXtX", "hCovMtx"]
        };
        for name in matrices {
            w.0.next();
            let _ = writeln!(a.text, "{name}");
            for _ in 0..i64::from(side) * i64::from(side) {
                let _ = writeln!(a.text, "{} ", shown(w.real()));
            }
        }
        if version != 1 {
            w.0.next();
            a.text.push_str("CondIdMap ");
            for _ in 0..a.conditions {
                let _ = write!(a.text, "{} ", w.whole());
            }
            a.text.push('\n');
        }
        Some(a)
    }

    pub fn frames(&self) -> i32 {
        self.conditions.wrapping_mul(self.estimates).wrapping_mul(2)
    }

    /// Whether a frame holds deviations.
    fn deviations(&self, frame: usize) -> bool {
        let h = self.estimates.max(1) as usize;
        frame % (2 * h) >= h
    }

    /// The deviations' frames squared, or (`back`) their roots.
    pub fn powers(&self, values: &mut [u8], n: usize, back: bool) {
        let power = if back { 0.5 } else { 2.0 };
        let frames = values.as_chunks_mut::<4>().0.chunks_mut(n.max(1));
        for (_, frame) in frames.enumerate().filter(|(f, _)| self.deviations(*f)) {
            for x in frame {
                let v = f64::from(f32::from_le_bytes(*x));
                *x = (pow(v, power) as f32).to_le_bytes();
            }
        }
    }

    /// The header written beside a volume of some rows and columns.
    pub fn write(&self, p: &mut Process, volume: &[u8], [columns, rows]: [i32; 2]) {
        let file = beside(p, volume);
        let line = |l: &str| match l.split_once(' ') {
            Some(("nrows", _)) => format!("nrows {rows}\n"),
            Some(("ncols", _)) => format!("ncols {columns}\n"),
            _ => format!("{l}\n"),
        };
        let text: String = self.text.lines().map(line).collect();
        let _ = std::fs::write(path_of(&file), text);
    }
}
