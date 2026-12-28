// SPDX-License-Identifier: Apache-2.0
//! `mri_diff`'s log (§5, item 9): what was asked, where and by whom, and the last difference's lines.

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop, system};

use super::Options;
use crate::text::doubles;

/// The log's lines before those of a difference.
pub(super) fn head(p: &mut Process, o: &Options) -> Vec<u8> {
    let c = &o.checks;
    let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
    let flag = |v: bool| i32::from(v).to_string().into_bytes();
    let number = |v: f64| doubles("%f", &[v]);
    let [first, second] = o.names();
    let rows: [(&str, Vec<u8>); 25] = [
        ("cwd", system::working_directory().unwrap_or_default()),
        ("cmdline", o.call.clone()),
        ("timestamp", p.cur_time_stamp()),
        ("sysname", system::system_name()),
        ("hostname", system::host_name().unwrap_or_default()),
        ("machine", system::machine_type()),
        ("user", p.user_name()),
        ("v1", first),
        ("v2", second),
        ("pixthresh", number(o.thresh)),
        ("resthresh", number(o.size_thresh)),
        ("geothresh", number(o.geometry_thresh)),
        ("checkres", flag(c.voxels)),
        ("checkacq", flag(c.acquisition)),
        ("checkpix", flag(c.values)),
        ("checkgeo", flag(c.geometry)),
        ("checkori", flag(c.orientation)),
        ("checkprec", flag(c.kind)),
        ("absdiff", flag(o.absolute)),
        ("diffabs", flag(o.magnitudes)),
        ("diffpct", flag(o.percent)),
        ("rss", flag(o.roots)),
        ("ssd", flag(o.squares)),
        ("rms", flag(o.root_mean)),
        (
            "logfile",
            if o.log.is_empty() {
                b"(null)".to_vec()
            } else {
                o.log.clone()
            },
        ),
    ];
    let mut out = format!("\n{VERSION}\n").into_bytes();
    out.extend_from_slice(&[&p.progname[..], b"\nFREESURFER_HOME ", &home, b"\n"].concat());
    for (name, value) in rows {
        out.extend_from_slice(format!("{name:<9} ").as_bytes());
        out.extend_from_slice(&value);
        out.push(b'\n');
    }
    out
}

/// The log of a difference written anew, when one was asked for.
pub(super) fn write(p: &mut Process, o: &Options, lines: &[u8]) -> Result<(), Stop> {
    if o.log.is_empty() {
        return Ok(());
    }
    let Ok(mut file) = CFile::open(&o.log, b"w") else {
        p.put_out(&[b"ERROR: could not open ", &o.log[..], b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    file.write_bytes(&[&head(p, o), lines].concat());
    let _ = file.close();
    Ok(())
}

/// An older log deleted.
pub(super) fn remove(p: &mut Process, log: &[u8]) -> Result<(), Stop> {
    let path = path_of(log);
    if !log.is_empty() && path.exists() && std::fs::remove_file(&path).is_err() {
        p.put_out(&[b"ERROR: could not delete ", log, b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(())
}
