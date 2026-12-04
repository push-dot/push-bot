use std::path::Path;
use std::process::{Command, ExitCode};

use crate::bun;
use crate::rustup::real_rustup_env;

fn step(env: &crate::rustup::Env, command: &str, args: &[&str], cwd: &Path) -> bool {
    Command::new(command)
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .envs(env)
        .status()
        .is_ok_and(|s| s.success())
}

pub fn run(root: &Path) -> ExitCode {
    let env = match real_rustup_env() {
        Ok(env) => env,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let bun = bun::path();
    let data = root.join("data");
    let xtask = root.join(".xtask");
    let comments = root.join(".contract-comments");
    let steps: [(&str, &[&str], &Path); 7] = [
        (bun.as_str(), &["exact.mjs", "lock"], root),
        ("cargo", &["fmt", "--check"], &data),
        ("cargo", &["test"], &data),
        ("cargo", &["fmt", "--check"], &xtask),
        ("cargo", &["test"], &xtask),
        ("cargo", &["fmt", "--check"], &comments),
        ("cargo", &["test"], &comments),
    ];
    for (command, args, cwd) in steps {
        if !step(&env, command, args, cwd) {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
