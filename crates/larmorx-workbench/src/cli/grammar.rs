// SPDX-License-Identifier: Apache-2.0
//! What a command takes, and how its arguments are read (`specs/wb-command.md` §3): parameters in a
//! fixed order, options that may stand before, between or behind them, each with parameters and options of
//! its own.

use crate::numbers::{to_f64, to_i64};

/// What a parameter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Surface,
    Metric,
    Volume,
    SurfaceOut,
    MetricOut,
    VolumeOut,
    Text,
    Number,
    Integer,
}

impl Kind {
    /// Whether an argument that begins with `-` and is no option can be its value.
    fn takes_dashes(self) -> bool {
        matches!(self, Kind::Text | Kind::Number | Kind::Integer)
    }

    /// What a shell may offer for it: the patterns with bash's extensions, or without.
    fn patterns(self, extended: bool) -> &'static [&'static str] {
        match (self, extended) {
            (Kind::Surface, _) => &["*.surf.gii"],
            (Kind::Metric, true) => &["*.@(@(func|shape|label).gii|metric)"],
            (Kind::Metric, false) => &["*.func.gii", "*.shape.gii", "*.metric", "*.label.gii"],
            (Kind::Volume, true) => &[
                "!(*.dconn|*.dtseries|*.pconn|*.ptseries|*.dscalar|*.dlabel|*.pscalar|*.pdconn|*.dpconn|*.pconnseries|*.pconnscalar|*.plabel).nii?(.gz)",
            ],
            (Kind::Volume, false) => &["*.nii.gz", "*.nii"],
            (Kind::Number | Kind::Integer, _) => &[],
            _ => &["*"],
        }
    }
}

/// A parameter: its kind, its name and what it means.
pub type Param = (Kind, &'static str, &'static str);

/// An option.
#[derive(Debug)]
pub struct Opt {
    pub switch: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    pub options: &'static [Opt],
}

/// A command.
#[derive(Debug)]
pub struct Command {
    pub switch: &'static str,
    pub title: &'static str,
    pub params: &'static [Param],
    pub options: &'static [Opt],
    pub help: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Integer(i64),
}

/// The arguments of a command, or of one of its options.
#[derive(Clone, Debug, Default)]
pub struct Given {
    values: Vec<Value>,
    /// Where each stands on the line.
    places: Vec<usize>,
    /// Those of each option, in the order they are declared in.
    options: Vec<Option<Given>>,
    /// The declared options.
    declared: Vec<&'static str>,
}

impl Given {
    fn new(options: &[Opt]) -> Given {
        Given {
            values: Vec::new(),
            places: Vec::new(),
            options: options.iter().map(|_| None).collect(),
            declared: options.iter().map(|o| o.switch).collect(),
        }
    }

    /// Where parameter `i` stands on the line: outputs are written in that order.
    pub fn place(&self, i: usize) -> usize {
        self.places.get(i).copied().unwrap_or(usize::MAX)
    }

    /// Parameter `i`, a text or a file's name.
    pub fn text(&self, i: usize) -> &str {
        match self.values.get(i) {
            Some(Value::Text(t)) => t,
            _ => "",
        }
    }

    /// Parameter `i`, a number.
    pub fn number(&self, i: usize) -> f64 {
        match self.values.get(i) {
            Some(Value::Number(v)) => *v,
            _ => f64::NAN,
        }
    }

    /// Parameter `i`, a whole number.
    pub fn integer(&self, i: usize) -> i64 {
        match self.values.get(i) {
            Some(Value::Integer(v)) => *v,
            _ => 0,
        }
    }

    /// The arguments of an option, when it is given.
    pub fn option(&self, switch: &str) -> Option<&Given> {
        let i = self.declared.iter().position(|d| *d == switch)?;
        self.options[i].as_ref()
    }

    /// The surfaces, metrics and volumes to read, in the order a command declares them: its parameters, then those of
    /// the options that are given.
    pub fn files(&self, command: &Command) -> Vec<(Kind, String)> {
        let mut out = Vec::new();
        self.level(command.params, command.options, &mut out);
        out
    }

    fn level(&self, params: &[Param], options: &[Opt], out: &mut Vec<(Kind, String)>) {
        for (i, &(kind, ..)) in params.iter().enumerate() {
            if matches!(kind, Kind::Surface | Kind::Metric | Kind::Volume) {
                out.push((kind, self.text(i).to_owned()));
            }
        }
        for (option, given) in options.iter().zip(&self.options) {
            if let Some(g) = given {
                g.level(option.params, option.options, out);
            }
        }
    }

    /// Whether an option is given.
    pub fn has(&self, switch: &str) -> bool {
        self.option(switch).is_some()
    }
}

/// An argument as an option's name and as a value.
pub struct Argument {
    /// With every dash as `-`.
    pub switch: String,
    pub value: String,
}

/// What is read of the arguments one after the other.
pub struct Arguments<'a> {
    pub all: &'a [Argument],
    at: usize,
    /// The places whose argument counted as an option's name.
    pub switches: Vec<usize>,
}

