use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::api_origin::origin_env;
use crate::bun;
use crate::rustup::real_rustup_env;
use crate::setup::pinned_commit;

fn stale_checkout(pinned: &str, head: &str, chosen: bool) -> Option<String> {
    (!chosen && !head.is_empty() && head != pinned)
        .then(|| format!(".exact/checkout is not Exact {pinned}: run bun run setup"))
}

fn checkout_head(root: &Path) -> String {
    Command::new("git")
        .args(["-C", ".exact/checkout", "rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn run(root: &Path, args: &[&str]) -> ExitCode {
    let chosen = ["EXACT", "EXACT2", "EXACT_REF"]
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    let pinned = fs::read_to_string(root.join("exact.mjs"))
        .ok()
        .and_then(|launcher| pinned_commit(&launcher).ok());
    if let Some(line) = pinned.and_then(|p| stale_checkout(&p, &checkout_head(root), chosen)) {
        eprintln!("{line}");
        return ExitCode::FAILURE;
    }
    let env_files: Vec<String> = [".env.local", ".env"]
        .iter()
        .filter_map(|f| fs::read_to_string(root.join(f)).ok())
        .collect();
    let env = match real_rustup_env().and_then(|rustup| origin_env(args, &rustup, &env_files)) {
        Ok(env) => env,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let status = Command::new(bun::path())
        .arg("exact.mjs")
        .args(args)
        .current_dir(root)
        .env_clear()
        .envs(&env)
        .status();
    match status {
        Ok(s) => s
            .code()
            .map(|c| ExitCode::from(c as u8))
            .unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            eprintln!("bun exact.mjs: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stale_checkout;

    #[test]
    fn only_a_checkout_of_another_commit_nobody_chose_stops_the_build() {
        assert_eq!(
            stale_checkout("new", "old", false).as_deref(),
            Some(".exact/checkout is not Exact new: run bun run setup")
        );
        assert_eq!(stale_checkout("new", "new", false), None);
        assert_eq!(stale_checkout("new", "old", true), None);
        assert_eq!(stale_checkout("new", "", false), None);
    }
}
