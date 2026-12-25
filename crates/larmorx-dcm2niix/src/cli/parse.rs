// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The command's arguments, read as the original reads them (`main`, `main_console.cpp`): an option by its
//! first letters, its value the next argument by its first letter; what follows the last option is the
//! folder.

use larmorx_core::cscan::{strtod, strtol10};
use larmorx_core::defects::{self, Notices};

use super::help;
use super::settings;
use super::{Call, Printer, Settings, VERSION_ASKED};
use crate::series::{Conflict, Format, Search, Sidecar, Stack, VERSION, Which, personal};

/// How a run without a conversion ends.
type Ended = u8;

/// The original's words for an argument that is not there.
const NOTHING: &str = "(null)";
/// First letters a value may have.
const VALUES: &[u8] = b"yYnNoOhHiIjlLJBb01234";
/// The most series `-n` takes.
const SERIES: usize = 16;

/// Reads the arguments into `call`; the folder or the file to convert, where one is named.
pub(super) fn parse(
    args: &[String],
    call: &mut Call,
    settings: &Settings,
    notices: &mut Notices,
    printer: &mut Printer,
) -> Result<Option<String>, Ended> {
    if args.is_empty() {
        printer.say(help::help(&settings.program, call, notices));
        return Err(0);
    }
    let mut parser = Parser {
        args,
        at: 0,
        after: 0,
        series: Some(Vec::new()),
        named: false,
        save: false,
        reset: false,
        again: false,
        call,
        settings,
        notices,
        printer,
    };
    while parser.at < args.len() {
        let option = &args[parser.at];
        if option.len() > 1 && option.starts_with('-') {
            parser.option(option)?;
            if std::mem::take(&mut parser.again) {
                (parser.at, parser.after) = (0, 0);
                continue;
            }
            parser.after = parser.at + 1;
        }
        parser.at += 1;
    }
    parser.end()
}

struct Parser<'a, 'p> {
    args: &'a [String],
    at: usize,
    /// The place after the last option and its value.
    after: usize,
    /// The numbers of `-n`; `None`: the series are listed.
    series: Option<Vec<f64>>,
    /// Whether `-f` was given.
    named: bool,
    /// `-g y`, `-g o`.
    save: bool,
    /// Whether the settings were set back.
    reset: bool,
    /// Whether the arguments are read once more from the first.
    again: bool,
    call: &'a mut Call,
    settings: &'a Settings,
    notices: &'a mut Notices,
    printer: &'a mut Printer<'p>,
}

impl Parser<'_, '_> {
    fn has_value(&self) -> bool {
        self.at + 1 < self.args.len()
    }

    /// The next argument.
    fn value(&mut self) -> String {
        self.at += 1;
        self.args[self.at].clone()
    }

    /// The first byte of the next argument (0 of an empty one), if a value may begin with it.
    fn letter(&mut self) -> Result<u8, Ended> {
        let value = self.value();
        let letter = value.as_bytes().first().copied().unwrap_or(0);
        if letter == 0 || VALUES.contains(&letter) {
            return Ok(letter);
        }
        let option = self.args[self.at - 1].clone();
        let line = format!(" Error: invalid option '{option} {value}'\n");
        self.printer.say(line);
        self.notices
            .add(&defects::DCM_96, "an option's value that is none");
        Err(u8::from(self.notices.fix()))
    }

    fn yes(&mut self) -> Result<bool, Ended> {
        Ok(!matches!(self.letter()?, b'n' | b'N' | b'0'))
    }

    /// An option that is none, or whose value is missing: the original tells it and goes on.
    fn wrong(&mut self, option: &str) -> Result<(), Ended> {
        let fix = self.notices.fix();
        let next = self.args.get(self.at + 1).map_or(NOTHING, String::as_str);
        let known = b"abcdefgijlmnopqrstvwxyz".contains(&option.as_bytes()[1]);
        let long = ["--big-endian", "--progress", "--diffCyclingModeGE"].contains(&option);
        let line = if fix && next == NOTHING && (known || long) {
            format!(" Error: invalid option '{option}': its value is missing\n")
        } else if fix {
            format!(" Error: invalid option '{option}'\n")
        } else {
            format!(" Error: invalid option '{option} {next}'\n")
        };
        self.printer.say(line);
        self.notices
            .add(&defects::DCM_96, "an option that is none, or has no value");
        if fix { Err(1) } else { Ok(()) }
    }

