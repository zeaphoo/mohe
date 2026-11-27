//! End-to-end simulation tests: build circuits from dump text, step, check results.

use circuit_core::sim::Simulator;

fn step(sim: &mut Simulator, ms: u64) {
    // first call primes last_iter_time, then simulate 16ms frames like the UI does
    sim.run_circuit(false, 1);
    let mut t = 1u64;
    while t < 1 + ms {
        t = (t + 16).min(1 + ms);
        sim.last_frame_time = t;
        sim.run_circuit(false, t);
    }
}

// run 16ms frames until simulated time reaches target_t
fn run_until(sim: &mut Simulator, target_t: f64) {
    sim.run_circuit(false, 1);
    let mut t = 1u64;
    while sim.cx.t < target_t {
        t += 16;
        sim.last_frame_time = t;
        sim.run_circuit(false, t);
    }
}

#[test]
fn voltage_divider() {
    // 5V DC source driving two 1k resistors to ground; midpoint = 2.5V
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
r 160 64 160 128 0 1000
w 96 128 160 128 0
g 160 128 160 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117; // default sim speed
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    // r1 = elms[1]: (96,64)-(160,64), volts should be 5 and 2.5
    let r1 = &sim.elms[1];
    let (v0, v1) = (r1.base().volts[0], r1.base().volts[1]);
    assert!((v0 - 5.0).abs() < 1e-9, "v0 = {v0}");
    assert!((v1 - 2.5).abs() < 1e-9, "v1 = {v1}");
    assert!((r1.get_current() - 2.5e-3).abs() < 1e-12);
}

#[test]
fn rc_charge() {
    // 5V DC through 1k into 1uF to ground; Vc(t) = 5(1 - e^{-t/RC}), RC = 1ms
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
c 160 64 160 128 0 1.0E-6 0.0 0.001
w 96 128 160 128 0
g 160 128 160 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    run_until(&mut sim, 1e-3);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let cap = &sim.elms[2];
    let vc = cap.base().volts[0] - cap.base().volts[1];
    let expect = 5.0 * (1.0 - (-sim.cx.t / 1e-3).exp());
    assert!((vc - expect).abs() < 0.02, "Vc = {vc}, expected {expect}");
}

#[test]
fn lc_oscillation() {
    // cap precharged to 5V in loop with 1H inductor: V(t) = 5 cos(t/sqrt(LC)).
    // sqrt(LC) = 1ms; after half period V = -5.
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
c 96 64 96 128 0 1.0E-6 5.0 0.001
l 96 128 96 64 0 1.0 0.0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    run_until(&mut sim, std::f64::consts::PI * 1e-3);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let cap = &sim.elms[0];
    let vc = cap.base().volts[0] - cap.base().volts[1];
    let expect = 5.0 * (sim.cx.t / 1e-3).cos();
    assert!((vc - expect).abs() < 0.1, "Vc = {vc}, expected {expect}");
}

#[test]
fn frame_rate_limited_by_steprate_not_500ms_break() {
    // Regression: the app must update last_frame_time every frame like
    // Java update() (lastFrameTime = lastTime); otherwise the 500ms
    // safety break triggers after the first iteration of every frame and
    // the sim advances ~27x too slowly at high speed settings.
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
r 160 64 160 128 0 1000
w 96 128 160 128 0
g 160 128 160 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 172; // iterCount ~10.2, steprate 1632
    sim.run_circuit(false, 1); // prime last_iter_time
    let mut t = 1u64;
    for _ in 0..62 {
        t += 16;
        sim.run_circuit(false, t);
        sim.last_frame_time = t; // Java update(): lastFrameTime = lastTime
    }
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    // speed 172 budget = 1632 macro steps per wall second (~27 per 16ms frame)
    assert!(
        sim.time_step_count > 1500,
        "advanced only {} macro steps in ~1s (500ms-break bug?)",
        sim.time_step_count
    );
}

#[test]
fn kcl_invariant_divider() {
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
r 160 64 160 128 0 1000
w 96 128 160 128 0
g 160 128 160 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    // sum of currents into each non-ground node must be ~0
    for node in 1..sim.node_list.len() {
        let mut sum = 0.0;
        for link in &sim.node_list[node].links {
            sum += sim.elms[link.elm].get_current_into_node(link.num);
        }
        assert!(sum.abs() < 1e-9, "node {node}: KCL sum = {sum}");
    }
}

// drive a 2-input gate with two DC sources, return the output voltage
fn gate_out(ty: u32, a: f64, b: f64) -> f64 {
    let text = format!(
        "\
$ 1 5.0E-6 4 25 5.0 50
{ty} 96 96 208 96 0 2 0 5
v 96 144 96 80 0 0 40 {a} 0 0 0.5
v 144 144 96 112 0 0 40 {b} 0 0 0.5
w 96 144 144 144 0
g 144 144 144 160 0 0
"
    );
    let mut sim = Simulator::new();
    sim.load_circuit(&text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 100);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    sim.elms[0].base().volts[2]
}

