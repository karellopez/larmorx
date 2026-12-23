// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! A command's declared parameters and options (`OperationParameters`), and what Workbench makes of
//! them (`CommandParser`): the parsing, the help text and the completion hints.
//!
//! Options may stand anywhere among the parameters of their own level; an option's own parameters
//! follow it at once. Inputs are read in the order of the declaration, outputs written in the order
//! the command line names them.

use unicode_normalization::UnicodeNormalization;

use larmorx_core::defects::WB_01;

use crate::Error;
use crate::log::Log;
use crate::qt::number::{to_f64, to_i64};

/// What a parameter takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `true` or `false`.
    Boolean,
    /// A number.
    Double,
    /// A whole number.
    Integer,
    /// Any text.
    Text,
    /// A label file.
    Label,
    /// A metric file.
    Metric,
    /// A surface file.
    Surface,
    /// A volume file.
    Volume,
}

/// One required parameter, input or output.
#[derive(Clone, Copy, Debug)]
pub struct Param {
    kind: Kind,
    name: &'static str,
    text: &'static str,
}

/// The parameters and options of one level: a command's, or an option's.
#[derive(Clone, Debug, Default)]
pub struct Level {
    inputs: Vec<Param>,
    outputs: Vec<Param>,
    options: Vec<Opt>,
    repeatable: Vec<Opt>,
}

/// An option: its switch, its older spellings, its text and its own level.
#[derive(Clone, Debug)]
pub struct Opt {
    switch: &'static str,
    legacy: Vec<&'static str>,
    text: &'static str,
    level: Level,
}

impl Level {
    /// A level without parameters.
    pub fn new() -> Level {
        Level::default()
    }

    /// Adds a required input.
    #[must_use]
    pub fn input(mut self, kind: Kind, name: &'static str, text: &'static str) -> Level {
        self.inputs.push(Param { kind, name, text });
        self
    }

    /// Adds a required output.
    #[must_use]
    pub fn output(mut self, kind: Kind, name: &'static str, text: &'static str) -> Level {
        self.outputs.push(Param { kind, name, text });
        self
    }

    /// Adds an option.
    #[must_use]
    pub fn option(mut self, switch: &'static str, text: &'static str, level: Level) -> Level {
        self.options.push(Opt {
            switch,
            legacy: Vec::new(),
            text,
            level,
        });
        self
    }

    /// Adds an option that may be given several times.
    #[must_use]
    pub fn repeatable(mut self, switch: &'static str, text: &'static str, level: Level) -> Level {
        self.repeatable.push(Opt {
            switch,
            legacy: Vec::new(),
            text,
            level,
        });
        self
    }

    /// Adds an older spelling to the option added last.
    #[must_use]
    pub fn legacy(mut self, switch: &'static str) -> Level {
        if let Some(o) = self.options.last_mut() {
            o.legacy.push(switch);
        }
        self
    }
}

impl Opt {
    fn matches(&self, switch: &str) -> bool {
        self.switch == switch || self.legacy.contains(&switch)
    }
}

/// A parsed parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `true` or `false`.
    Boolean(bool),
    /// A number.
    Double(f64),
    /// A whole number.
    Integer(i64),
    /// A text.
    Text(String),
    /// A file's name and kind.
    File(Kind, String),
}

/// An output the command line names, with its place in the order of writing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The parameter's name.
    pub name: &'static str,
    /// The kind of file.
    pub kind: Kind,
    /// The file's name.
    pub file: String,
    /// Its place among all outputs of the command line.
    pub order: usize,
}

