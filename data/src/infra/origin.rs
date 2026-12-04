use super::constants::{ORIGIN_SETTING, PREVIEW_OSES, PREVIEW_SETTING, PRODUCTION_TRUST, STAGING_ORIGIN, TRUST_SETTING};

fn named_in(env_file: &str) -> Option<&str> {
    setting_in(env_file, ORIGIN_SETTING)
}

pub fn setting_in<'a>(env_file: &'a str, name: &str) -> Option<&'a str> {
    env_file.lines().find_map(|line| {
        let value = line.trim_start().strip_prefix(name)?.trim_start().strip_prefix('=')?;
        let value = value.trim_start().split(|c: char| c.is_whitespace() || c == '#').next()?;
        Some(value.trim_matches(|c| c == '"' || c == '\'')).filter(|v| !v.is_empty())
    })
}

pub fn preview_refusal(preview: Option<&str>, trust: Option<&str>, os: Option<&str>) -> Option<String> {
    if preview != Some("1") {
        return None;
    }
    if trust == Some(PRODUCTION_TRUST) {
        return Some(format!(
            "{PREVIEW_SETTING}=1 is a local preview of the Rust sources: a release build ({TRUST_SETTING}={PRODUCTION_TRUST}) never takes it."
        ));
    }
    (!os.is_some_and(|os| PREVIEW_OSES.contains(&os))).then(|| {
        format!(
            "{PREVIEW_SETTING}=1 is for the web and Linux screen tests only (a Linux host built on a Mac is a macos build): a {} build (share, ios, a device) never takes it.",
            os.unwrap_or("native")
        )
    })
}

pub fn resolve_origin(set: Option<&str>, env_files: &[&str], trust: Option<&str>) -> Result<String, String> {
    let named = set.filter(|v| !v.is_empty()).or_else(|| env_files.iter().find_map(|f| named_in(f)));
    let origin = match named {
        Some(origin) => origin,
        None if trust == Some(PRODUCTION_TRUST) => {
            return Err(format!(
                "{ORIGIN_SETTING} is not set: a release build ({TRUST_SETTING}={PRODUCTION_TRUST}) names its server (README.md, PUSH_BOT_API_ORIGIN)."
            ))
        }
        None => STAGING_ORIGIN,
    };
    let host = origin.strip_prefix("https://").or_else(|| origin.strip_prefix("http://")).unwrap_or_default();
    if host.is_empty() || host.contains('/') {
        return Err(format!("{ORIGIN_SETTING}={origin} is not an origin: write it as https://host"));
    }
    Ok(origin.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRODUCTION: &str = super::super::constants::PUSH_BE_PRODUCTION;

    #[test]
    fn a_development_build_without_a_server_gets_staging() {
        assert_eq!(resolve_origin(None, &[], None).unwrap(), STAGING_ORIGIN);
        assert_eq!(resolve_origin(Some(""), &["OTHER=1\n"], Some("development")).unwrap(), STAGING_ORIGIN);
    }

    #[test]
    fn a_release_build_without_a_server_fails() {
        let error = resolve_origin(None, &["PUSH_BOT_API_ORIGIN=\n"], Some("production")).unwrap_err();
        assert!(error.contains("PUSH_BOT_API_ORIGIN is not set"), "{error}");
    }

    #[test]
    fn the_environment_wins_then_env_local_then_env() {
        let files = [
            "PUSH_BOT_API_ORIGIN=http://127.0.0.1:8787 # local\n",
            &format!("PUSH_BOT_API_ORIGIN={PRODUCTION}\n"),
        ];
        assert_eq!(resolve_origin(Some(PRODUCTION), &files, None).unwrap(), PRODUCTION);
        assert_eq!(resolve_origin(None, &files, Some("production")).unwrap(), "http://127.0.0.1:8787");
        assert_eq!(
            resolve_origin(None, &["", &format!("  PUSH_BOT_API_ORIGIN = \"{PRODUCTION}\"\n")], None).unwrap(),
            PRODUCTION
        );
    }

    #[test]
    fn a_value_that_is_not_an_origin_fails() {
        assert!(resolve_origin(Some("push-be.youngjoon568.workers.dev"), &[], None).is_err());
        assert!(resolve_origin(Some("https://push-be.youngjoon568.workers.dev/api/v1"), &[], None).is_err());
    }

    #[test]
    fn only_a_screen_test_build_outside_a_release_takes_the_rust_preview() {
        assert!(preview_refusal(Some("1"), Some("production"), Some("unknown")).is_some());
        assert!(preview_refusal(Some("1"), Some("production"), Some("linux")).is_some());
        assert!(preview_refusal(Some("1"), Some("development"), Some("ios")).is_some());
        assert!(preview_refusal(Some("1"), None, Some("android")).is_some());
        assert!(preview_refusal(Some("1"), None, None).is_some());
        assert_eq!(preview_refusal(Some("1"), Some("development"), Some("unknown")), None);
        assert_eq!(preview_refusal(Some("1"), None, Some("linux")), None);
        assert_eq!(preview_refusal(Some("1"), None, Some("macos")), None);
        assert_eq!(preview_refusal(None, Some("production"), Some("ios")), None);
    }

    #[test]
    fn a_setting_is_read_from_an_env_file_by_its_name() {
        assert_eq!(setting_in("PUSH_BOT_EAS_PROJECT_ID = \"abc\" # eas\n", "PUSH_BOT_EAS_PROJECT_ID"), Some("abc"));
        assert_eq!(setting_in("APNS_SANDBOX=\n", "APNS_SANDBOX"), None);
    }
}
