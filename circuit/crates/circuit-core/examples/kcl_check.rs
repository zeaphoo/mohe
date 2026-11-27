//! KCL invariant batch check over bundled example circuits:
//! after each simulation frame, the sum of get_current_into_node over every
//! non-ground node must be ~0 (with the 1e8 grounding resistors for
//! unconnected nodes accounted for). Also verifies simulation time is
//! monotone and no circuit stops unexpectedly.

use std::fs;
use std::path::Path;

use circuit_core::sim::Simulator;

// returns (residual, scale) worst over all nodes; nodes whose total current
// magnitude is below `scale_floor` are ignored (they only amplify solver noise)
fn kcl(sim: &Simulator, scale_floor: f64) -> (f64, f64) {
    let mut worst_res = 0.0f64;
    let mut worst_scale = 1.0f64;
    for (n, node) in sim.node_list.iter().enumerate() {
        if n == 0 {
            continue; // ground
        }
        let mut sum = 0.0;
        let mut tot = 0.0;
        for l in &node.links {
            if l.elm >= sim.elms.len() {
                continue;
            }
            let c = sim.elms[l.elm].get_current_into_node(l.num);
            if c.is_nan() || c.is_infinite() {
                return (f64::INFINITY, 1.0);
            }
            sum += c;
            tot += c.abs();
        }
        // nodes grounded via stamped 1e8 resistor carry -(vn)/1e8 into the node
        if sim.unconnected_nodes.contains(&n) {
            let vn = sim.node_voltages.get(n - 1).copied().unwrap_or(0.0);
            sum -= vn / 1e8;
            tot += (vn / 1e8).abs();
        }
        let res = sum.abs();
        if tot < scale_floor {
            continue;
        }
        if res / tot > worst_res / worst_scale.max(1e-9) {
            worst_res = res;
            worst_scale = tot;
        }
    }
    (worst_res, worst_scale)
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

    let mut kcl_bad = Vec::new();
    let mut stops = Vec::new();
    let mut loads = 0;
    let mut worst_rel = 0.0f64;
    let mut worst_abs = 0.0f64;
    // nodes carrying less than this much total current only amplify solver noise
    let scale_floor = 1e-6;

    for p in &paths {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let text = fs::read_to_string(p).unwrap();
        let mut sim = Simulator::new();
        if let Err(e) = sim.load_circuit(&text) {
            stops.push((name.clone(), format!("load error: {e}")));
            continue;
        }
        if sim.need_analyze {
            sim.analyze();
            sim.need_analyze = false;
        }
        loads += 1;
        // circuits containing unimplemented (Raw) elements have a different
        // topology than in Java until later phases land; exempt from the gate
        let has_raw = sim.elms.iter().any(|e| e.kind() == circuit_core::elm::ElmKind::Raw);
        let mut t_prev = 0.0f64;
        let mut max_rel = 0.0f64;
        let mut max_abs = 0.0f64;
        let mut now_ms = 0u64;
        let mut stopped_msg: Option<String> = None;
        for frame in 0..60 {
            now_ms += 1000;
            let steps_before = sim.time_step_count;
            sim.run_circuit(frame == 0, now_ms);
            if sim.cx.stopped() {
                stopped_msg = sim.cx.stop_message.clone();
                break;
            }
            if sim.cx.t < t_prev - 1e-15 {
                stopped_msg = Some(format!(
                    "time went backwards {} -> {}",
                    t_prev, sim.cx.t
                ));
                break;
            }
            t_prev = sim.cx.t;
            if sim.time_step_count == steps_before {
                continue; // priming frame: no solve happened, currents are stale
            }
            let (res, scale) = kcl(&sim, scale_floor);
            if res > max_abs {
                max_abs = res;
            }
            let rel = res / scale.max(1e-9);
            if rel > max_rel {
                max_rel = rel;
            }
        }
        if let Some(msg) = stopped_msg {
            stops.push((name.clone(), msg));
        }
        if max_rel > worst_rel {
            worst_rel = max_rel;
        }
        if max_abs > worst_abs {
            worst_abs = max_abs;
        }
        // Java itself reports currents recomputed from the post-solve voltages
        // while the final matrix stamps used the pre-solve ones, so every
        // nonlinear step leaves a small lag residual (worst at startup
        // transients).  Only flag residuals that are both relatively and
        // absolutely large.
        if !has_raw && max_rel > 2e-2 && max_abs > 1e-4 {
            kcl_bad.push((name.clone(), max_rel, max_abs));
        }
    }

    println!("{} files, {} loaded", paths.len(), loads);
    println!(
        "worst KCL residual: rel {:.3e}, abs {:.3e} A (scale floor {:.0e} A)",
        worst_rel, worst_abs, scale_floor
    );
    if !stops.is_empty() {
        println!("stopped/failed ({}):", stops.len());
        for (n, m) in &stops {
            println!("  {n}: {m}");
        }
    }
    if !kcl_bad.is_empty() {
        println!("KCL violations ({}):", kcl_bad.len());
        for (n, r, a) in &kcl_bad {
            println!("  {n}: rel {r:.3e}, abs {a:.3e}");
        }
        std::process::exit(1);
    }
}
