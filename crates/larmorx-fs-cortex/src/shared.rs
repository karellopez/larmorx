// SPDX-License-Identifier: Apache-2.0
//! What the steps of one run of a script read of the same subject: the common subject's surfaces and labels are read once, with the
//! grid of a surface's vertices, and stay in memory for the steps after (each of FreeSurfer's programs reads them again). A file that
//! was written since is read again, and so is one of which its reader has anything to say.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Surface, read};
use larmorx_fs_volumes::transform::apart;

use crate::nearest::Cells;

/// A surface that several steps use.
pub(crate) struct Common {
    surface: Surface,
    cells: OnceLock<Option<Cells<'static>>>,
}

/// A surface: the step's own, or one of several steps.
pub(crate) enum Read {
    Own(Box<Surface>),
    Common(Arc<Common>),
}

impl Deref for Read {
    type Target = Surface;
    fn deref(&self) -> &Surface {
        match self {
            Read::Own(s) => s,
            Read::Common(s) => &s.surface,
        }
    }
}

impl Read {
    pub fn own(s: Surface) -> Read {
        Read::Own(Box::new(s))
    }

    /// The grid of its vertices; none when a coordinate is no number.
    pub fn cells(&self) -> Option<Cow<'_, Cells<'_>>> {
        match self {
            Read::Own(s) => Cells::new(&s.position).map(Cow::Owned),
            Read::Common(s) => {
                let cells = s
                    .cells
                    .get_or_init(|| Cells::of(s.surface.position.clone()));
                cells.as_ref().map(Cow::Borrowed)
            }
        }
    }
}

/// When a file was last written, and its length.
type Age = Option<(SystemTime, u64)>;

fn age(file: &[u8]) -> Age {
    let about = std::fs::metadata(path_of(file)).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// Something read of a file, as it was then, and the number of the last error after it.
struct Kept<T> {
    age: Age,
    errno: i32,
    what: T,
}

type Slot<T> = Arc<Mutex<Option<Kept<T>>>>;

/// The files of one kind that were read, by their names.
struct Shelf<T>(Mutex<HashMap<Vec<u8>, Slot<T>>>);

impl<T> Default for Shelf<T> {
    fn default() -> Self {
        Shelf(Mutex::default())
    }
}

impl<T: Clone> Shelf<T> {
    /// What the file `key` gave, or what `read` gives now, which is kept when it says nothing. None: `read` is to be asked where its
    /// words are heard. Another thread that wants the same file waits.
    fn get(
        &self,
        p: &mut Process,
        file: &[u8],
        key: &[u8],
        read: impl FnOnce(&mut Process) -> Result<Option<T>, Stop>,
    ) -> Option<T> {
        let slot = {
            let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            all.entry(key.to_vec()).or_default().clone()
        };
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let now = age(file);
        now?;
        if let Some(kept) = slot.as_ref().filter(|k| k.age == now) {
            p.errno = kept.errno;
            return Some(kept.what.clone());
        }
        let before = p.errno;
        let (what, out, err) = apart(p, read);
        match what {
            Ok(Some(what)) if out.is_empty() && err.is_empty() => {
                *slot = Some(Kept {
                    age: now,
                    errno: p.errno,
                    what: what.clone(),
                });
                Some(what)
            }
            _ => {
                p.errno = before;
                None
            }
        }
    }
}

/// The common subject's files.
#[derive(Default)]
pub(crate) struct Shared {
    /// The beginning of their names: the subject's folder.
    of: Vec<u8>,
    surfaces: Shelf<Arc<Common>>,
    labels: Shelf<Arc<Vec<bool>>>,
    passes: Shelf<i32>,
}

impl Shared {
    pub fn new(folder: &[u8], subject: &[u8]) -> Shared {
        Shared {
            of: [folder, b"/", subject, b"/"].concat(),
            ..Shared::default()
        }
    }

    fn has(&self, file: &[u8]) -> bool {
        file.starts_with(&self.of)
    }
}

/// `MRISread`: a surface, once for all the steps where it is the common subject's.
pub(crate) fn surface(
    p: &mut Process,
    shared: Option<&Shared>,
    file: &[u8],
) -> Result<Option<Read>, Stop> {
    if let Some(shared) = shared.filter(|s| s.has(file)) {
        let kept = shared.surfaces.get(p, file, file, |p| {
            let surface = read::mris_read(p, file, true)?;
            Ok(surface.map(|surface| {
                Arc::new(Common {
                    surface,
                    cells: OnceLock::new(),
                })
            }))
        });
        if let Some(s) = kept {
            return Ok(Some(Read::Common(s)));
        }
    }
    Ok(read::mris_read(p, file, true)?.map(Read::own))
}

/// The vertices of a label of the common subject (its file `file`, for a surface of `n` vertices) as `read` gives them; none where
/// `read` is to be asked itself.
pub(crate) fn label(
    p: &mut Process,
    shared: Option<&Shared>,
    file: &[u8],
    n: usize,
    read: impl FnOnce(&mut Process) -> Result<Option<Vec<bool>>, Stop>,
) -> Option<Vec<bool>> {
    let shared = shared.filter(|s| s.has(file))?;
    let key = [file, format!(" {n}").as_bytes()].concat();
    let kept = shared
        .labels
        .get(p, file, &key, |p| Ok(read(p)?.map(Arc::new)));
    kept.map(|k| k.to_vec())
}

/// The passes of a smoothing of `fwhm` mm on the common subject's surface `file`, as `count` counts them; none where `count` is to be
/// asked itself.
pub(crate) fn passes(
    p: &mut Process,
    shared: Option<&Shared>,
    file: &[u8],
    fwhm: f64,
    count: impl FnOnce(&mut Process) -> Result<Option<i32>, Stop>,
) -> Option<i32> {
    let shared = shared.filter(|s| s.has(file))?;
    let key = [file, format!(" {:016x}", fwhm.to_bits()).as_bytes()].concat();
    shared.passes.get(p, file, &key, count)
}
