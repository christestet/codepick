//! The version comes from Cargo, so that it is named only once, in `Cargo.toml`.

fn main() {
    println!(
        "cargo:rustc-env=CODEPICK_VERSION={}",
        env!("CARGO_PKG_VERSION")
    );
}