impl<'a> Arguments<'a> {
    pub fn new(all: &'a [Argument]) -> Arguments<'a> {
        Arguments {
            all,
            at: 0,
            switches: Vec::new(),
        }
    }

    /// The arguments of a command.
    pub fn command(&mut self, command: &Command) -> Result<Given, String> {
        let mut given = Given::new(command.options);
        self.parameters(command.params, command.options, &mut given)?;
        while let Some(a) = self.all.get(self.at) {
            if !self.option(command.options, &mut given)? {
                return Err(format!("Unexpected parameter: {}", a.value));
            }
        }
        Ok(given)
    }

    /// Reads an option, when the next argument is one of `options`.
    fn option(&mut self, options: &'static [Opt], given: &mut Given) -> Result<bool, String> {
        let Some(i) = self
            .all
            .get(self.at)
            .and_then(|a| options.iter().position(|o| o.switch == a.switch))
        else {
            return Ok(false);
        };
        let option = &options[i];
        self.switches.push(self.at);
        self.at += 1;
        if given.options[i].is_some() {
            return Err(format!(
                "Option \"{}\" specified more than once",
                option.switch
            ));
        }
        let mut own = Given::new(option.options);
        self.parameters(option.params, option.options, &mut own)?;
        while self.option(option.options, &mut own)? {}
        given.options[i] = Some(own);
        Ok(true)
    }

    fn parameters(
        &mut self,
        params: &[Param],
        options: &'static [Opt],
        given: &mut Given,
    ) -> Result<(), String> {
        for &(kind, name, _) in params {
            let a = loop {
                let Some(a) = self.all.get(self.at) else {
                    return Err(format!("{name} is missing (No more parameters)."));
                };
                if !a.switch.starts_with('-') || !self.option(options, given)? {
                    break a;
                }
            };
            if a.switch.starts_with('-') && !kind.takes_dashes() {
                return Err(format!(
                    "Invalid option \"{}\" while next required argument is <{name}>, option is either incorrect, or incorrectly placed",
                    a.value
                ));
            }
            given.places.push(self.at);
            self.at += 1;
            given.values.push(match kind {
                Kind::Number => Value::Number(to_f64(&a.value).ok_or_else(|| {
                    format!("{name} needs a floating point, got \"{}\".", a.value)
                })?),
                Kind::Integer => Value::Integer(
                    to_i64(&a.value)
                        .ok_or_else(|| format!("{name} needs an integer, got \"{}\".", a.value))?,
                ),
                _ => Value::Text(a.value.clone()),
            });
        }
        Ok(())
    }
}

/// What may stand after `args` of a command: patterns of files and lists of options, as a shell's
/// completion takes them.
pub fn hints(command: &Command, args: &[String], extended: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    level(
        command.params,
        command.options,
        args,
        &mut at,
        extended,
        &mut out,
    );
    out
}

/// Goes through the arguments of one level; whether it can go on behind them (all of its parameters are
/// there).
fn level(
    params: &[Param],
    options: &[Opt],
    args: &[String],
    at: &mut usize,
    extended: bool,
    out: &mut Vec<String>,
) -> bool {
    let mut used = vec![false; options.len()];
    let mut n = 0;
    let mut open = true;
    while *at < args.len() {
        let a = &args[*at];
        if let Some(i) = options.iter().position(|o| o.switch == a) {
            *at += 1;
            used[i] = true;
            let before = out.len();
            let done = level(
                options[i].params,
                options[i].options,
                args,
                at,
                extended,
                out,
            );
            if !done {
                return false;
            }
            if *at < args.len() {
                out.truncate(before);
            }
        } else if n < params.len() {
            n += 1;
            *at += 1;
        } else {
            open = false;
            break;
        }
    }
    let _ = open;
    if *at < args.len() {
        return true;
    }
    if let Some((kind, _, _)) = params.get(n) {
        out.extend(
            kind.patterns(extended)
                .iter()
                .map(|p| format!("fileglob {p}")),
        );
    }
    let left: Vec<&str> = options
        .iter()
        .zip(&used)
        .filter(|(_, u)| !**u)
        .map(|(o, _)| o.switch)
        .collect();
    if !left.is_empty() {
        out.push(format!("wordlist {}", left.join("\\ ")));
    }
    n == params.len()
}

/// The help of a command, in larmorx's words.
pub fn help(command: &Command) -> String {
    let mut out = format!("{}\n   wb_command {}\n", command.title, command.switch);
    for (_, name, what) in command.params {
        out.push_str(&format!("      <{name}> - {what}\n"));
    }
    options_help(command.options, 1, &mut out);
    out.push_str(&format!("\n{}\n", folded(command.help, "      ")));
    out
}

fn options_help(options: &[Opt], depth: usize, out: &mut String) {
    let pad = "   ".repeat(depth + 1);
    for o in options {
        out.push_str(&format!("\n{pad}[{}] - {}\n", o.switch, o.help));
        for (_, name, what) in o.params {
            out.push_str(&format!("{pad}   <{name}> - {what}\n"));
        }
        options_help(o.options, depth + 1, out);
    }
}

/// A text in lines of at most 100 characters.
pub fn folded(text: &str, pad: &str) -> String {
    let mut out = String::new();
    for paragraph in text.split("\n\n") {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let mut length = 0;
        for word in paragraph.split_whitespace() {
            if length == 0 || length + word.len() + 1 > 100 {
                if length > 0 {
                    out.push('\n');
                }
                out.push_str(pad);
                length = pad.len();
            } else {
                out.push(' ');
                length += 1;
            }
            out.push_str(word);
            length += word.len();
        }
    }
    out
}
