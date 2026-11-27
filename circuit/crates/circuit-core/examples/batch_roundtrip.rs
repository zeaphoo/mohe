//! Batch round-trip check over bundled example circuits (task #6 sanity).

use std::fs;
use std::path::Path;

use circuit_core::dump::{dump_circuit, fmt_f64, read_circuit};

// Java PotElm.setPoints: position = slider.getValue()*.0099+.005 with
// slider value = (int)(position*100); predicts the next dump of a "174" line.
fn quantized_pot_line(line: &str) -> Option<String> {
    let toks: Vec<&str> = line.split_whitespace().collect();
    if toks.len() < 8 || toks[0] != "174" {
        return None;
    }
    let pos: f64 = toks[7].parse().ok()?;
    let q = (pos * 100.0) as i32 as f64 * 0.0099 + 0.005;
    let mut out: Vec<String> = toks.iter().map(|t| t.to_string()).collect();
    out[7] = fmt_f64(q);
    Some(out.join(" "))
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/circuits");
    let filter = std::env::args().nth(1);
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "txt").unwrap_or(false))
        .filter(|p| {
            filter
                .as_ref()
                .map(|f| p.file_name().unwrap().to_string_lossy().contains(f.as_str()))
                .unwrap_or(true)
        })
        .collect();
    paths.sort();
    let mut fails = 0;
    let mut total_elms = 0;
    let mut raw_elms = 0;
    for p in &paths {
        let text = fs::read_to_string(p).unwrap();
        match read_circuit(&text) {
            Ok(mut lc) => {
                total_elms += lc.elms.len();
                raw_elms += lc
                    .elms
                    .iter()
                    .filter(|e| e.kind() == circuit_core::elm::ElmKind::Raw)
                    .count();
                let d1 = dump_circuit(
                    &lc.options,
                    &mut lc.elms,
                    &mut lc.models,
                    &lc.scope_lines.clone(),
                    &lc.adjustable_lines.clone(),
                    lc.hint,
                );
                match read_circuit(&d1) {
                    Ok(mut lc2) => {
                        let d2 = dump_circuit(
                            &lc2.options,
                            &mut lc2.elms,
                            &mut lc2.models,
                            &lc2.scope_lines.clone(),
                            &lc2.adjustable_lines.clone(),
                            lc2.hint,
                        );
                        // d1 may differ from the original file due to one-time
                        // quantization (e.g. PotElm slider, same as Java setPoints);
                        // require the fixed point: d2 == d3.
                        match read_circuit(&d2) {
                            Ok(mut lc3) => {
                                let d3 = dump_circuit(
                                    &lc3.options,
                                    &mut lc3.elms,
                                    &mut lc3.models,
                                    &lc3.scope_lines.clone(),
                                    &lc3.adjustable_lines.clone(),
                                    lc3.hint,
                                );
                                if d2 != d3 {
                                    let mut real_fail = false;
                                    let mut pot_drift = false;
                                    for (l2, l3) in d2.lines().zip(d3.lines()) {
                                        if l2 != l3 {
                                            if let Some(expected) = quantized_pot_line(l2) {
                                                if l3 == expected {
                                                    pot_drift = true;
                                                    continue;
                                                }
                                            }
                                            real_fail = true;
                                        }
                                    }
                                    if real_fail || !pot_drift {
                                        fails += 1;
                                        println!(
                                            "MISMATCH: {}",
                                            p.file_name().unwrap().to_string_lossy()
                                        );
                                        if filter.is_some() {
                                            println!("--- d2 ---\n{d2}--- d3 ---\n{d3}---");
                                        } else {
                                            for (l2, l3) in d2.lines().zip(d3.lines()) {
                                                if l2 != l3 {
                                                    println!("  d2: {l2}");
                                                    println!("  d3: {l3}");
                                                }
                                            }
                                        }
                                    } else {
                                        println!(
                                            "NOTE (pot slider drift, same as Java): {}",
                                            p.file_name().unwrap().to_string_lossy()
                                        );
                                    }
                                } else if d1 != d2 {
                                    println!(
                                        "NOTE (one-time drift): {}",
                                        p.file_name().unwrap().to_string_lossy()
                                    );
                                }
                            }
                            Err(e) => {
                                fails += 1;
                                println!(
                                    "REPARSE FAIL (d2): {}: {}",
                                    p.file_name().unwrap().to_string_lossy(),
                                    e
                                );
                            }
                        }
                    }
                    Err(e) => {
                        fails += 1;
                        println!(
                            "REPARSE FAIL: {}: {}",
                            p.file_name().unwrap().to_string_lossy(),
                            e
                        );
                    }
                }
            }
            Err(e) => {
                fails += 1;
                println!("PARSE FAIL: {}: {}", p.file_name().unwrap().to_string_lossy(), e);
            }
        }
    }
    println!(
        "{} files, {} failures, {} elements ({} still Raw)",
        paths.len(),
        fails,
        total_elms,
        raw_elms
    );
    if fails > 0 {
        std::process::exit(1);
    }
}
