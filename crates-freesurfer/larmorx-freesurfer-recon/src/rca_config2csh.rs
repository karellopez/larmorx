// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-config2csh` (`scripts/rca-config2csh`, 48 lines of Python, queue item 3.7-09): the parameters
//! of a file `rca-config` wrote, as tcsh's `set` lines on standard output: `set <name> = <value>`, a
//! text in double quotes (single ones when it holds a double quote), a truth value as 1 or 0, a list
//! as `( a b )`, nothing as `()`.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh};

use crate::rca_config::{needs_home, python_error, read_config};
use crate::yaml::{Parameters, Value, get};

/// The script's name.
pub const NAME: &str = "rca-config2csh";

/// `rca-config2csh`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    needs_home(sh)?;
    let Some(file) = args.first() else {
        return python_error(sh, "IndexError: list index out of range");
    };
    let config = read_config(sh, file)?;
    for (name, keys) in &config {
        let Some(v) = get(keys, "value") else {
            sh.say(&format!(
                "error: config parameter \"{name}\" is missing value"
            ));
            return Err(1);
        };
        let _ = writeln!(sh.out, "set {name} = {}", csh_value(v));
    }
    Ok(())
}

/// A value as the `set` line writes it.
fn csh_value(v: &Value) -> String {
    match v {
        Value::None => "()".to_owned(),
        Value::Bool(b) => u8::from(*b).to_string(),
        Value::Text(s) if s.contains('"') => format!("'{s}'"),
        Value::Text(s) => format!("\"{s}\""),
        Value::List(l) => {
            let items: Vec<String> = l.iter().map(Value::show).collect();
            format!("( {} )", items.join(" "))
        }
        other => other.show(),
    }
}

/// The parameters as recon-all has them once it has run the `set` lines: each name's words.
pub fn shell_variables(config: &Parameters) -> Vec<(String, Vec<String>)> {
    config
        .iter()
        .map(|(name, keys)| {
            let words = match get(keys, "value") {
                None | Some(Value::None) => Vec::new(),
                Some(Value::Bool(b)) => vec![u8::from(*b).to_string()],
                Some(Value::List(l)) => l.iter().map(Value::show).collect(),
                Some(v) => vec![v.show()],
            };
            (name.clone(), words)
        })
        .collect()
}
