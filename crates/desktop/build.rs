//! The version comes from Cargo, so that it is named only once, in `Cargo.toml`.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "cargo:rustc-env=CODEPICK_VERSION={}",
        env!("CARGO_PKG_VERSION")
    );
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=windows");
        let version = [
            concat!("MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
            concat!("MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
            concat!("PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
        ];
        embed_resource::compile("windows/codepick.rc", version).manifest_required()?;
    }
    Ok(())
}
