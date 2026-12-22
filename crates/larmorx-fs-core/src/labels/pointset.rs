// SPDX-License-Identifier: Apache-2.0
//! Point sets (`fsPointSet`, §81) and their JSON files read (`loadfsPointSet`, §85). FS-431, FS-433.

use larmorx_core::defects::{FS_431, FS_433};
use larmorx_core::json::{Dialect, Error, Value, parse};

use crate::clib::printf::sprintf_f64;
use crate::clib::strerror;
use crate::io::CFile;
use crate::io::errno::ERANGE;
use crate::maths::mfiles::{CStream, Call};
use crate::process::{Process, Stop};
use crate::strings::c_str;

/// A point of a set.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub value: f64,
    pub index: i32,
    pub count: i32,
    pub labelname: Vec<u8>,
}

impl Point {
    /// A point of value `value`, index and count 0, without a name.
    pub fn new(x: f64, y: f64, z: f64, value: f64) -> Point {
        Point {
            x,
            y,
            z,
            value,
            index: 0,
            count: 0,
            labelname: Vec::new(),
        }
    }
}

impl Default for Point {
    fn default() -> Point {
        Point::new(0.0, 0.0, 0.0, 1.0)
    }
}

/// A point set (`fsPointSet`).
#[derive(Clone, Debug, PartialEq)]
pub struct PointSet {
    pub points: Vec<Point>,
    /// The space's name.
    pub vox2ras: Vec<u8>,
    /// Whether the printers show the points of count 0, and of index 0.
    pub include_zero_count: bool,
    pub include_zero_index: bool,
}

impl Default for PointSet {
    fn default() -> PointSet {
        PointSet {
            points: Vec::new(),
            vox2ras: b"scanner_ras".to_vec(),
            include_zero_count: true,
            include_zero_index: true,
        }
    }
}

/// `%g`.
fn g(b: &mut Vec<u8>, v: f64) {
    b.extend_from_slice(&sprintf_f64(b"%g", v));
}

/// A text written into a new file: whether it opened.
fn write_file(name: &[u8], text: &[u8]) -> bool {
    let Ok(mut fp) = CFile::open(c_str(name), b"w") else {
        return false;
    };
    fp.write_bytes(text);
    let _ = fp.close();
    true
}

impl PointSet {
    /// `add(point)`: its place.
    pub fn add(&mut self, p: Point) -> i32 {
        self.points.push(p);
        self.points.len() as i32 - 1
    }

    fn place(&self, i: i32) -> Option<usize> {
        usize::try_from(i).ok().filter(|&i| i < self.points.len())
    }

    /// `set(i, x, y, z, value)`: 1 for a place outside the set.
    pub fn set_values(&mut self, i: i32, x: f64, y: f64, z: f64, value: f64) -> i32 {
        let Some(i) = self.place(i) else {
            return 1;
        };
        let p = &mut self.points[i];
        (p.x, p.y, p.z, p.value) = (x, y, z, value);
        0
    }

    /// `set(i, point)`: all but the name; 1 for a place outside the set.
    pub fn set_point(&mut self, i: i32, from: &Point) -> i32 {
        let r = self.set_values(i, from.x, from.y, from.z, from.value);
        if r == 0 {
            let p = &mut self.points[i as usize];
            (p.count, p.index) = (from.count, from.index);
        }
        r
    }

    /// `get(i)`: the point, or a new one of count -1 for a place outside the set.
    pub fn get(&self, i: i32) -> Point {
        self.place(i).map_or_else(
            || Point {
                count: -1,
                ..Point::default()
            },
            |i| self.points[i].clone(),
        )
    }

    /// The points the printers show.
    fn shown(&self) -> impl Iterator<Item = &Point> {
        self.points.iter().filter(|p| {
            (p.count != 0 || self.include_zero_count) && (p.index != 0 || self.include_zero_index)
        })
    }

    /// `print(stream)`'s text (the row number is always 0, as FreeSurfer's).
    pub fn print_text(&self) -> Vec<u8> {
        let mut b = Vec::new();
        for p in self.shown() {
            b.extend_from_slice(format!("  0 {:4} {:6}", p.index, p.count).as_bytes());
            for v in [p.x, p.y, p.z, p.value] {
                b.push(b' ');
                b.extend_from_slice(&sprintf_f64(b"%8.4f", v));
            }
            b.push(b'\n');
        }
        b
    }

    /// `printCoords(stream)`'s text.
    pub fn coords_text(&self) -> Vec<u8> {
        let mut b = Vec::new();
        for p in self.shown() {
            b.extend_from_slice(format!("{:4}", p.index).as_bytes());
            for v in [p.x, p.y, p.z] {
                b.push(b' ');
                b.extend_from_slice(&sprintf_f64(b"%8.4f", v));
            }
            b.push(b'\n');
        }
        b
    }

