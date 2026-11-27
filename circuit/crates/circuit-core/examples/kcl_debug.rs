//! Debug helper: per-node KCL breakdown for one circuit.

use std::fs;
use std::path::Path;

use circuit_core::sim::Simulator;

fn main() {
    let name = std::env::args().nth(1).expect("usage: kcl_debug <circuit.txt>");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/circuits");
    let mut name = name;
    if !name.ends_with(".txt") {
        name.push_str(".txt");
    }
    let path = if Path::new(&name).exists() {
        Path::new(&name).to_path_buf()
    } else {
        dir.join(&name)
    };
    let text = fs::read_to_string(&path).unwrap();
    let mut sim = Simulator::new();
    sim.load_circuit(&text).unwrap();
    if sim.need_analyze {
        sim.analyze();
        sim.need_analyze = false;
    }
    println!("unconnected nodes: {:?}", sim.unconnected_nodes);
    for (i, e) in sim.elms.iter().enumerate() {
        let a: &dyn std::any::Any = &**e;
        if let Some(c) = a.downcast_ref::<circuit_core::elm::capacitor::CapacitorElm>() {
            println!("cap {} volt_diff={} cur_source={}", i, c.volt_diff, c.cur_source_value);
        }
        if let Some(l) = a.downcast_ref::<circuit_core::elm::inductor::InductorElm>() {
            println!("ind {} current={}", i, l.ind.current);
        }
    }
    for (n, node) in sim.node_list.iter().enumerate() {
        let links: Vec<String> = node
            .links
            .iter()
            .map(|l| format!("{}:{}", l.elm, l.num))
            .collect();
        println!("node {} internal={} links=[{}]", n, node.internal, links.join(" "));
    }
    let mut now = 0u64;
    for frame in 0..30 {
        now += 1000;
        sim.run_circuit(frame == 0, now);
        if sim.cx.stopped() {
            println!("stopped: {:?}", sim.cx.stop_message);
            break;
        }
        let mut worst = 0.0f64;
        for (n, node) in sim.node_list.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let mut sum = 0.0;
            let mut parts = Vec::new();
            for l in &node.links {
                let c = sim.elms[l.elm].get_current_into_node(l.num);
                sum += c;
                parts.push(format!("[{}:{}]={:+.6e}", l.elm, l.num, c));
            }
            if sim.unconnected_nodes.contains(&n) {
                let vn = sim.node_voltages.get(n - 1).copied().unwrap_or(0.0);
                sum -= vn / 1e8;
                parts.push(format!("1e8={:+.6e}", -vn / 1e8));
            }
            if sum.abs() > worst {
                worst = sum.abs();
                if sum.abs() > 1e-9 {
                    println!(
                        "frame {} NODE {} residual {:+.6e}: {}",
                        frame,
                        n,
                        sum,
                        parts.join(" ")
                    );
                }
            }
        }
    }
    println!("t = {}", sim.cx.t);
    for (n, node) in sim.node_list.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let mut sum = 0.0;
        let mut parts = Vec::new();
        for l in &node.links {
            let c = sim.elms[l.elm].get_current_into_node(l.num);
            sum += c;
            parts.push(format!(
                "[{}:{}]={:+.6e}",
                l.elm,
                l.num,
                c
            ));
        }
        if sim.unconnected_nodes.contains(&n) {
            let vn = sim.node_voltages.get(n - 1).copied().unwrap_or(0.0);
            sum -= vn / 1e8;
            parts.push(format!("1e8={:+.6e}", -vn / 1e8));
        }
        if sum.abs() > 1e-9 {
            println!("NODE {} residual {:+.6e}: {}", n, sum, parts.join(" "));
        }
    }
    for (i, e) in sim.elms.iter().enumerate() {
        println!("elm {}: {:?}", i, e.kind());
    }
}
