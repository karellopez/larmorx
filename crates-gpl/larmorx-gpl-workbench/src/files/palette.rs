// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The colour settings of a map (`PaletteColorMapping`), which Workbench keeps as XML in the
//! metadata of each array of a metric file and writes back for every map a command makes.

use crate::log::Events;
use crate::qt::number::{number, number_f, to_f32, to_i32};
use crate::qt::qxml::{Attributes, Handler, parse_str};

use super::istream::Scanner;
use super::xml_writer::encode_special;

const SCALE_MODES: &[&str] = &[
    "MODE_AUTO_SCALE",
    "MODE_AUTO_SCALE_ABSOLUTE_PERCENTAGE",
    "MODE_AUTO_SCALE_PERCENTAGE",
    "MODE_USER_SCALE",
];
const THRESHOLD_TESTS: &[&str] = &["THRESHOLD_TEST_SHOW_OUTSIDE", "THRESHOLD_TEST_SHOW_INSIDE"];
/// The types of older files (`THRESHOLD_TYPE_MAPPED`, `..._AVERAGE_AREA`) are no longer among them.
const THRESHOLD_TYPES: &[&str] = &[
    "THRESHOLD_TYPE_OFF",
    "THRESHOLD_TYPE_NORMAL",
    "THRESHOLD_TYPE_FILE",
];
const RANGE_MODES: &[&str] = &[
    "PALETTE_THRESHOLD_RANGE_MODE_FILE",
    "PALETTE_THRESHOLD_RANGE_MODE_MAP",
    "PALETTE_THRESHOLD_RANGE_MODE_UNLIMITED",
];
const OUTLINE_MODES: &[&str] = &["OFF", "OUTLINE", "OUTLINE_AND_DATA"];
const INVERT_MODES: &[&str] = &[
    "OFF",
    "POSITIVE_WITH_NEGATIVE",
    "POSITIVE_NEGATIVE_SEPARATE",
];
const HISTOGRAM_MODES: &[&str] = &[
    "PALETTE_HISTOGRAM_RANGE_ALL",
    "PALETTE_HISTOGRAM_RANGE_MATCH_PALETTE",
];
const BAR_MODES: &[&str] = &["NONE", "DATA", "PERCENTILE", "SIGN_ONLY"];
const NUMBER_MODES: &[&str] = &["AUTO", "DECIMAL", "SCIENTIFIC"];
const COLOURS: &[&str] = &[
    "NONE", "CUSTOM", "AQUA", "BLACK", "BLUE", "FUCHSIA", "GRAY", "GREEN", "LIME", "MAROON",
    "NAVY", "OLIVE", "PURPLE", "RED", "SILVER", "TEAL", "WHITE", "YELLOW",
];

/// Where Workbench finds a palette it cannot read, as its message says.
const METHOD: &str =
    "const caret::PaletteColorMapping* caret::GiftiDataArray::getPaletteColorMapping() const";
const LOCATION: &str = "GiftiDataArray.cxx:1681";

/// The palette Workbench gives a map that names none.
const DEFAULT_NAME: &str = "ROY-BIG-BL";

