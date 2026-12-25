// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The command `larmorx dcm2niix`: the program's own arguments, messages and exit status
//! (`main_console.cpp`), its settings file and its help.
//!
//! ```text
//! larmorx [--n-threads N] [--upstream-defects fix|reproduce] [--personal-details keep|remove]
//!         dcm2niix [options] <in_folder>
//! ```
//!
//! Every option has the original's spelling, so a command typed for dcm2niix needs `larmorx` in front of
//! it and nothing else. What differs on purpose: a wrong option ends the run with status 1 (the original
//! goes on, or ends with 0), and `-u` asks nobody.
//!
//! `--personal-details remove`: nothing on the one list of what identifies a person
//! ([`larmorx_io::itk_image::identifies_person`]) is printed or written: sidecars and headers go without,
//! the images are called `%f_%p_%s`, without the examination's date, and a call that asks for more of the
//! person is refused ([`personal`](crate::series::personal)). `keep`, the default, changes nothing.

mod help;
mod parse;
mod settings;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Instant;

use larmorx_core::cli::{Overrides, omp_num_threads};
use larmorx_core::defects::{self, Notices, UpstreamDefects};
use larmorx_core::personal::{self, PersonalDetails};

use crate::message::{Messages, Stream};
use crate::series::{
    Conflict, Folder, Gradients, NAME_WITHOUT_DATE, Options, Output, Picture, Refused, Search,
    Series, VERSION, convert, example,
};
use crate::{Image, NiftiHeader};

/// The exit status after the version was asked for.
const VERSION_ASKED: u8 = 3;

/// What a run takes from around it.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// The environment: `HOME` (`USERPROFILE` on Windows) for the settings file, `OMP_NUM_THREADS`,
    /// `LARMORX_UPSTREAM_DEFECTS`, `LARMORX_PERSONAL_DETAILS`.
    pub vars: BTreeMap<String, String>,
    /// How the command is called, for the help.
    pub program: String,
}

impl Settings {
    /// This process's environment.
    pub fn from_process() -> Settings {
        let text = |s: std::ffi::OsString| s.to_string_lossy().into_owned();
        Settings {
            vars: std::env::vars_os()
                .map(|(k, v)| (text(k), text(v)))
                .collect(),
            program: "larmorx dcm2niix".into(),
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// What becomes of the person's details.
    fn details(&self) -> Result<PersonalDetails, String> {
        PersonalDetails::from_value(self.get(personal::ENV).map(std::ffi::OsStr::new))
    }

    /// The file with the user's own defaults.
    fn file(&self) -> PathBuf {
        let home = self.get("HOME");
        let home = home.or_else(|| self.get("USERPROFILE").filter(|_| cfg!(windows)));
        // (As the original prints a home that is not set.)
        PathBuf::from(format!("{}/.dcm2nii.ini", home.unwrap_or("(null)")))
    }
}

/// A call as its arguments and the settings file say it.
#[derive(Clone, Debug)]
struct Call {
    options: Options,
    folder: String,
    /// `-z`: whether images are compressed; `-1` to `-9`: how much.
    gz: bool,
    level: u32,
    /// `-l`: 0 (n), 1 (y), 2 (o), or what the settings file holds.
    range: i32,
    settings_file: PathBuf,
    /// `--personal-details remove`: nothing of the person in names, sidecars and other files.
    without_person: bool,
}

impl Call {
    fn new(settings: &Settings, mode: UpstreamDefects, n_threads: usize) -> Call {
        let without_person = settings.details() == Ok(PersonalDetails::Remove);
        let mut options = Options {
            n_threads,
            sidecar: crate::series::Sidecar::Beside,
            ..Options::default()
        };
        options.prefs.defects = mode;
        if without_person {
            options.prefs.details = PersonalDetails::Remove;
            options.name = NAME_WITHOUT_DATE.into();
        }
        Call {
            options,
            folder: String::new(),
            gz: false,
            level: 6,
            range: 2,
            settings_file: settings.file(),
            without_person,
        }
    }
}

/// `larmorx dcm2niix <args>` in this process's environment; `given`: larmorx's own options, which stand
/// before `dcm2niix`. The exit status.
pub fn run_given(
    args: &[String],
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut settings = Settings::from_process();
    for (name, value) in given.environment() {
        match value {
            Some(v) => settings.vars.insert(name.to_owned(), v),
            None => settings.vars.remove(name),
        };
    }
    run(args, &settings, out, err)
}

/// The command with an environment given; what it prints reaches `out` and `err` while it runs.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mode = settings.get(defects::ENV).map(std::ffi::OsStr::new);
    let mode = match UpstreamDefects::from_value(mode) {
        Ok(mode) => mode,
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            return 1;
        }
    };
    if let Err(e) = settings.details() {
        let _ = writeln!(err, "error: {e}");
        return 1;
    }
    let mut printer = Printer {
        out,
        err,
        broken: false,
    };
    let mut notices = Notices::new(mode);
    let status = command(args, settings, &mut notices, &mut printer);
    notices.print(printer.err);
    let _ = printer.out.flush();
    if printer.broken && status == 0 {
        1
    } else {
        status
    }
}

/// The two streams of a run.
struct Printer<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// Whether a line could not be written.
    broken: bool,
}

