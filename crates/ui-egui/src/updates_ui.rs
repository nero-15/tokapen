//! tokapen: never construct a PhotoCraft updater, including for manual checks.

use crate::PhotocraftApp;
use serde_json::Value;

#[derive(Default)]
pub(crate) struct Runtime {}

impl Runtime {
    pub(crate) fn available(&self) -> bool {
        false
    }
}

pub(crate) fn check(_app: &mut PhotocraftApp, _ctx: &egui::Context, _params: Value) -> Result<Value, String> {
    Err("tokapen では更新の確認を行いません。".into())
}

/// Answer the read-only command without creating an updater or doing any I/O.
pub(crate) fn status(app: &PhotocraftApp, params: &Value) -> Result<Value, String> {
    if !(params.is_null() || params.as_object().is_some_and(serde_json::Map::is_empty)) {
        return Err("updates.status takes no parameters".into());
    }
    Ok(serde_json::json!({
        "supported": app.updates_rt.available(),
        "currentVersion": photocraft_engine::build_info::VERSION,
        "result": {"status": "idle"},
    }))
}

pub(crate) fn tick(app: &mut PhotocraftApp) {
    app.ui.updates_open = false;
}

pub(crate) fn show(_app: &mut PhotocraftApp, _ctx: &egui::Context) {}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn status_message(_app: &PhotocraftApp) -> Option<String> {
    None
}

/// Keep the upstream snapshot example callable without offering an install.
#[cfg(not(target_arch = "wasm32"))]
pub fn preview_release(_app: &mut PhotocraftApp, _version: &str, _url: &str) {}

#[cfg(test)]
mod tokapen_tests {
    use super::*;

    #[test]
    fn update_checks_stay_disabled_even_with_an_imported_preference() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), crate::Services::default());
        let ctx = app.ctx().clone();
        for enabled in [true, false] {
            app.session.edit_prefs(|p| p.general.automatically_check_updates = enabled);
            tick(&mut app);
            assert!(!app.updates_rt.available());
            for params in [Value::Null, serde_json::json!({})] {
                let state = crate::menus::invoke(&mut app, &ctx, "updates.status", params).expect("read disabled updater status");
                assert_eq!(state["supported"], false);
                assert_eq!(state["currentVersion"], photocraft_engine::build_info::VERSION);
                assert_eq!(state["result"], serde_json::json!({"status": "idle"}));
            }
            assert!(crate::menus::invoke(&mut app, &ctx, "updates.status", serde_json::json!({"check": true})).is_err());
            assert!(check(&mut app, &ctx, Value::Null).is_err());
            assert!(!app.ui.updates_open);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            preview_release(&mut app, "99.0.0", "https://example.invalid");
            assert!(!app.updates_rt.available());
            assert!(!app.ui.updates_open);
        }
    }
}
