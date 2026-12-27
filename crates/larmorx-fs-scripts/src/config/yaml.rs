// SPDX-License-Identifier: Apache-2.0
//! A file of parameters read as YAML 1.1 (yaml.org/spec/1.1): block and flow collections, plain, quoted and block text, comments, anchors, the tags of
//! text, numbers and dates (not `!!set`, `!!omap`, `!!pairs` and `!!binary`, which no file of parameters has: a fault), one document.
//! What is wrong with a file is said in the words of PyYAML's errors, as the official scripts print them (black-box runs).

use super::value::{Value, plain};
use crate::python::repr;

/// A place in the text: the character's number, its line and its column, all from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    at: usize,
    line: usize,
    column: usize,
}

/// What stands where something else had to.
type Fault = String;

/// Reads the one document of `text`; `name` is the file's, for the messages. `None`: an empty one.
pub(super) fn read(text: &str, name: &str) -> Result<Value, Fault> {
    let printable = |c: char| matches!(c, '\t' | '\n' | '\r' | ' '..='~' | '\u{85}' | '\u{a0}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..);
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some((k, c)) = text.chars().enumerate().find(|(_, c)| !printable(*c)) {
        return Err(format!(
            "yaml.reader.ReaderError: unacceptable character #x{:04x}: special characters are not allowed\n  in \"{name}\", position {k}",
            c as u32
        ));
    }
    let mut r = Reader {
        text: text.chars().collect(),
        here: Place {
            at: 0,
            line: 0,
            column: 0,
        },
        name,
        anchors: Vec::new(),
    };
    r.document()
}

struct Reader<'a> {
    text: Vec<char>,
    here: Place,
    name: &'a str,
    anchors: Vec<(String, Value)>,
}

/// What a scalar's scan found.
struct Scalar {
    text: String,
    quoted: bool,
}