/// A map's colour settings, in the order they are written in.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    scale_mode: &'static str,
    /// The largest and smallest negative and the smallest and largest positive percentile.
    auto_percentages: [f32; 4],
    auto_absolute_percentages: [f32; 2],
    user_scale: [f32; 4],
    name: String,
    interpolate: bool,
    invert: &'static str,
    show_positive: bool,
    show_zero: bool,
    show_negative: bool,
    threshold_test: &'static str,
    threshold_type: &'static str,
    failure_in_green: bool,
    threshold_normal: [f32; 2],
    threshold_mapped: [f32; 2],
    threshold_mapped_average: [f32; 2],
    threshold_data_name: String,
    threshold_range_mode: &'static str,
    threshold_linked: bool,
    outline_mode: &'static str,
    outline_colour: &'static str,
    histogram_range_mode: &'static str,
    histogram_bars: bool,
    histogram_envelope: bool,
    histogram_bars_colour: &'static str,
    histogram_envelope_colour: &'static str,
    histogram_line_width: f32,
    histogram_buckets: i32,
    number_mode: &'static str,
    precision: i32,
    subdivisions: i32,
    bar_mode: &'static str,
    tick_marks: bool,
    /// Whether the thresholds were ever set from the data (or read from a file).
    thresholds_set: bool,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            scale_mode: "MODE_AUTO_SCALE_ABSOLUTE_PERCENTAGE",
            auto_percentages: [98.0, 2.0, 2.0, 98.0],
            auto_absolute_percentages: [2.0, 98.0],
            user_scale: [-100.0, 0.0, 0.0, 100.0],
            name: DEFAULT_NAME.to_owned(),
            interpolate: true,
            invert: "OFF",
            show_positive: true,
            show_zero: false,
            show_negative: true,
            threshold_test: "THRESHOLD_TEST_SHOW_INSIDE",
            threshold_type: "THRESHOLD_TYPE_OFF",
            failure_in_green: false,
            threshold_normal: [-1.0, 1.0],
            threshold_mapped: [-1.0, 1.0],
            threshold_mapped_average: [-1.0, 1.0],
            threshold_data_name: String::new(),
            threshold_range_mode: "PALETTE_THRESHOLD_RANGE_MODE_MAP",
            threshold_linked: false,
            outline_mode: "OFF",
            outline_colour: "WHITE",
            histogram_range_mode: "PALETTE_HISTOGRAM_RANGE_ALL",
            histogram_bars: true,
            histogram_envelope: false,
            histogram_bars_colour: "CUSTOM",
            histogram_envelope_colour: "RED",
            histogram_line_width: 0.5,
            histogram_buckets: 100,
            number_mode: "AUTO",
            precision: 2,
            subdivisions: 0,
            bar_mode: "DATA",
            tick_marks: false,
            thresholds_set: false,
        }
    }
}

impl Palette {
    /// The palette of an array's metadata: the settings of its XML text over the default ones,
    /// the default ones alone when there is no text or when it cannot be read.
    pub fn from_metadata(xml: &str, events: &mut Events) -> Palette {
        if xml.is_empty() {
            return Palette::default();
        }
        let mut reader = Reader {
            palette: Palette {
                thresholds_set: true,
                ..Palette::default()
            },
            open: false,
            stack: Vec::new(),
            text: String::new(),
            warnings: Vec::new(),
        };
        let result = parse_str(xml, &mut reader);
        for w in reader.warnings {
            events.warning(w);
        }
        match result {
            Ok(()) => reader.palette,
            Err(message) => {
                events.severe(
                    format!(
                        "Failed to parse Palette XML: Parse Error while reading \
                         PaletteColorMapping XML: {message}"
                    ),
                    METHOD,
                    LOCATION,
                );
                Palette::default()
            }
        }
    }

    /// `resetMapThresholdingSelections`: a palette whose thresholds were never set takes the
    /// smallest and the largest finite value of its map.
    pub fn set_thresholds_from(&mut self, values: &[f32]) {
        if self.thresholds_set {
            return;
        }
        let (mut min, mut max) = (0.0, 0.0);
        let mut first = true;
        for &v in values.iter().filter(|v| v.is_finite()) {
            if first {
                (min, max) = (v, v);
                first = false;
            } else {
                if v < min {
                    min = v;
                }
                if v > max {
                    max = v;
                }
            }
        }
        self.threshold_test = "THRESHOLD_TEST_SHOW_INSIDE";
        self.threshold_range_mode = "PALETTE_THRESHOLD_RANGE_MODE_MAP";
        self.threshold_normal = [min, max];
        self.thresholds_set = true;
    }

    /// The default settings with another palette.
    pub fn named(name: &str) -> Palette {
        Palette {
            name: name.to_owned(),
            ..Palette::default()
        }
    }

    /// The settings as XML (`encodeInXML`).
    pub fn to_xml(&self) -> String {
        self.to_xml_at("")
    }

