//! Regression: after Reset the simulation must restart cleanly.
//! analyze() used to accumulate stale voltage_sources entries, so the second
//! analyze after Reset built a matrix with an empty vs row -> "Matrix error"
//! and the sim stopped permanently.
use circuit_app::app::CircuitApp;

fn make_input(t: f64) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1100.0, 700.0),
        )),
        time: Some(t),
        ..Default::default()
    }
}

// parse the capacitor (dump type 'c') volt_diff from a dump
fn cap_vdiff(dump: &str) -> f64 {
    for line in dump.lines() {
        if let Some(rest) = line.strip_prefix("c ") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            // c x y x2 y2 0 cap vdiff init
            if toks.len() >= 7 {
                return toks[6].parse().unwrap_or(f64::NAN);
            }
        }
    }
    f64::NAN
}

#[test]
fn reset_restarts_simulation() {
    let mut app = CircuitApp::new();
    assert!(!app.sim.elms.is_empty());
    let ctx = egui::Context::default();

    // first run advances normally
    for i in 1..=200 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| app.frame(ctx));
    }
    assert!(app.sim.cx.t > 0.0, "first run should advance");
    assert!(app.sim.cx.stop_message.is_none());

    // reset, then run again: must restart from t=0 and keep advancing
    app.reset_action();
    assert_eq!(app.sim.cx.t, 0.0);
    assert!(app.sim.sim_running);
    assert!(app.sim.cx.stop_message.is_none());

    for i in 201..=400 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| app.frame(ctx));
    }
    assert!(
        app.sim.cx.stop_message.is_none(),
        "sim stopped after reset: {:?}",
        app.sim.cx.stop_message
    );
    assert!(app.sim.sim_running, "sim should still be running after reset");
    assert!(app.sim.cx.t > 0.0, "sim must advance after reset");

    // the capacitor should move off its reset value (initial voltage -10)
    let v = cap_vdiff(&app.dump_full());
    assert!((v - -10.0).abs() > 0.1, "cap should oscillate after reset, got {v}");
}
