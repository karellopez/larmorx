// SPDX-License-Identifier: Apache-2.0
//! The colour settings of a metric's column or a volume's map, read from their XML text and written
//! again with every setting.

use std::borrow::Cow;

use larmorx_core::cfmt;

use crate::numbers::{Stream, to_f32, to_i32};
use crate::report::Report;
use crate::xml::{Event, Reader, XmlError, document, escaped};

/// What a setting's text may be.
#[derive(Clone, Copy)]
enum Kind {
    /// Any text.
    Text,
    /// One of these words; another one is an error of the palette.
    One(&'static [&'static str]),
    /// One of these words; another one is said and leaves the default.
    Mild(&'static [&'static str]),
    /// A colour's name.
    Colour,
    /// `true` (`t`, `1`) or anything else, which is false.
    Truth,
    /// This many numbers.
    Numbers(usize),
    Number,
    Count,
    /// Always the default.
    Fixed,
}

const COLOURS: &[&str] = &[
    "AQUA", "BLACK", "BLUE", "CUSTOM", "FUCHSIA", "GRAY", "GREEN", "LIME", "MAROON", "NAVY",
    "NONE", "OLIVE", "PURPLE", "RED", "SILVER", "TEAL", "WHITE", "YELLOW",
];

/// Every setting in the order they are written, with its default.
const SETTINGS: [(&str, Kind, &str); 33] = [
    (
        "ScaleMode",
        Kind::One(&[
            "MODE_AUTO_SCALE",
            "MODE_AUTO_SCALE_ABSOLUTE_PERCENTAGE",
            "MODE_AUTO_SCALE_PERCENTAGE",
            "MODE_USER_SCALE",
        ]),
        "MODE_AUTO_SCALE_ABSOLUTE_PERCENTAGE",
    ),
    (
        "AutoScalePercentageValues",
        Kind::Numbers(4),
        "98.000000 2.000000 2.000000 98.000000",
    ),
    (
        "AutoScaleAbsolutePercentageValues",
        Kind::Numbers(2),
        "2.000000 98.000000",
    ),
    (
        "UserScaleValues",
        Kind::Numbers(4),
        "-100.000000 0.000000 0.000000 100.000000",
    ),
    ("PaletteName", Kind::Text, "ROY-BIG-BL"),
    ("InterpolatePalette", Kind::Truth, "true"),
    (
        "InvertPalette",
        Kind::Mild(&[
            "OFF",
            "POSITIVE_WITH_NEGATIVE",
            "POSITIVE_NEGATIVE_SEPARATE",
        ]),
        "OFF",
    ),
    ("DisplayPositiveData", Kind::Truth, "true"),
    ("DisplayZeroData", Kind::Truth, "false"),
    ("DisplayNegativeData", Kind::Truth, "true"),
    (
        "ThresholdTest",
        Kind::One(&["THRESHOLD_TEST_SHOW_INSIDE", "THRESHOLD_TEST_SHOW_OUTSIDE"]),
        "THRESHOLD_TEST_SHOW_INSIDE",
    ),
    (
        "ThresholdType",
        Kind::One(&[
            "THRESHOLD_TYPE_OFF",
            "THRESHOLD_TYPE_NORMAL",
            "THRESHOLD_TYPE_FILE",
        ]),
        "THRESHOLD_TYPE_OFF",
    ),
    ("ThresholdFailureInGreen", Kind::Fixed, "false"),
    (
        "ThresholdNormalValues",
        Kind::Numbers(2),
        "-1.000000 1.000000",
    ),
    (
        "ThresholdMappedValues",
        Kind::Numbers(2),
        "-1.000000 1.000000",
    ),
    (
        "ThresholdMappedAvgAreaValues",
        Kind::Numbers(2),
        "-1.000000 1.000000",
    ),
    ("ThresholdDataName", Kind::Text, ""),
    (
        "ThresholdRangeMode",
        Kind::One(&[
            "PALETTE_THRESHOLD_RANGE_MODE_MAP",
            "PALETTE_THRESHOLD_RANGE_MODE_FILE",
            "PALETTE_THRESHOLD_RANGE_MODE_UNLIMITED",
        ]),
        "PALETTE_THRESHOLD_RANGE_MODE_MAP",
    ),
    ("ThresholdLowHighLinked", Kind::Truth, "false"),
    (
        "ThresholdOutlineDrawingMode",
        Kind::Mild(&["OFF", "OUTLINE", "OUTLINE_AND_DATA"]),
        "OFF",
    ),
    ("ThresholdOutlineDrawingColor", Kind::Mild(COLOURS), "WHITE"),
    (
        "HistogramRangeMode",
        Kind::One(&[
            "PALETTE_HISTOGRAM_RANGE_ALL",
            "PALETTE_HISTOGRAM_RANGE_MATCH_PALETTE",
        ]),
        "PALETTE_HISTOGRAM_RANGE_ALL",
    ),
    ("HistogramBarsVisible", Kind::Truth, "true"),
    ("HistogramEnvelopeVisible", Kind::Truth, "false"),
    ("HistogramBarsColor", Kind::Colour, "CUSTOM"),
    ("HistogramEnvelopeColor", Kind::Colour, "RED"),
    ("HistogramEnvelopeLineWidthPercentage", Kind::Number, "0.5"),
    ("HistogramNumberOfBuckets", Kind::Count, "100"),
    (
        "NumericFormatMode",
        Kind::One(&["AUTO", "DECIMAL", "SCIENTIFIC"]),
        "AUTO",
    ),
    ("PrecisionDigits", Kind::Count, "2"),
    ("NumericSubivisions", Kind::Count, "0"),
    (
        "ColorBarValuesMode",
        Kind::One(&["DATA", "NONE", "PERCENTILE", "SIGN_ONLY"]),
        "DATA",
    ),
    ("ShowTickMarksSelected", Kind::Truth, "false"),
];

