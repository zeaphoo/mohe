//! Round-trip test over every shipped plain-text circuit file
//! (assets/circuits from the example set, assets/tests from the
//! circuitjs1 test suite).

use circuit_core::dump::{dump_circuit, read_circuit};

fn assets_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn round_trip_file(path: &std::path::Path) {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut lc = read_circuit(&text)
        .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    let n_elms = lc.elms.len();
    let dump1 = dump_circuit(
        &lc.options,
        &mut lc.elms,
        &mut lc.models,
        &lc.scope_lines.clone(),
        &lc.adjustable_lines.clone(),
        lc.hint,
    );
    let mut lc2 = read_circuit(&dump1)
        .unwrap_or_else(|e| panic!("re-parse {}: {e}", path.display()));
    assert_eq!(
        lc2.elms.len(),
        n_elms,
        "{}: element count changed on round trip",
        path.display()
    );
    let dump2 = dump_circuit(
        &lc2.options,
        &mut lc2.elms,
        &mut lc2.models,
        &lc2.scope_lines.clone(),
        &lc2.adjustable_lines.clone(),
        lc2.hint,
    );
    assert_eq!(
        dump1, dump2,
        "{}: dump not stable across round trip",
        path.display()
    );
}

fn run_dir(dir: &str) -> usize {
    let dir = assets_dir().join(dir);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("txt"))
        .collect();
    paths.sort();
    for p in &paths {
        round_trip_file(p);
    }
    paths.len()
}

#[test]
fn all_example_circuits_round_trip() {
    let n = run_dir("circuits");
    assert!(n >= 330, "expected the full example set, found {n}");
}

#[test]
fn all_test_circuits_round_trip() {
    let n = run_dir("tests");
    assert!(n >= 30, "expected the circuitjs1 test set, found {n}");
}
