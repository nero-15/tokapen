use super::*;

fn white_paper() -> Document {
    let mut session = Session::new();
    session.execute("file.new", json!({"width": 64, "height": 45, "background": "#ffffff"})).unwrap();
    (*session.active().unwrap().doc).clone()
}

fn page() -> Value {
    json!({"printer":"test", "paper":[842,595], "printable":[20,10,780,540]})
}

#[test]
fn blank_and_erased_paper_cannot_go_to_a_printer() {
    let mut doc = white_paper();
    assert!(!has_ink(&doc));
    doc.layers[0].surface_mut().unwrap().write_pixel(63, 44, &[0., 0., 0., 1.]);
    assert!(has_ink(&doc));
    doc.layers[0].surface_mut().unwrap().write_pixel(63, 44, &[1.; 4]);
    assert!(!has_ink(&doc));
}

#[test]
fn all_four_corners_fit_the_driver_and_the_dry_run_matches_the_preview() {
    let mut doc = white_paper();
    for (x, y) in [(0, 0), (63, 0), (0, 44), (63, 44)] {
        doc.layers[0].surface_mut().unwrap().write_pixel(x, y, &[0., 0., 0., 1.]);
    }
    let (mut args, layout) = placement(&doc, &page()).unwrap();
    assert_eq!(args["copies"], 1);
    let (x, y, w, h) = layout.rect;
    let top = layout.paper.1 - y - h;
    assert!(x >= 20.0 && x + w <= 800.0 && top >= 10.0 && top + h <= 550.0);
    assert!((x + w / 2.0 - 410.0).abs() < 1e-6 && (top + h / 2.0 - 280.0).abs() < 1e-6);
    args["dryRun"] = json!(true);
    args["send"] = json!(false);
    let mut session = Session::new();
    session.add_document(doc, None);
    let result = session.execute("file.print", args).unwrap();
    assert_eq!(result["sent"], false);
    assert_eq!(result["imageRect"], json!([x, y, w, h]));
}

#[test]
fn no_fallback_to_letter_or_virtual_file_dialog() {
    let doc = white_paper();
    for (key, value) in [("paper", json!([792, 612])), ("printable", Value::Null), ("printer", json!("Microsoft Print to PDF"))] {
        let mut bad = page();
        bad[key] = value;
        assert!(placement(&doc, &bad).is_err());
    }
}

#[test]
fn waiting_during_cooldown_does_not_freeze_the_screen() {
    let mut state = PrintState::default();
    let now = Instant::now();
    state.lock.finish(now);
    state.phase = Phase::Waiting;
    assert!(!state.can_prepare(false, now));
    assert!(!state.can_prepare(true, now + Duration::from_secs(20)));
    assert!(state.can_prepare(false, now + Duration::from_secs(20)));
    state.back();
    assert!(!state.can_prepare(false, now + Duration::from_secs(20)));
}

#[test]
fn a_cancelled_preview_never_overwrites_a_later_request() {
    let worker = std::thread::spawn(|| Err("old"));
    let mut state = PrintState { phase: Phase::Preparing(worker), ..Default::default() };
    state.back();
    assert!(!state.is_open());
    state.phase = Phase::Waiting;
    assert!(matches!(state.cancelled.take().unwrap().join(), Ok(Err("old"))));
    state.poll();
    assert!(matches!(state.phase, Phase::Waiting));
}

#[test]
fn an_offline_printer_reports_failure_and_never_resubmits_on_poll() {
    let mut state = PrintState { phase: Phase::Sending(std::thread::spawn(|| Err(HELP))), ..Default::default() };
    while matches!(state.phase, Phase::Sending(_)) {
        state.poll();
        std::thread::yield_now();
    }
    assert!(matches!(state.phase, Phase::Message(HELP)));
    state.confirm();
    state.poll();
    assert!(matches!(state.phase, Phase::Message(HELP)));
    state.back();
    assert!(!state.is_open());
}