fn place(name: &str) -> usize {
    SETTINGS
        .iter()
        .position(|s| s.0 == name)
        .expect("a setting")
}

/// A palette's settings, each as its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette(Vec<Cow<'static, str>>);

impl Default for Palette {
    fn default() -> Palette {
        Palette(SETTINGS.iter().map(|s| Cow::Borrowed(s.2)).collect())
    }
}

/// Numbers with six decimals and a blank between them.
fn fixed(numbers: &[f32]) -> String {
    let texts: Vec<String> = numbers.iter().map(|&v| cfmt::f(f64::from(v), 6)).collect();
    texts.join(" ")
}

impl Palette {
    /// The settings of values without any: the defaults, with their least and greatest finite value as
    /// the thresholds.
    pub fn of_values(values: &[f32]) -> Palette {
        let (low, high) = range(values);
        let mut p = Palette::default();
        p.set("ThresholdNormalValues", fixed(&[low, high]));
        p
    }

    fn set(&mut self, name: &str, text: String) {
        self.0[place(name)] = Cow::Owned(text);
    }

    /// The defaults with another palette's name.
    pub fn named(mut self, name: &str) -> Palette {
        self.set("PaletteName", name.to_owned());
        self
    }

    /// Reads a palette's text; `None` when it cannot be read (which is said): the defaults count then.
    pub fn read(text: &str, report: &mut Report) -> Option<Palette> {
        let mut said = Vec::new();
        match Palette::parse(text, &mut said) {
            Ok(p) => {
                said.into_iter().for_each(|s| report.warn(s));
                Some(p)
            }
            Err(why) => {
                said.into_iter().for_each(|s| report.warn(s));
                report.severe(format!(
                    "Failed to parse Palette XML: Parse Error while reading PaletteColorMapping XML: {why}"
                ));
                None
            }
        }
    }

