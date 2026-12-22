// SPDX-License-Identifier: Apache-2.0
//! `talairach_avi`'s command line (spec §2).

use super::atlas::ATLAS;

/// What a command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arguments {
    /// `--i`, `--xfm`.
    pub input: Vec<u8>,
    pub xfm: Vec<u8>,
    /// `--atlas`: a 4dfp image root in the atlas folder.
    pub atlas: Vec<u8>,
    /// `--log`: the log instead of `talairach_avi.log` beside the transform.
    pub log: Option<Vec<u8>>,
}

/// A command line read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Run(Arguments),
    /// `--help`, `-h` or no argument: the help text, exit status 1.
    Help,
    /// `--version`.
    Version,
    /// A usage error: its line, exit status 1.
    Error(Vec<u8>),
}

fn error(parts: &[&[u8]]) -> Parsed {
    let mut b = b"ERROR: ".to_vec();
    for p in parts {
        b.extend_from_slice(p);
    }
    Parsed::Error(b)
}

/// Reads the arguments (without the program's name).
pub fn parse(args: &[Vec<u8>]) -> Parsed {
    if args.is_empty() {
        return Parsed::Help;
    }
    let (mut input, mut xfm, mut atlas, mut log) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let slot = match flag.as_slice() {
            b"--i" => &mut input,
            b"--xfm" => &mut xfm,
            b"--atlas" => &mut atlas,
            b"--log" => &mut log,
            b"--help" | b"-h" => return Parsed::Help,
            b"--version" => return Parsed::Version,
            // FreeSurfer's echoes its script; there is nothing of that kind here
            b"--debug" => continue,
            other => return error(&[b"flag ", other, b" not recognized"]),
        };
        match it.next() {
            Some(v) => *slot = Some(v.clone()),
            None => return error(&[b"flag ", flag, b" requires one argument"]),
        }
    }
    let Some(input) = input else {
        return error(&[b"must specify an input volume"]);
    };
    let Some(xfm) = xfm else {
        return error(&[b"must specify an output transform file"]);
    };
    Parsed::Run(Arguments {
        input,
        xfm,
        atlas: atlas.unwrap_or_else(|| ATLAS.as_bytes().to_vec()),
        log,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Parsed {
        let args: Vec<Vec<u8>> = line.split_whitespace().map(|a| a.into()).collect();
        parse(&args)
    }

    fn message(line: &str) -> String {
        match read(line) {
            Parsed::Error(m) => String::from_utf8(m).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn recon_all_s_call() {
        let Parsed::Run(a) = read("--i orig_nu.mgz --xfm transforms/talairach.auto.xfm") else {
            panic!()
        };
        assert_eq!(a.atlas, b"711-2C_as_mni_average_305");
        assert_eq!((a.input, a.log), (b"orig_nu.mgz".to_vec(), None));
    }

    #[test]
    fn the_messages_of_the_probe_s_cases() {
        assert_eq!(
            message("--i in.mgz"),
            "ERROR: must specify an output transform file"
        );
        assert_eq!(
            message("--xfm a.xfm"),
            "ERROR: must specify an input volume"
        );
        assert_eq!(
            message("--i in.mgz --xfm a.xfm --frobnicate"),
            "ERROR: flag --frobnicate not recognized"
        );
        for f in [
            "--i",
            "--i in.mgz --xfm",
            "--i in.mgz --atlas",
            "--i in.mgz --log",
        ] {
            let flag = f.split_whitespace().last().unwrap();
            assert_eq!(
                message(f),
                format!("ERROR: flag {flag} requires one argument")
            );
        }
        assert_eq!(read(""), Parsed::Help);
        assert_eq!(read("-h"), Parsed::Help);
        assert_eq!(read("--version"), Parsed::Version);
    }
}