/// The parsed parameters and options of one level.
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    /// The inputs by name, in the declaration's order.
    pub inputs: Vec<(&'static str, Value)>,
    /// The outputs, in the declaration's order.
    pub outputs: Vec<Output>,
    /// The options given, in the declaration's order.
    pub options: Vec<(&'static str, Parsed)>,
    /// The repeatable options given: each switch in the declaration's order with its instances and
    /// their places on the command line.
    pub repeatable: Vec<(&'static str, Vec<(usize, Parsed)>)>,
}

impl Parsed {
    /// The option `switch`, when it was given.
    pub fn option(&self, switch: &str) -> Option<&Parsed> {
        self.options
            .iter()
            .find(|(s, _)| *s == switch)
            .map(|(_, p)| p)
    }

    /// The instances of the repeatable option `switch`.
    pub fn instances(&self, switch: &str) -> &[(usize, Parsed)] {
        self.repeatable
            .iter()
            .find(|(s, _)| *s == switch)
            .map_or(&[], |(_, v)| v)
    }

    fn input(&self, name: &str) -> &Value {
        self.inputs
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
            .expect("a parameter the command declares")
    }

    /// The text of an input: a string or a file's name.
    pub fn text(&self, name: &str) -> &str {
        match self.input(name) {
            Value::Text(s) | Value::File(_, s) => s,
            _ => "",
        }
    }

    /// The number of an input.
    pub fn double(&self, name: &str) -> f64 {
        match *self.input(name) {
            Value::Double(v) => v,
            _ => f64::NAN,
        }
    }

    /// The whole number of an input.
    pub fn integer(&self, name: &str) -> i64 {
        match *self.input(name) {
            Value::Integer(v) => v,
            _ => 0,
        }
    }

    /// The truth value of an input.
    pub fn boolean(&self, name: &str) -> bool {
        matches!(self.input(name), Value::Boolean(true))
    }

    /// The output called `name`.
    pub fn output(&self, name: &str) -> &Output {
        self.outputs
            .iter()
            .find(|o| o.name == name)
            .expect("an output the command declares")
    }

    /// Every output, in the order the command line names them.
    pub fn all_outputs(&self) -> Vec<&Output> {
        fn collect<'a>(p: &'a Parsed, into: &mut Vec<&'a Output>) {
            into.extend(&p.outputs);
            for (_, o) in &p.options {
                collect(o, into);
            }
            for (_, instances) in &p.repeatable {
                for (_, o) in instances {
                    collect(o, into);
                }
            }
        }
        let mut all = Vec::new();
        collect(self, &mut all);
        all.sort_by_key(|o| o.order);
        all
    }
}

/// `fixUnicodeHyphens`: Unicode's normalization form C, then every dash as `-`; the characters
/// that are neither ASCII nor dashes, by their UTF-16 code.
pub fn fix_hyphens(s: &str) -> (String, bool, Vec<u16>) {
    if s.is_ascii() {
        return (s.to_owned(), false, Vec::new());
    }
    let (mut replaced, mut others) = (false, Vec::new());
    let mut out = String::with_capacity(s.len());
    for c in s.nfc() {
        match u32::from(c) {
            0..=127 => out.push(c),
            8208..=8213 | 8722 | 11834 | 11835 | 65123 | 65293 => {
                out.push('-');
                replaced = true;
            }
            _ => {
                out.push(c);
                others.extend(c.encode_utf16(&mut [0; 2]).iter());
            }
        }
    }
    (out, replaced, others)
}

/// Says what [`fix_hyphens`] found, as Workbench does while it goes through the arguments. The
/// notes about other characters say nothing about the call; the corrected mode leaves them out.
pub fn log_other_characters(log: &mut Log<'_>, others: &[u16]) {
    if log.fix() {
        return;
    }
    for c in others {
        log.info(&format!(
            "non-ascii character code {c} not recognized as dash/hyphen/minus"
        ));
    }
}

/// The arguments, with the place reached (`ProgramParameters`).
#[derive(Debug)]
pub struct Arguments {
    list: Vec<String>,
    at: usize,
}

impl Arguments {
    /// All arguments, from the first one.
    pub fn new(list: Vec<String>) -> Arguments {
        Arguments { list, at: 0 }
    }

    /// Whether one is left.
    pub fn has_next(&self) -> bool {
        self.at < self.list.len()
    }

    /// The next one; `what` is what it should have been.
    pub fn next(&mut self, what: &str) -> Result<String, Error> {
        let Some(s) = self.list.get(self.at) else {
            return Err(Error::new(format!(
                "{what} is missing (No more parameters)."
            )));
        };
        self.at += 1;
        Ok(s.clone())
    }

    /// One step back.
    pub fn backup(&mut self) {
        self.at = self.at.saturating_sub(1);
    }

    /// The place reached.
    pub fn index(&self) -> usize {
        self.at
    }

    /// Goes to a place.
    pub fn set_index(&mut self, at: usize) {
        self.at = at;
    }

    /// Takes the last `n` arguments read out of the list.
    pub fn remove_last(&mut self, n: usize) {
        self.list.drain(self.at - n..self.at);
        self.at -= n;
    }

    /// An error when an argument is left over.
    pub fn verify_all_processed(&mut self) -> Result<(), Error> {
        if self.has_next() {
            let s = self.next("unexpected")?;
            return Err(Error::new(format!("Unexpected parameter: {s}")));
        }
        Ok(())
    }
}

/// An argument as the parser reads it: with its dashes replaced, and as it was given.
struct Argument {
    fixed: String,
    raw: String,
}

struct Parser<'p, 'l> {
    arguments: &'p mut Arguments,
    log: &'p mut Log<'l>,
    outputs: usize,
}

/// Parses the arguments of a command (`parseComponent` from the command's own level, then
/// `verifyAllParametersProcessed`).
pub fn parse(level: &Level, arguments: &mut Arguments, log: &mut Log<'_>) -> Result<Parsed, Error> {
    let mut parser = Parser {
        arguments,
        log,
        outputs: 0,
    };
    let parsed = parser.level(level)?;
    arguments.verify_all_processed()?;
    Ok(parsed)
}

impl Parser<'_, '_> {
    fn argument(&mut self, what: &str) -> Result<Argument, Error> {
        let raw = self.arguments.next(what)?;
        let (fixed, replaced, others) = fix_hyphens(&raw);
        log_other_characters(self.log, &others);
        if replaced && (!self.log.fix() || fixed.starts_with('-')) {
            self.log.warning(&format!(
                "replaced non-ascii hyphen/dash characters in argument '{raw}' with ascii '-'"
            ));
        }
        Ok(Argument { fixed, raw })
    }

    /// The text of an argument: as Workbench rewrites it, or as it was given (WB-01).
    fn text(&mut self, a: Argument) -> String {
        if a.fixed == a.raw {
            return a.raw;
        }
        self.log.defect(
            &WB_01,
            format!("the argument '{}' became '{}'", a.raw, a.fixed),
        );
        if self.log.fix() { a.raw } else { a.fixed }
    }

    fn level(&mut self, level: &Level) -> Result<Parsed, Error> {
        let mut parsed = Parsed {
            repeatable: level
                .repeatable
                .iter()
                .map(|o| (o.switch, Vec::new()))
                .collect(),
            ..Parsed::default()
        };
        let mut options: Vec<Option<Parsed>> = vec![None; level.options.len()];
        let mut i = 0;
        while i < level.inputs.len() {
            let p = &level.inputs[i];
            let a = self.argument(p.name)?;
            if a.fixed.starts_with('-') {
                if self.option(&a.fixed, level, &mut options, &mut parsed)? {
                    continue;
                }
                // probably a negative number, or a text: only a file cannot begin with a dash
                if !matches!(p.kind, Kind::Text | Kind::Integer | Kind::Double) {
                    return Err(invalid_option(&a.fixed, p.name));
                }
            }
            let value = self.value(p, a)?;
            parsed.inputs.push((p.name, value));
            i += 1;
        }
        let mut i = 0;
        while i < level.outputs.len() {
            let p = &level.outputs[i];
            let a = self.argument(p.name)?;
            if a.fixed.starts_with('-') {
                if !self.option(&a.fixed, level, &mut options, &mut parsed)? {
                    return Err(invalid_option(&a.fixed, p.name));
                }
                continue;
            }
            let file = self.text(a);
            parsed.outputs.push(Output {
                name: p.name,
                kind: p.kind,
                file,
                order: self.outputs,
            });
            self.outputs += 1;
            i += 1;
        }
        while self.arguments.has_next() {
            let a = self.argument("option")?;
            if !a.fixed.starts_with('-')
                || !self.option(&a.fixed, level, &mut options, &mut parsed)?
            {
                self.arguments.backup();
                break;
            }
        }
        parsed.options = level
            .options
            .iter()
            .zip(options)
            .filter_map(|(o, p)| Some((o.switch, p?)))
            .collect();
        Ok(parsed)
    }

    fn option(
        &mut self,
        switch: &str,
        level: &Level,
        options: &mut [Option<Parsed>],
        parsed: &mut Parsed,
    ) -> Result<bool, Error> {
        if let Some(k) = level.options.iter().position(|o| o.matches(switch)) {
            if options[k].is_some() {
                return Err(Error::new(format!(
                    "Option \"{switch}\" specified more than once"
                )));
            }
            options[k] = Some(self.level(&level.options[k].level)?);
            return Ok(true);
        }
        if let Some(k) = level.repeatable.iter().position(|o| o.matches(switch)) {
            let at = self.arguments.index() - 1;
            let instance = self.level(&level.repeatable[k].level)?;
            parsed.repeatable[k].1.push((at, instance));
            return Ok(true);
        }
        Ok(false)
    }

    fn value(&mut self, p: &Param, a: Argument) -> Result<Value, Error> {
        Ok(match p.kind {
            Kind::Boolean => match a.raw.to_lowercase().as_str() {
                "true" | "t" => Value::Boolean(true),
                "false" | "f" => Value::Boolean(false),
                other => {
                    return Err(Error::new(format!(
                        "{} is not a boolean value (true/false) but is \"{other}\".",
                        p.name
                    )));
                }
            },
            Kind::Double => Value::Double(to_f64(&a.raw).ok_or_else(|| {
                Error::new(format!(
                    "{} needs a floating point, got \"{}\".",
                    p.name, a.raw
                ))
            })?),
            Kind::Integer => Value::Integer(to_i64(&a.raw).ok_or_else(|| {
                Error::new(format!("{} needs an integer, got \"{}\".", p.name, a.raw))
            })?),
            Kind::Text => Value::Text(self.text(a)),
            kind => Value::File(kind, self.text(a)),
        })
    }
}

fn invalid_option(switch: &str, name: &str) -> Error {
    Error::new(format!(
        "Invalid option \"{switch}\" while next required argument is <{name}>, option is either \
         incorrect, or incorrectly placed"
    ))
}

// ---- the help text -----------------------------------------------------------------------------

const INDENT: usize = 3;
const MAX_WIDTH: usize = 79;
const MAX_INDENT: usize = 31;

fn indent(n: usize) -> String {
    " ".repeat(n.min(MAX_INDENT))
}

/// `formatString`: wraps a text at 79 columns; `hang` indents the lines after a break further.
fn format_text(text: &str, level: usize, hang: bool) -> String {
    let s: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut pad = indent(level);
    let mut broken = false;
    let mut at = 0;
    while at < s.len() {
        if hang {
            pad = indent(if broken { level + INDENT } else { level });
        }
        let room = MAX_WIDTH - pad.len();
        let mut end = at;
        while end - at < room && end < s.len() && s[end] != '\n' {
            end += 1;
        }
        let piece = |a: usize, b: usize| s[a..b].iter().collect::<String>();
        if end >= s.len() {
            out.push_str(&format!("{pad}{}\n", piece(at, end)));
        } else if s[end] == '\n' {
            while end < s.len() && s[end] == '\n' {
                end += 1;
            }
            broken = false;
            out.push_str(&format!("{pad}{}", piece(at, end)));
        } else {
            let limit = end;
            while end > at && s[end] != ' ' {
                end -= 1;
            }
            broken = true;
            if end > at {
                while end > at && s[end] == ' ' {
                    end -= 1;
                }
                if end > at {
                    end += 1;
                }
                out.push_str(&format!("{pad}{}\n", piece(at, end)));
            } else {
                // no blank to break at: a hyphen
                end = limit - 1;
                out.push_str(&format!("{pad}{}-\n", piece(at, end)));
            }
        }
        at = end;
        if broken {
            while at < s.len() && s[at] == ' ' {
                at += 1;
            }
        }
    }
    out
}

fn describe(level: &Level, at: usize, out: &mut String) {
    for p in &level.inputs {
        out.push_str(&format_text(
            &format!("<{}> - {}", p.name, p.text),
            at,
            true,
        ));
    }
    for p in &level.outputs {
        let line = format!("<{}> - output - {}", p.name, p.text);
        out.push_str(&format_text(&line, at, true));
    }
    for (options, repeatable) in [(&level.options, ""), (&level.repeatable, "repeatable - ")] {
        for o in options {
            out.push('\n');
            let line = format!("[{}] - {repeatable}{}", o.switch, o.text);
            out.push_str(&format_text(&line, at, true));
            describe(&o.level, at + INDENT, out);
        }
    }
}

/// A command's help text (`getHelpInformation`).
pub fn help(switch: &str, short: &str, level: &Level, prose: &str) -> String {
    let mut out = format_text(short, 0, true);
    out.push_str(&format!("{}wb_command {switch}\n", indent(INDENT)));
    describe(level, 2 * INDENT, &mut out);
    out.push('\n');
    out.push_str(&format_text(prose, 2 * INDENT, false));
    out
}

// ---- completion --------------------------------------------------------------------------------

#[derive(Default)]
struct Completion {
    hints: String,
    complete: bool,
    found: bool,
}

/// The completion hints of a command's arguments (`doCompletion`), empty when they are past it.
pub fn completion(level: &Level, arguments: &mut Arguments, extended_globs: bool) -> String {
    let c = complete_level(level, arguments, extended_globs);
    if arguments.has_next() {
        return String::new();
    }
    c.hints
}

fn add_hint(hints: &mut String, hint: &str) {
    if hint.is_empty() {
        return;
    }
    if !hints.is_empty() {
        hints.push(' ');
    }
    hints.push_str(hint);
}

fn option_hints(level: &Level, present: &[bool]) -> String {
    let switches: Vec<&str> = level
        .options
        .iter()
        .zip(present)
        .filter(|(_, p)| !**p)
        .map(|(o, _)| o.switch)
        .chain(level.repeatable.iter().map(|o| o.switch))
        .collect();
    if switches.is_empty() {
        String::new()
    } else {
        format!("wordlist {}", switches.join("\\ "))
    }
}

fn kind_hint(kind: Kind, extended: bool) -> &'static str {
    match (kind, extended) {
        (Kind::Boolean, _) => "wordlist true\\ TRUE\\ false\\ FALSE",
        (Kind::Double | Kind::Integer, _) => "",
        (Kind::Text, _) => "fileglob *",
        (Kind::Label, _) => "fileglob *.label.gii",
        (Kind::Metric, true) => "fileglob *.@(@(func|shape|label).gii|metric)",
        (Kind::Metric, false) => {
            "fileglob *.func.gii fileglob *.shape.gii fileglob *.metric fileglob *.label.gii"
        }
        (Kind::Surface, _) => "fileglob *.surf.gii",
        (Kind::Volume, true) => {
            "fileglob !(*.dconn|*.dtseries|*.pconn|*.ptseries|*.dscalar|*.dlabel|*.pscalar|\
             *.pdconn|*.dpconn|*.pconnseries|*.pconnscalar|*.plabel).nii?(.gz)"
        }
        (Kind::Volume, false) => "fileglob *.nii.gz fileglob *.nii",
    }
}

