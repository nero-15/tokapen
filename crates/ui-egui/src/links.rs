//! tokapen: the Help menu and the desktop service never launch a browser.

use serde_json::{Value, json};

use crate::PhotocraftApp;

pub const TUTORIALS: &str = "https://getartcraft.com/tutorials";
pub const SMART_OBJECT_HELP: &str = "https://getartcraft.com/docs/photocraft/guides/paint-on-a-smart-object";

pub fn url_for(_id: &str) -> Option<&'static str> {
    None
}

pub fn open(app: &mut PhotocraftApp, _ctx: &egui::Context, _url: &str) -> Value {
    app.ui.status = "外部リンクは無効です。".into();
    json!({"opened": false})
}

/// The shortcut summary is saved locally. Do not hand arbitrary paths to a browser.
pub fn open_file(app: &mut PhotocraftApp, path: &str) {
    let summary = std::path::Path::new(path);
    if !summary.has_root()
        || path.starts_with("//")
        || path.starts_with(r"\\")
        || summary.extension().and_then(|ext| ext.to_str()).is_none_or(|ext| !ext.eq_ignore_ascii_case("htm"))
    {
        return;
    }
    // The native launcher does not install a browser service. A host may provide a local viewer.
    if let Some(viewer) = &app.services.open_url
        && let Err(error) = viewer(path)
    {
        app.ui.status = error;
    }
}

#[cfg(test)]
mod tokapen_tests {
    use super::*;

    #[test]
    fn no_link_reaches_the_platform_or_browser() {
        let services = crate::Services { open_url: Some(Box::new(|_| panic!("external link opened"))), ..Default::default() };
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), services);
        let ctx = app.ctx().clone();
        let mut output = ctx.run_ui(Default::default(), |_| {
            open(&mut app, &ctx, "https://example.invalid/");
            open_file(&mut app, "https://example.invalid/test.htm");
            open_file(&mut app, "//example.invalid/test.htm");
            open_file(&mut app, r"\\example.invalid\test.htm");
        });
        output.textures_delta.clear();
        assert!(!output.platform_output.commands.iter().any(|cmd| matches!(cmd, egui::OutputCommand::OpenUrl(_))));
        for id in ["help.website", "help.discord", "help.artcraftWebsite", "help.github", "help.reportIssue"] {
            assert!(url_for(id).is_none());
        }
    }
}
