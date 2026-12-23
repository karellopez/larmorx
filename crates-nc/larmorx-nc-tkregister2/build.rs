// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
// Sets `LARMORX_NC_TKREGISTER2_PEP440_VERSION`: this package's version in PEP 440's form, as the other
// programs print theirs (larmorx-core's conversion, Apache-2.0, included as it is).

include!("../../crates/larmorx-core/src/pep440.rs");

fn main() {
    let cargo = std::env::var("CARGO_PKG_VERSION").expect("Cargo sets CARGO_PKG_VERSION");
    let v = cargo_to_pep440(&cargo).unwrap_or_else(|e| panic!("larmorx-nc-tkregister2: {e}"));
    println!("cargo:rustc-env=LARMORX_NC_TKREGISTER2_PEP440_VERSION={v}");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../crates/larmorx-core/src/pep440.rs");
}
