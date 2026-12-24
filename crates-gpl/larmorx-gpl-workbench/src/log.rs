// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Workbench's log on standard error (`CaretLogger`, `LogHandlerStandardError`), and the notices of
//! the original's corrected defects.
//!
//! The commands' own messages are reproduced from the level INFO up (the default); the internal
//! traces of the levels below (`-logging FINE` and lower) are Workbench's program's own and are not.
//! Workbench also takes its default level from `wb_view`'s preferences file; larmorx does not.

use std::io::Write;

use larmorx_core::defects::{Defect, Notices, UpstreamDefects};

/// The levels, from the most to the least severe, with the name each message begins with.
pub const LEVELS: &[(&str, &str)] = &[
    ("SEVERE", "SEVERE"),
    ("WARNING", "WARNING"),
    ("INFO", "Info"),
    ("CONFIG", "Config"),
    ("FINE", "Fine"),
    ("FINER", "Finer"),
    ("FINEST", "Finest"),
    ("ALL", "ALL"),
    ("OFF", "Off"),
];

const SEVERE: usize = 0;
const WARNING: usize = 1;
const INFO: usize = 2;

/// The log of one call.
pub struct Log<'a> {
    err: &'a mut dyn Write,
    /// How many levels are printed, from SEVERE on.
    enabled: usize,
    /// The defects of the original that changed this result (or would have).
    pub notices: Notices,
}

impl<'a> Log<'a> {
    /// A log at the level INFO.
    pub fn new(err: &'a mut dyn Write, mode: UpstreamDefects) -> Log<'a> {
        Log {
            err,
            enabled: INFO + 1,
            notices: Notices::new(mode),
        }
    }

    /// Sets the level by its name; `false` when there is none of that name.
    pub fn set_level(&mut self, name: &str) -> bool {
        let Some(k) = LEVELS.iter().position(|(n, _)| *n == name) else {
            return false;
        };
        self.enabled = match name {
            "OFF" => 0,
            _ => k + 1,
        };
        true
    }

    /// Whether the original's defects are corrected.
    pub fn fix(&self) -> bool {
        self.notices.fix()
    }

    /// Records a defect of the original that this call met.
    pub fn defect(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        self.notices.add(defect, detail);
    }

    fn publish(&mut self, level: usize, text: &str, after: &str) {
        if level < self.enabled {
            let _ = write!(self.err, "\n{}: {text}\n{after}\n", LEVELS[level].1);
        }
    }

    /// A message of the level SEVERE, with the method and the file and line of the original that
    /// give it, which a release build prints too.
    pub fn severe(&mut self, text: &str, method: &str, location: &str) {
        self.publish(
            SEVERE,
            text,
            &format!("Method: {method}\nLocation: {location}\n"),
        );
    }

    /// A message of the level WARNING.
    pub fn warning(&mut self, text: &str) {
        self.publish(WARNING, text, "");
    }

    /// A message of the level INFO.
    pub fn info(&mut self, text: &str) {
        self.publish(INFO, text, "");
    }

    /// Writes text to standard error as it is.
    pub fn write_err(&mut self, text: &str) -> std::io::Result<()> {
        self.err.write_all(text.as_bytes())
    }

    /// Prints the notices, one line each.
    pub fn print_notices(&mut self) {
        self.notices.print(self.err);
    }
}

/// What reading or writing one file has to say, kept so that files read side by side speak in the
/// order of the command line.
#[derive(Debug)]
pub struct Events {
    mode: UpstreamDefects,
    list: Vec<Event>,
}

#[derive(Debug)]
enum Event {
    Severe(String, &'static str, &'static str),
    Warning(String),
    Info(String),
    Defect(&'static Defect, String),
    Plain(&'static str),
}

impl Events {
    /// Nothing said yet.
    pub fn new(mode: UpstreamDefects) -> Events {
        Events {
            mode,
            list: Vec::new(),
        }
    }

    /// Whether the original's defects are corrected.
    pub fn fix(&self) -> bool {
        self.mode.fix()
    }

    /// D13's mode.
    pub fn mode(&self) -> UpstreamDefects {
        self.mode
    }

    /// A message of the level SEVERE; see [`Log::severe`].
    pub fn severe(&mut self, text: String, method: &'static str, location: &'static str) {
        self.list.push(Event::Severe(text, method, location));
    }

    /// A message of the level WARNING.
    pub fn warning(&mut self, text: impl Into<String>) {
        self.list.push(Event::Warning(text.into()));
    }

    /// A message of the level INFO.
    pub fn info(&mut self, text: impl Into<String>) {
        self.list.push(Event::Info(text.into()));
    }

    /// A line that Qt itself writes, as it is.
    pub fn plain(&mut self, line: &'static str) {
        self.list.push(Event::Plain(line));
    }

    /// What another file or thread had to say, after what is said already.
    pub fn append(&mut self, other: Events) {
        self.list.extend(other.list);
    }

    /// A defect of the original; see [`Log::defect`].
    pub fn defect(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        self.list.push(Event::Defect(defect, detail.into()));
    }
}

impl Log<'_> {
    /// Says what a file had to say.
    pub fn replay(&mut self, events: Events) {
        for e in events.list {
            match e {
                Event::Severe(text, method, location) => self.severe(&text, method, location),
                Event::Warning(text) => self.warning(&text),
                Event::Info(text) => self.info(&text),
                Event::Defect(defect, detail) => self.defect(defect, detail),
                Event::Plain(line) => {
                    let _ = self.write_err(line);
                }
            }
        }
    }
}
