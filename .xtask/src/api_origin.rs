use crate::rustup::Env;

pub const NAME: &str = "PUSH_BOT_API_ORIGIN";
pub const STAGING_ORIGIN: &str = "https://push-be-staging.youngjoon568.workers.dev";
const TRUST: &str = "EXACT_UPDATE_TRUST";
const RELEASE_VERBS: &[&str] = &["deploy", "push", "release"];
const RELEASE_FLAGS: &[&str] = &[
    "--release",
    "--archive",
    "--distribution",
    "--bundle",
    "--appstore",
];

pub fn is_release_build(args: &[&str], env: &Env) -> bool {
    RELEASE_VERBS.contains(&args.first().copied().unwrap_or(""))
        || args.iter().any(|a| RELEASE_FLAGS.contains(a))
        || env.get(TRUST).map(String::as_str) == Some("production")
}

fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn named_in(env_file: &str) -> bool {
    env_file.split(['\n', '\r']).any(|line| {
        let rest = line.trim_start_matches(blank);
        let Some(rest) = rest.strip_prefix(NAME) else {
            return false;
        };
        let Some(rest) = rest.trim_start_matches(blank).strip_prefix('=') else {
            return false;
        };
        rest.trim_start_matches(blank)
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace() && c != '#')
    })
}

pub fn origin_env(args: &[&str], env: &Env, env_files: &[String]) -> Result<Env, String> {
    if env.get(NAME).is_some_and(|v| !v.is_empty()) || env_files.iter().any(|f| named_in(f)) {
        return Ok(env.clone());
    }
    if is_release_build(args, env) {
        return Err(format!(
            "{NAME} is not set: a release build names its server (README.md, PUSH_BOT_API_ORIGIN)."
        ));
    }
    let mut out = env.clone();
    out.insert(NAME.into(), STAGING_ORIGIN.into());
    Ok(out)
}