    fn option(&mut self, option: &str) -> Result<(), Ended> {
        let more = self.has_value();
        let second = option.as_bytes()[1];
        match option {
            _ if second == b'h' => {
                let help = help::help(&self.settings.program, self.call, self.notices);
                self.printer.say(help);
            }
            "--big-endian" if more => {
                if matches!(self.value().bytes().next(), Some(b'y' | b'Y')) {
                    self.call.options.big_endian = true;
                    self.printer
                        .say("NIfTI data will be big-endian (byte-swapped)\n");
                }
            }
            "--ignore_trigger_times" => {
                self.call.options.prefs.ignore_trigger_times = true;
                self.printer
                    .say("ignore_trigger_times may have unintended consequences (issue 499)\n");
            }
            "--terse" => self.call.options.name_endings = false,
            "--version" => return self.version(),
            "--progress" if more => {
                self.call.options.progress = match self.value().bytes().next() {
                    Some(b'n' | b'N' | b'0') => 0,
                    Some(b'2') => 2,
                    _ => 1,
                }
            }
            "--xml" => {
                let xml = help::xml(self.notices);
                self.printer.say(xml);
                return Err(0);
            }
            "--diffCyclingModeGE" if more => self.cycling(),
            _ if second.is_ascii_digit() && second != b'0' => {
                let level = strtol10(option.as_bytes()).0.unsigned_abs();
                self.call.level = level.min(11) as u32;
            }
            _ if second == b'u' && cfg!(unix) => return self.update(),
            _ if second == b'v' && !more => return self.version(),
            _ if more => return self.short(option, second),
            _ => return self.wrong(option),
        }
        Ok(())
    }

    fn version(&mut self) -> Result<(), Ended> {
        self.printer.say(format!("{VERSION}\n"));
        Err(VERSION_ASKED)
    }

    /// The original asks GitHub for its newest release (3: it got no answer).
    fn update(&mut self) -> Result<(), Ended> {
        self.printer.say(format!(
            "larmorx never asks the internet by itself: it is {} and has what dcm2niix {VERSION} does; newer releases are at https://github.com/karellopez/larmorx/releases\n",
            env!("CARGO_PKG_VERSION")
        ));
        Err(3)
    }

    fn cycling(&mut self) {
        let value = self.value();
        let what = match value.bytes().next() {
            Some(b'0') => "OFF",
            Some(b'1') => "All-TR",
            Some(b'2') => "2-TR",
            Some(b'3') => "3-TR",
            _ => return,
        };
        let mode = value.as_bytes()[0] - b'0';
        self.call.options.diffusion_cycling = i32::from(mode);
        self.printer.say(format!(
            "undocumented '--diffCyclingModeGE {mode}' cycling {what}\n"
        ));
    }