    /// Reads one; what is only odd goes to `said`.
    pub fn parse(text: &str, said: &mut Vec<String>) -> Result<Palette, String> {
        let mut p = Palette::default();
        let broken = |e: XmlError| e.to_string();
        let text = match document(text.as_bytes().to_vec()) {
            Ok(t) => t,
            Err(XmlError::Ended) => return Ok(p),
            Err(e) => return Err(broken(e)),
        };
        let mut reader = Reader::new(&text);
        let mut inside = String::new();
        let mut depth = 0;
        loop {
            match reader.next_event() {
                Ok(Event::Start { name, attributes }) => {
                    depth += 1;
                    inside.clear();
                    if depth == 1 {
                        if name != "PaletteColorMapping" {
                            return Err(format!(
                                "Root element is \"{name}\" but should be PaletteColorMapping"
                            ));
                        }
                        let version = attributes
                            .iter()
                            .find(|(a, _)| *a == "Version")
                            .map(|(_, v)| v.as_str());
                        match version.filter(|v| !v.is_empty()).map(|v| (v, to_i32(v))) {
                            None | Some((_, Some(..=1))) => {}
                            Some((_, Some(v))) => {
                                return Err(format!(
                                    "Version of PaletteColorMapping ({v}) is greater than version(s) supported (1)."
                                ));
                            }
                            Some((v, None)) => {
                                return Err(format!(
                                    "integer required for XML attribute Version, got '{v}' instead"
                                ));
                            }
                        }
                    }
                }
                Ok(Event::Text(t)) => t.add_to(&mut inside).map_err(broken)?,
                Ok(Event::End { name }) => {
                    if depth == 1 {
                        // (a palette that marks nothing has its threshold's range from the file)
                        if p.0[place("ThresholdType")] == "THRESHOLD_TYPE_OFF" {
                            p.set(
                                "ThresholdRangeMode",
                                "PALETTE_THRESHOLD_RANGE_MODE_FILE".to_owned(),
                            );
                        }
                    } else {
                        p.take(name, &inside, said)?;
                    }
                    depth -= 1;
                    inside.clear();
                }
                // (a text that is cut counts as far as it goes: observed)
                Ok(Event::Done) | Err(XmlError::Ended) => return Ok(p),
                Err(e) => return Err(broken(e)),
            }
        }
    }

    /// One setting from a text; an unknown one is passed over.
    fn take(&mut self, name: &str, text: &str, said: &mut Vec<String>) -> Result<(), String> {
        // (an older name of the bars' colour)
        let name = if name == "HistogramColor" {
            "HistogramBarsColor"
        } else {
            name
        };
        let Some(i) = SETTINGS.iter().position(|s| s.0 == name) else {
            return Ok(());
        };
        let word = match (name, text) {
            ("ThresholdTest", "THRESHOLD_TEST_SHOW_ABOVE") => "THRESHOLD_TEST_SHOW_OUTSIDE",
            ("ThresholdTest", "THRESHOLD_TEST_SHOW_BELOW") => "THRESHOLD_TEST_SHOW_INSIDE",
            ("InvertPalette", "true") => "POSITIVE_WITH_NEGATIVE",
            ("InvertPalette", "false") => "OFF",
            // (two words may stand there, the first counts)
            ("InvertPalette", t) => t.split(' ').next().unwrap_or_default(),
            (_, t) => t,
        };
        let refused = || Err(format!("Invalid {name}: {text}"));
        self.0[i] = match SETTINGS[i].1 {
            Kind::Text => Cow::Owned(text.to_owned()),
            Kind::One(words) if words.contains(&word) => Cow::Owned(word.to_owned()),
            Kind::Colour if COLOURS.contains(&word) => Cow::Owned(word.to_owned()),
            Kind::One(_) | Kind::Colour => return refused(),
            Kind::Mild(words) if words.contains(&word) => Cow::Owned(word.to_owned()),
            Kind::Mild(_) => {
                said.push(match name {
                    "InvertPalette" => format!("Invalid PaletteInvertModeEnum::Enum value \"{text}\""),
                    "ThresholdOutlineDrawingMode" => {
                        format!("XML Parser Warning: Invalid PaletteThresholdOutlineDrawingModeEnum::Enum {text}")
                    }
                    _ => format!("XML Parser Warning: Invalid CaretColorEnum::Enum for palette outline color {text}"),
                });
                return Ok(());
            }
            Kind::Truth => {
                let yes = ["true", "t", "1"]
                    .iter()
                    .any(|w| text.eq_ignore_ascii_case(w));
                Cow::Borrowed(if yes { "true" } else { "false" })
            }
            Kind::Numbers(n) => {
                // (only the last one may be missing in what is there: it is 0 then, observed)
                let mut stream = Stream::new(text.as_bytes());
                let mut numbers = Vec::with_capacity(n);
                for k in 0..n {
                    let there = stream.more();
                    match stream.f32() {
                        Some(v) => numbers.push(v),
                        None if there && k + 1 == n => numbers.push(0.0),
                        // (this one's default stays without a word: observed)
                        None if name == "AutoScaleAbsolutePercentageValues" => return Ok(()),
                        None => return refused(),
                    }
                }
                Cow::Owned(fixed(&numbers))
            }
            Kind::Number => Cow::Owned(cfmt::ostream(f64::from(to_f32(text).unwrap_or(0.0)))),
            Kind::Count => Cow::Owned(to_i32(text).unwrap_or(0).to_string()),
            Kind::Fixed => return Ok(()),
        };
        Ok(())
    }

