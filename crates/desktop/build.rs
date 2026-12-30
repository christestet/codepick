//! The version lives only in `package.blood`, where `release.py` raises it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a build has nobody to report to"
)]

use std::{env, fs, path::Path};

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let manifest = root.join("package.blood");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let text = fs::read_to_string(&manifest).expect("package.blood is readable");
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("version: \"")?.strip_suffix('"'))
        .expect("package.blood names a version");
    println!("cargo:rustc-env=CODEPICK_VERSION={version}");
}