impl Printer<'_> {
    fn print(&mut self, messages: &Messages) {
        for (stream, bytes) in messages.iter() {
            let done = match stream {
                Stream::Out => self.out.write_all(bytes),
                Stream::Err => self.err.write_all(bytes),
            };
            self.broken |= done.is_err();
        }
        self.broken |= self.out.flush().is_err();
    }

    fn fail(&mut self, line: impl AsRef<[u8]>) {
        let _ = self.out.flush();
        self.broken |= self.err.write_all(line.as_ref()).is_err();
    }

    fn say(&mut self, line: impl AsRef<[u8]>) {
        self.broken |= self.out.write_all(line.as_ref()).is_err();
    }
}

fn system() -> &'static str {
    if cfg!(target_os = "macos") {
        "MacOS"
    } else if cfg!(windows) {
        "Windows"
    } else {
        "Linux"
    }
}

fn command(
    args: &[String],
    settings: &Settings,
    notices: &mut Notices,
    printer: &mut Printer,
) -> u8 {
    let bits = usize::BITS;
    let made_by = if notices.fix() {
        let own = env!("CARGO_PKG_VERSION");
        format!("larmorx {own}, a port of Chris Rorden's dcm2niiX version {VERSION}")
    } else {
        let build = crate::Prefs::default().build();
        format!("Chris Rorden's dcm2niiX version {VERSION}{build}")
    };
    printer.say(format!("{made_by} ({bits}-bit {})\n", system()));
    let n_threads = omp_num_threads(settings.get("OMP_NUM_THREADS"));
    let mut call = Call::new(settings, notices.mode(), n_threads);
    settings::read(&mut call);
    let parsed = parse::parse(args, &mut call, settings, notices, printer);
    let input = match parsed {
        Ok(input) => input,
        Err(status) => return status,
    };
    call.options.range16 = help::range_of(call.range);
    call.options.gzip = call.gz.then_some(call.level);
    let Some(input) = input else {
        let mut log = Messages::default();
        let name = example(&call.options, &mut log, notices);
        printer.print(&log);
        let [plain, compressed] = call.options.format.endings();
        let ending = if call.gz { compressed } else { plain };
        printer.say(format!("Example output filename: '{name}{ending}'\n"));
        return 0;
    };
    let begun = Instant::now();
    let (status, more) = converted(Path::new(&input), &call, printer);
    notices.extend(more);
    if status != 0 {
        return u8::try_from(status).unwrap_or(1);
    }
    if call.options.search == Search::No {
        let whole = begun.elapsed().as_secs_f64();
        let core = if cfg!(windows) {
            String::new()
        } else {
            let own = processor_seconds().unwrap_or(whole);
            format!(" ({} for core code)", help::seconds(own))
        };
        let whole = help::seconds(whole);
        printer.say(format!("Conversion required {whole} seconds{core}.\n"));
    }
    0
}

/// The time the processors have worked for this process, where the system tells it in a file.
fn processor_seconds() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let fields = stat.rsplit_once(") ")?.1;
    let ticks = fields.split(' ').skip(11).take(2);
    let ticks: Vec<f64> = ticks.filter_map(|t| t.parse().ok()).collect();
    (ticks.len() == 2).then(|| (ticks[0] + ticks[1]) / 100.0)
}

/// Converts, on a thread of its own: this one prints what it tells.
fn converted(input: &Path, call: &Call, printer: &mut Printer) -> (i32, Vec<defects::Notice>) {
    let (send, receive) = channel::<Messages>();
    let done = std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            let mut output = Told {
                folder: Folder::new(&call.folder),
                send,
            };
            convert(input, &call.options, &mut output)
        });
        for messages in receive {
            printer.print(&messages);
        }
        match worker.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    });
    printer.print(&done.messages);
    (done.status, done.notices)
}

/// A folder whose messages are handed on while the conversion runs.
struct Told {
    folder: Folder,
    send: Sender<Messages>,
}

impl Output for Told {
    fn ready(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        self.folder.ready(input, log)
    }

    fn ready_to_read(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        self.folder.ready_to_read(input, log)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path(name)
    }

    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        self.folder.place(name, conflict, log)
    }

    fn reserve(
        &mut self,
        name: &str,
        conflict: Conflict,
        options: &Options,
        log: &mut Messages,
        notices: &mut Notices,
    ) -> Option<PathBuf> {
        self.folder.reserve(name, conflict, options, log, notices)
    }

    fn image(
        &mut self,
        path: &Path,
        header: &NiftiHeader,
        voxels: std::borrow::Cow<'_, [u8]>,
    ) -> std::io::Result<()> {
        self.folder.image(path, header, voxels)
    }

    fn picture(&mut self, path: &Path, picture: Picture<'_>) -> std::io::Result<()> {
        self.folder.picture(path, picture)
    }

    fn gradients(
        &mut self,
        path: &Path,
        gradients: &Gradients,
        separator: char,
    ) -> std::io::Result<()> {
        self.folder.gradients(path, gradients, separator)
    }

    fn sidecar(&mut self, path: &Path, text: &[u8]) -> std::io::Result<()> {
        self.folder.sidecar(path, text)
    }

    fn text(&mut self, path: &Path, text: &[u8]) -> std::io::Result<()> {
        self.folder.text(path, text)
    }

    fn dataset(&mut self, folder: &Path, files: &[(&str, String)]) -> std::io::Result<()> {
        self.folder.dataset(folder, files)
    }

    fn told(&mut self, log: &mut Messages) {
        if !log.is_empty() {
            // (The other end listens until this one goes.)
            let _ = self.send.send(std::mem::take(log));
        }
    }

    fn series(&mut self, _: Series, _: Option<Image>) {}
}
