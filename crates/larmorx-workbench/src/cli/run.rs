// SPDX-License-Identifier: Apache-2.0
//! One command's run: its files read and written, its messages printed as they come.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use larmorx_core::cfmt;
use larmorx_core::defects;
use larmorx_core::parallel::{resolve_threads, with_threads};
use larmorx_fs_core::clib::time::Zone;
use larmorx_fs_core::timedate::unix_seconds;
use rayon::prelude::*;

use super::grammar::{Command, Given, Kind};
use crate::gifti::{self, Refusal};
use crate::matrix::Matrix;
use crate::metadata::Metadata;
use crate::metric::Metric;
use crate::nifti::{Header, compressed};
use crate::nifti_out::{self, Stored};
use crate::ops::affine::{Spaces, parse};
use crate::report::{Failure, Level, Report};
use crate::surface::Surface;
use crate::volume::{Grid, Volume};
use crate::weights::Weights;

/// A run of a command.
pub struct Run<'a> {
    pub given: Given,
    pub report: Report,
    /// The folder relative names start in; `None`: the process's.
    pub dir: Option<PathBuf>,
    /// 0: every logical CPU.
    pub n_threads: usize,
    /// The least serious level that is printed.
    pub least: Option<Level>,
    /// The command line, for the outputs; `None`: they do not say how they were made.
    pub provenance: Option<String>,
    /// How volumes are stored.
    pub stored: Stored,
    /// How the inputs were made, in the order they were read: an entry of theirs each.
    parents: String,
    /// Files that were read before their turn, in the order of their turns.
    ahead: VecDeque<Ahead>,
    pub err: &'a mut dyn Write,
}

/// A file that was read.
enum Loaded {
    Surface(Surface),
    Metric(Metric),
    Volume(Volume),
}

/// A file that was read before its turn.
struct Ahead {
    kind: Kind,
    name: String,
    /// What there is to say of it.
    report: Report,
    file: Result<Loaded, Failure>,
}

/// Where the file `name` is, for a run in the folder `dir`.
fn place(dir: Option<&Path>, name: &str) -> PathBuf {
    dir.map_or_else(|| PathBuf::from(name), |d| d.join(name))
}

/// Checks a file's name before it is read.
fn readable(dir: Option<&Path>, name: &str) -> Result<PathBuf, Failure> {
    if name.is_empty() {
        return Err(Failure::new("Name of file for reading is empty."));
    }
    if name.starts_with("http://") || name.starts_with("https://") {
        return Err(Failure::of_file(
            name,
            "larmorx opens no network connection: fetch the file first.",
        ));
    }
    let path = place(dir, name);
    match std::fs::metadata(&path) {
        Err(_) => Err(Failure::of_file(name, "File does not exist.")),
        Ok(m) if m.is_dir() => Err(Failure::of_file(
            name,
            "Filename is a directory, not a file.",
        )),
        Ok(_) => Ok(path),
    }
}

/// Reads the surface, the metric or the volume in the file `name`.
fn load(
    dir: Option<&Path>,
    kind: Kind,
    name: &str,
    report: &mut Report,
) -> Result<Loaded, Failure> {
    let path = readable(dir, name)?;
    if kind == Kind::Volume {
        return Volume::read(name, &path, report).map(Loaded::Volume);
    }
    let mut bytes = Vec::new();
    let read = File::open(&path).and_then(|mut f| {
        bytes.reserve_exact(f.metadata().map_or(0, |m| m.len() as usize) + 1);
        f.read_to_end(&mut bytes)
    });
    if read.is_err() {
        return Err(Failure::of_file(
            name,
            "File is not readable due its permissions.",
        ));
    }
    let folder = path.parent().unwrap_or(Path::new("")).to_owned();
    let made = gifti::read(bytes, &folder, report).and_then(|g| {
        Ok(if kind == Kind::Surface {
            Loaded::Surface(Surface::from_gifti(g)?)
        } else {
            Loaded::Metric(Metric::from_gifti(g, name, report)?)
        })
    });
    made.map_err(|e| match e {
        Refusal::Invalid(why) => {
            Failure::of_file(name, &format!("File is not a valid GIFTI file: {why}"))
        }
        Refusal::File(why) => Failure::of_file(name, &why),
        Refusal::Words(why) => Failure(why),
    })
}