    /// The XML text of it.
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(2600);
        out.push_str("<PaletteColorMapping Version=\"1\">\n");
        for ((name, _, _), value) in SETTINGS.iter().zip(&self.0) {
            out.push_str(&format!("   <{name}>{}</{name}>\n", escaped(value)));
        }
        out.push_str("</PaletteColorMapping>\n");
        out
    }
}

/// The least and the greatest finite value (0 and 0 without one).
pub fn range(values: &[f32]) -> (f32, f32) {
    // (in lanes, so that the compiler can take many at once)
    let mut low = [f32::INFINITY; 16];
    let mut high = [f32::NEG_INFINITY; 16];
    let mut some = |c: &[f32]| {
        for ((l, h), &v) in low.iter_mut().zip(&mut high).zip(c) {
            let there = v.abs() <= f32::MAX;
            *l = if there && v < *l { v } else { *l };
            *h = if there && v > *h { v } else { *h };
        }
    };
    let (blocks, rest) = values.as_chunks::<16>();
    blocks.iter().for_each(|b| some(b));
    some(rest);
    let low = low.into_iter().fold(f32::INFINITY, f32::min);
    let high = high.into_iter().fold(f32::NEG_INFINITY, f32::max);
    if low > high { (0.0, 0.0) } else { (low, high) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    #[test]
    fn a_palette_comes_back() {
        let mut report = Report::new(UpstreamDefects::Fix);
        let p = Palette::of_values(&[1.0, f32::NAN, -2.5, f32::INFINITY]);
        let q = Palette::read(&p.text(), &mut report).unwrap();
        assert!(
            q.text()
                .contains("<ThresholdNormalValues>-2.500000 1.000000<")
        );
        // (read again, its threshold is off: the range is the file's)
        assert_eq!(
            q.text(),
            p.text().replace("RANGE_MODE_MAP", "RANGE_MODE_FILE")
        );
        assert!(report.messages.is_empty());
        assert_eq!(range(&[]), (0.0, 0.0));
        assert_eq!(range(&[f32::NAN; 40]), (0.0, 0.0));
    }

    #[test]
    fn wrong_palettes() {
        let mut report = Report::new(UpstreamDefects::Fix);
        let mut read = |inside: &str| {
            Palette::read(
                &format!("<PaletteColorMapping Version=\"1\">{inside}</PaletteColorMapping>"),
                &mut report,
            )
            .map(|p| p.text())
        };
        assert!(
            read("<ThresholdNormalValues>1 x</ThresholdNormalValues>")
                .unwrap()
                .contains("<ThresholdNormalValues>1.000000 0.000000<")
        );
        assert_eq!(
            read("<ThresholdNormalValues>x 1</ThresholdNormalValues>"),
            None
        );
        assert_eq!(
            read("<ThresholdNormalValues>1</ThresholdNormalValues>"),
            None
        );
        assert_eq!(read("<ScaleMode>x</ScaleMode>"), None);
        assert!(
            read("<InvertPalette>x</InvertPalette><New>1</New>")
                .unwrap()
                .contains("<InvertPalette>OFF<")
        );
        assert_eq!(report.messages.len(), 4);
    }
}
