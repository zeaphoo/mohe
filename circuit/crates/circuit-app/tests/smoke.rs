//! Headless smoke test: drive several CircuitApp frames without a window.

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

#[test]
fn frames_run_and_simulation_advances() {
    let mut app = CircuitApp::new();
    // default example (lrc.txt) should be loaded
    assert!(!app.sim.elms.is_empty(), "expected default example circuit");

    let ctx = egui::Context::default();
    let mut t = 0.0;
    for _ in 0..60 {
        t += 1.0 / 60.0;
        let full = ctx.run(make_input(t), |ctx| {
            app.frame(ctx);
        });
        let _ = full;
    }

    assert!(app.sim.cx.t > 0.0, "simulation time should advance");
    assert!(
        !app.sim.cx.stopped(),
        "sim stopped: {:?}",
        app.sim.cx.stop_message
    );
}

#[test]
fn blank_circuit_renders() {
    let mut app = CircuitApp::new();
    app.new_circuit();
    assert!(app.sim.elms.is_empty());
    let ctx = egui::Context::default();
    for i in 0..5 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| {
            app.frame(ctx);
        });
    }
}

fn input_with_events(t: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1100.0, 700.0),
        )),
        time: Some(t),
        events,
        ..Default::default()
    }
}

fn pointer(pos: egui::Pos2) -> egui::Event {
    egui::Event::PointerMoved(pos)
}
fn press(pos: egui::Pos2) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Default::default(),
    }
}
fn release(pos: egui::Pos2) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }
}

