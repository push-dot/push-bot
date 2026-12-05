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
        .args(["test", "--lib", "features::a2ui::tests::gen"])
        .current_dir(root.join("src"))
        .env_clear()
        .envs(&env);
    if write {
        cargo.env("A2UI_GEN_WRITE", "1");
    }
    match cargo.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            print!("{stdout}");
            eprint!("{}", String::from_utf8_lossy(&out.stderr));
            if !out.status.success() {
                return ExitCode::FAILURE;
            }
            if ran(&stdout) == 0 {
                eprintln!("a2ui-gen: no test matched features::a2ui::tests::gen, so nothing was checked or written");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

pub fn ran(stdout: &str) -> usize {
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix("test result: ok. "))
        .filter_map(|rest| rest.split(' ').next()?.parse::<usize>().ok())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::ran;

    #[test]
    fn a_run_that_matched_no_test_counts_zero() {
        let none = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 600 filtered out; finished in 0.00s\n";
        assert_eq!(ran(none), 0);
        let one = "running 1 test\ntest features::a2ui::tests::gen::x ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 650 filtered out; finished in 0.10s\n";
        assert_eq!(ran(one), 1);
    }
}
