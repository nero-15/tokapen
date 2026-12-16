//! Only plain primary input and the two history shortcuts reach the child workspace.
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
    let Some(state) = &mut app.tokapen else { return false };
    input.events.retain_mut(|e| match e {
        // egui resolves these requests only against a matching visible widget.
        // An assistive click does not synthesize a pointer hold at the adult gate.
        Event::AccessKitActionRequest(request) => {
            request.data.is_none() && matches!(request.action, egui::accesskit::Action::Focus | egui::accesskit::Action::Click)
        }
        Event::Text(_) | Event::Ime(_) if state.book.typing() => true,
        Event::Key { key: Key::Backspace | Key::Enter | Key::ArrowRight | Key::ArrowLeft, modifiers, .. } if state.book.typing() && modifiers.is_none() => true,
        Event::Key { key: Key::Escape, pressed: true, repeat: false, .. } => {
            state.studio.cancel = true;
            false
        }
        Event::Key { key, pressed: true, repeat: false, modifiers, .. }
            if modifiers.is_none() && matches!(key, Key::Enter | Key::Space | Key::Tab | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown) =>
        {
            if matches!(state.scene, Scene::Drawing)
                && state.studio.page == super::studio::Page::Draw
                && !state.printer.is_open()
                && !state.exporter.is_open()
                && !state.kit.magic_open
                && !state.kit.mixing()
                && !state.replay.active()
            {
                state.studio.key = Some(*key);
                false
            } else {
                !matches!(state.scene, Scene::Gate(_) | Scene::Adult { .. }) && !state.replay.active()
            }
        }
        Event::Key { key, pressed: true, repeat: false, modifiers, .. } if modifiers.ctrl && !modifiers.alt && !modifiers.shift => {
            if matches!(state.scene, Scene::Drawing)
                && state.studio.page == super::studio::Page::Draw
                && !state.replay.active()
                && !state.printer.is_open()
                && !state.exporter.is_open()
                && !state.kit.magic_open
                && !state.kit.mixing()
                && state.fill.is_none()
            {
                match key {
                    Key::Z => state.keys.push(Edit::Undo),
                    Key::Y => state.keys.push(Edit::Redo),
                    _ => {}
                }
            }
            false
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
        Event::PointerMoved(_) | Event::PointerGone | Event::WindowFocused(_) | Event::Touch { .. } | Event::MouseMoved(_) => true,
        _ => false,
    });
    true
}
