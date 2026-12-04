use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::api_origin::origin_env;
use crate::bun;
use crate::rustup::real_rustup_env;

pub fn run(root: &Path, args: &[&str]) -> ExitCode {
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
