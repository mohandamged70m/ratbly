//! Copy WebView2Loader.dll beside the built exe.
//!
//! Dioxus Desktop (Wry) loads the WebView2 loader dynamically. `dx`
//! bundling handles this, but plain `cargo build`/`cargo run` does not,
//! leaving a double-clicked exe that fails with
//! "WebView2Loader.dll was not found". This runs on every build.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let Some(out_dir) = std::env::var_os("OUT_DIR") else {
        return;
    };
    // OUT_DIR = <profile>/build/tratebly/<hash>/out (layout varies by
    // cargo version), so walk up to the "build" component and take its
    // parent as the profile dir.
    let out_path = Path::new(&out_dir);
    let Some(profile_dir) = out_path
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
    else {
        return;
    };
    // Re-run when the dependency's build output appears/changes: this
    // script may execute before webview2-com-sys's own build script.
    let deps_build_dir = profile_dir.join("build").join("webview2-com-sys");
    println!("cargo:rerun-if-changed={}", deps_build_dir.display());
    let Some(src) = find_loader(&profile_dir) else {
        println!(
            "cargo:warning=WebView2Loader.dll not found (OUT_DIR={}, profile={})",
            out_dir.display(),
            profile_dir.display()
        );
        return;
    };
    let dst = profile_dir.join("WebView2Loader.dll");
    if let Err(e) = std::fs::copy(&src, &dst) {
        println!("cargo:warning=could not copy WebView2Loader.dll: {e}");
    }
}

fn find_loader(profile_dir: &Path) -> Option<PathBuf> {
    let build_dir = profile_dir.join("build").join("webview2-com-sys");
    for entry in std::fs::read_dir(&build_dir).ok()? {
        let candidate = entry.ok()?.path().join("out/x64/WebView2Loader.dll");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}
