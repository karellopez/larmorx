// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! What the licences ask for: the agreement whole and unchanged, in the crate and in the program; the
//! licence and the notices of the FreeSurfer crates the program links, kept current; and no path in
//! `Cargo.lock` between this program and FSL's code.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

/// `distribution/docs/license.cortechs.txt` of FreeSurfer 8.2.0.
const AGREEMENT_SHA256: &str = "7720012f4a2047e5d6d286573ec49f09819b55eeab5d17d4a4a96720d3441ef5";

#[test]
fn the_agreement_is_whole() {
    let text = larmorx_nc_tkregister2::LICENSE;
    let digest: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, AGREEMENT_SHA256);
    assert!(text.contains("CorTechs Labs, Inc."));
    let notice = include_str!("../NOTICE");
    let flat = notice.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains(
        "This product includes FreeSurfer developed by CorTechs Labs, Inc. and The General Hospital \
         Corporation"
    ));
}

#[test]
fn freesurfers_licence_and_notices_are_current_copies() {
    for (name, copy, original) in [
        (
            "LICENSE-larmorx-freesurfer.txt",
            include_str!("../LICENSES/LICENSE-larmorx-freesurfer.txt"),
            include_str!("../../../crates-freesurfer/LICENSE"),
        ),
        (
            "FreeSurfer-LICENSE.txt",
            include_str!("../LICENSES/FreeSurfer-LICENSE.txt"),
            include_str!("../../../crates-freesurfer/LICENSES/FreeSurfer-LICENSE.txt"),
        ),
        (
            "NOTICE-larmorx-freesurfer.txt",
            include_str!("../LICENSES/NOTICE-larmorx-freesurfer.txt"),
            include_str!("../../../crates-freesurfer/NOTICE"),
        ),
        (
            "IJG.txt",
            include_str!("../LICENSES/IJG.txt"),
            include_str!("../../../crates-freesurfer/LICENSES/IJG.txt"),
        ),
        (
            "BSL-1.0.txt",
            include_str!("../LICENSES/BSL-1.0.txt"),
            include_str!("../../../crates-freesurfer/LICENSES/BSL-1.0.txt"),
        ),
    ] {
        assert!(
            copy == original,
            "LICENSES/{name} differs from crates-freesurfer's file: copy it again"
        );
    }
    // the parts of larmorx (Apache-2.0) the program holds, as in crates-nc/LICENSES/: the package
    // carries its own copies
    for (name, copy, original) in [
        (
            "Apache-2.0.txt",
            include_str!("../LICENSES/Apache-2.0.txt"),
            include_str!("../../LICENSES/Apache-2.0.txt"),
        ),
        (
            "NOTICE-larmorx.txt",
            include_str!("../LICENSES/NOTICE-larmorx.txt"),
            include_str!("../../../NOTICE"),
        ),
        (
            "libtiff.txt",
            include_str!("../LICENSES/libtiff.txt"),
            include_str!("../../LICENSES/libtiff.txt"),
        ),
        (
            "MIT-arm-optimized-routines.txt",
            include_str!("../LICENSES/MIT-arm-optimized-routines.txt"),
            include_str!("../../LICENSES/MIT-arm-optimized-routines.txt"),
        ),
    ] {
        assert!(
            copy == original,
            "LICENSES/{name} differs from larmorx's file: copy it again"
        );
    }
}

/// Every package `Cargo.lock` reaches from `root` (the tests' dependencies included).
fn reached(root: &str) -> BTreeSet<String> {
    let lock = include_str!("../../Cargo.lock");
    let mut deps: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for package in lock.split("[[package]]").skip(1) {
        let name = package
            .lines()
            .find_map(|l| l.strip_prefix("name = \""))
            .and_then(|l| l.strip_suffix('"'))
            .expect("a name");
        let list = package
            .lines()
            .filter_map(|l| l.strip_prefix(" \"")?.strip_suffix("\","))
            .map(|d| d.split(' ').next().expect("a name"))
            .collect();
        deps.insert(name, list);
    }
    let mut seen = BTreeSet::new();
    let mut todo = vec![root];
    while let Some(p) = todo.pop() {
        if seen.insert(p.to_owned()) {
            todo.extend(&deps[p]);
        }
    }
    seen
}

#[test]
fn no_fsl_code_in_this_program_and_none_of_it_in_larmorx_nc() {
    let own = reached("larmorx-nc-tkregister2");
    assert!(own.contains("larmorx-freesurfer-core"));
    let fsl: Vec<&String> = own
        .iter()
        .filter(|p| p.starts_with("larmorx-nc-") && *p != "larmorx-nc-tkregister2")
        .collect();
    assert!(
        fsl.is_empty(),
        "FSL's crates in tkregister2_cmdl's program: {fsl:?}"
    );
    let nc = reached("larmorx-nc-cli");
    assert!(nc.contains("larmorx-nc-core"));
    let fs: Vec<&String> = nc
        .iter()
        .filter(|p| p.contains("freesurfer") || p.contains("tkregister2"))
        .collect();
    assert!(
        fs.is_empty(),
        "FreeSurfer's code in the program larmorx-nc: {fs:?}"
    );
}
