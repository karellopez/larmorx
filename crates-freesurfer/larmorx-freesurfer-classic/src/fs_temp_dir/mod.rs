// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs_temp_dir` (`io/fs_temp_dir.cpp`, queue item 3.6-13): an empty temporary folder made and its
//! name printed. The base: `--base <dir>`; else `FS_TMPDIR`; else with `--scratch` `/scratch`; else
//! the library's choice (`makeTempDir`: `/scratch` when it exists, `TMPDIR`, `/tmp`:
//! [`larmorx_freesurfer_core::utils::make_temp_dir`]).

pub mod main {
    use std::io::Write;

    use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, Value, output_help_xml};
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::log::Fatal;
    use larmorx_freesurfer_core::run::Settings;
    use larmorx_freesurfer_core::utils::make_temp_dir;

    use crate::small::{Run, run_main};

    /// The program's name.
    pub const NAME: &str = "fs_temp_dir";

    /// `fs_temp_dir.help.xml`, the text `--help` renders.
    pub const HELP_XML: &[u8] = include_bytes!("fs_temp_dir.help.xml");

    /// `fs_temp_dir`'s entry point.
    pub fn run(
        args: &[String],
        settings: &Settings,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> u8 {
        run_main(args, settings, out, err, main)
    }

    /// `main(argc, argv)`.
    fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<u8, Fatal> {
        let mut av = vec![NAME.to_owned()];
        av.extend(args.iter().cloned());
        let mut parser = ArgumentParser::new(g, r.err)?;
        parser.add_help(g, r.err, HELP_XML)?;
        parser.add_argument2(g, r.err, "-b", "--base", 1, ArgType::String, false)?;
        parser.add_argument(g, r.err, "--scratch", 0, ArgType::Unknown, false)?;
        parser.parse(g, r.env, r.out, r.err, &av, output_help_xml)?;
        let mut env = r.env.clone();
        if parser.exists(g, r.err, "scratch")? && env.get("FS_TMPDIR").is_none() {
            env.set("FS_TMPDIR", "/scratch");
        }
        if parser.exists(g, r.err, "base")?
            && let Value::Str(base) = parser.retrieve(g, r.err, "base", "std::string")?
        {
            env.set("FS_TMPDIR", base);
        }
        let d = make_temp_dir(g, &env, r.dir, r.err)?;
        let _ = writeln!(r.out, "{d}");
        Ok(0)
    }
}