fn complete_level(level: &Level, arguments: &mut Arguments, extended: bool) -> Completion {
    let mut present = vec![false; level.options.len()];
    let mut out = Completion::default();
    let params = level.inputs.iter().map(|p| (p, false));
    let params: Vec<(&Param, bool)> = params
        .chain(level.outputs.iter().map(|p| (p, true)))
        .collect();
    let mut i = 0;
    while i < params.len() {
        let (p, is_output) = params[i];
        if let Ok(raw) = arguments.next(p.name) {
            let a = fix_hyphens(&raw).0;
            let option = a
                .starts_with('-')
                .then(|| complete_option(&a, level, &mut present, arguments, extended))
                .flatten();
            let Some(option) = option else {
                i += 1;
                continue;
            };
            if !option.complete {
                return option;
            }
            if arguments.has_next() {
                continue;
            }
            out.hints = option.hints;
        }
        let hint = if is_output {
            "fileglob *"
        } else {
            kind_hint(p.kind, extended)
        };
        add_hint(&mut out.hints, hint);
        add_hint(&mut out.hints, &option_hints(level, &present));
        return out;
    }
    // the options after the last parameter: the last one found decides
    let mut last = Completion::default();
    while let Ok(raw) = arguments.next("option") {
        let a = fix_hyphens(&raw).0;
        if !a.starts_with('-') {
            arguments.backup();
            last = Completion::default();
            break;
        }
        match complete_option(&a, level, &mut present, arguments, extended) {
            Some(option) => last = option,
            None => {
                arguments.backup();
                break;
            }
        }
    }
    if last.found {
        if !last.complete {
            return last;
        }
        if !arguments.has_next() {
            let local = option_hints(level, &present);
            if !last.hints.is_empty() {
                last.hints.push(' ');
            }
            last.hints.push_str(&local);
            return last;
        }
    }
    out.complete = true;
    if !arguments.has_next() {
        out.hints = option_hints(level, &present);
    }
    out
}

fn complete_option(
    switch: &str,
    level: &Level,
    present: &mut [bool],
    arguments: &mut Arguments,
    extended: bool,
) -> Option<Completion> {
    let inner = if let Some(k) = level.options.iter().position(|o| o.matches(switch)) {
        present[k] = true;
        &level.options[k].level
    } else {
        &level.repeatable.iter().find(|o| o.matches(switch))?.level
    };
    let mut c = complete_level(inner, arguments, extended);
    c.found = true;
    Some(c)
}
