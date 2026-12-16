//! Synthetic, headless regression checks. The clock ends at egui's first
//! submitted frame containing a live or committed stroke. It does not include
//! display scan-out, physical pen sampling or GPU presentation.
#![cfg(test)]
use super::{filter, history, model::Pen, render, store::Store};
use crate::PhotocraftApp;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use serde_json::json;
use std::time::{Duration, Instant};

struct Rig {
    app: Box<PhotocraftApp>,
    time: f64,
    _dir: tempfile::TempDir,
}
impl Rig {
    fn new(pen: Pen) -> Self {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        let dir = tempfile::tempdir().unwrap();
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.store = Store::at(dir.path().join("art"));
        app.run("file.new", json!({"width":400,"height":400,"background":"white"})).unwrap();
        app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
        app.session.active_mut().unwrap().history.clear();
        state.kit.select(pen);
        state.resume(&mut app).unwrap();
        app.tokapen = Some(state);
        let mut rig = Self { app, time: 0., _dir: dir };
        rig.frame(vec![]);
        rig
    }
    fn frame(&mut self, events: Vec<Event>) -> Duration {
        self.time += 0.008;
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))), time: Some(self.time), events, ..Default::default() };
        let ctx = self.app.ctx().clone();
        let start = Instant::now();
        assert!(filter(&mut self.app, &mut input));
        let mut output = ctx.run_ui(input, |ui| {
            assert!(render(&mut self.app, ui));
        });
        let elapsed = start.elapsed();
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
        assert!(self.app.tokapen.as_ref().unwrap().error.is_none());
        elapsed
    }
    fn stroke(&mut self, path: &[Pos2], save: bool, record: bool) -> Duration {
        let screen = |v: Pos2| pos2(661., 410.) + (v - pos2(200., 200.)) * 1.75;
        let press = |v: Pos2, pressed| Event::PointerButton { pos: screen(v), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(screen(path[0]))]);
        if save {
            self.time += 3.5;
        }
        if record {
            self.app.tokapen.as_mut().unwrap().replay = Default::default();
        }
        let rev = self.app.session.active().unwrap().revision;
        let mut elapsed = Duration::ZERO;
        let mut submitted = false;
        let events = std::iter::once(press(path[0], true))
            .chain(path[1..].iter().map(|&v| Event::PointerMoved(screen(v))))
            .chain(std::iter::once(press(*path.last().unwrap(), false)));
        for event in events {
            let duration = self.frame(vec![event]);
            if !submitted {
                elapsed += duration;
                submitted = self.app.live_stroke.is_some() || self.app.session.active().unwrap().revision != rev;
            }
        }
        assert!(submitted);
        elapsed
    }
}

#[test]
fn synthetic_dot_fast_curve_and_traverse_cover_the_path_in_one_undo() {
    let dot = vec![pos2(100., 180.)];
    let curve = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.;
            pos2(54. + 292. * t, 200. + 94. * (std::f32::consts::TAU * t).sin())
        })
        .collect();
    let line = vec![pos2(22., 127.), pos2(378., 127.)];
    for path in [dot, curve, line] {
        for pen in [Pen::Ink, Pen::Spray, Pen::Mirror] {
            let mut rig = Rig::new(pen);
            rig.stroke(&path, false, false);
            let st = rig.app.session.active().unwrap();
            let surface = st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap();
            let mut pixels = vec![[0; 4]; 400 * 400];
            surface.read_rgba8_into(photocraft_doc::Rect::new(0, 0, 400, 400), &mut pixels);
            // Individual spray particles intentionally have gaps and jitter.
            let reach = if pen == Pen::Spray { 68 } else { 13 };
            let covered = |q: Pos2| {
                let (x, y) = (q.x.round() as i32, q.y.round() as i32);
                ((y - reach).max(0)..=(y + reach).min(399)).any(|j| ((x - reach).max(0)..=(x + reach).min(399)).any(|i| pixels[(j * 400 + i) as usize][3] > 0))
            };
            let check = |q: Pos2| {
                assert!(covered(q), "{pen:?} missed the synthetic stroke");
                if pen == Pen::Mirror {
                    assert!(covered(pos2(400. - q.x, q.y)));
                }
            };
            check(path[0]);
            for edge in path.windows(2) {
                for i in 1..=48 {
                    check(edge[0] + (edge[1] - edge[0]) * (i as f32 / 48.));
                }
            }
            assert!(st.history.can_undo());
            history(&mut rig.app, false);
            let st = rig.app.session.active().unwrap();
            assert!(!st.history.can_undo());
            st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap().read_rgba8_into(photocraft_doc::Rect::new(0, 0, 400, 400), &mut pixels);
            assert!(pixels.iter().all(|p| p[3] == 0));
        }
    }
}