    /// The settings as an element inside others, each line behind `pad` (`writeAsXML`).
    pub fn to_xml_at(&self, pad: &str) -> String {
        let mut out = format!("{pad}<PaletteColorMapping Version=\"1\">\n");
        let mut put = |tag: &str, text: &str| {
            out.push_str(&format!("{pad}   <{tag}>{text}</{tag}>\n"));
        };
        let list = |v: &[f32]| {
            v.iter()
                .map(|&x| number_f(f64::from(x), 6))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let yes = |b: bool| if b { "true" } else { "false" };
        put("ScaleMode", self.scale_mode);
        put("AutoScalePercentageValues", &list(&self.auto_percentages));
        put(
            "AutoScaleAbsolutePercentageValues",
            &list(&self.auto_absolute_percentages),
        );
        put("UserScaleValues", &list(&self.user_scale));
        put("PaletteName", &encode_special(&self.name));
        put("InterpolatePalette", yes(self.interpolate));
        put("InvertPalette", self.invert);
        put("DisplayPositiveData", yes(self.show_positive));
        put("DisplayZeroData", yes(self.show_zero));
        put("DisplayNegativeData", yes(self.show_negative));
        put("ThresholdTest", self.threshold_test);
        put("ThresholdType", self.threshold_type);
        put("ThresholdFailureInGreen", yes(self.failure_in_green));
        put("ThresholdNormalValues", &list(&self.threshold_normal));
        put("ThresholdMappedValues", &list(&self.threshold_mapped));
        put(
            "ThresholdMappedAvgAreaValues",
            &list(&self.threshold_mapped_average),
        );
        put(
            "ThresholdDataName",
            &encode_special(&self.threshold_data_name),
        );
        put("ThresholdRangeMode", self.threshold_range_mode);
        put("ThresholdLowHighLinked", yes(self.threshold_linked));
        put("ThresholdOutlineDrawingMode", self.outline_mode);
        put("ThresholdOutlineDrawingColor", self.outline_colour);
        put("HistogramRangeMode", self.histogram_range_mode);
        put("HistogramBarsVisible", yes(self.histogram_bars));
        put("HistogramEnvelopeVisible", yes(self.histogram_envelope));
        put("HistogramBarsColor", self.histogram_bars_colour);
        put("HistogramEnvelopeColor", self.histogram_envelope_colour);
        put(
            "HistogramEnvelopeLineWidthPercentage",
            &number(f64::from(self.histogram_line_width)),
        );
        put(
            "HistogramNumberOfBuckets",
            &self.histogram_buckets.to_string(),
        );
        put("NumericFormatMode", self.number_mode);
        put("PrecisionDigits", &self.precision.to_string());
        put("NumericSubivisions", &self.subdivisions.to_string());
        put("ColorBarValuesMode", self.bar_mode);
        put("ShowTickMarksSelected", yes(self.tick_marks));
        out.push_str(&format!("{pad}</PaletteColorMapping>\n"));
        out
    }
}

/// The name of an enumeration, when it is one.
fn choice(names: &'static [&'static str], text: &str) -> Option<&'static str> {
    names.iter().find(|n| **n == text).copied()
}

/// `toFloatVector`: the numbers of a text; the one that fails ends them and counts as 0.
fn numbers(text: &str) -> Vec<f32> {
    let mut s = Scanner::new(text.as_bytes());
    let mut v = Vec::new();
    loop {
        match s.f32() {
            Some(x) => v.push(x),
            None => {
                v.push(0.0);
                return v;
            }
        }
        if s.at_end() {
            return v;
        }
    }
}

/// The reader of a `PaletteColorMapping` element inside another document.
#[derive(Debug, Default)]
pub(crate) struct PaletteReader(Reader);

impl PaletteReader {
    /// A start tag inside the element (its own first).
    pub fn start(&mut self, name: &str, attributes: &Attributes) -> Result<(), String> {
        self.0.start_element(name, attributes)
    }