    /// An option of one letter with its value.
    fn short(&mut self, option: &str, letter: u8) -> Result<(), Ended> {
        match letter {
            b'a' => self.call.options.by_folder = self.yes()?,
            b'b' => self.sidecar(option)?,
            b'c' => {
                let value = self.value();
                // (An empty one takes the files' own comments away.)
                self.call.options.comment = if value.is_empty() { "\t".into() } else { value };
            }
            b'd' => {
                let value = self.value();
                if value.starts_with(|c: char| c.is_ascii_digit()) {
                    let depth = strtol10(value.as_bytes()).0;
                    self.call.options.depth = u32::try_from(depth).unwrap_or(u32::MAX);
                }
            }
            b'e' => {
                let format = match self.letter()? {
                    b'y' | b'Y' | b'1' => Format::Nrrd,
                    b'o' | b'O' | b'2' => Format::Mgh,
                    b'j' | b'J' | b'3' => Format::Jnifti,
                    b'b' | b'B' | b'4' => Format::Bjnifti,
                    _ => self.call.options.format,
                };
                self.call.options.format = format;
            }
            b'g' => self.defaults()?,
            b'i' => self.call.options.ignore_derived = self.yes()?,
            b'j' => {
                if matches!(self.letter()?, b'y' | b'Y' | b'1') {
                    self.call.options.compare_ge_times = true;
                    self.printer
                        .say("undocumented '-j y' compares GE slice timing from 0021,105E\n");
                }
            }
            b'l' => {
                self.call.range = match self.letter()? {
                    b'o' | b'O' => 2,
                    b'n' | b'N' | b'0' => 0,
                    _ => 1,
                }
            }
            b'm' => self.stack()?,
            b'p' => self.call.options.philips_precise = self.yes()?,
            b'r' => self.call.options.rename |= matches!(self.letter()?, b'y' | b'Y'),
            b'q' => match self.letter()? {
                b'y' | b'Y' => self.call.options.search = Search::Count,
                b'l' | b'L' => self.call.options.search = Search::List,
                _ => {}
            },
            b's' => self.call.options.single_file = self.yes()?,
            b't' => self.call.options.text = self.yes()?,
            b'v' => {
                self.call.options.prefs.verbose = match self.letter()? {
                    b'n' | b'N' | b'0' => 0,
                    b'h' | b'H' | b'2' => 2,
                    _ => 1,
                }
            }
            b'w' => match self.letter()? {
                b'0' => self.call.options.conflict = Conflict::Skip,
                b'1' => self.call.options.conflict = Conflict::Overwrite,
                b'2' => self.call.options.conflict = Conflict::AddLetter,
                _ => {}
            },
            b'x' => {
                let letter = self.letter()?;
                let options = &mut self.call.options;
                options.crop = !matches!(letter, b'n' | b'N' | b'0' | b'i' | b'I');
                options.turn_3d &= !matches!(letter, b'i' | b'I');
            }
            b'y' => {
                let before = self.call.options.turn_rows;
                let rows = match self.letter()? {
                    b'y' | b'Y' => true,
                    b'n' | b'N' => false,
                    _ => before,
                };
                self.call.options.turn_rows = rows;
                if rows != before {
                    self.printer.say(
                        "Advanced feature: You are flipping the default order of rows in your image.\n",
                    );
                }
            }
            b'z' => match self.letter()? {
                b'3' => {
                    self.call.gz = false;
                    self.call.options.volumes_apart = true;
                }
                b'n' | b'N' | b'0' => self.call.gz = false,
                // (`y` and `o` name pigz, which this release never finds: it compresses by itself.)
                _ => self.call.gz = true,
            },
            b'f' => {
                self.call.options.name = self.value();
                self.named = true;
            }
            b'o' => self.call.folder = self.value(),
            b'n' => self.series()?,
            _ => return self.wrong(option),
        }
        Ok(())
    }

    fn sidecar(&mut self, option: &str) -> Result<(), Ended> {
        let options = &mut self.call.options;
        match option.as_bytes().get(2) {
            None => {
                let before = options.sidecar;
                let only = matches!(before, Sidecar::Only | Sidecar::Nothing);
                self.call.options.sidecar = match self.letter()? {
                    // (What was asked for before stays: `-b o -b n` reads and writes nothing.)
                    b'n' | b'N' | b'0' if only => Sidecar::Nothing,
                    b'n' | b'N' | b'0' => Sidecar::None,
                    b'i' | b'I' => Sidecar::Nothing,
                    b'o' | b'O' => Sidecar::Only,
                    _ if only => Sidecar::Only,
                    _ => Sidecar::Beside,
                };
            }
            Some(b'a') => self.call.options.anonymous = self.yes()?,
            Some(b'i') => self.call.options.bids_subject = self.value(),
            Some(b'v') => self.call.options.bids_session = self.value(),
            Some(_) => {
                self.printer.say(format!(
                    "Error: Unknown command line argument: '{option}'\n"
                ));
                self.notices.add(&defects::DCM_96, "an option that is none");
                if self.notices.fix() {
                    return Err(1);
                }
            }
        }
        Ok(())
    }