fn report(name: &str, mut values: Vec<Duration>) -> [Duration; 2] {
    values.sort_unstable();
    let metrics = [50, 95].map(|p| values[(values.len() * p).div_ceil(100) - 1]);
    eprintln!("synthetic input → egui submission {name} n={} median={:?} p95={:?}", values.len(), metrics[0], metrics[1]);
    metrics
}

// There is no previous release benchmark. Use this process's warm control,
// with fixed scheduler slack and a separate ceiling for synchronous saves.
fn in_budget(control: [Duration; 2], measured: [Duration; 2], save: bool) -> bool {
    let slack = if save { [200, 600] } else { [45, 160] };
    (0..2).all(|i| measured[i] <= control[i] * 4 + Duration::from_millis(slack[i]))
}

#[test]
fn timing_guard_detects_a_synthetic_regression() {
    let control = [Duration::from_millis(4); 2];
    assert!(in_budget(control, control, false));
    assert!(!in_budget(control, [Duration::from_secs(2); 2], true));
}

#[test]
fn first_submission_latency_by_workload() {
    const N: usize = 20;
    let path = |i: usize| [pos2(100., 30. + i as f32 * 16.), pos2(138., 30. + i as f32 * 16.)];
    let mut rig = Rig::new(Pen::Ink);
    let control = report("warm control", (0..N).map(|i| rig.stroke(&path(i), false, false)).collect());
    for (name, save, record) in [("first", false, false), ("continuous", false, false), ("autosave", true, false), ("replay capture", false, true)] {
        let mut values = Vec::new();
        let mut rig = Rig::new(Pen::Ink);
        if save {
            rig.stroke(&path(N), false, false);
        }
        for i in 0..N {
            if name == "first" && i != 0 {
                rig = Rig::new(Pen::Ink);
            }
            values.push(rig.stroke(&path(i), save, record));
            if save {
                // A new pen-down at 3.5s must beat the idle checkpoint. Leave
                // the document idle after release and verify it really saves.
                if i == 0 {
                    assert!(rig.app.session.active().unwrap().path.is_none());
                }
                rig.frame(vec![]);
                rig.time += 3.5;
                rig.frame(vec![]);
                let active = rig.app.session.active().unwrap();
                assert!(active.path.is_some() && !active.is_dirty());
            }
        }
        let measured = report(name, values);
        assert!(in_budget(control, measured, save), "{name} exceeded the same-run time budget");
    }
}

#[test]
fn tufts_and_foam_keep_placement_after_undo_reopen_and_flatten() {
    use super::export::image;
    for pen in [Pen::Grass, Pen::Fur, Pen::Foam] {
        let mut rig = Rig::new(pen);
        rig.stroke(&[pos2(24., 130.), pos2(165., 240.), pos2(355., 80.)], false, false);
        let session = &mut rig.app.session;
        let before = image::render(&session.active().unwrap().doc).unwrap();
        assert!(session.undo());
        assert!(!session.active().unwrap().history.can_undo());
        assert!(session.redo());
        let bytes = photocraft_format::save_to_bytes(&session.active().unwrap().doc, &Default::default()).unwrap();
        let reopened = photocraft_format::load_from_bytes(&bytes).unwrap();
        assert!(image::render(&reopened).unwrap().data == before.data);
    }
}
