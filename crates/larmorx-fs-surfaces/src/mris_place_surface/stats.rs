// SPDX-License-Identifier: Apache-2.0
//! The intensities `mris_autodet_gwstats` found (`specs/mris_autodet_gwstats.md` §7): what is white, gray and fluid in this volume.

use larmorx_core::cscan::{is_c_space, strtod, strtol10};
use larmorx_core::defects::{FS_1478, FS_1555};
use larmorx_fs_core::Process;
use larmorx_fs_core::files::path_of;

use super::text;

/// The five intensities that bound one surface's targets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Limits {
    pub inside_high: f64,
    pub border_high: f64,
    pub border_low: f64,
    pub outside_low: f64,
    pub outside_high: f64,
}

/// How a number of the file is held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Whole,
    Single,
    Double,
}

use Held::{Double, Single, Whole};

/// The file's lines in their order: the name as written with its blanks, how the number is held, what it is before a file is read.
const LINES: [(&str, Held, f64); 40] = [
    ("hemicode           ", Whole, 0.0),
    ("white_border_hi    ", Double, 0.0),
    ("white_border_low   ", Double, 0.0),
    ("white_outside_low  ", Double, 0.0),
    ("white_inside_hi    ", Double, 0.0),
    ("white_outside_hi   ", Double, 0.0),
    ("pial_border_hi    ", Double, 0.0),
    ("pial_border_low   ", Double, 0.0),
    ("pial_outside_low  ", Double, 0.0),
    ("pial_inside_hi    ", Double, 0.0),
    ("pial_outside_hi   ", Double, 0.0),
    ("use_mode ", Whole, 1.0),
    ("variablesigma ", Single, 3.0),
    ("std_scale ", Double, 1.0),
    ("adWHITE_MATTER_MEAN ", Single, 110.0),
    ("MAX_WHITE ", Single, 120.0),
    ("MIN_BORDER_WHITE ", Single, 85.0),
    ("MAX_BORDER_WHITE ", Single, 105.0),
    ("MAX_GRAY ", Single, 95.0),
    ("MID_GRAY ", Single, 0.0),
    ("MIN_GRAY_AT_CSF_BORDER ", Single, 40.0),
    ("MAX_GRAY_AT_CSF_BORDER ", Single, 75.0),
    ("MIN_CSF ", Single, 10.0),
    ("adMAX_CSF ", Single, 40.0),
    ("white_mean ", Single, 0.0),
    ("white_mode ", Single, 0.0),
    ("white_std ", Single, 0.0),
    ("gray_mean ", Single, 0.0),
    ("gray_mode ", Single, 0.0),
    ("gray_std ", Single, 0.0),
    ("min_border_white ", Single, 85.0),
    ("max_border_white ", Single, 105.0),
    ("min_gray_at_white_border ", Single, 70.0),
    ("max_gray ", Single, 95.0),
    ("min_gray_at_csf_border ", Single, 40.0),
    ("max_gray_at_csf_border ", Single, 75.0),
    ("min_csf ", Single, 10.0),
    ("max_csf ", Single, 40.0),
    ("max_gray_scale ", Double, 0.0),
    ("max_scale_down ", Double, 0.2),
];

/// Where a number stands in the file.
pub(crate) mod at {
    pub const SIDE: usize = 0;
    pub const WHITE: usize = 1;
    pub const PIAL: usize = 6;
    pub const MIDDLE_GRAY: usize = 19;
    pub const WHITE_MEAN: usize = 24;
    pub const GRAY_MEAN: usize = 27;
    pub const MOST_FLUID: usize = 37;
}

/// The ten limits an option sets, by the options' names, in the file's order from [`at::WHITE`] on.
pub(crate) const GIVEN: [&str; 10] = [
    "--white_border_hi",
    "--white_border_low",
    "--white_outside_low",
    "--white_inside_hi",
    "--white_outside_hi",
    "--pial_border_hi",
    "--pial_border_low",
    "--pial_outside_low",
    "--pial_inside_hi",
    "--pial_outside_hi",
];

/// The numbers, in the file's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stats {
    pub numbers: [f64; 40],
    /// A file was read, or the numbers were made.
    pub read: bool,
    /// They were made here, from the image.
    pub detected: bool,
}

impl Default for Stats {
    fn default() -> Stats {
        Stats {
            numbers: LINES.map(|(_, _, v)| v),
            read: false,
            detected: false,
        }
    }
}

/// What C's `scanf` makes of a word and a number after it, again and again.
struct Scan<'a>(&'a [u8]);

impl Scan<'_> {
    fn blanks(&mut self) {
        let n = self.0.iter().take_while(|c| is_c_space(**c)).count();
        self.0 = &self.0[n..];
    }

    /// Passes over a word; whether there was one.
    fn word(&mut self) -> bool {
        self.blanks();
        let n = self.0.iter().take_while(|c| !is_c_space(**c)).count();
        self.0 = &self.0[n..];
        n > 0
    }

    fn number(&mut self, held: Held) -> Option<f64> {
        self.blanks();
        let (v, n) = match held {
            Whole => {
                let (v, n) = strtol10(self.0);
                (f64::from(v as i32), n)
            }
            _ => strtod(self.0),
        };
        self.0 = &self.0[n..];
        (n > 0).then_some(v)
    }
}

