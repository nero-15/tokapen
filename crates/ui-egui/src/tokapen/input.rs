//! Whitelist child actions before egui can deliver raw events to the desktop shell.
use super::Scene;
use crate::PhotocraftApp;
use egui::{Event, Key, Modifiers, PointerButton};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Edit {
    Undo,
    Redo,
}

pub(crate) fn filter(app: &mut PhotocraftApp, input: &mut egui::RawInput) -> bool {
    // Before egui dispatches the first event after sleep, discard the stale
    // gesture. The logic pass will restore the child's gallery.
    if let (Some(state), Some(time)) = (app.tokapen.as_ref(), input.time)
        && state.adult_expired(time)
    {
        input.events.clear();
        input.dropped_files.clear();
        input.hovered_files.clear();
        return true;
    }
    if !app.child_canvas {
        return false;
    }
    input.dropped_files.clear();
    input.hovered_files.clear();
    if app.ctx().input(|i| i.modifiers.any()) {
        input.events.push(Event::ModifiersChanged(Modifiers::NONE));
    }
    use super::studio::Page;
    let (mut pointer, pressed) = app.ctx().input(|i| (i.pointer.hover_pos(), i.pointer.primary_down()));
    let Some(state) = &mut app.tokapen else { return false };
    let drawing = matches!(state.scene, Scene::Drawing)
        && state.studio.page == Page::Draw
        && !state.printer.is_open()
        && !state.exporter.is_open()
        && !state.kit.magic_open
        && !state.kit.mixing()
        && !state.replay.active();
    let typing = state.book.typing() || state.exporter.typing() || state.studio.page == Page::Menu || matches!(state.scene, Scene::Gallery);
    // The first down event has not reached egui yet. A shortcut in the
    // same batch must not change a pen, undo, or open a dialog.
    let contact = pressed
        || app.live_stroke.is_some()
        || state.fill.is_some()
        || state.kit.studio.active()
        || input.events.iter().any(|e| {
            matches!(
                e,
                Event::PointerButton { button: PointerButton::Primary, pressed: true, .. }
                    | Event::Touch { phase: egui::TouchPhase::Start | egui::TouchPhase::Move, .. }
            )
        });
    // A committed Japanese word can arrive in the same batch as Enter.
    let ime = state.studio.composing || input.events.iter().any(|e| matches!(e, Event::Ime(_)));
    let idle = drawing && !contact && !ime && !typing;
    let scroll = matches!(state.scene, Scene::Gallery | Scene::Album)
        || matches!(state.studio.page, Page::Menu | Page::Library | Page::Keys)
        || state.exporter.is_open();
    if !typing {
        state.studio.composing = false;
    }
    // Some keyboard layouts report only the committed character for '?'. A
    // physical key (including auto-repeat) always takes precedence.
    let text_help = idle && !input.events.iter().any(|event| matches!(event, Event::Key { key: Key::Questionmark | Key::Slash, .. }));
    input.events.retain_mut(|e| {
        // The raw hook runs before egui labels held keys as repeats. Retain
        // the latch across modal transitions until the physical key comes up.
        if let Event::Key { key: key @ (Key::Enter | Key::Space), pressed, .. } = e {
            let slot = usize::from(*key == Key::Space);
            if std::mem::replace(&mut state.studio.accept_held[slot], *pressed) && *pressed {
                return false;
            }
        }
        match e {
            // egui resolves these requests only against a matching visible widget.
            // An assistive click does not synthesize a pointer hold at the adult gate.
            Event::AccessKitActionRequest(request) => {
                request.data.is_none() && matches!(request.action, egui::accesskit::Action::Focus | egui::accesskit::Action::Click)
            }
            Event::Ime(event) => {
                state.studio.composing = typing && matches!(event,egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                typing
            }
            Event::Text(_) if typing => true,
            Event::Text(text) if text_help && text == "?" => {
                state.studio.queued.push_back((Key::Questionmark, false));
                false
            }
            Event::Key { key: Key::Enter | Key::Space, repeat: true, .. } => false,
            Event::Key { key: Key::Enter | Key::Space, .. } if ime => false,
            Event::Key { key: Key::Backspace | Key::Enter | Key::ArrowRight | Key::ArrowLeft | Key::Delete | Key::Home | Key::End, modifiers, .. }
                if typing && modifiers.is_none() =>
            {
                true
            }
            Event::Key { key: Key::Escape, pressed: true, repeat: false, .. } => {
                if ime {
                    return typing;
                }
                state.studio.cancel = true;
                false
            }
            Event::Key { key, pressed: true, repeat: false, modifiers, .. } => {
                let plain = modifiers.is_none();
                let shift = modifiers.shift && !modifiers.ctrl && !modifiers.command && !modifiers.mac_cmd && !modifiers.alt;
                let command = (modifiers.command || modifiers.ctrl || modifiers.mac_cmd) && !modifiers.alt;
                let navigate = (plain && matches!(key, Key::Enter | Key::Space | Key::Tab | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown))
                    || (shift && *key == Key::Tab);
                if idle {
                    let mut key = *key;
                    if shift && key == Key::Slash {
                        key = Key::Questionmark;
                    }
                    if command && key == Key::Z {
                        state.keys.push(if modifiers.shift { Edit::Redo } else { Edit::Undo });
                    } else if command && !modifiers.shift && key == Key::Y {
                        state.keys.push(Edit::Redo);
                    } else if navigate
                        || (plain && matches!(key, Key::Num1 | Key::Num2 | Key::Num3))
                        || ((plain || shift) && key == Key::Questionmark)
                        || (command && !modifiers.shift && key == Key::K)
                    {
                        state.studio.queued.push_back((key, shift));
                    }
                    false
                } else {
                    navigate && !drawing && !contact && !ime && !matches!(state.scene, Scene::Gate(_) | Scene::Adult { .. }) && !state.replay.active()
                }
            }
            Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.is_none() => {
                if idle && !state.kit.focused && !state.kit.hide_tools && state.kit.rail.zip(pointer).is_some_and(|(r, p)| r.contains(p)) {
                    let factor = match unit {
                        egui::MouseWheelUnit::Point => 1.,
                        egui::MouseWheelUnit::Line => 36.,
                        egui::MouseWheelUnit::Page => 360.,
                    };
                    state.kit.scroll -= delta.y * factor;
                }
                scroll
            }
            Event::PointerMoved(p) => {
                pointer = Some(*p);
                true
            }
            Event::PointerGone => {
                pointer = None;
                true
            }
            Event::PointerButton { button, modifiers, .. } => {
                *modifiers = Modifiers::NONE;
                *button == PointerButton::Primary
            }
            Event::ModifiersChanged(modifiers) => {
                *modifiers = Modifiers::NONE;
                true
            }
            Event::WindowFocused(true) => {
                state.fullscreen = false;
                true
            }
            Event::WindowFocused(false) => {
                state.studio.accept_held = [false; 2];
                state.studio.composing = false;
                true
            }
            Event::Touch { .. } | Event::MouseMoved(_) => true,
            _ => false,
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Tool;
    use crate::tokapen::studio::Page;

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, modifiers, physical_key: None, pressed: true, repeat: false }
    }

    fn send(app: &mut PhotocraftApp, events: Vec<Event>) -> Vec<Event> {
        let mut raw = egui::RawInput { events, ..Default::default() };
        assert!(filter(app, &mut raw));
        raw.events
    }

    #[test]
    fn child_shortcuts_never_reach_the_desktop_tool_or_a_confirmation() {
        for tool in [Tool::MixerBrush, Tool::Gradient] {
            let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
            app.ui.tool = tool;
            app.enable_tokapen();
            app.tokapen.as_mut().unwrap().scene = Scene::Drawing;
            let events = || [Key::Num1, Key::Num2, Key::Num3, Key::Enter].map(|k| key(k, Modifiers::NONE)).to_vec();
            assert!(send(&mut app, events()).is_empty());
            let state = app.tokapen.as_mut().unwrap();
            assert_eq!(state.studio.queued.len(), 4);
            state.studio.queued.clear();
            state.scene = Scene::Erase;
            assert!(send(&mut app, events()).is_empty(), "a held Enter must not confirm the newly opened dialog");
            let release = Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
            send(&mut app, vec![release]);
            assert!(matches!(send(&mut app, events()).as_slice(), [Event::Key { key: Key::Enter, .. }]));
            assert!(app.tokapen.as_ref().unwrap().studio.queued.is_empty());
            assert_eq!(app.ui.tool, tool);
        }
    }

    #[test]
    fn help_and_search_are_ordered_but_do_not_leak_from_ime_or_auto_repeat() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        app.tokapen.as_mut().unwrap().scene = Scene::Drawing;
        let mut repeated = key(Key::Enter, Modifiers::NONE);
        if let Event::Key { repeat, .. } = &mut repeated {
            *repeat = true;
        }
        assert!(send(&mut app, vec![key(Key::Slash, Modifiers::SHIFT), Event::Text("?".into()), repeated.clone(), key(Key::K, Modifiers::CTRL)]).is_empty());
        assert!(send(&mut app, vec![Event::Text("?".into())]).is_empty());
        let state = app.tokapen.as_mut().unwrap();
        assert_eq!(state.studio.queued.drain(..).map(|q| q.0).collect::<Vec<_>>(), [Key::Questionmark, Key::K, Key::Questionmark]);
        state.studio.page = Page::Menu;
        let input = send(
            &mut app,
            vec![Event::Ime(egui::ImeEvent::Preedit { text: "し".into(), active_range_chars: None }), key(Key::Questionmark, Modifiers::NONE), repeated],
        );
        assert_eq!(input.len(), 1);
        assert!(app.tokapen.as_ref().unwrap().studio.composing);
        let input = send(&mut app, vec![key(Key::Enter, Modifiers::NONE), Event::Ime(egui::ImeEvent::Commit("紙".into()))]);
        assert!(matches!(input.as_slice(), [Event::Ime(egui::ImeEvent::Commit(_))]));
        let state = app.tokapen.as_ref().unwrap();
        assert!(!state.studio.composing);
        assert!(state.studio.queued.is_empty());
    }
}
