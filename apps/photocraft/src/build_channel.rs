//! The build-time nightly identity shared by the build script and its pure regression tests.
pub fn is_nightly_version(version: &str) -> bool {
    let Some((base, suffix)) = version.split_once("-nightly.") else { return false };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let base: Vec<_> = base.split('.').collect();
    let parts: Vec<_> = suffix.split('.').collect();
    base.len() == 3
        && base.iter().all(|s| digits(s))
        && parts.len() == 4
        && parts[0].len() == 8
        && digits(parts[0])
        && digits(parts[1])
        && digits(parts[2])
        && parts[3].strip_prefix('g').is_some_and(|sha| sha.len() == 12 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}
/// tokapen: the four unsigned 16-bit fields in Windows VERSIONINFO.
pub fn windows_version(version: &str) -> Option<u64> {
    fn component(text: &str) -> Option<u64> {
        let value = text.parse::<u16>().ok()?;
        (value.to_string() == text).then_some(u64::from(value))
    }
    let (base, candidate) = match version.split_once("-rc.") {
        Some((base, rc)) => (base, component(rc).filter(|n| *n > 0)?),
        None => (version, 0),
    };
    let mut fields = base.split('.');
    let number = component(fields.next()?)? << 48 | component(fields.next()?)? << 32 | component(fields.next()?)? << 16 | candidate;
    fields.next().is_none().then_some(number)
}

pub fn windows_icon_path(nightly: bool) -> &'static str {
    if nightly { "../../assets/app-icon/photocraft-nightly.ico" } else { "../../assets/app-icon/photocraft.ico" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokapen_windows_resources_accept_only_numeric_versions_and_candidates() {
        assert_eq!(windows_version("1.0.0-rc.1"), Some(0x0001_0000_0000_0001));
        assert_eq!(windows_version("2.3.4"), Some(0x0002_0003_0004_0000));
        for invalid in ["1.0", "1.2.3-rc.0", "01.0.0", "1.2.3-rc.65536", "1.2.3\n", "1.2.3.4", "1.2.3-dev"] {
            assert_eq!(windows_version(invalid), None);
        }
    }

    #[test]
    fn windows_resource_uses_the_flavor_specific_icon_without_changing_stable() {
        assert_eq!(windows_icon_path(false), "../../assets/app-icon/photocraft.ico");
        assert_eq!(windows_icon_path(true), "../../assets/app-icon/photocraft-nightly.ico");
    }

    #[test]
    fn explicit_feed_identity_is_required_for_a_nightly_build() {
        assert!(is_nightly_version("0.23.1-nightly.20261120.17.1.gabcdef012345"));
        for invalid in [
            "",
            "0.23.1",
            "0.23.1-nightly",
            "0.23.1-nightly.20261120",
            "0.23.1-nightly.20261120.17.1.gABCDEF012345",
            "0.23.1-nightly.20261120.17.1.gabcdef012345\n",
        ] {
            assert!(!is_nightly_version(invalid), "{invalid:?}");
        }
    }
    #[test]
    fn version_cannot_inject_a_path_or_an_extra_build_directive() {
        for invalid in [
            "../0.23.1-nightly.20261120.1.1.gabcdef012345",
            "0.23.1-nightly.20261120.1.1.gabcdef012345/other",
            "0.23.1-nightly.20261120.1.1.gabcdef012345\ncargo:rustc-cfg=other",
        ] {
            assert!(!is_nightly_version(invalid));
        }
    }
}