#[test]
fn drag_out_places_new_element() {
    use circuit_app::app::NewKind;
    let mut app = CircuitApp::new();
    app.new_circuit();
    let ctx = egui::Context::default();
    // one frame so panels are laid out
    let _ = ctx.run(make_input(0.016), |ctx| app.frame(ctx));

    app.start_add(NewKind::Resistor);
    // pan = [40,40], zoom = 1: world (64,64) -> screen (104,104)
    let a = egui::pos2(104.0, 104.0);
    let b = egui::pos2(200.0, 104.0); // world (160,64)
    let _ = ctx.run(input_with_events(0.032, vec![pointer(a), press(a)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.048, vec![pointer(b)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.064, vec![pointer(b), release(b)]), |ctx| {
        app.frame(ctx)
    });

    assert_eq!(app.sim.elms.len(), 1, "resistor should be placed");
    assert!(matches!(
        app.sim.elms[0].kind(),
        circuit_core::elm::ElmKind::Resistor
    ));
    let bb = &app.sim.elms[0].base().bounding_box;
    assert!(bb.w > 0);
}

#[test]
fn click_toggles_switch() {
    use circuit_core::elm::switch_elm::SwitchElm;
    use circuit_core::elm::CircuitElm;
    let mut app = CircuitApp::new();
    app.new_circuit();
    let mut sw = SwitchElm::new(96, 64);
    sw.set_position(96, 64, 160, 64);
    app.sim.elms.push(Box::new(sw));
    app.sim.need_analyze = true;
    let ctx = egui::Context::default();
    let _ = ctx.run(make_input(0.016), |ctx| app.frame(ctx));
    let pos0 = app.sim.elms[0]
        .as_any_mut()
        .downcast_mut::<SwitchElm>()
        .unwrap()
        .position;

    // click at switch midpoint: world (128,64) -> screen (168,104)
    let c = egui::pos2(168.0, 104.0);
    let _ = ctx.run(input_with_events(0.032, vec![pointer(c), press(c)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.048, vec![pointer(c), release(c)]), |ctx| {
        app.frame(ctx)
    });

    let pos1 = app.sim.elms[0]
        .as_any_mut()
        .downcast_mut::<SwitchElm>()
        .unwrap()
        .position;
    assert_ne!(pos0, pos1, "click should toggle the switch");
}


#[test]
fn scope_samples_while_running() {
    let mut app = CircuitApp::new();
    assert!(!app.sim.elms.is_empty());
    // pick first element with <= 2 posts (scopeable)
    let mut target = None;
    for i in 0..app.sim.elms.len() {
        if app.sim.elms[i].post_count() <= 2 {
            target = Some(i);
            break;
        }
    }
    let t = target.expect("some scopeable element");
    let n0 = app.scopes.len();
    app.add_scope(t);
    assert_eq!(app.scopes.len(), n0 + 1);
    let ctx = egui::Context::default();
    for i in 1..=20 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| app.frame(ctx));
    }
    assert!(app.scopes[n0].plot_count() > 0, "scope should collect samples");
}

#[test]
fn undo_restores_after_delete() {
    let mut app = CircuitApp::new();
    let n = app.sim.elms.len();
    assert!(n > 0);
    app.select_all();
    app.do_delete();
    assert_eq!(app.sim.elms.len(), 0);
    app.do_undo();
    assert_eq!(app.sim.elms.len(), n, "undo should restore elements");
}

#[test]
fn double_click_opens_edit_dialog() {
    use circuit_app::app::NewKind;
    let mut app = CircuitApp::new();
    app.new_circuit();
    let ctx = egui::Context::default();
    let _ = ctx.run(make_input(0.016), |ctx| app.frame(ctx));

    app.start_add(NewKind::Resistor);
    // place resistor from world (64,64) to (160,64)
    let a = egui::pos2(104.0, 104.0);
    let b = egui::pos2(200.0, 104.0);
    let _ = ctx.run(input_with_events(0.032, vec![pointer(a), press(a)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.048, vec![pointer(b)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.064, vec![pointer(b), release(b)]), |ctx| {
        app.frame(ctx)
    });
    assert_eq!(app.sim.elms.len(), 1);
    // Java stays in add-mode after placing; exit it before double-clicking
    let esc = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let _ = ctx.run(input_with_events(0.07, vec![esc]), |ctx| app.frame(ctx));
    assert!(app.pending_kind.is_none(), "Escape should leave add mode");

    // double-click at the resistor midpoint: world (128,64) -> screen (168,104)
    let c = egui::pos2(168.0, 104.0);
    assert!(app.edit.is_none());
    let _ = ctx.run(input_with_events(0.08, vec![pointer(c), press(c)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.09, vec![release(c)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.10, vec![press(c)]), |ctx| {
        app.frame(ctx)
    });
    let _ = ctx.run(input_with_events(0.11, vec![release(c)]), |ctx| {
        app.frame(ctx)
    });
    assert!(
        app.edit.is_some(),
        "double click should open the edit dialog"
    );
}

#[test]
fn scope_added_mid_simulation_does_not_crash() {
    let mut app = CircuitApp::new();
    assert!(!app.sim.elms.is_empty());
    let ctx = egui::Context::default();
    for i in 1..=5 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| app.frame(ctx));
    }
    // add a scope without a draw() having allocated its ring yet (the
    // context-menu path); the next timestep must not index an empty buffer
    let target = (0..app.sim.elms.len())
        .find(|&i| app.sim.elms[i].can_view_in_scope())
        .expect("some scopeable element");
    app.add_scope(target);
    for i in 6..=20 {
        let _ = ctx.run(make_input(i as f64 * 0.016), |ctx| app.frame(ctx));
    }
    assert!(!app.sim.cx.stopped());
}

#[test]
fn scope_lines_load_and_dump() {
    // lrc.txt (the default example) ships with three 'o' scope lines
    let mut app = CircuitApp::new();
    assert_eq!(app.scopes.len(), 3, "scopes should be built from 'o' lines");
    let dump = app.dump_full();
    let o_count = dump.lines().filter(|l| l.starts_with("o ")).count();
    assert_eq!(o_count, 3, "dump should contain the active scopes");
    // reload our own dump: scopes survive the round trip
    app.load_text(&dump);
    assert_eq!(app.scopes.len(), 3, "scopes should survive round trip");
    assert_eq!(app.scopes[0].elm, 4);
    assert_eq!(app.scopes[0].speed, 64);
}

#[test]
fn scope_dump_line_format() {
    use circuit_app::scopes::Scope;
    let mut s = Scope::new(7);
    s.speed = 16;
    assert_eq!(
        s.dump_line().unwrap(),
        "o 7 16 0 266240 0.5 1.0 0 1 0"
    );
    s.fft = true;
    s.xy_elm = Some(3);
    s.xy_value = 0;
    let line = s.dump_line().unwrap();
    assert!(line.starts_with("o 3 16 0 "), "xy dumps X source first: {line}");
    assert!(line.contains(" 2 "), "two plots");
}
