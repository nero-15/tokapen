//! tokapen: set an explicit Windows identity on both channels before creating any windows.

use std::sync::OnceLock;

#[derive(Clone, Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("{0}")]
    Configuration(String),
}

pub fn initialize(app_id: &str) -> Result<(), IdentityError> {
    configure(cfg!(windows), app_id, |id| {
        static RESULT: OnceLock<Result<(), String>> = OnceLock::new();
        RESULT
            .get_or_init(|| {
                #[cfg(windows)]
                {
                    winsafe::SetCurrentProcessExplicitAppUserModelID(id).map_err(|error| format!("cannot set the tokapen Windows identity: {error}"))?;
                    let actual = winsafe::GetCurrentProcessExplicitAppUserModelID()
                        .map_err(|error| format!("cannot read back the tokapen Windows identity: {error}"))?;
                    if actual != id {
                        return Err("the native Windows identity did not match the selected channel".into());
                    }
                    Ok(())
                }
                #[cfg(not(windows))]
                {
                    let _ = id;
                    Ok(())
                }
            })
            .clone()
    })
    .map_err(IdentityError::Configuration)
}

fn configure(windows: bool, app_id: &str, set: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
    if windows { set(app_id) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn non_windows_does_not_call_the_explicit_identity_api() {
        configure(false, "nightly-id", |_| panic!("only Windows needs an explicit identity")).unwrap();
    }

    #[test]
    fn stable_uses_its_own_application_identity_on_windows() {
        let id = photocraft_ui_egui::os_window::APP_ID;
        let applied = std::cell::Cell::new(false);
        configure(true, id, |name| {
            applied.set(name == "io.github.nero15.tokapen");
            Ok(())
        })
        .unwrap();
        assert!(applied.get());
    }

    #[test]
    fn nightly_applies_the_supplied_identity_once() {
        let calls = std::cell::Cell::new(0);
        configure(true, "nightly-id", |id| {
            assert_eq!(id, "nightly-id");
            calls.set(calls.get() + 1);
            Ok(())
        })
        .unwrap();
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn native_identity_failure_is_returned_instead_of_starting_a_window() {
        let started = std::cell::Cell::new(false);
        let result = configure(true, "nightly-id", |_| Err("native identity refused".into())).map(|()| started.set(true));
        assert_eq!(result.unwrap_err(), "native identity refused");
        assert!(!started.get());
    }
}
