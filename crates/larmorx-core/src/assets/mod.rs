// SPDX-License-Identifier: Apache-2.0
//! The files from outside that larmorx's programs need (atlases, standard images, templates): one table
//! ([`table`]) and one service that finds them and fetches what is not there, for every program, from
//! Rust and from Python alike.
//!
//! A program asks for a file with [`need`]:
//!
//! ```no_run
//! # use larmorx_core::assets;
//! let atlas = assets::need(
//!     "freesurfer",
//!     "average/RB_all_2020-01-02.gca",
//!     &|name| std::env::var_os(name),
//!     &mut |line: &str| eprintln!("larmorx: {line}"),
//! )?;
//! # Ok::<(), assets::Missing>(())
//! ```
//!
//! The places, in this order: an installed original (`FREESURFER_HOME`, `FSLDIR`), whose files are used
//! as they are; larmorx's data cache ([`cache_dir`]); the file's owner's server, from which it is
//! fetched into the cache once. (A folder that a call names is the program's own business: it is then
//! the only place.) With [`OFFLINE_ENV`] nothing is fetched. A program that reads many files of
//! FreeSurfer's asks for FreeSurfer's folder ([`freesurfer_home`]): in the cache its files lie as in
//! FreeSurfer's own.
//!
//! A file gets its name only when it is whole and its SHA-256 is the table's; what a stopped download
//! brought is kept and goes on (`download`); several processes may ask at once.

mod archive;
mod download;
mod freesurfer;
pub mod table;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

pub use archive::{Wanted, extract};
pub use download::{Item, Manners, Tool, host, manners, tools};
pub use table::{Archive, File, Packing, Set, Source, TABLE};

/// The variable that names larmorx's data cache.
pub const CACHE_ENV: &str = "LARMORX_DATA_DIR";
/// The variable that forbids every download (`1`; `0` or empty: allowed).
pub const OFFLINE_ENV: &str = "LARMORX_OFFLINE";

/// Reads a variable of the environment that a call was given.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// Who hears what the service does. A closure over a line of text is one.
pub trait Talk {
    /// A line for the person (without the program's name).
    fn say(&mut self, line: &str);
    /// Asked now and then while it waits: whether to give up.
    fn stop(&mut self) -> bool {
        false
    }
}

impl<F: FnMut(&str)> Talk for F {
    fn say(&mut self, line: &str) {
        self(line);
    }
}

/// Why something could not be fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    /// The person stopped it.
    pub stopped: bool,
    /// What arrived is kept: another call goes on there.
    pub(crate) goes_on: bool,
}

impl Failure {
    fn new(message: String) -> Failure {
        Failure {
            message,
            stopped: false,
            goes_on: false,
        }
    }

    fn stopped() -> Failure {
        Failure {
            message: "stopped".to_owned(),
            stopped: true,
            goes_on: true,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Failure {}

/// A file that a program needs and that is nowhere.
#[derive(Clone, Debug)]
pub struct Missing {
    /// The file, in the set's folder.
    pub path: String,
    /// `None`: the table does not know it.
    pub set: Option<Box<Set>>,
    /// Every place looked.
    pub looked: Vec<String>,
    pub why: Failure,
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(set) = &self.set else {
            return write!(f, "larmorx knows no file {} to fetch", self.path);
        };
        write!(
            f,
            "{} (of {}) was not found (looked in: {}): {}. `larmorx fetch {}` fetches it on a computer \
             with a network; the folder it fills can be copied, and {CACHE_ENV} names it",
            self.path,
            set.what,
            self.looked.join("; "),
            self.why,
            set.name
        )?;
        if let Some(i) = set.installed {
            write!(f, "; or {} names an installed original", i.env)?;
        }
        Ok(())
    }
}

impl std::error::Error for Missing {}

/// larmorx's data cache: `LARMORX_DATA_DIR`, else the platform's user cache folder (`$XDG_CACHE_HOME`
/// or `~/.cache` on Linux, `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows) with `larmorx`
/// in it.
pub fn cache_dir(env: Env<'_>) -> Option<PathBuf> {
    let var = |n: &str| env(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    var(CACHE_ENV).or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|d| d.join("larmorx").join("cache"))
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|d| d.join("Library").join("Caches").join("larmorx"))
        } else {
            var("XDG_CACHE_HOME")
                .or_else(|| var("HOME").map(|d| d.join(".cache")))
                .map(|d| d.join("larmorx"))
        }
    })
}

