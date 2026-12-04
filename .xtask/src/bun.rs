use std::env;

pub fn path() -> String {
    env::var("npm_execpath")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "bun".into())
}