    /// `writeCoords(file)`: 1 when it does not open.
    pub fn write_coords(&self, name: &[u8]) -> i32 {
        i32::from(!write_file(name, &self.coords_text()))
    }

    /// `save(file)`: the JSON text ([`PointSet::json`]); a file that does not open is not written.
    pub fn save(&self, name: &[u8]) -> bool {
        write_file(name, &self.json());
        true
    }

    /// The set's JSON text (§81).
    pub fn json(&self) -> Vec<u8> {
        let mut b = b"{\n    \"data_type\": \"fs_pointset\",\n    \"points\": [\n".to_vec();
        for (i, p) in self.points.iter().enumerate() {
            b.extend_from_slice(b"        {\n            \"coordinates\": {\n");
            for (name, v, end) in [("x", p.x, ",\n"), ("y", p.y, ",\n"), ("z", p.z, "\n")] {
                b.extend_from_slice(format!("                \"{name}\": ").as_bytes());
                g(&mut b, v);
                b.extend_from_slice(end.as_bytes());
            }
            b.extend_from_slice(b"            },\n");
            if !p.labelname.is_empty() {
                b.extend_from_slice(b"            \"labelname\": \"");
                b.extend_from_slice(&p.labelname);
                b.extend_from_slice(b"\",\n");
            }
            b.extend_from_slice(format!("            \"index\": {},\n", p.index).as_bytes());
            b.extend_from_slice(b"            \"value\": ");
            g(&mut b, p.value);
            b.extend_from_slice(format!(",\n            \"count\": {},\n", p.count).as_bytes());
            b.extend_from_slice(b"            \"legacy_stat\": 1\n        }");
            b.extend_from_slice(if i + 1 < self.points.len() {
                b",\n"
            } else {
                b"\n"
            });
        }
        b.extend_from_slice(b"    ],\n    \"vox2ras\": \"");
        b.extend_from_slice(&self.vox2ras);
        b.extend_from_slice(b"\"\n}\n");
        b
    }

    /// `save_as_ctrlpoint(file)`: the older control-point text.
    pub fn save_as_ctrlpoint(&self, name: &[u8]) -> bool {
        let mut b = Vec::new();
        for p in &self.points {
            for (v, end) in [(p.x, b' '), (p.y, b' '), (p.z, b'\n')] {
                g(&mut b, v);
                b.push(end);
            }
        }
        b.extend_from_slice(
            format!("info\nnumpoints {}\nuseRealRAS 1\n", self.points.len()).as_bytes(),
        );
        write_file(name, &b);
        true
    }

    /// The table `writeCentroidTable` writes (§81).
    pub fn centroid_table(&self, lta: &[u8]) -> Vec<u8> {
        let mut b = b"#SegCentroid\n".to_vec();
        if !lta.is_empty() {
            b.extend_from_slice(b"# Reg ");
            b.extend_from_slice(lta);
            b.push(b'\n');
        }
        let idw = self.points.iter().map(|p| p.index.to_string().len());
        let idw = idw.max().unwrap_or(0).max(2);
        let longest = self.points.iter().map(|p| p.labelname.len()).max();
        let names = longest.filter(|&n| n > 0).map(|n| n.max(10));
        b.extend_from_slice(format!("{:>idw$}", "# ID").as_bytes());
        if let Some(w) = names {
            b.extend_from_slice(format!("    {:<w$}", "StructName").as_bytes());
        }
        for letter in ["R", "A", "S"] {
            b.extend_from_slice(format!(" {:>12}", format!("{letter}    ")).as_bytes());
        }
        b.extend_from_slice(b"\n# ");
        b.resize(b.len() + idw + 39 + names.map_or(0, |w| w + 4), b'-');
        b.push(b'\n');
        for p in &self.points {
            b.extend_from_slice(format!("{:>idw$}", p.index).as_bytes());
            if let Some(w) = names {
                b.extend_from_slice(b"    ");
                b.extend_from_slice(&p.labelname);
                b.resize(b.len() + w - p.labelname.len(), b' ');
            }
            for v in [p.x, p.y, p.z] {
                b.push(b' ');
                b.extend_from_slice(&sprintf_f64(b"%12.4f", v));
            }
            b.push(b'\n');
        }
        b
    }
}

/// FreeSurfer's copy of nlohmann/json: its wording of `type_error.305` for a key.
struct FreeSurferJson;

impl Dialect for FreeSurferJson {
    fn operator_index_message(&self, numeric: bool, type_name: &str) -> String {
        let what = if numeric { "numeric" } else { "string" };
        format!("cannot use operator[] with a {what} argument with {type_name}")
    }
}

