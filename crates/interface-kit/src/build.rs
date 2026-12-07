//! For a plugin's build script: builds its page with the program. `ui/` is compiled to
//! WebAssembly by a second cargo, in a build folder of its own, and its bindings are
//! written beside it by the library the `wasm-bindgen` command is made of, so
//! `cargo build -p <plugin>` is the whole build. Needs the `wasm32-unknown-unknown`
//! target of the toolchain in use (`rustup target add wasm32-unknown-unknown`).

use std::{env, fs, path::PathBuf, process::Command};

use anyhow::{Context, Result, ensure};

/// The shared part of every page, which a change to also builds again.
const SHARED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../interface-ui");

/// Builds `ui/` of the plugin whose build script calls this into `$OUT_DIR/page`, as
/// `page.js` and `page_bg.wasm`.
pub fn page() -> Result<()> {
    for input in ["ui/src", "ui/Cargo.toml", "web", "licenses"] {
        println!("cargo:rerun-if-changed={input}");
    }
    for input in ["src", "web", "Cargo.toml"] {
        println!("cargo:rerun-if-changed={SHARED}/{input}");
    }
    // The window is made for macOS only; elsewhere the program is a stub with no page.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let built = out.join("ui");
    let wasm = format!("{}_ui.wasm", env::var("CARGO_PKG_NAME")?.replace('-', "_"));

    let mut cargo = Command::new(env::var("CARGO")?);
    cargo
        .args([
            "build",
            "--profile",
            "page",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .arg("--manifest-path")
        .arg(here.join("ui/Cargo.toml"))
        .arg("--target-dir")
        .arg(&built);
    // The page is built from the same locked versions as the program.
    if here.join("../../Cargo.lock").is_file() {
        cargo.arg("--locked");
    }
    // What cargo told this script about the program's own build is not for the page's.
    for (name, _) in env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if name == "CARGO_ENCODED_RUSTFLAGS"
            || name == "RUSTFLAGS"
            || name == "CARGO_BUILD_TARGET"
            || name == "CARGO_TARGET_DIR"
            || name == "CARGO_MAKEFLAGS"
            || name == "TARGET"
            || name == "PROFILE"
            || name.starts_with("CARGO_CFG_")
            || name.starts_with("CARGO_FEATURE_")
            || name.starts_with("CARGO_PKG_")
            || name.starts_with("CARGO_MANIFEST_")
            || name.starts_with("DEP_")
        {
            cargo.env_remove(name);
        }
    }
    let status = cargo.status().context("cannot start cargo for the page")?;
    ensure!(
        status.success(),
        "the page did not build; is the wasm32-unknown-unknown target installed?"
    );

    let page = out.join("page");
    fs::create_dir_all(&page)?;
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(built.join("wasm32-unknown-unknown/page").join(wasm))
        .web(true)?
        .typescript(false)
        .out_name("page")
        .generate(&page)?;
    Ok(())
}