/// Whether [`OFFLINE_ENV`] forbids downloads.
pub fn offline(env: Env<'_>) -> bool {
    env(OFFLINE_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}

/// The SHA-256 of `bytes`, in hexadecimal digits.
pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The SHA-256 of a file.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut piece = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hex(&hash.finalize())),
            n => hash.update(&piece[..n]),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A number of bytes for people: `72 MB`, `3.3 MB`, `12 kB`.
pub fn size(bytes: u64) -> String {
    let (kb, mb) = (bytes as f64 / 1e3, bytes as f64 / 1e6);
    match bytes {
        0..1000 => format!("{bytes} bytes"),
        1000..1_000_000 => format!("{} kB", kb.round().min(999.0)),
        1_000_000..10_000_000 => format!("{mb:.1} MB"),
        _ => format!("{mb:.0} MB"),
    }
}

/// The path of the file `path` of `family` ([`table`]), fetched into the data cache if it is nowhere:
/// what a program calls.
pub fn need(
    family: &str,
    path: &str,
    env: Env<'_>,
    talk: &mut dyn Talk,
) -> Result<PathBuf, Missing> {
    Service::new(env, talk).need(family, path)
}

/// FreeSurfer's folder with the files `paths` in it: `FREESURFER_HOME` when it is set (as it is), else
/// the data cache's, laid out as FreeSurfer's own, the files that are not there yet fetched. With no
/// `paths`, everything recon-all's classic stream reads.
pub fn freesurfer_home(
    paths: &[&str],
    env: Env<'_>,
    talk: &mut dyn Talk,
) -> Result<PathBuf, Missing> {
    if let Some(home) = env("FREESURFER_HOME").filter(|h| !h.is_empty()) {
        return Ok(home.into());
    }
    Service::new(env, talk).folder("freesurfer", table::FREESURFER_FOLDER, paths)
}

/// The state of a file in the data cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Right,
    Absent,
    /// It is not the table's file: what is wrong with it.
    Damaged(String),
}

/// The service, for a call that needs more than [`need`].
pub struct Service<'a> {
    env: Env<'a>,
    talk: &'a mut dyn Talk,
    table: &'a [Set],
    tools: Vec<Tool>,
    manners: fn(&str) -> Manners,
}

