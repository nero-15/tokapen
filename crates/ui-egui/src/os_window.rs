//! The app id every tokapen OS window carries: the main window (`main.rs`), the runtime's
//! windows (`InstallSpec::app_id`) and the extra windows built with [`builder`], so docks show
//! the tokapen icon on them and Wayland compositors' window rules can match them (Hyprland's
//! `class:`, #6697). Without one the app id is empty.

use craft::window::policy::{Decision, Frame, Os};

/// tokapen: distinct from the upstream app even when both are running.
pub const APP_ID: &str = "io.github.nero15.tokapen";
/// tokapen: the Flatpak ID shared with the launch profile, distinct from the native window ID.
pub const NIGHTLY_PACKAGE_ID: &str = "io.github.nero15.tokapen.nightly";

/// Immutable startup identity. The desktop selects it before any UI/runtime service is created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchIdentity {
    Stable,
    NightlyV1,
}

static IDENTITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn select_identity(identity: LaunchIdentity) -> Result<(), String> {
    let value = match identity {
        LaunchIdentity::Stable => 1,
        LaunchIdentity::NightlyV1 => 2,
    };
    IDENTITY
        .compare_exchange(0, value, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| "the window launch identity was already selected".into())
}

/// The identity explicitly selected by the native launcher. Harnesses have no launch identity.
pub(crate) fn selected_identity() -> Option<LaunchIdentity> {
    match IDENTITY.load(std::sync::atomic::Ordering::Acquire) {
        1 => Some(LaunchIdentity::Stable),
        2 => Some(LaunchIdentity::NightlyV1),
        _ => None,
    }
}

pub fn identity() -> LaunchIdentity {
    selected_identity().unwrap_or(LaunchIdentity::Stable)
}

pub const fn id_for(identity: LaunchIdentity) -> &'static str {
    match identity {
        LaunchIdentity::Stable => APP_ID,
        LaunchIdentity::NightlyV1 => "io.github.nero15.tokapen.nightly-v1",
    }
}

// Flatpak exports desktop entries under its fixed application ID, and the compositor
// needs the matching ID for each window. This only changes the display identifier;
// profile selection and stable service eligibility still use LaunchIdentity.
fn id_for_container(identity: LaunchIdentity, flatpak_id: Option<&str>) -> &'static str {
    if identity == LaunchIdentity::NightlyV1 && flatpak_id == Some(NIGHTLY_PACKAGE_ID) { NIGHTLY_PACKAGE_ID } else { id_for(identity) }
}

pub fn app_id() -> &'static str {
    let launch = identity();
    if cfg!(target_os = "linux") && launch == LaunchIdentity::NightlyV1 {
        id_for_container(launch, std::env::var("FLATPAK_ID").ok().as_deref())
    } else {
        id_for(launch)
    }
}

pub const fn name_for(identity: LaunchIdentity) -> &'static str {
    match identity {
        LaunchIdentity::Stable => "tokapen",
        LaunchIdentity::NightlyV1 => "tokapen Nightly",
    }
}

pub const fn stable_services_for(identity: LaunchIdentity) -> bool {
    matches!(identity, LaunchIdentity::Stable)
}

pub fn stable_services_allowed() -> bool {
    stable_services_for(identity())
}

/// Keep the native viewport and the studio runtime on the same frame for the whole session.
/// The child canvas skips the studio shell that normally draws integrated captions.
pub fn launch_frame(mut decision: Decision, os: Os, child_launch: bool) -> Decision {
    if child_launch && os == Os::Windows {
        decision.frame = Frame::Native;
        decision.overridden = Some(false);
    }
    decision
}

pub(crate) fn child_fullscreen(os: Os) -> bool {
    os != Os::Windows
}

/// A builder for an extra OS window, carrying [`APP_ID`].
pub fn builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default().with_app_id(app_id())
}

#[cfg(test)]
mod tests {
    use craft::window::policy::{self, Backend, Desktop, DesktopKind, Frame, Os, Runtime, TitleBarPref, WindowKind};

    #[test]
    fn tokapen_windows_child_keeps_native_controls_even_with_a_custom_frame_override() {
        let desktop = Desktop { kind: DesktopKind::Other, ssd: None, gtk_theme: None, icon_theme: None };
        for forced in [None, Some("app")] {
            let decision = policy::decide(Os::Windows, Runtime::Native, Backend::from_env(), &desktop, WindowKind::Main, TitleBarPref::Integrated, forced);
            assert!(matches!(decision.frame, Frame::Integrated(_)));
            assert_eq!(super::launch_frame(decision.clone(), Os::Windows, false), decision);
            let child = super::launch_frame(decision, Os::Windows, true);
            assert_eq!(child.frame, Frame::Native);
            assert_eq!(child.overridden, Some(false));
            assert_eq!(policy::apply(Default::default(), &child.frame).decorations, Some(true));
        }
    }

    #[test]
    fn tokapen_windows_keeps_the_title_bar_on_each_child_entry() {
        assert!(!super::child_fullscreen(Os::Windows));
        assert!(super::child_fullscreen(Os::Mac));
        assert!(super::child_fullscreen(Os::Linux));
    }

    #[test]
    fn extra_windows_carry_the_app_id() {
        assert_eq!(super::builder().app_id.as_deref(), Some("io.github.nero15.tokapen"));
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    #[test]
    fn nightly_flatpak_window_matches_exported_desktop_id() {
        let nightly_flatpak = Some("io.github.nero15.tokapen.nightly");
        assert_eq!(id_for_container(LaunchIdentity::NightlyV1, nightly_flatpak), "io.github.nero15.tokapen.nightly");
        for other in [None, Some(APP_ID), Some("ai.storyteller.photocraft.nightly")] {
            assert_eq!(id_for_container(LaunchIdentity::NightlyV1, other), "io.github.nero15.tokapen.nightly-v1");
        }
        assert_eq!(id_for_container(LaunchIdentity::Stable, nightly_flatpak), APP_ID);
    }

    #[test]
    fn nightly_identity_is_distinct_and_never_enables_stable_services() {
        assert_eq!(id_for(LaunchIdentity::Stable), APP_ID);
        assert_ne!(id_for(LaunchIdentity::NightlyV1), APP_ID);
        assert!(stable_services_for(LaunchIdentity::Stable));
        assert!(!stable_services_for(LaunchIdentity::NightlyV1));
    }
}