impl<'a> Run<'a> {
    pub fn new(report: Report, dir: Option<PathBuf>, err: &'a mut dyn Write) -> Run<'a> {
        Run {
            given: Given::default(),
            report,
            dir,
            n_threads: 1,
            least: Some(Level::Info),
            provenance: None,
            stored: Stored::default(),
            parents: String::new(),
            ahead: VecDeque::new(),
            err,
        }
    }

    /// Runs some of the command's work on its threads.
    pub fn work<T: Send>(
        &mut self,
        work: impl FnOnce(&mut Report) -> T + Send,
    ) -> Result<T, Failure> {
        let report = &mut self.report;
        with_threads(self.n_threads, || work(report)).map_err(|e| Failure(e.to_string()))
    }

    /// Prints the messages there are.
    pub fn say(&mut self) {
        for (level, text) in self.report.messages.drain(..) {
            if self.least.is_some_and(|l| level <= l) {
                let _ = write!(self.err, "\n{}: {text}\n\n", level.word());
            }
        }
    }

    /// Where a file is.
    pub fn path(&self, name: &str) -> PathBuf {
        place(self.dir.as_deref(), name)
    }

    /// Reads the surfaces, metrics and volumes that the line names side by side; each is handed out, with its
    /// messages, when its turn comes ([`Run::file`]).
    pub fn read_ahead(&mut self, command: &Command) -> Result<(), Failure> {
        let names = self.given.files(command);
        if names.len() < 2 || resolve_threads(self.n_threads) < 2 {
            return Ok(());
        }
        let mode = self.report.notices.mode();
        let dir = &self.dir;
        let read = |(kind, name): (Kind, String)| {
            let mut report = Report::new(mode);
            let file = load(dir.as_deref(), kind, &name, &mut report);
            Ahead {
                kind,
                name,
                report,
                file,
            }
        };
        self.ahead = with_threads(self.n_threads, || {
            names.into_par_iter().map(read).collect::<Vec<_>>()
        })
        .map_err(|e| Failure(e.to_string()))?
        .into();
        Ok(())
    }

    /// The next file.
    fn file(&mut self, kind: Kind, name: &str) -> Result<Loaded, Failure> {
        let ahead = self.ahead.pop_front();
        let file = if let Some(a) = ahead.filter(|a| a.kind == kind && a.name == name) {
            self.report.messages.extend(a.report.messages);
            self.report.notices.extend(a.report.notices.into_vec());
            a.file
        } else {
            let dir = self.dir.clone();
            self.work(|report| load(dir.as_deref(), kind, name, report))?
        };
        self.say();
        file
    }

    /// Keeps how an input was made.
    fn parent(&mut self, name: &str, provenance: Option<&str>) {
        if let Some(p) = provenance {
            self.parents.push_str(&format!("{name}:\n{p}\n\n"));
        }
    }

    pub fn metric(&mut self, name: String) -> Result<Metric, Failure> {
        let Loaded::Metric(m) = self.file(Kind::Metric, &name)? else {
            return Err(Failure::new("no metric"));
        };
        self.parent(&name, m.provenance.as_deref());
        Ok(m)
    }

    /// The metric that an option of one parameter names, when it is given.
    pub fn metric_of(&mut self, option: &str) -> Result<Option<Metric>, Failure> {
        let name = self.given.option(option).map(|o| o.text(0).to_owned());
        name.map(|n| self.metric(n)).transpose()
    }

    pub fn surface(&mut self, name: String) -> Result<Surface, Failure> {
        let Loaded::Surface(s) = self.file(Kind::Surface, &name)? else {
            return Err(Failure::new("no surface"));
        };
        self.parent(&name, s.provenance());
        Ok(s)
    }

    /// A volume with its values.
    pub fn volume(&mut self, name: String) -> Result<Volume, Failure> {
        let Loaded::Volume(v) = self.file(Kind::Volume, &name)? else {
            return Err(Failure::new("no volume"));
        };
        self.parent(&name, v.provenance.as_deref());
        Ok(v)
    }

    /// The matrix in a text file.
    pub fn affine(&mut self, name: String) -> Result<Matrix, Failure> {
        let path = self.path(&name);
        if name.is_empty() || !path.exists() {
            return Err(Failure(format!("affine file '{name}' does not exist")));
        }
        let mut text = Vec::new();
        if path.is_dir() {
            return Err(Failure(format!("error while reading file '{name}'")));
        }
        if File::open(&path)
            .and_then(|mut f| f.read_to_end(&mut text))
            .is_err()
        {
            return Err(Failure(format!("error opening file '{name}' for reading")));
        }
        let m = parse(&text, &name, &mut self.report);
        self.say();
        m
    }

    /// What the official program's library says by itself when a volume's name is empty.
    fn nameless(&mut self, name: &str) {
        if name.is_empty() {
            self.say();
            let _ = writeln!(self.err, "QFSFileEngine::open: No file name specified");
        }
    }

    /// Where a volume's voxels are, by its header.
    pub fn spaces(&mut self, name: String) -> Result<Spaces, Failure> {
        self.nameless(&name);
        let path = self.path(&name);
        let grid = Header::read(&name, &path, &mut self.report).and_then(|h| {
            let world = h.matrix(&mut self.report);
            // (each of its two matrices is asked for by itself, and says what the header has wrong)
            let again = h.matrix(&mut self.report);
            let flirt = h.flirt(&again)?;
            h.close(&mut self.report);
            Ok(Spaces { world, flirt })
        });
        self.say();
        grid
    }

    /// A volume's grid, by its header.
    pub fn grid(&mut self, name: String) -> Result<Grid, Failure> {
        self.nameless(&name);
        let path = self.path(&name);
        let grid = Header::read(&name, &path, &mut self.report).map(|h| {
            let grid = Grid {
                dims: h.grid_dims(),
                matrix: h.matrix(&mut self.report),
            };
            h.close(&mut self.report);
            grid
        });
        self.say();
        grid
    }

    /// The entries that say how an output was made.
    fn made(&self) -> Metadata {
        let mut m = Metadata::default();
        if let Some(line) = &self.provenance {
            m.set("Provenance", line.as_str());
            m.set("ProgramProvenance", program());
            let dir = self.dir.clone().or_else(|| std::env::current_dir().ok());
            m.set(
                "WorkingDirectory",
                dir.map_or(String::new(), |d| d.to_string_lossy().into_owned()),
            );
            if !self.parents.is_empty() {
                m.set("ParentProvenance", self.parents.as_str());
            }
        }
        m
    }

    /// Where an output goes, after its name and what is there were checked.
    fn writable(&mut self, name: &str) -> Result<PathBuf, Failure> {
        self.say();
        if name.is_empty() {
            return Err(Failure::new("Name of file for writing is empty."));
        }
        let path = self.path(name);
        let there = std::fs::metadata(&path);
        if there.as_ref().is_ok_and(|m| m.is_dir()) {
            return Err(Failure::of_file(
                name,
                "Filename is a directory, not a file.",
            ));
        }
        if there.is_ok() && File::options().append(true).open(&path).is_err() {
            return Err(Failure::of_file(
                name,
                "File is not writable due its permissions.",
            ));
        }
        Ok(path)
    }

    /// Writes a GIFTI file; `kind`: what it is, and its usual endings.
    fn write_gifti(
        &mut self,
        name: &str,
        kind: (&str, &[&str]),
        write: impl FnOnce(&mut dyn Write, &Metadata, &mut Report) -> std::io::Result<()> + Send,
    ) -> Result<(), Failure> {
        if !kind.1.iter().any(|e| name.ends_with(e)) {
            self.report.warn(format!(
                "{} file '{name}' should be saved ending in {}, see wb_command -gifti-help",
                kind.0,
                kind.1.join(" or ")
            ));
        }
        let path = self.writable(name)?;
        let mut to = path;
        if !name.is_ascii() {
            self.report
                .defect(&defects::WB_07, "the output has the name it was given");
            if !self.report.fix() {
                let _ = std::fs::remove_file(&to);
                to = self.path(&plainer(name));
            }
        }
        let made = self.made();
        let Ok(file) = File::create(&to) else {
            return Err(Failure::of_file(
                name,
                &format!("Unable to open {name} for writing."),
            ));
        };
        let mut file = BufWriter::with_capacity(1 << 16, file);
        let done =
            self.work(|report| write(&mut file, &made, report).and_then(|()| file.flush()))?;
        self.say();
        done.map_err(|e| Failure::of_file(name, &format!("Error while writing: {e}")))
    }

    /// Writes a volume of one map.
    pub fn write_volume(
        &mut self,
        name: String,
        grid: &Grid,
        values: &[f32],
    ) -> Result<(), Failure> {
        if !name.ends_with(".nii.gz") && !name.ends_with(".nii") {
            self.report.warn(format!(
                "volume file '{name}' should be saved ending in .nii.gz or .nii, other formats are not supported"
            ));
        }
        let path = self.writable(&name)?;
        let zipped = compressed(&name);
        let Ok(file) = File::create(&path) else {
            return Err(Failure(format!(
                "failed to open {} '{name}', unable to create file",
                if zipped { "compressed file" } else { "file" }
            )));
        };
        let (made, stored, date) = (self.made(), self.stored, now());
        let mut file = BufWriter::with_capacity(1 << 16, file);
        let done = self.work(|report| {
            let to = nifti_out::Output {
                grid,
                stored,
                metadata: &made,
                date: &date,
                zipped,
            };
            to.write(&mut file, values, report)
                .and_then(|()| file.flush())
        })?;
        self.say();
        done.map_err(|e| Failure::of_file(&name, &format!("Error while writing: {e}")))
    }

    pub fn write_metric(&mut self, name: String, metric: &Metric) -> Result<(), Failure> {
        self.write_gifti(
            &name,
            ("metric", &[".func.gii", ".shape.gii"]),
            |f, m, r| metric.write(f, m, r),
        )
    }

    pub fn write_surface(&mut self, name: String, surface: &Surface) -> Result<(), Failure> {
        self.write_gifti(&name, ("surface", &[".surf.gii"]), |f, m, r| {
            surface.write(f, m, r)
        })
    }

    /// Writes each vertex's voxels and their weights as a text.
    pub fn write_weights(
        &mut self,
        name: &str,
        weights: &Weights,
        dims: [usize; 3],
    ) -> Result<(), Failure> {
        let failure = || Failure(format!("failed to open output textfile '{name}'"));
        let file = File::create(self.path(name)).map_err(|_| failure())?;
        let text = self.work(|_| {
            (0..weights.rows())
                .into_par_iter()
                .with_min_len(1 << 8)
                .map(|v| {
                    let row = weights.of(v);
                    let mut line = format!("{v}, {}", row.len());
                    for &(i, w) in row {
                        let i = i as usize;
                        let (x, y, z) =
                            (i % dims[0], i / dims[0] % dims[1], i / (dims[0] * dims[1]));
                        let _ = write!(line, ", {x}, {y}, {z}, {}", cfmt::ostream(f64::from(w)));
                    }
                    line.push('\n');
                    line
                })
                .collect::<Vec<String>>()
        })?;
        let mut file = BufWriter::with_capacity(1 << 16, file);
        text.iter()
            .try_for_each(|line| file.write_all(line.as_bytes()))
            .and_then(|()| file.flush())
            .map_err(|_| failure())
    }

    /// Writes an affine's text. A file there is replaced, whatever its permissions.
    pub fn write_affine(&mut self, name: String, text: &str) -> Result<(), Failure> {
        let path = self.path(&name);
        let failure = || Failure(format!("error opening file '{name}' for writing"));
        if name.is_empty() {
            return Err(failure());
        }
        if path.is_dir() {
            // WB-16: Workbench removes an empty folder of that name
            let empty = std::fs::read_dir(&path).is_ok_and(|mut d| d.next().is_none());
            if empty {
                self.report.defect(
                    &defects::WB_16,
                    "an empty folder has the name of the output",
                );
            }
            if self.report.fix() || !empty || std::fs::remove_dir(&path).is_err() {
                return Err(failure());
            }
        } else {
            let _ = std::fs::remove_file(&path);
        }
        std::fs::write(&path, text).map_err(|_| failure())
    }
}

/// A name as Workbench writes a GIFTI file under it: a line for each byte that is not ASCII, and
/// nothing behind the last character that is (WB-07).
fn plainer(name: &str) -> String {
    let end = name.rfind(|c: char| c.is_ascii()).map_or(0, |i| i + 1);
    name[..end]
        .bytes()
        .map(|b| if b.is_ascii() { char::from(b) } else { '_' })
        .collect()
}

/// The local time, as volumes have it.
fn now() -> String {
    let given = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    let (zone, folder) = (given("TZ"), given("TZDIR"));
    let zone = Zone::from_tz(
        zone.as_deref().map(str::as_bytes),
        folder.as_deref().map(str::as_bytes),
    );
    let t = zone.localtime(unix_seconds(std::time::SystemTime::now()));
    t.map_or_else(String::new, |t| {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            i64::from(t.year) + 1900,
            t.mon + 1,
            t.mday,
            t.hour,
            t.min,
            t.sec
        )
    })
}

/// The program, as the outputs name it.
fn program() -> String {
    format!(
        "larmorx {}\nType: clean room of Connectome Workbench's wb_command (larmorx-workbench)\nVersion: {}\nFollows: Connectome Workbench 2.2.1\nLicence: Apache-2.0\nOperating System: {}\n",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
}