impl Stats {
    /// Reads the statistics' file into these; `false` after a message. The file is read by its lines' order, their names passed over: one
    /// that is not what it should be is refused, and `reproduce` takes what FreeSurfer makes of it (FS-1478).
    pub fn read(&mut self, p: &mut Process, name: &[u8]) -> bool {
        let Ok(text) = std::fs::read(path_of(name)) else {
            p.put_out(&[b"ERROR: reading ", name, b"\n"].concat());
            return false;
        };
        let mut scan = Scan(&text);
        let mut good = 0;
        for ((of, held, _), to) in LINES.iter().zip(&mut self.numbers) {
            let named = {
                scan.blanks();
                scan.0.starts_with(of.trim_end().as_bytes())
            };
            if scan.word()
                && let Some(v) = scan.number(*held)
            {
                *to = if *held == Single {
                    f64::from(v as f32)
                } else {
                    v
                };
                good += usize::from(named);
            }
        }
        self.read = true;
        if good < LINES.len() {
            if p.mode().reproduce() {
                p.note(
                    &FS_1478,
                    "a file of statistics that is not whole taken as it is",
                );
                return true;
            }
            p.note(
                &FS_1478,
                "a file of statistics that is not whole refused (FreeSurfer goes on)",
            );
            let missing = LINES.len() - good;
            p.put_out(
                &[
                    b"ERROR: reading ",
                    name,
                    format!(
                        ": {missing} of its 40 lines are not what mris_autodet_gwstats writes\n"
                    )
                    .as_bytes(),
                ]
                .concat(),
            );
            return false;
        }
        true
    }

    /// The file's text.
    pub fn written(&self) -> String {
        let lines = LINES.iter().zip(&self.numbers);
        lines
            .map(|((name, held, _), v)| match held {
                Whole => format!("{name}{}\n", *v as i32),
                _ => format!("{name}{}\n", text("%f", *v)),
            })
            .collect()
    }

    /// One of the five numbers of a surface's kind.
    fn limits(&self, from: usize) -> Limits {
        let v = &self.numbers[from..from + 5];
        Limits {
            border_high: v[0],
            border_low: v[1],
            outside_low: v[2],
            inside_high: v[3],
            outside_high: v[4],
        }
    }

    /// An intensity between the white mean and the gray one, which has the part `f` in it.
    pub fn between(&self, f: f64) -> f64 {
        f * self.numbers[at::GRAY_MEAN] + (1.0 - f) * self.numbers[at::WHITE_MEAN]
    }

    pub fn pial(&self) -> Limits {
        self.limits(at::PIAL)
    }

    /// The white surface's limits, `factor` how much of the gray mean its lowest border intensity holds when an option says so, `given`
    /// whether another gave that intensity (FS-1555: FreeSurfer uses the factor, 1 when not given, whatever else it was told).
    pub fn white(&self, p: &mut Process, factor: Option<f64>, given: bool) -> Limits {
        let mut l = self.limits(at::WHITE);
        if self.detected {
            if p.mode().reproduce() {
                p.note(&FS_1555, "0 in place of the intensity detected");
                l.border_low = 0.0;
                return l;
            }
            p.note(&FS_1555, "the intensity detected is used (FreeSurfer: 0)");
        }
        let f = factor.unwrap_or(1.0);
        let mixed = self.between(f);
        // (the file holds six decimals of what FreeSurfer reads as a single-precision mean)
        if (factor.is_some() && !given) || l.border_low as f32 == mixed as f32 {
            l.border_low = mixed;
        } else if l.border_low != mixed {
            if p.mode().reproduce() {
                p.note(&FS_1555, "the gray mean in place of the intensity given");
                l.border_low = mixed;
            } else if given {
                p.note(&FS_1555, "the intensity given is used");
            }
        }
        l
    }

    pub fn middle_gray(&self) -> f64 {
        self.numbers[at::MIDDLE_GRAY]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_reads_back() {
        let mut p = Process::silent(
            larmorx_fs_core::Environment::default(),
            larmorx_core::defects::UpstreamDefects::Fix,
        );
        let folder = tempfile::tempdir().unwrap();
        let name = folder.path().join("stats.dat");
        let bytes = name.to_str().unwrap().as_bytes();
        let mut one = Stats::default();
        for (k, v) in one.numbers.iter_mut().enumerate() {
            *v = 2.0 * k as f64 + 0.5 * f64::from(u8::from(k != 0 && k != 11));
        }
        std::fs::write(&name, one.written()).unwrap();
        let mut two = Stats::default();
        assert!(two.read(&mut p, bytes));
        assert_eq!(one.numbers, two.numbers);
        // a line that is missing
        let short: Vec<String> = one.written().lines().skip(1).map(String::from).collect();
        std::fs::write(&name, short.join("\n")).unwrap();
        assert!(!Stats::default().read(&mut p, bytes));
    }
}
