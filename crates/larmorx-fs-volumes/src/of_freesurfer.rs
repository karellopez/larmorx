// SPDX-License-Identifier: Apache-2.0
//! The data files of FreeSurfer's that programs of this crate read: the installation's, else larmorx's own copy.

use larmorx_core::assets;
use larmorx_fs_core::Process;
use larmorx_fs_core::files::{file_exists, path_of};

/// A file by its name in FreeSurfer's folder: `FREESURFER_HOME`'s; where it is not there, by default, the one in larmorx's
/// data cache, fetched at the first use. None without the variable where larmorx has none either: the program then says
/// what FreeSurfer's says, after a line on why.
pub fn file(p: &mut Process, name: &str) -> Option<Vec<u8>> {
    let home = p.env.get("FREESURFER_HOME");
    let own = home.map(|home| [home, b"/", name.as_bytes()].concat());
    if p.mode().reproduce() || own.as_ref().is_some_and(|own| file_exists(own)) {
        return own;
    }
    let mut said = Vec::new();
    let found = {
        let env = |name: &str| {
            let value = p.env.non_empty(name)?;
            Some(path_of(value).into_os_string())
        };
        assets::need("freesurfer", name, &env, &mut |line: &str| {
            said.push(line.to_owned());
        })
    };
    let (missing, found) = match found {
        Ok(path) => (None, Some(path.into_os_string().into_encoded_bytes())),
        Err(missing) => (Some(missing.to_string()), own),
    };
    for line in said.iter().chain(&missing) {
        p.put_err(format!("larmorx: {line}\n").as_bytes());
    }
    found
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::env::Environment;

    use super::*;

    #[test]
    fn the_installation_first_then_the_cache() {
        const NAME: &str = "lib/bem/ic4.tri";
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path();
        std::fs::create_dir_all(here.join("home/lib/bem")).unwrap();
        let bytes = |p: std::path::PathBuf| p.into_os_string().into_encoded_bytes();
        let ask = |home: Option<&str>, mode: UpstreamDefects| {
            let mut env = Environment::new();
            env.set(b"LARMORX_OFFLINE", b"1");
            env.set(b"LARMORX_DATA_DIR", &bytes(here.join("cache")));
            if let Some(home) = home {
                env.set(b"FREESURFER_HOME", &bytes(here.join(home)));
            }
            file(&mut Process::silent(env, mode), NAME)
        };
        let own = [&bytes(here.join("home"))[..], b"/", NAME.as_bytes()].concat();
        // nowhere: the installation's name for the program's own message, or none
        assert_eq!(ask(Some("home"), UpstreamDefects::Fix), Some(own.clone()));
        assert_eq!(
            ask(Some("home"), UpstreamDefects::Reproduce),
            Some(own.clone())
        );
        assert_eq!(ask(None, UpstreamDefects::Fix), None);
        assert_eq!(ask(None, UpstreamDefects::Reproduce), None);
        // in the installation
        std::fs::write(here.join("home").join(NAME), b"x").unwrap();
        assert_eq!(ask(Some("home"), UpstreamDefects::Fix), Some(own));
    }
}
