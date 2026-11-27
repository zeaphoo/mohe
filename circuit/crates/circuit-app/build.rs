//! Build script: embeds `assets/setuplist.txt` and every `assets/circuits/*.txt`
//! as Rust string literals, so the app works without a filesystem (wasm).
//!
//! Generates `$OUT_DIR/assets_embedded.rs` with:
//! - `SETUPLIST: &str`
//! - `CIRCUITS: &[(&str, &str)]` (file name -> circuit text, sorted)

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let assets = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../assets");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let setup_path = assets.join("setuplist.txt");
    let circuits_dir = assets.join("circuits");

    let setup = fs::read_to_string(&setup_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", setup_path.display()));

    let mut circuits: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&circuits_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("txt") {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned)
                .unwrap_or_default();
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            circuits.push((name, text));
        }
    }
    circuits.sort();

    let mut out = String::new();
    out.push_str(&format!("pub const SETUPLIST: &str = {setup:?};\n\n"));
    out.push_str("pub const CIRCUITS: &[(&str, &str)] = &[\n");
    for (name, text) in &circuits {
        out.push_str(&format!("    ({name:?}, {text:?}),\n"));
    }
    out.push_str("];\n");

    fs::write(out_dir.join("assets_embedded.rs"), out).expect("write assets_embedded.rs");

    println!("cargo:rerun-if-changed={}", setup_path.display());
    println!("cargo:rerun-if-changed={}", circuits_dir.display());
}