/// The document's points and space (§85, steps 1 to 4).
fn point_set(j: &mut Value) -> Result<PointSet, Error> {
    let d = &FreeSurferJson;
    let mut set = PointSet {
        vox2ras: j.index_key(b"vox2ras", d)?.get_string()?.to_vec(),
        ..PointSet::default()
    };
    for p in j.index_key(b"points", d)?.iter() {
        let mut p = p.clone();
        let mut c = p.index_key(b"coordinates", d)?.clone();
        let value = p.index_key(b"legacy_stat", d)?.get_f64()?;
        let z = c.index_key(b"z", d)?.get_f64()?;
        let y = c.index_key(b"y", d)?.get_f64()?;
        let x = c.index_key(b"x", d)?.get_f64()?;
        set.points.push(Point::new(x, y, z, value));
    }
    Ok(set)
}

/// The last number token of a JSON text that parsed.
fn last_number(text: &[u8]) -> Option<&[u8]> {
    let mut last = None;
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            b'"' => {
                i += 1;
                while i < text.len() && text[i] != b'"' {
                    i += if text[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            b'-' | b'0'..=b'9' => {
                let n = text[i..]
                    .iter()
                    .position(|c| !matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E'))
                    .unwrap_or(text.len() - i);
                last = Some(&text[i..i + n]);
                i += n;
            }
            _ => i += 1,
        }
    }
    last
}

impl Process {
    /// `remove(i)` of a point set (FS-431: nothing for a place outside it).
    pub fn point_set_remove(&mut self, set: &mut PointSet, i: i32) {
        match set.place(i) {
            Some(i) => {
                set.points.remove(i);
            }
            None => self.note(
                &FS_431,
                "a point outside the set not removed (undefined behaviour in FreeSurfer)",
            ),
        }
    }

    /// `writeCentroidTable(file, lta)` (§81): whether the file opened.
    pub fn point_set_write_centroid_table(
        &mut self,
        set: &PointSet,
        name: &[u8],
        lta: &[u8],
    ) -> bool {
        let name = c_str(name);
        let Ok(mut fp) = CFile::open(name, b"w") else {
            self.put_err(&[b"could not open writable file at ", name, b"\n"].concat());
            return false;
        };
        self.put_out(&[b"writing results to ", name, b"\n"].concat());
        fp.write_bytes(&set.centroid_table(lta));
        let _ = fp.close();
        true
    }

    /// `loadfsPointSet(file)` (§85): the set a JSON file holds; what is not one ends the program
    /// (FS-433).
    pub fn load_fs_point_set(&mut self, name: &[u8]) -> Result<PointSet, Stop> {
        let name = c_str(name);
        // a file that does not open reads as an empty one
        let (text, failed) = match CFile::open(name, b"r") {
            Ok(mut fp) => fp.read_rest(),
            Err(e) => {
                self.errno = e;
                (Vec::new(), None)
            }
        };
        if let Some(e) = failed {
            self.errno = e;
            let text = format!(
                "basic_filebuf::underflow error reading the file: {}",
                strerror(e)
            );
            return Err(self.point_set_exception(name, "std::__ios_failure", text.as_bytes()));
        }
        let read = parse(&text, false).and_then(|(mut j, n)| Ok((point_set(&mut j)?, n)));
        match read {
            Ok((set, n)) => {
                if let Some(t) = last_number(&text[..n.min(text.len())]) {
                    self.number_errno(t);
                }
                Ok(set)
            }
            Err(e) => {
                let kind = format!("nlohmann::detail::{}", e.kind);
                Err(self.point_set_exception(name, &kind, &e.message))
            }
        }
    }

    /// `errno` after a number token's conversion (§85).
    fn number_errno(&mut self, token: &[u8]) {
        self.errno = 0;
        let text = String::from_utf8_lossy(token);
        if !token.iter().any(|c| matches!(c, b'.' | b'e' | b'E')) {
            let fits = if token[0] == b'-' {
                text.parse::<i64>().is_ok()
            } else {
                text.parse::<u64>().is_ok()
            };
            if fits {
                return;
            }
            self.errno = ERANGE;
        }
        let mut s = CStream::new(token.to_vec());
        Call::new().lf(self, &mut s);
    }

    /// FS-433: an exception of the reader.
    fn point_set_exception(&mut self, name: &[u8], kind: &str, text: &[u8]) -> Stop {
        if self.mode().reproduce() {
            self.note(
                &FS_433,
                "the point set's error ended the program by an abort, as FreeSurfer",
            );
            let mut m =
                format!("terminate called after throwing an instance of '{kind}'\n  what():  ")
                    .into_bytes();
            m.extend_from_slice(text);
            m.push(b'\n');
            self.put_err(&m);
            self.flush();
            return Stop::Exit(134);
        }
        self.note(
            &FS_433,
            "a point set that does not read ends the program with an error message (FreeSurfer aborts)",
        );
        let m = [b"loadfsPointSet(", name, b"): ", text].concat();
        self.error(&m);
        Stop::Exit(1)
    }
}
