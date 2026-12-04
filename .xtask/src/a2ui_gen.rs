use std::path::Path;
use std::process::{Command, ExitCode};

use crate::rustup::real_rustup_env;

pub fn run(root: &Path, write: bool) -> ExitCode {
    let env = match real_rustup_env() {
        Ok(env) => env,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let mut cargo = Command::new("cargo");
    cargo
        .args(["test", "--lib", "domain::a2ui::tests::gen"])
        .current_dir(root.join("data"))
        .env_clear()
        .envs(&env);
    if write {
        cargo.env("A2UI_GEN_WRITE", "1");
    }
    match cargo.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
