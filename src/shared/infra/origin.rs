use super::constants::{ORIGIN_SETTING, PRODUCTION_TRUST, PUSH_BE_PRODUCTION, SHORT_ORIGIN_SETTING, STAGING_ORIGIN, TRUST_SETTING};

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

pub fn draft_host(value: Option<&str>, trust: Option<&str>, origin: &str) -> String {
    if trust == Some(PRODUCTION_TRUST) || origin == PUSH_BE_PRODUCTION {
        return String::new();
    }
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return String::new();
    };
    if bare_host(value) {
        value.to_string()
    } else {
        String::new()
    }
}

fn bare_host(value: &str) -> bool {
    value.contains('.')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.'))
}

pub fn short_origin(value: Option<&str>, trust: Option<&str>) -> Result<String, String> {
    let value = value.unwrap_or_default();
    if value.is_empty() || trust == Some(PRODUCTION_TRUST) {
        return Ok(String::new());
    }
    if value.strip_prefix("https://").is_some_and(bare_host) {
        Ok(value.to_string())
    } else {
        Err(format!(
            "{SHORT_ORIGIN_SETTING} is not an origin: write it as https://host with nothing after the host"
        ))
    }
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
    fn a_development_build_takes_a_bare_draft_host_and_production_drops_it() {
        assert_eq!(draft_host(Some("draft.example.com"), Some("development"), STAGING_ORIGIN), "draft.example.com");
        assert_eq!(draft_host(Some("draft.example.com"), None, STAGING_ORIGIN), "draft.example.com");
        assert_eq!(draft_host(Some("draft.example.com"), Some(PRODUCTION_TRUST), STAGING_ORIGIN), "");
        assert_eq!(draft_host(Some("draft.example.com"), Some("development"), PRODUCTION), "");
        assert_eq!(draft_host(Some("https://draft.example.com"), None, STAGING_ORIGIN), "");
        assert_eq!(draft_host(Some("*.example.com"), None, STAGING_ORIGIN), "");
        assert_eq!(draft_host(Some(""), None, STAGING_ORIGIN), "");
        assert_eq!(draft_host(None, None, STAGING_ORIGIN), "");
    }

    #[test]
    fn a_short_origin_is_https_and_a_host_and_nothing_else() {
        assert_eq!(short_origin(None, None).unwrap(), "");
        assert_eq!(short_origin(Some(""), Some("development")).unwrap(), "");
        assert_eq!(short_origin(Some("https://short.example"), None).unwrap(), "https://short.example");
        for value in [
            "short.example",
            "http://short.example",
            "https://short.example/",
            "https://short.example/api",
            "https://short.example?a=1",
            "https://user@short.example",
            "https://",
        ] {
            let error = short_origin(Some(value), None).unwrap_err();
            assert!(error.contains(SHORT_ORIGIN_SETTING) && !error.contains("short.example"), "{error}");
        }
    }

    #[test]
    fn production_trust_makes_the_short_origin_empty() {
        assert_eq!(short_origin(Some("https://short.example"), Some(PRODUCTION_TRUST)).unwrap(), "");
        assert_eq!(short_origin(Some("not an origin"), Some(PRODUCTION_TRUST)).unwrap(), "");
    }

    #[test]
    fn a_setting_is_read_from_an_env_file_by_its_name() {
        assert_eq!(setting_in("PUSH_BOT_EAS_PROJECT_ID = \"abc\" # eas\n", "PUSH_BOT_EAS_PROJECT_ID"), Some("abc"));
        assert_eq!(setting_in("APNS_SANDBOX=\n", "APNS_SANDBOX"), None);
    }
}