#[test]
fn gate_truth_tables() {
    for &(a, b) in &[(0.0, 0.0), (5.0, 0.0), (0.0, 5.0), (5.0, 5.0)] {
        let (ab, bb) = (a > 2.5, b > 2.5);
        let out = |ty: u32| gate_out(ty, a, b) > 2.5;
        assert_eq!(out(150), ab && bb, "AND a={a} b={b}");
        assert_eq!(out(151), !(ab && bb), "NAND a={a} b={b}");
        assert_eq!(out(152), ab || bb, "OR a={a} b={b}");
        assert_eq!(out(153), !(ab || bb), "NOR a={a} b={b}");
        assert_eq!(out(154), ab ^ bb, "XOR a={a} b={b}");
    }
}

#[test]
fn probe_reads_voltage() {
    // probe across divider midpoint and ground; must not load the circuit
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
r 160 64 160 128 0 1000
w 96 128 160 128 0
g 160 128 160 144 0 0
p 160 64 224 64 1 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let probe = &sim.elms[5];
    assert!((probe.get_voltage_diff() - 2.5).abs() < 1e-9);
}

#[test]
fn diode_forward() {
    // 5V through 1k into default diode (Is=1.714e-7, n=2) to ground.
    // Vd = n*VT*ln(I/Is + 1) with I = (5-Vd)/1k => Vd ~ 0.53V
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 128 96 64 0 0 40 5.0 0 0 0.5
r 96 64 160 64 0 1000
d 160 64 160 128 2 default
w 160 128 96 128 0
g 96 128 96 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let d = &sim.elms[2];
    let vd = d.base().volts[0] - d.base().volts[1];
    let i = d.get_current();
    assert!((vd - 0.53).abs() < 0.05, "Vd = {vd}");
    // self-consistency: I = (5-Vd)/R and I = Is*(exp(Vd/(n*VT))-1)
    assert!((i - (5.0 - vd) / 1000.0).abs() < 1e-9, "I = {i}");
    let vt = 0.025865;
    let i2 = 1.7143528192808883e-7 * ((vd / (2.0 * vt)).exp() - 1.0);
    assert!((i - i2).abs() < i * 0.02, "I = {i}, diode eq gives {i2}");
}

#[test]
fn opamp_follower() {
    // op-amp with output tied to inverting input; Vout = V+ = 2V
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 64 160 64 96 0 0 40 2.0 0 0 0.5
w 64 96 160 112 0
a 160 96 256 96 8 15 -15 1e6 0 0 100000
w 256 96 160 80 0
g 64 160 64 176 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let op = &sim.elms[2];
    let vout = op.base().volts[2];
    assert!((vout - 2.0).abs() < 1e-3, "Vout = {vout}");
}

#[test]
fn npn_saturated_switch() {
    // NPN with 10k base resistor and 1k collector resistor from 5V:
    // beta*Ib ~ 43mA >> (5V-Vce)/1k, so transistor saturates (Vce < 0.3V)
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 144 96 80 0 0 40 5.0 0 0 0.5
w 96 80 160 80 0
r 160 80 192 80 0 10000
w 192 80 192 96 0
t 192 96 240 96 0 1 0 0 100 default
r 240 80 240 48 0 1000
w 240 48 96 48 0
w 96 48 96 80 0
w 240 112 240 128 0
w 96 144 240 128 0
g 240 128 240 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let t = &sim.elms[4];
    let vce = t.base().volts[1] - t.base().volts[2];
    assert!(vce < 0.3 && vce > 0.0, "Vce = {vce}");
    // collector current ~ (5 - Vce)/1k
    let ic = (5.0 - t.base().volts[1]) / 1000.0;
    assert!(ic > 4e-3, "Ic = {ic}");
}

#[test]
fn nmosfet_switch() {
    // NMOS gate at 5V, drain via 1k to 5V, source grounded.
    // Vgs=5 > Vt=1.5 -> on; linear-region Vds ~ 0.07V for beta=0.02
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 144 96 80 0 0 40 5.0 0 0 0.5
w 96 80 192 80 0
w 192 80 192 96 0
f 192 96 240 96 32 1.5 0.02
r 240 80 240 48 0 1000
w 240 48 96 48 0
w 96 48 96 80 0
w 240 112 240 128 0
w 96 144 240 128 0
g 240 128 240 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    assert!(!sim.cx.stopped(), "sim stopped: {:?}", sim.cx.stop_message);
    let f = &sim.elms[3];
    let vds = f.base().volts[2] - f.base().volts[1];
    assert!(vds < 0.2 && vds > 0.0, "Vds = {vds}");
}

#[test]
fn kcl_invariant_nonlinear() {
    // KCL must hold on the NPN switch circuit too
    let text = "\
$ 1 5.0E-6 4 25 5.0 50
v 96 144 96 80 0 0 40 5.0 0 0 0.5
w 96 80 160 80 0
r 160 80 192 80 0 10000
w 192 80 192 96 0
t 192 96 240 96 0 1 0 0 100 default
r 240 80 240 48 0 1000
w 240 48 96 48 0
w 96 48 96 80 0
w 240 112 240 128 0
w 96 144 240 128 0
g 240 128 240 144 0 0
";
    let mut sim = Simulator::new();
    sim.load_circuit(text).unwrap();
    sim.speed_bar = 117;
    step(&mut sim, 1000);
    for node in 1..sim.node_list.len() {
        let mut sum = 0.0;
        for link in &sim.node_list[node].links {
            sum += sim.elms[link.elm].get_current_into_node(link.num);
        }
        assert!(sum.abs() < 1e-9, "node {node}: KCL sum = {sum}");
    }
}
