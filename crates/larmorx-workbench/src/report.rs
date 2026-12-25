// SPDX-License-Identifier: Apache-2.0
//! What a command says beside its result: messages by level, the defects of Workbench it met, and why it
//! failed.

use std::fmt;

use larmorx_core::defects::{Defect, Notices, UpstreamDefects};

/// How serious a message is, the most serious first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Severe,
    Warning,
    Info,
    Config,
    Fine,
    Finer,
    Finest,
}

impl Level {
    /// The word a message begins with.
    pub fn word(self) -> &'static str {
        match self {
            Level::Severe => "SEVERE",
            Level::Warning => "WARNING",
            Level::Info => "Info",
            Level::Config => "Config",
            Level::Fine => "Fine",
            Level::Finer => "Finer",
            Level::Finest => "Finest",
        }
    }
}

/// A command's messages and notices so far.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub messages: Vec<(Level, String)>,
    pub notices: Notices,
}

impl Report {
    pub fn new(mode: UpstreamDefects) -> Report {
        Report {
            messages: Vec::new(),
            notices: Notices::new(mode),
        }
    }

    pub fn severe(&mut self, text: impl Into<String>) {
        self.messages.push((Level::Severe, text.into()));
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.messages.push((Level::Warning, text.into()));
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.messages.push((Level::Info, text.into()));
    }

    /// Whether Workbench's defects are corrected.
    pub fn fix(&self) -> bool {
        self.notices.fix()
    }

    /// Names a defect that changed the result, or would have.
    pub fn defect(&mut self, defect: &'static Defect, detail: impl Into<String>) {
        self.notices.add(defect, detail);
    }
}

/// Why a command failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure(pub String);

impl Failure {
    pub fn new(text: impl Into<String>) -> Failure {
        Failure(text.into())
    }

    /// An error about the file `name`, in Workbench's form.
    pub fn of_file(name: &str, text: &str) -> Failure {
        let (folder, file) = match name.rfind('/') {
            Some(0) => ("/", &name[1..]),
            Some(i) => (&name[..i], &name[i + 1..]),
            None => ("", name),
        };
        let folder = if folder.is_empty() {
            String::new()
        } else {
            format!("PATH TO FILE: {folder}\n")
        };
        Failure(format!("NAME OF FILE: {file}\n{folder}   {text}"))
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Failure {}