impl<'a> Service<'a> {
    pub fn new(env: Env<'a>, talk: &'a mut dyn Talk) -> Service<'a> {
        Service {
            env,
            talk,
            table: TABLE,
            tools: tools(),
            manners,
        }
    }

    /// With another table (a test's).
    pub fn with_table(self, table: &'a [Set]) -> Service<'a> {
        Service { table, ..self }
    }

    /// With other programs that fetch an address, in the order they are looked for.
    pub fn with_tools(self, tools: Vec<Tool>) -> Service<'a> {
        Service { tools, ..self }
    }

    /// The sets that a word of `larmorx fetch` means: `all`, a family or a set.
    pub fn named(&self, word: &str) -> Vec<&'a Set> {
        self.table
            .iter()
            .filter(|s| word == "all" || s.family == word || s.name == word)
            .collect()
    }

    /// The set's folder in the data cache.
    pub fn folder_of(&self, set: &Set) -> Result<PathBuf, Failure> {
        let cache = cache_dir(self.env).ok_or_else(|| {
            Failure::new(format!(
                "there is no folder for larmorx's data cache (no home folder): set {CACHE_ENV}"
            ))
        })?;
        Ok(join(&cache, set.folder))
    }

    /// The folder where an installed original keeps the set's files.
    pub fn installed(&self, set: &Set) -> Option<PathBuf> {
        let i = set.installed?;
        let home = (self.env)(i.env).filter(|v| !v.is_empty())?;
        Some(join(Path::new(&home), i.below))
    }

    /// [`need`].
    pub fn need(&mut self, family: &str, path: &str) -> Result<PathBuf, Missing> {
        let known = self
            .table
            .iter()
            .filter(|s| s.family == family)
            .find_map(|s| Some((s, s.file(path)?)));
        let Some((set, file)) = known else {
            return Err(Missing {
                path: path.to_owned(),
                set: None,
                looked: Vec::new(),
                why: Failure::new("it is not in the table".to_owned()),
            });
        };
        let mut looked = Vec::new();
        if let Some(i) = set.installed {
            match self.installed(set).map(|d| join(&d, path)) {
                Some(p) if p.is_file() => return Ok(p),
                Some(p) => looked.push(format!("{} {}", i.env, p.display())),
                None => looked.push(format!("{} (not set)", i.env)),
            }
        }
        let done = self.folder_of(set).and_then(|folder| {
            let p = join(&folder, path);
            looked.push(format!("larmorx's data cache {}", p.display()));
            if !holds(&p, file) {
                self.bring(set, &[file], &folder)?;
            }
            Ok(p)
        });
        done.map_err(|why| Missing {
            path: path.to_owned(),
            set: Some(Box::new(*set)),
            looked,
            why,
        })
    }

    /// The folder `folder` of the data cache that holds the files `paths` of a family, or all of the
    /// family's files of that folder.
    fn folder(&mut self, family: &str, folder: &str, paths: &[&str]) -> Result<PathBuf, Missing> {
        let mut known = 0;
        let mut at = None;
        for set in self.table {
            if set.family != family || set.folder != folder {
                continue;
            }
            let wanted: Vec<&File> = set
                .files
                .iter()
                .filter(|f| paths.is_empty() || paths.contains(&f.path))
                .collect();
            known += wanted.len();
            let place = self.folder_of(set);
            let done = place.and_then(|d| {
                let lacking: Vec<&File> = wanted
                    .iter()
                    .copied()
                    .filter(|f| !holds(&join(&d, f.path), f))
                    .collect();
                if !lacking.is_empty() {
                    self.bring(set, &lacking, &d)?;
                }
                Ok(d)
            });
            at = Some(done.map_err(|why| Missing {
                path: wanted.first().map_or("", |f| f.path).to_owned(),
                set: Some(Box::new(*set)),
                looked: vec!["larmorx's data cache".to_owned()],
                why,
            })?);
        }
        at.filter(|_| known > 0 && known >= paths.len())
            .ok_or_else(|| Missing {
                path: paths.join(", "),
                set: None,
                looked: Vec::new(),
                why: Failure::new("it is not in the table".to_owned()),
            })
    }

    /// Fills the data cache with a set: what is not there, or is not the table's file, is fetched.
    /// The set's folder.
    pub fn fetch(&mut self, set: &Set) -> Result<PathBuf, Failure> {
        let folder = self.folder_of(set)?;
        let lacking: Vec<&File> = set
            .files
            .iter()
            .filter(|f| state(&join(&folder, f.path), f) != State::Right)
            .collect();
        if !lacking.is_empty() {
            self.bring(set, &lacking, &folder)?;
        }
        Ok(folder)
    }

    /// Every file of a set in the data cache, its SHA-256 computed again.
    pub fn check(&self, set: &Set) -> Result<Vec<(&'static File, State)>, Failure> {
        let folder = self.folder_of(set)?;
        let files = set.files.iter();
        Ok(files
            .map(|f| (f, state(&join(&folder, f.path), f)))
            .collect())
    }

    /// How many files of a set are in the data cache (by their sizes).
    pub fn count(&self, set: &Set) -> usize {
        let Ok(folder) = self.folder_of(set) else {
            return 0;
        };
        let files = set.files.iter();
        files.filter(|f| holds(&join(&folder, f.path), f)).count()
    }

    /// Fetches `files` of a set into `folder`.
    fn bring(&mut self, set: &Set, files: &[&File], folder: &Path) -> Result<(), Failure> {
        self.may_fetch(folder)?;
        // the archives whole, first; then the single files
        let mut archives: Vec<&'static Archive> = Vec::new();
        for a in files.iter().filter_map(|f| f.archive()) {
            if !archives.contains(&a) {
                archives.push(a);
            }
        }
        let single: Vec<&&File> = files.iter().filter(|f| f.archive().is_none()).collect();
        let mut servers: Vec<String> = Vec::new();
        let urls = files.iter().filter_map(|f| f.url());
        for h in urls.map(|u| host(&u).to_owned()) {
            if !servers.contains(&h) {
                servers.push(h);
            }
        }
        let bytes = archives.iter().map(|a| a.bytes).sum::<u64>()
            + single.iter().map(|f| f.bytes).sum::<u64>();
        let name = match files {
            [one] if archives.is_empty() => one.path.to_owned(),
            _ if single.is_empty() && archives.len() == 1 => archives[0].name.to_owned(),
            _ => format!("{} files", files.len()),
        };
        let mut licences: Vec<&str> = files
            .iter()
            .map(|f| f.licence.unwrap_or(set.licence))
            .collect();
        licences.sort_by_key(|l| *l != set.licence);
        licences.dedup();
        self.talk.say(&format!(
            "fetching {} ({name}, {}) from {} into {}; owner: {}; licence: {}",
            set.what,
            size(bytes),
            servers.join(" and "),
            folder.display(),
            set.owner,
            licences.join("; ")
        ));
        for a in archives {
            // (every member that the table knows of, so that it is fetched once)
            let wanted: Vec<Wanted<'_>> = set
                .files
                .iter()
                .filter_map(|f| match f.source {
                    Source::Archive(of, member) if of == a => Some(Wanted {
                        member,
                        bytes: f.bytes,
                        sha256: f.sha256,
                        to: join(folder, f.path),
                    }),
                    _ => None,
                })
                .collect();
            self.archive(a, a.url, folder, &wanted)?;
        }
        let many = single.len() > 1;
        for (k, f) in single.iter().enumerate() {
            let to = join(folder, f.path);
            if many {
                let part = format!("{}/{}", k + 1, single.len());
                self.talk
                    .say(&format!("  {part} {} ({})", f.path, size(f.bytes)));
            }
            if let Source::Text(text) = f.source {
                archive::write(&to, text.as_bytes())
                    .map_err(|e| Failure::new(format!("{}: {e}", to.display())))?;
            } else if let Some(url) = f.url() {
                self.download(&Item {
                    url: &url,
                    bytes: f.bytes,
                    sha256: f.sha256,
                    to: &to,
                })?;
            }
        }
        Ok(())
    }

    /// Fetches an archive from `url` and takes `wanted` out of it, which go into `folder`; the
    /// archive itself is not kept.
    pub fn archive(
        &mut self,
        archive: &Archive,
        url: &str,
        folder: &Path,
        wanted: &[Wanted<'_>],
    ) -> Result<(), Failure> {
        let item = Item {
            url,
            bytes: archive.bytes,
            sha256: archive.sha256,
            to: folder,
        };
        let there = || {
            wanted
                .iter()
                .all(|w| download::is_there(&w.to, w.bytes, w.sha256))
        };
        self.arrive(&item, folder, &there, &mut |whole| {
            extract(whole, archive.packing, wanted).map_err(Failure::new)
        })
    }

    /// Fetches one file, whole and right or not at all.
    pub fn download(&mut self, item: &Item<'_>) -> Result<(), Failure> {
        let there = || download::is_there(item.to, item.bytes, item.sha256);
        let folder = item.to.parent().unwrap_or(Path::new("."));
        self.arrive(item, folder, &there, &mut |whole| {
            download::place(whole, item.to)
                .map_err(|e| Failure::new(format!("{} cannot be written: {e}", item.to.display())))
        })
    }

    fn arrive(
        &mut self,
        item: &Item<'_>,
        folder: &Path,
        there: &dyn Fn() -> bool,
        finish: &mut dyn FnMut(&Path) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        self.may_fetch(folder)?;
        let arriving = cache_dir(self.env)
            .unwrap_or_else(|| folder.to_path_buf())
            .join("downloads");
        let manners = (self.manners)(host(item.url));
        download::fetch(
            item,
            &arriving,
            there,
            finish,
            &self.tools,
            manners,
            self.talk,
        )
    }

    fn may_fetch(&self, folder: &Path) -> Result<(), Failure> {
        if !offline(self.env) {
            return Ok(());
        }
        Err(Failure::new(format!(
            "{OFFLINE_ENV} is set, so nothing is downloaded: fill {} on a computer with a network \
             (`larmorx fetch`)",
            folder.display()
        )))
    }
}

/// A path of the table (with `/`) in a folder.
fn join(folder: &Path, path: &str) -> PathBuf {
    let mut out = folder.to_path_buf();
    out.extend(path.split('/').filter(|p| !p.is_empty()));
    out
}

/// Whether a file is there, by its size.
fn holds(path: &Path, file: &File) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == file.bytes)
}

fn state(path: &Path, file: &File) -> State {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return State::Absent,
        Err(e) => return State::Damaged(e.to_string()),
        Ok(m) if m.len() != file.bytes => {
            return State::Damaged(format!("{} bytes, not {}", m.len(), file.bytes));
        }
        Ok(_) => {}
    }
    match sha256_file(path) {
        Ok(sum) if sum == file.sha256 => State::Right,
        Ok(sum) => State::Damaged(format!("its SHA-256 is {sum}, not {}", file.sha256)),
        Err(e) => State::Damaged(e.to_string()),
    }
}
