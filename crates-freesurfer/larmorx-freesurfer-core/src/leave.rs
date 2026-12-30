// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What a program still holds at its end (larmorx's own code, not a translation; track A relay 89).
//!
//! FreeSurfer's programs end with `exit(0)` and leave their surfaces and volumes to the system. A surface of
//! recon-all is a million small allocations, 12 ms to release one by one, so a program of the replica leaves
//! them too: where its process ends with it. In a process that goes on (recon-all and the other scripts run
//! their programs in their own process, one after the other; a test, a library's caller) they are released:
//! until 2026-12-30 every step of `recon-all` kept its surfaces, and a whole head ended at 6.7 GiB.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the process ends with the program it runs.
static ENDS: AtomicBool = AtomicBool::new(false);

/// Says that this process runs one program and ends (the program `larmorx-freesurfer` says it).
pub fn own_process() {
    ENDS.store(true, Ordering::Relaxed);
}

/// Says that the process goes on after its programs: a script's shell.
pub fn goes_on() {
    ENDS.store(false, Ordering::Relaxed);
}

/// `x` at the end of a program: left to the process's end where that is the program's, else released.
pub fn leave<T>(x: T) {
    if ENDS.load(Ordering::Relaxed) {
        std::mem::forget(x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn released_where_the_process_goes_on() {
        let x = Arc::new(0);
        own_process();
        leave(x.clone());
        assert_eq!(Arc::strong_count(&x), 2);
        goes_on();
        leave(x.clone());
        assert_eq!(Arc::strong_count(&x), 2);
    }
}
