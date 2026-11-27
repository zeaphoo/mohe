//! Temporary diagnostic: load a circuit dump, run, print element currents.

use circuit_core::sim::Simulator;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/circuits/lrc.txt")
            .to_string_lossy()
            .into_owned()
    });
    let text = std::fs::read_to_string(&path).expect("read circuit");
    let mut sim = Simulator::new();
    sim.load_circuit(&text).expect("load circuit");
    // run like the UI: 16ms frames for 200ms
    sim.speed_bar = 117;
    sim.run_circuit(false, 1);
    let mut t = 1u64;
    while t < 200 {
        t = (t + 16).min(200);
        sim.last_frame_time = t;
        sim.run_circuit(false, t);
    }
    println!("stopped: {:?}", sim.cx.stop_message);
    println!("t = {:.6}", sim.cx.t);
    println!("node voltages ({} nodes):", sim.node_list.len());
    for n in 1..sim.node_list.len() {
        let v = sim.node_voltages[n - 1];
        println!("  node {n}: {v:.6} V");
    }
    println!("elements ({}):", sim.elms.len());
    for (i, e) in sim.elms.iter().enumerate() {
        let b = e.base();
        println!(
            "  [{i}] {:?} nodes={:?} volts={:?} I={:.9} Vd={:.6}",
            e.kind(),
            b.nodes,
            b.volts,
            e.get_current(),
            e.get_voltage_diff(),
        );
    }
    println!("wire currents:");
    for wi in &sim.wire_info_list {
        println!("  wire {} post {}: I={:.9}", wi.wire, wi.post, sim.elms[wi.wire].get_current());
    }
    // dot animation state
    println!("show_dots = {}, current_bar = {}, convention = default true", sim.show_dots, sim.current_bar);
    for (i, e) in sim.elms.iter().enumerate() {
        println!("  [{i}] cur_count = {}", e.base().cur_count);
    }
}