    /// `-g`: the settings file is written (y), forgotten (i), or both (o). Forgotten settings are set back,
    /// and the arguments read once more from the first.
    fn defaults(&mut self) -> Result<(), Ended> {
        let letter = self.letter()?;
        self.save |= matches!(letter, b'y' | b'Y' | b'o' | b'O');
        if self.reset || !matches!(letter, b'i' | b'I' | b'o' | b'O') {
            return Ok(());
        }
        self.reset = true;
        self.printer.say(if letter.eq_ignore_ascii_case(&b'i') {
            "Defaults ignored\n"
        } else {
            "Defaults reset\n"
        });
        let mode = self.notices.mode();
        let new = Call::new(self.settings, mode, self.call.options.n_threads);
        *self.call = new;
        if self.notices.reproduce() {
            // The original forgets the name of the file with the rest.
            self.call.settings_file = std::path::PathBuf::new();
        }
        self.series = Some(Vec::new());
        self.again = true;
        Ok(())
    }

    fn stack(&mut self) -> Result<(), Ended> {
        let letter = self.letter()?;
        let options = &mut self.call.options;
        match letter {
            b'n' | b'N' | b'0' => options.stack = Stack::Never,
            b'y' | b'Y' | b'1' => options.stack = Stack::Always,
            b'2' => {
                options.stack = Stack::XRay;
                options.by_series_number = true;
                self.printer
                    .say("Advanced feature: '-m 2' ignores Series Instance UID.\n");
            }
            b'o' | b'O' => options.stack_varying = false,
            _ => {}
        }
        Ok(())
    }

    fn series(&mut self) -> Result<(), Ended> {
        let value = self.value();
        let (number, used) = strtod(value.as_bytes());
        if used == 0 && self.notices.fix() {
            // (The original takes it for series 0, and finds none.)
            self.printer
                .say(format!(" Error: invalid option '-n {value}'\n"));
            self.notices
                .add(&defects::DCM_96, "an option's value that is none");
            return Err(1);
        }
        if number < 0.0 {
            self.series = None;
            return Ok(());
        }
        match &mut self.series {
            Some(all) if all.len() < SERIES => all.push(number),
            _ => self.printer.say(format!(
                "Warning: too many series specified, ignoring -n {value}\n"
            )),
        }
        Ok(())
    }

    fn end(self) -> Result<Option<String>, Ended> {
        let call = self.call;
        if call.without_person {
            let asked = personal(&call.options);
            if !asked.is_empty() {
                let mut asked = asked.join(", ");
                if !self.named && asked.contains('%') && !call.options.rename {
                    asked += &format!("; the names are those of {}", call.settings_file.display());
                }
                self.printer.fail(format!(
                    "error: --personal-details remove: this call asks for what it takes out: {asked}\n"
                ));
                return Err(1);
            }
        }
        call.options.which = match self.series {
            None => Which::List,
            Some(all) if all.is_empty() => Which::All,
            Some(all) => Which::These(all),
        };
        if call.options.rename && !self.named {
            call.options.name = if cfg!(windows) {
                "%t\\%s_%p\\%4r_%o.dcm".into()
            } else {
                "%t/%s_%p/%4r_%o.dcm".into()
            };
            self.printer.say(format!(
                "renaming without output filename, assuming '-f {}'\n",
                call.options.name
            ));
        }
        if self.save {
            if self.reset {
                self.notices.add(&defects::DCM_92, "-g o");
            }
            let file = &call.settings_file;
            if settings::save(call) {
                self.printer
                    .say(format!("Saving defaults file {}\n", file.display()));
            }
        }
        let folders = &self.args[self.after..];
        if folders.len() > 1 {
            let n = folders.len();
            self.printer.say(format!(
                "Warning: only processing last of {n} input files (recompile with 'myEnableMultipleInputs' to recursively process multiple files)\n"
            ));
        }
        Ok(folders.last().cloned())
    }
}