impl Reader<'_> {
    fn peek(&self, more: usize) -> Option<char> {
        self.text.get(self.here.at + more).copied()
    }

    /// Whether a blank, a line's end or the text's end stands there.
    fn space(&self, more: usize) -> bool {
        self.peek(more)
            .is_none_or(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
    }

    fn step(&mut self, n: usize) {
        for _ in 0..n {
            let Some(c) = self.peek(0) else { return };
            self.here.at += 1;
            if c == '\n' || (c == '\r' && self.peek(0) != Some('\n')) {
                self.here.line += 1;
                self.here.column = 0;
            } else {
                self.here.column += 1;
            }
        }
    }

    fn place(&self, p: Place) -> String {
        format!(
            "  in \"{}\", line {}, column {}",
            self.name,
            p.line + 1,
            p.column + 1
        )
    }

    /// PyYAML's error: what was being read and where, what is wrong and where.
    fn fault(&self, kind: &str, context: Option<(&str, Place)>, problem: &str, at: Place) -> Fault {
        let mut text = format!("yaml.{kind}: ");
        if let Some((what, from)) = context {
            text += &format!("{what}\n");
            // (one place is named once)
            if from != at {
                text += &format!("{}\n", self.place(from));
            }
        }
        text + &format!("{problem}\n{}", self.place(at))
    }

    /// Goes to the next token: blanks, comments and line ends are passed.
    fn next_token(&mut self) {
        loop {
            while self.peek(0) == Some(' ') {
                self.step(1);
            }
            if self.peek(0) == Some('#') {
                while self.peek(0).is_some_and(|c| !matches!(c, '\n' | '\r')) {
                    self.step(1);
                }
            }
            match self.peek(0) {
                Some('\n' | '\r') => self.step(1),
                _ => return,
            }
        }
    }

    /// Whether one of the marks between documents stands here.
    fn mark(&self, mark: &str) -> bool {
        self.here.column == 0
            && mark
                .chars()
                .enumerate()
                .all(|(k, c)| self.peek(k) == Some(c))
            && self.space(3)
    }

    fn ended(&self) -> bool {
        self.peek(0).is_none() || self.mark("---") || self.mark("...")
    }

    fn document(&mut self) -> Result<Value, Fault> {
        self.next_token();
        // (a directive, `%YAML 1.1`)
        while self.here.column == 0 && self.peek(0) == Some('%') {
            while self.peek(0).is_some_and(|c| c != '\n') {
                self.step(1);
            }
            self.next_token();
        }
        let mark = self.here;
        if self.mark("---") {
            self.step(3);
        }
        self.next_token();
        let first = self.here;
        let value = self.block(-1, mark.line == first.line && mark != first)?;
        self.next_token();
        while self.mark("...") {
            self.step(3);
            self.next_token();
        }
        if self.mark("---") {
            return Err(format!(
                "yaml.composer.ComposerError: expected a single document in the stream\n{}\nbut found another document\n{}",
                self.place(first),
                self.place(self.here)
            ));
        }
        if self.peek(0).is_some() {
            let problem = format!(
                "expected '<document start>', but found '{}'",
                self.token(-1)?
            );
            return Err(self.fault("parser.ParserError", None, &problem, self.here));
        }
        Ok(value)
    }

    /// What PyYAML calls the token that begins here, in a block whose lines begin at `column`.
    fn token(&mut self, column: isize) -> Result<&'static str, Fault> {
        let c = self.peek(0);
        let next = self.here.column as isize == column;
        Ok(match c {
            None => "<stream end>",
            Some('-') if self.space(1) && next => "-",
            Some('-') if self.space(1) => "<block sequence start>",
            Some('?') if self.space(1) => "<block mapping start>",
            Some(':') if self.space(1) => ":",
            Some(',') => ",",
            Some(']') => "]",
            Some('}') => "}",
            _ => {
                let from = self.here;
                if c == Some('!') {
                    // (a key may have a tag)
                    self.tag()?;
                    while self.peek(0) == Some(' ') {
                        self.step(1);
                    }
                }
                let key = self.key()?.is_some();
                self.here = from;
                match c {
                    _ if key && next => "?",
                    _ if key => "<block mapping start>",
                    Some('[') => "[",
                    Some('{') => "{",
                    Some('&') => "<anchor>",
                    Some('*') => "<alias>",
                    Some('!') => "<tag>",
                    _ => "<scalar>",
                }
            }
        })
    }

    /// A node of a block whose parent stands at the column `parent`. `inline`: it begins on its parent's line, where no map and no list of
    /// lines may begin.
    fn block(&mut self, parent: isize, inline: bool) -> Result<Value, Fault> {
        let (start, column) = (self.here, self.here.column as isize);
        if self.ended() || (!inline && column <= parent) {
            return Ok(Value::None);
        }
        match self.peek(0) {
            Some('-') if self.space(1) => {
                if inline {
                    let problem = "sequence entries are not allowed here";
                    return Err(self.fault("scanner.ScannerError", None, problem, self.here));
                }
                return self.sequence(column, false);
            }
            Some('&') => {
                if self.key()?.is_some() {
                    self.here = start;
                    return self.map(column);
                }
                self.here = start;
                let name = self.name("an anchor")?;
                let line = self.here.line;
                self.next_token();
                let same = inline && line == self.here.line;
                let value = self.block(parent, same)?;
                self.anchored(name, &value);
                return Ok(value);
            }
            Some('!') => {
                let from = self.here;
                if self.key()?.is_some() {
                    self.here = start;
                    return self.map(column);
                }
                self.here = start;
                let tag = self.tag()?;
                let line = self.here.line;
                self.next_token();
                let same = inline && line == self.here.line;
                return self.tagged(&tag, from, parent, same);
            }
            Some('|' | '>') => return self.lines(parent),
            Some('?') if self.space(1) && inline => {
                let problem = "mapping keys are not allowed here";
                return Err(self.fault("scanner.ScannerError", None, problem, self.here));
            }
            Some('?' | ':') if self.space(1) && !inline => return self.map(column),
            _ => {}
        }
        let from = self.here;
        if self.key()?.is_none() {
            self.here = from;
            let value = self.leaf(parent, 0)?;
            let end = self.here;
            while self.peek(0) == Some(' ') {
                self.step(1);
            }
            if self.peek(0) == Some(':') && self.space(1) {
                // (a text over several lines is no key)
                let problem = "mapping values are not allowed here";
                return Err(self.fault("scanner.ScannerError", None, problem, self.here));
            }
            self.here = end;
            return Ok(value);
        }
        if inline {
            let problem = "mapping values are not allowed here";
            return Err(self.fault("scanner.ScannerError", None, problem, self.here));
        }
        self.here = from;
        self.map(column)
    }

    /// The name of an anchor or an alias after its mark.
    fn name(&mut self, what: &str) -> Result<String, Fault> {
        let from = self.here;
        let name = self.word(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        let ends = |c: char| " \t\r\n\u{85}?:,]}%@`".contains(c);
        if name.is_empty() || !self.peek(0).is_none_or(ends) {
            let found = self.peek(0).map_or("\\x00".to_owned(), String::from);
            let context = format!("while scanning {what}");
            let problem = format!("expected alphabetic or numeric character, but found '{found}'");
            let context = Some((&context[..], from));
            return Err(self.fault("scanner.ScannerError", context, &problem, self.here));
        }
        Ok(name)
    }

    /// A tag without its first mark: `!str` for YAML's own.
    fn tag(&mut self) -> Result<String, Fault> {
        let from = self.here;
        let name = if self.peek(1) == Some('<') {
            let whole = self.word(|c| !" \t\n\r>".contains(c));
            self.step(1);
            let own = whole.strip_prefix("<tag:yaml.org,2002:");
            own.map_or_else(|| whole[1..].to_owned(), |own| format!("!{own}"))
        } else {
            // (the characters of an address)
            self.word(|c| c.is_ascii_alphanumeric() || "-;/?:@&=+$,_.!~*'()[]%".contains(c))
        };
        if name == "!" || !self.space(0) {
            let found = self.peek(0).map_or("\\x00".to_owned(), String::from);
            let (what, needed) = if name.is_empty() || name == "!" {
                ("while parsing a tag", "URI")
            } else {
                ("while scanning a tag", "' '")
            };
            let problem = format!("expected {needed}, but found '{found}'");
            return Err(self.fault(
                "scanner.ScannerError",
                Some((what, from)),
                &problem,
                self.here,
            ));
        }
        Ok(name)
    }

    /// The characters after a mark that belong to its name.
    fn word(&mut self, own: impl Fn(char) -> bool) -> String {
        self.step(1);
        let mut name = String::new();
        while let Some(c) = self.peek(0).filter(|c| own(*c)) {
            name.push(c);
            self.step(1);
        }
        name
    }

    fn anchored(&mut self, name: String, value: &Value) {
        self.anchors.retain(|(n, _)| *n != name);
        self.anchors.push((name, value.clone()));
    }

    /// A node with a tag: those of the values that YAML names itself.
    fn tagged(
        &mut self,
        tag: &str,
        from: Place,
        parent: isize,
        inline: bool,
    ) -> Result<Value, Fault> {
        let at = self.here;
        let value = self.block(parent, inline)?;
        self.typed(tag, from, at, value)
    }

    /// The value of the text that begins at `at` as its tag, which stands at `from`, has it.
    fn typed(&self, tag: &str, from: Place, at: Place, value: Value) -> Result<Value, Fault> {
        let quoted = matches!(self.text.get(at.at), Some('"' | '\''));
        let written: String = self.text[at.at..self.here.at].iter().collect();
        let own = if quoted {
            value.text()
        } else {
            written.trim_end().to_owned()
        };
        Ok(match (tag, &value) {
            ("!str", Value::List(_) | Value::Map(_)) | ("!seq", _) | ("!map", _) => value,
            ("!str", _) => Value::Text(own),
            ("", _) => value,
            ("!null", _) => Value::None,
            ("!int" | "!float" | "!bool", _) => match (tag, plain(&own)?) {
                ("!int", n @ Value::Whole(_)) | ("!bool", n @ Value::Bool(_)) => n,
                ("!float", Value::Whole(n)) => Value::Number(n.parse().unwrap_or(f64::NAN)),
                ("!float", x @ Value::Number(_)) => x,
                ("!bool", _) => return Err(format!("KeyError: {}", repr(&own))),
                (kind, _) => {
                    let what = if kind == "!int" {
                        "invalid literal for int() with base 10"
                    } else {
                        "could not convert string to float"
                    };
                    return Err(format!("ValueError: {what}: {}", repr(&own)));
                }
            },
            ("!timestamp", _) => plain(&own)?,
            _ => {
                let full = match tag.strip_prefix('!') {
                    Some(own) => format!("tag:yaml.org,2002:{own}"),
                    None => format!("!{tag}"),
                };
                let problem = format!("could not determine a constructor for the tag '{full}'");
                return Err(self.fault("constructor.ConstructorError", None, &problem, from));
            }
        })
    }

    /// A key that a map's line begins with, up to its `:`; `None` where none is.
    fn key(&mut self) -> Result<Option<Value>, Fault> {
        let line = self.here.line;
        let value = match self.peek(0) {
            Some('?' | '-' | ':') if self.space(1) => return Ok(None),
            Some('|' | '>') | None => return Ok(None),
            Some('!') => {
                let from = self.here;
                let tag = self.tag()?;
                while self.peek(0) == Some(' ') {
                    self.step(1);
                }
                let at = self.here;
                return match self.key()? {
                    Some(key) => self.typed(&tag, from, at, key).map(Some),
                    None => Ok(None),
                };
            }
            Some('&') => {
                let name = self.name("an anchor")?;
                while self.peek(0) == Some(' ') {
                    self.step(1);
                }
                if self.space(0) || self.peek(0) == Some('#') {
                    return Ok(None);
                }
                if self.peek(0) == Some(':') && self.space(1) {
                    // (a name for nothing: the key is empty)
                    self.anchored(name, &Value::None);
                    return Ok(Some(Value::None));
                }
                let value = self.key()?;
                if let Some(value) = &value {
                    self.anchored(name, value);
                }
                return Ok(value);
            }
            _ => self.leaf(isize::MAX - 1, 0)?,
        };
        while self.peek(0) == Some(' ') {
            self.step(1);
        }
        let found = self.here.line == line && self.peek(0) == Some(':') && self.space(1);
        Ok(found.then_some(value))
    }

    /// A list whose items begin with `-` at `column`.
    /// `under`: it stands under its key's first letter, where the next key ends it.
    fn sequence(&mut self, column: isize, under: bool) -> Result<Value, Fault> {
        let first = self.here;
        let mut items = Vec::new();
        while !self.ended()
            && self.here.column as isize == column
            && self.peek(0) == Some('-')
            && self.space(1)
        {
            self.step(1);
            self.next_token();
            items.push(self.block(column, false)?);
            self.next_token();
        }
        if !self.ended() && !under && self.here.column as isize >= column {
            let problem = format!("expected <block end>, but found '{}'", self.token(column)?);
            let context = Some(("while parsing a block collection", first));
            return Err(self.fault("parser.ParserError", context, &problem, self.here));
        }
        Ok(Value::List(items))
    }

    /// A map whose keys begin at `column`.
    fn map(&mut self, column: isize) -> Result<Value, Fault> {
        let first = self.here;
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        while !self.ended() && self.here.column as isize == column {
            let from = self.here;
            let explicit = self.peek(0) == Some('?') && self.space(1);
            let key = if explicit {
                self.step(1);
                self.next_token();
                let key = self.block(column, false)?;
                self.next_token();
                key
            } else if (self.peek(0) == Some('-') && self.space(1))
                || matches!(self.peek(0), Some(',' | ']' | '}'))
                || (self.peek(0) == Some(':') && self.space(1))
            {
                break;
            } else {
                match self.key()? {
                    Some(key) => key,
                    None => return Err(self.lost(from, column)),
                }
            };
            let mut value = Value::None;
            if self.peek(0) == Some(':') && self.space(1) {
                self.step(1);
                let line = self.here.line;
                self.next_token();
                let same = line == self.here.line;
                // (a list may begin under its key's first letter)
                let under = self.here.column as isize == column
                    && self.peek(0) == Some('-')
                    && self.space(1);
                value = if under && !same && !self.ended() {
                    self.sequence(column, true)?
                } else {
                    self.block(column, same && !explicit)?
                };
            }
            if matches!(key, Value::List(_) | Value::Map(_)) {
                let context = Some(("while constructing a mapping", first));
                let problem = "found unhashable key";
                return Err(self.fault("constructor.ConstructorError", context, problem, from));
            }
            match pairs.iter_mut().find(|(k, _)| k.same_key(&key)) {
                Some(pair) => pair.1 = value,
                None => pairs.push((key, value)),
            }
            self.next_token();
        }
        if !self.ended() && self.here.column as isize >= column {
            let problem = format!("expected <block end>, but found '{}'", self.token(column)?);
            let context = Some(("while parsing a block mapping", first));
            return Err(self.fault("parser.ParserError", context, &problem, self.here));
        }
        Ok(Value::Map(pairs))
    }

    /// The error at a line of a map at `column` without a `:`: where the text that begins it ends, over its lines.
    fn lost(&mut self, from: Place, column: isize) -> Fault {
        self.here = from;
        if let Err(fault) = self.leaf(column, 0) {
            return fault;
        }
        // (a text without quotes ends after the line ends that follow it, any other thing where the next one begins)
        let quoted = self
            .text
            .get(from.at)
            .is_some_and(|c| "\"'[{*&!".contains(*c));
        if quoted || !self.gap(false).1 {
            self.next_token();
            if self.peek(0).is_some_and(|c| "\t%@`".contains(c)) {
                // (what cannot begin anything is found first)
                return self.leaf(column, 0).err().unwrap_or_default();
            }
        }
        let context = Some(("while scanning a simple key", from));
        let problem = "could not find expected ':'";
        self.fault("scanner.ScannerError", context, problem, self.here)
    }

    /// A scalar, an alias or a flow collection. `depth`: how many flow collections it stands in.
    fn leaf(&mut self, parent: isize, depth: usize) -> Result<Value, Fault> {
        let from = self.here;
        match self.peek(0) {
            Some('[') => self.flow_list(depth + 1),
            Some('{') => self.flow_map(depth + 1),
            Some('*') => {
                let name = self.name("an alias")?;
                let found = self.anchors.iter().find(|(n, _)| *n == name);
                found.map(|(_, v)| v.clone()).ok_or_else(|| {
                    let problem = format!("found undefined alias '{name}'");
                    self.fault("composer.ComposerError", None, &problem, from)
                })
            }
            Some('%') if self.here.column == 0 => {
                self.step(1);
                let found = self.peek(0).map_or("\\x00".to_owned(), String::from);
                let context = Some(("while scanning a directive", from));
                let problem =
                    format!("expected alphabetic or numeric character, but found '{found}'");
                Err(self.fault("scanner.ScannerError", context, &problem, self.here))
            }
            _ => {
                let scalar = self.scalar(parent, depth)?;
                if scalar.quoted {
                    return Ok(Value::Text(scalar.text));
                }
                match &scalar.text[..] {
                    "=" | "<<" => {
                        let name = if scalar.text == "=" { "value" } else { "merge" };
                        let problem = format!(
                            "could not determine a constructor for the tag 'tag:yaml.org,2002:{name}'"
                        );
                        Err(self.fault("constructor.ConstructorError", None, &problem, from))
                    }
                    text => plain(text),
                }
            }
        }
    }

    fn scalar(&mut self, parent: isize, depth: usize) -> Result<Scalar, Fault> {
        let c = self.peek(0);
        if let Some(mark @ ('"' | '\'')) = c {
            let text = self.quoted(mark)?;
            return Ok(Scalar { text, quoted: true });
        }
        // (a word may begin with one of these three when more follows)
        let begins = match c {
            Some('-') => !self.space(1),
            Some('?' | ':') => depth == 0 && !self.space(1),
            Some(c) => !"\t,[]{}#&*!|>%@`".contains(c),
            None => false,
        };
        if !begins {
            let shown = match c {
                Some('\t') => "'\\t'".to_owned(),
                Some(c) => format!("'{c}'"),
                None => "'\\0'".to_owned(),
            };
            let (kind, what, problem) = match c {
                Some(c @ (',' | ']' | '}' | ':')) if c != ':' || depth > 0 => (
                    "parser.ParserError",
                    ["while parsing a block node", "while parsing a flow node"]
                        [usize::from(depth > 0)],
                    format!("expected the node content, but found '{c}'"),
                ),
                None => (
                    "parser.ParserError",
                    "while parsing a flow node",
                    "expected the node content, but found '<stream end>'".to_owned(),
                ),
                _ => (
                    "scanner.ScannerError",
                    "while scanning for the next token",
                    format!("found character {shown} that cannot start any token"),
                ),
            };
            return Err(self.fault(kind, Some((what, self.here)), &problem, self.here));
        }
        let text = self.words(parent, depth);
        Ok(Scalar {
            text,
            quoted: false,
        })
    }

    /// The blanks up to the next text, line ends too: what stands for them in a text (one line's end is a blank, the empty lines after it are
    /// line ends), and whether the line has changed.
    fn gap(&mut self, tabs: bool) -> (String, bool) {
        let (from, line) = (self.here.at, self.here.line);
        let blank = |c: Option<char>| c == Some(' ') || (tabs && c == Some('\t'));
        while blank(self.peek(0)) {
            self.step(1);
        }
        if !matches!(self.peek(0), Some('\n' | '\r')) {
            return (self.text[from..self.here.at].iter().collect(), false);
        }
        while blank(self.peek(0)) || matches!(self.peek(0), Some('\n' | '\r')) {
            self.step(1);
        }
        let ends = self.here.line - line;
        let folded = if ends == 1 {
            " ".to_owned()
        } else {
            "\n".repeat(ends - 1)
        };
        (folded, true)
    }

    /// Text without quotes, over several lines when they stand further in than `parent`.
    fn words(&mut self, parent: isize, depth: usize) -> String {
        let mut text = String::new();
        let mut between = String::new();
        loop {
            let from = self.here.at;
            while let Some(c) = self.peek(0) {
                let after = |set: &str| self.peek(1).is_some_and(|c| set.contains(c));
                let colon = c == ':' && (self.space(1) || (depth > 0 && after(",[]{}")));
                if " \t\n\r".contains(c) || colon || (depth > 0 && ",?[]{}".contains(c)) {
                    break;
                }
                self.step(1);
            }
            if from == self.here.at {
                return text;
            }
            text += &between;
            text.extend(&self.text[from..self.here.at]);
            let last = self.here;
            let (gap, moved) = self.gap(false);
            let outside = depth == 0 && self.here.column as isize <= parent;
            if gap.is_empty() || self.peek(0) == Some('#') || (moved && (outside || self.ended())) {
                self.here = last;
                return text;
            }
            between = gap;
        }
    }

    /// Text between quotes, which may go on over lines.
    fn quoted(&mut self, mark: char) -> Result<String, Fault> {
        let first = self.here;
        let mut text = String::new();
        self.step(1);
        loop {
            match self.peek(0) {
                None => {
                    let problem = "found unexpected end of stream";
                    return Err(self.unquoted(first, problem));
                }
                Some(' ' | '\t' | '\n' | '\r') => {
                    let (gap, moved) = self.gap(true);
                    if moved && self.ended() && self.peek(0).is_some() {
                        let problem = "found unexpected document separator";
                        return Err(self.unquoted(first, problem));
                    }
                    text += &gap;
                }
                Some(c) if c == mark => {
                    if mark == '\'' && self.peek(1) == Some('\'') {
                        text.push('\'');
                        self.step(2);
                        continue;
                    }
                    self.step(1);
                    return Ok(text);
                }
                Some('\\') if mark == '"' => {
                    self.step(1);
                    self.escape(first, &mut text)?;
                }
                Some(c) => {
                    text.push(c);
                    self.step(1);
                }
            }
        }
    }

    fn unquoted(&self, first: Place, problem: &str) -> Fault {
        let context = Some(("while scanning a quoted scalar", first));
        self.fault("scanner.ScannerError", context, problem, self.here)
    }

    /// What a backslash and the characters after it stand for.
    fn escape(&mut self, first: Place, text: &mut String) -> Result<(), Fault> {
        let c = self.peek(0);
        let known = match c {
            Some('0') => '\0',
            Some('a') => '\u{7}',
            Some('b') => '\u{8}',
            Some('t' | '\t') => '\t',
            Some('n') => '\n',
            Some('v') => '\u{b}',
            Some('f') => '\u{c}',
            Some('r') => '\r',
            Some('e') => '\u{1b}',
            Some(c @ (' ' | '"' | '\\' | '/')) => c,
            Some('N') => '\u{85}',
            Some('_') => '\u{a0}',
            Some('L') => '\u{2028}',
            Some('P') => '\u{2029}',
            Some('\n' | '\r') => {
                // (the line goes on)
                let (gap, _) = self.gap(true);
                if gap != " " {
                    *text += &gap;
                }
                return Ok(());
            }
            Some(x @ ('x' | 'u' | 'U')) => {
                self.step(1);
                let long = match x {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let mut value = 0;
                for _ in 0..long {
                    let c = self.peek(0);
                    let Some(digit) = c.and_then(|c| c.to_digit(16)) else {
                        let found = c.map_or("\\x00".to_owned(), String::from);
                        let problem = format!(
                            "expected escape sequence of {long} hexadecimal numbers, but found '{found}'"
                        );
                        return Err(self.escaped(first, &problem));
                    };
                    value = value * 16 + digit;
                    self.step(1);
                }
                text.push(char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER));
                return Ok(());
            }
            _ => {
                let found = c.map_or("\\x00".to_owned(), String::from);
                let problem = format!("found unknown escape character '{found}'");
                return Err(self.escaped(first, &problem));
            }
        };
        text.push(known);
        self.step(1);
        Ok(())
    }

    fn escaped(&self, first: Place, problem: &str) -> Fault {
        let context = Some(("while scanning a double-quoted scalar", first));
        self.fault("scanner.ScannerError", context, problem, self.here)
    }

    /// `|` and `>`: the lines that stand further in than `parent`, as they are or folded.
    fn lines(&mut self, parent: isize) -> Result<Value, Fault> {
        let first = self.here;
        let folded = self.peek(0) == Some('>');
        self.step(1);
        let (mut keep, mut inside) = (None, None);
        while let Some(c) = self.peek(0) {
            match c {
                '+' | '-' if keep.is_none() => keep = Some(c == '+'),
                '1'..='9' if inside.is_none() => {
                    let more = c as usize - '0' as usize;
                    inside = Some(parent.max(0) as usize + more);
                }
                _ => break,
            }
            self.step(1);
        }
        let beside = !self.space(0);
        while self.peek(0) == Some(' ') {
            self.step(1);
        }
        if self.peek(0) == Some('#') && !beside {
            while self.peek(0).is_some_and(|c| c != '\n') {
                self.step(1);
            }
        }
        if !self.space(0) {
            let context = Some(("while scanning a block scalar", first));
            let found = self.peek(0).map_or(String::new(), String::from);
            let what = if beside {
                "chomping or indentation indicators"
            } else {
                "a comment or a line break"
            };
            let problem = format!("expected {what}, but found '{found}'");
            return Err(self.fault("scanner.ScannerError", context, &problem, self.here));
        }
        self.step(1);
        let least = (parent + 1).max(1) as usize;
        let mut lines: Vec<String> = Vec::new();
        let mut open = false;
        while self.peek(0).is_some() {
            let blanks = (0..).take_while(|&k| self.peek(k) == Some(' ')).count();
            let blank = matches!(self.peek(blanks), None | Some('\n' | '\r'));
            if !blank && blanks < inside.unwrap_or(least) {
                break;
            }
            if !blank && inside.is_none() {
                inside = Some(blanks);
            }
            self.step(blanks.min(inside.unwrap_or(blanks)));
            let from = self.here.at;
            while self.peek(0).is_some_and(|c| !matches!(c, '\n' | '\r')) {
                self.step(1);
            }
            lines.push(self.text[from..self.here.at].iter().collect());
            open = self.peek(0).is_none();
            if self.peek(0) == Some('\r') && self.peek(1) == Some('\n') {
                self.step(1);
            }
            self.step(1);
        }
        let used = lines
            .iter()
            .rposition(|l| !l.is_empty())
            .map_or(0, |k| k + 1);
        let empty = lines.len() - used;
        let further = |line: &str| line.starts_with([' ', '\t']);
        let mut text = String::new();
        let mut waiting = 0;
        let mut before: Option<&str> = None;
        for line in &lines[..used] {
            if line.is_empty() {
                waiting += 1;
                continue;
            }
            if let Some(before) = before {
                let joined = folded && !further(before) && !further(line);
                match (joined, waiting) {
                    (true, 0) => text.push(' '),
                    (true, n) => text += &"\n".repeat(n),
                    (false, n) => text += &"\n".repeat(n + 1),
                }
            } else {
                text += &"\n".repeat(waiting);
            }
            text += line;
            (before, waiting) = (Some(line.as_str()), 0);
        }
        if keep != Some(false) && used > 0 && !(open && empty == 0) {
            text.push('\n');
        }
        if keep == Some(true) {
            text += &"\n".repeat(empty);
        }
        Ok(Value::Text(text))
    }

    /// `[a, b: c]`.
    fn flow_list(&mut self, depth: usize) -> Result<Value, Fault> {
        let first = self.here;
        self.step(1);
        let mut items = Vec::new();
        loop {
            self.next_token();
            if self.peek(0) == Some(']') {
                self.step(1);
                return Ok(Value::List(items));
            }
            let key = self.marked(depth)?;
            let marked = key.is_some();
            let item = match key {
                Some(key) => key,
                None => self.item(depth)?,
            };
            let value = self.paired(depth, "]")?;
            items.push(match value.or(marked.then_some(Value::None)) {
                Some(value) => Value::Map(vec![(item, value)]),
                None => item,
            });
            self.parted(first, "sequence", ']')?;
        }
    }

    /// `{a: 1, b}`.
    fn flow_map(&mut self, depth: usize) -> Result<Value, Fault> {
        let first = self.here;
        self.step(1);
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        loop {
            self.next_token();
            if self.peek(0) == Some('}') {
                self.step(1);
                return Ok(Value::Map(pairs));
            }
            let key = match self.marked(depth)? {
                Some(key) => key,
                None => self.item(depth)?,
            };
            let value = self.paired(depth, "}")?.unwrap_or(Value::None);
            match pairs.iter_mut().find(|(k, _)| k.same_key(&key)) {
                Some(pair) => pair.1 = value,
                None => pairs.push((key, value)),
            }
            self.parted(first, "mapping", '}')?;
        }
    }

    /// A node inside a flow collection, nothing where its end or the next one follows.
    fn item(&mut self, depth: usize) -> Result<Value, Fault> {
        let from = self.here;
        match self.peek(0) {
            Some('&') => {
                let name = self.name("an anchor")?;
                let value = self.item_or_nothing(depth)?;
                self.anchored(name, &value);
                Ok(value)
            }
            Some('!') => {
                let tag = self.tag()?;
                self.next_token();
                let at = self.here;
                let value = self.item_or_nothing(depth)?;
                self.typed(&tag, from, at, value)
            }
            _ => self.leaf(-1, depth),
        }
    }

    fn item_or_nothing(&mut self, depth: usize) -> Result<Value, Fault> {
        self.next_token();
        if self.peek(0).is_none_or(|c| ",]}:".contains(c)) {
            return Ok(Value::None);
        }
        self.item(depth)
    }

    /// `? a`: a key of a flow collection with its mark; `None` where none stands.
    fn marked(&mut self, depth: usize) -> Result<Option<Value>, Fault> {
        if self.peek(0) != Some('?') {
            return Ok(None);
        }
        self.step(1);
        self.item_or_nothing(depth).map(Some)
    }

    /// The value after a `:` in a flow collection; `None` without one.
    fn paired(&mut self, depth: usize, end: &str) -> Result<Option<Value>, Fault> {
        self.next_token();
        if self.peek(0) != Some(':') {
            return Ok(None);
        }
        self.step(1);
        self.next_token();
        if self.peek(0).is_none_or(|c| c == ',' || end.contains(c)) {
            return Ok(Some(Value::None));
        }
        self.item(depth).map(Some)
    }

    /// The comma after an item, or the collection's end.
    fn parted(&mut self, first: Place, what: &str, end: char) -> Result<(), Fault> {
        self.next_token();
        match self.peek(0) {
            Some(',') => self.step(1),
            Some(c) if c == end => {}
            c => {
                let found = match c {
                    None => "<stream end>".to_owned(),
                    Some(c @ ('[' | ']' | '{' | '}' | ':' | '?')) => c.to_string(),
                    _ => {
                        let from = self.here;
                        let key = self.key()?.is_some();
                        self.here = from;
                        if key { "?" } else { "<scalar>" }.to_owned()
                    }
                };
                let context = format!("while parsing a flow {what}");
                let problem = format!("expected ',' or '{end}', but got '{found}'");
                let context = Some((&context[..], first));
                return Err(self.fault("parser.ParserError", context, &problem, self.here));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        read(text, "f").map_or_else(|e| e, |v| v.repr())
    }

    #[test]
    fn collections() {
        for (text, value) in [
            ("", "None"),
            ("# x\n", "None"),
            (
                "a: 1\nb:\n  c: 'x'\n  d: [1, a b, {e: f}, g: h]\n",
                "{'a': 1, 'b': {'c': 'x', 'd': [1, 'a b', {'e': 'f'}, {'g': 'h'}]}}",
            ),
            (
                "a:\n- 1\n-\n- b: 2\n  c: 3\nd:\n",
                "{'a': [1, None, {'b': 2, 'c': 3}], 'd': None}",
            ),
            ("- - a\n  - b\n- c\n", "[['a', 'b'], 'c']"),
            ("? a\n: b\n", "{'a': 'b'}"),
            ("a: &x [1]\nb: *x\n", "{'a': [1], 'b': [1]}"),
            (
                "[?a, ? b: c, ?, &x d, *x, !!str 1, e: ]",
                "[{'a': None}, {'b': 'c'}, {None: None}, 'd', 'd', '1', {'e': None}]",
            ),
            ("{? a, b: , ?c: 1}", "{'a': None, 'b': None, 'c': 1}"),
            ("a: 1\n&x: 2\n&y b: *x\n", "{'a': 1, None: 2, 'b': None}"),
            ("a: 1\na: 2\n1: x\nyes: y\n", "{'a': 2, 1: 'y'}"),
            ("---\na: b\n...\n", "{'a': 'b'}"),
            ("a: !!str 007\n", "{'a': '007'}"),
            (
                "! a: ! 1\n!!str 2: !!float 3\n!<tag:yaml.org,2002:int> 4: !\n",
                "{'a': 1, '2': 3.0, 4: None}",
            ),
        ] {
            assert_eq!(shown(text), value, "{text}");
        }
    }

    #[test]
    fn texts() {
        for (text, value) in [
            (
                "a: one\n  two\n\n  three # no\n",
                "{'a': 'one two\\nthree'}",
            ),
            ("a: 'it''s\n  so'\n", "{'a': \"it's so\"}"),
            ("a: \"x\\ty\\x41\\\n   z\"\n", "{'a': 'x\\tyAz'}"),
            (
                "a: |\n  x\n   y\n\n  z\n\nb: 1\n",
                "{'a': 'x\\n y\\n\\nz\\n', 'b': 1}",
            ),
            (
                "a: >-\n  x\n  y\n\n  z\n   w\n  v\n",
                "{'a': 'x y\\nz\\n w\\nv'}",
            ),
            ("a: |+\n  x\n\n", "{'a': 'x\\n\\n'}"),
            ("a: b#c\n", "{'a': 'b#c'}"),
            ("a: -b\n", "{'a': '-b'}"),
        ] {
            assert_eq!(shown(text), value, "{text}");
        }
    }

    #[test]
    fn faults() {
        for (text, fault) in [
            (
                "a: b: c\n",
                "yaml.scanner.ScannerError: mapping values are not allowed here\n  in \"f\", line 1, column 5",
            ),
            (
                "a: 'x\n",
                "yaml.scanner.ScannerError: while scanning a quoted scalar\n  in \"f\", line 1, column 4\nfound unexpected end of stream\n  in \"f\", line 2, column 1",
            ),
            (
                "a:\n  b: 1\n c: 2\n",
                "yaml.parser.ParserError: while parsing a block mapping\n  in \"f\", line 1, column 1\nexpected <block end>, but found '<block mapping start>'\n  in \"f\", line 3, column 2",
            ),
            (
                "a: 1\nb\n",
                "yaml.scanner.ScannerError: while scanning a simple key\n  in \"f\", line 2, column 1\ncould not find expected ':'\n  in \"f\", line 3, column 1",
            ),
            (
                "a: @b\n",
                "yaml.scanner.ScannerError: while scanning for the next token\nfound character '@' that cannot start any token\n  in \"f\", line 1, column 4",
            ),
        ] {
            assert_eq!(shown(text), fault, "{text}");
        }
    }
}