    /// An end tag inside the element.
    pub fn end(&mut self, name: &str) -> Result<(), String> {
        self.0.end_element(name)
    }

    /// Character data inside the element.
    pub fn characters(&mut self, text: &str) {
        self.0.text.push_str(text);
    }

    /// The warnings since the last call.
    pub fn warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.0.warnings)
    }
}

#[derive(Debug, Default)]
struct Reader {
    palette: Palette,
    /// Whether the outermost element was seen.
    open: bool,
    stack: Vec<bool>,
    text: String,
    warnings: Vec<String>,
}

impl Reader {
    fn set(&mut self, tag: &str) -> Result<(), String> {
        let text = std::mem::take(&mut self.text);
        let yes = matches!(text.as_str(), "true" | "TRUE" | "True" | "T" | "t" | "1");
        let pair = |what: &str| -> Result<[f32; 2], String> {
            match numbers(&text)[..] {
                [a, b, ..] => Ok([a, b]),
                _ => Err(format!(
                    "PaletteColorMappingXmlElements::threshild mapped{what} does not contain two \
                     values."
                )),
            }
        };
        let four = || -> Result<[f32; 4], String> {
            match numbers(&text)[..] {
                [a, b, c, d, ..] => Ok([a, b, c, d]),
                _ => Err(
                    "PaletteColorMappingXmlElements::auto scale percenter does not contain four \
                     values."
                        .to_owned(),
                ),
            }
        };
        let named =
            |names, what: &str| choice(names, &text).ok_or_else(|| format!("Invalid {what}{text}"));
        let p = &mut self.palette;
        match tag {
            "AutoScalePercentageValues" => p.auto_percentages = four()?,
            "AutoScaleAbsolutePercentageValues" => {
                if let [a, b, ..] = numbers(&text)[..] {
                    p.auto_absolute_percentages = [a, b];
                }
            }
            "DisplayNegativeData" => p.show_negative = yes,
            "DisplayPositiveData" => p.show_positive = yes,
            "DisplayZeroData" => p.show_zero = yes,
            "InterpolatePalette" => p.interpolate = yes,
            "InvertPalette" => {
                let name = match text.as_str() {
                    "POSITIVE_NEGATIVE_SEPARATE NONE" | "POSITIVE_NEGATIVE_SEPARATE_NONE" => {
                        "POSITIVE_NEGATIVE_SEPARATE"
                    }
                    other => other,
                };
                p.invert = match (choice(INVERT_MODES, name), name) {
                    (Some(name), _) => name,
                    (None, "true") => "POSITIVE_WITH_NEGATIVE",
                    (None, "false") => "OFF",
                    (None, _) => {
                        self.warnings.push(format!(
                            "Invalid PaletteInvertModeEnum::Enum value \"{text}\""
                        ));
                        "OFF"
                    }
                }
            }
            "PaletteName" => p.name = text,
            "ThresholdDataName" => p.threshold_data_name = text,
            "ThresholdFailureInGreen" => {}
            "ThresholdMappedAvgAreaValues" => p.threshold_mapped_average = pair(" average area")?,
            "ThresholdMappedValues" => p.threshold_mapped = pair("")?,
            "ThresholdNormalValues" => p.threshold_normal = pair(" normal")?,
            "ThresholdTest" => {
                let name = match text.as_str() {
                    "THRESHOLD_TEST_SHOW_ABOVE" => "THRESHOLD_TEST_SHOW_OUTSIDE",
                    "THRESHOLD_TEST_SHOW_BELOW" => "THRESHOLD_TEST_SHOW_INSIDE",
                    other => other,
                };
                p.threshold_test = choice(THRESHOLD_TESTS, name)
                    .ok_or_else(|| format!("Invalid PaletteColorMapping::thresoldTest {text}"))?;
            }
            "ThresholdType" => {
                p.threshold_type = named(THRESHOLD_TYPES, "PaletteColorMapping::thresholdType: ")?;
            }
            "ScaleMode" => p.scale_mode = named(SCALE_MODES, "PaletteColorMapping::scaleMode: ")?,
            "UserScaleValues" => p.user_scale = four()?,
            "ThresholdRangeMode" => {
                p.threshold_range_mode =
                    named(RANGE_MODES, "PaletteThresholdRangeModeEnum::Enum: ")?;
            }
            "ThresholdLowHighLinked" => p.threshold_linked = yes,
            "ThresholdOutlineDrawingMode" => match choice(OUTLINE_MODES, &text) {
                Some(name) => p.outline_mode = name,
                None => self.warnings.push(format!(
                    "XML Parser Warning: Invalid PaletteThresholdOutlineDrawingModeEnum::Enum \
                     {text}"
                )),
            },
            "ThresholdOutlineDrawingColor" => match choice(COLOURS, &text) {
                Some(name) => p.outline_colour = name,
                None => self.warnings.push(format!(
                    "XML Parser Warning: Invalid CaretColorEnum::Enum for palette outline color \
                     {text}"
                )),
            },
            "PaletteColorMapping" => {
                if p.threshold_type == "THRESHOLD_TYPE_OFF" {
                    p.threshold_range_mode = "PALETTE_THRESHOLD_RANGE_MODE_FILE";
                }
            }
            "HistogramRangeMode" => {
                p.histogram_range_mode =
                    named(HISTOGRAM_MODES, "PaletteHistogramRangeModeEnum::Enum: ")?;
            }
            "HistogramBarsVisible" => p.histogram_bars = yes,
            "HistogramEnvelopeVisible" => p.histogram_envelope = yes,
            "HistogramBarsColor" | "HistogramColor" => {
                p.histogram_bars_colour = named(COLOURS, "CaretColorEnum::Enum: ")?;
            }
            "HistogramEnvelopeColor" => {
                p.histogram_envelope_colour = named(COLOURS, "CaretColorEnum::Enum: ")?;
            }
            "HistogramEnvelopeLineWidthPercentage" => {
                p.histogram_line_width = to_f32(&text).unwrap_or(0.0);
            }
            "HistogramNumberOfBuckets" => p.histogram_buckets = to_i32(&text).unwrap_or(0),
            "NumericFormatMode" => {
                p.number_mode = named(NUMBER_MODES, "NumericFormatModeEnum::Enum: ")?;
            }
            "PrecisionDigits" => p.precision = to_i32(&text).unwrap_or(0),
            "NumericSubivisions" => p.subdivisions = to_i32(&text).unwrap_or(0),
            "ColorBarValuesMode" => {
                p.bar_mode = named(BAR_MODES, "PaletteColorBarValuesModeEnum::Enum: ")?;
            }
            "ShowTickMarksSelected" => p.tick_marks = yes,
            // an element of a later version
            _ => {}
        }
        Ok(())
    }
}

impl Handler for Reader {
    fn start_element(&mut self, name: &str, attributes: &Attributes) -> Result<(), String> {
        self.stack.push(self.open);
        if !self.open {
            if name != "PaletteColorMapping" {
                return Err(format!(
                    "Root element is \"{name}\" but should be PaletteColorMapping"
                ));
            }
            self.open = true;
            let version = match attributes.get("Version") {
                None => 0,
                Some(v) => to_i32(v).ok_or_else(|| {
                    format!("integer required for XML attribute Version, got '{v}' instead")
                })?,
            };
            if version > 1 {
                return Err(format!(
                    "Version of PaletteColorMapping ({version}) is greater than version(s) \
                     supported (1)."
                ));
            }
        }
        self.text.clear();
        Ok(())
    }

    fn end_element(&mut self, name: &str) -> Result<(), String> {
        if self.open {
            self.set(name)?;
        }
        self.text.clear();
        self.open = self.stack.pop().unwrap_or(false);
        Ok(())
    }

    fn characters(&mut self, text: &str) -> Result<(), String> {
        self.text.push_str(text);
        Ok(())
    }
}
