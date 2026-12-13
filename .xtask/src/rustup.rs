use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};

pub const HINT: &str = "No rustup found. Exact builds with the toolchain its rust-toolchain.toml pins, which only rustup's cargo selects (a Homebrew cargo fails with \"the `-Z` flag is only accepted on the nightly channel\"). Install rustup (https://rustup.rs), or set CARGO_HOME to its directory.";

pub type Env = HashMap<String, String>;

fn which(name: &str, path: &str) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|file| file.exists())
}

#[cfg(unix)]
pub fn is_proxy(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (dir.join("cargo").metadata(), dir.join("rustup").metadata()) {
        (Ok(cargo), Ok(rustup)) => cargo.ino() == rustup.ino() && cargo.dev() == rustup.dev(),
        _ => false,
    }
}

#[cfg(not(unix))]
pub fn is_proxy(dir: &Path) -> bool {
    dir.join("cargo").exists() && dir.join("rustup").exists()
}

fn home_of(env: &Env) -> PathBuf {
    let home = env
        .get("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| env.get("USERPROFILE").filter(|v| !v.is_empty()));
    let base = home
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_default();
    base.join(".cargo")
}

pub fn rustup_bin(
    env: &Env,
    exists: &dyn Fn(&Path) -> bool,
    proxy: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let cargo_home = env
        .get("CARGO_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_of(env));
    let on_path = which("rustup", env.get("PATH").map(String::as_str).unwrap_or(""));
    let mut dirs = vec![cargo_home.join("bin")];
    dirs.extend(on_path.and_then(|p| p.parent().map(Path::to_path_buf)));
    dirs.into_iter()
        .find(|dir| exists(&dir.join("rustup")) && exists(&dir.join("cargo")) && proxy(dir))
}

pub fn rustup_env(
    env: &Env,
    exists: &dyn Fn(&Path) -> bool,
    proxy: &dyn Fn(&Path) -> bool,
) -> Result<Env, String> {
    let dir = rustup_bin(env, exists, proxy).ok_or_else(|| HINT.to_string())?;
    let rest = env.get("PATH").cloned().unwrap_or_default();
    let tail = rest
        .split(delimiter())
        .filter(|entry| !entry.is_empty() && Path::new(entry) != dir);
    let path = std::iter::once(dir.to_string_lossy().into_owned())
        .chain(tail.map(String::from))
        .collect::<Vec<_>>()
        .join(&delimiter().to_string());
    let mut out = env.clone();
    out.insert("PATH".into(), path);
    Ok(out)
}

fn delimiter() -> char {
    if cfg!(windows) {
        ';'
    } else {
        ':'
    }
}

const CARGO_RUN_VARS: &[&str] = &[
    "RUSTUP_TOOLCHAIN",
    "DYLD_FALLBACK_LIBRARY_PATH",
    "EXACT_STRICT_LOCAL_INSETS",
    "CARGO",
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_CRATE_NAME",
    "CARGO_PRIMARY_PACKAGE",
    "CARGO_MAKEFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
];

pub fn without_cargo_run_vars(env: Env) -> Env {
    env.into_iter()
        .filter(|(k, _)| {
            !CARGO_RUN_VARS.contains(&k.as_str())
                && !k.starts_with("CARGO_PKG_")
                && !k.starts_with("CARGO_BIN_")
        })
        .collect()
}

pub fn utf8_process_env() -> Env {
    without_cargo_run_vars(
        env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect(),
    )
}

pub fn real_rustup_env() -> Result<Env, String> {
    rustup_env(&utf8_process_env(), &|p| p.exists(), &is_proxy)
}

/// Prepends `~/.cargo/bin` (from `HOME` / `USERPROFILE` or `CARGO_HOME`) so a rustup install
/// that landed during setup is visible before the next subprocess runs.
fn cargo_bin_dir(env: &Env) -> PathBuf {
    env.get("CARGO_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_of(env))
        .join("bin")
}

pub fn with_cargo_bin_on_path(mut env: Env) -> Env {
    let bin = cargo_bin_dir(&env);
    let bin_s = bin.to_string_lossy();
    if bin_s.is_empty() {
        return env;
    }
    let rest = env.get("PATH").cloned().unwrap_or_default();
    let tail = rest
        .split(delimiter())
        .filter(|entry| !entry.is_empty() && Path::new(entry) != bin.as_path());
    let path = std::iter::once(bin_s.into_owned())
        .chain(tail.map(String::from))
        .collect::<Vec<_>>()
        .join(&delimiter().to_string());
    env.insert("PATH".into(), path);
    env
}

/// Environment for subprocesses in setup: cargo bin first, then rustup's PATH tweak when present.
pub fn setup_child_env() -> Env {
    let base = with_cargo_bin_on_path(utf8_process_env());
    rustup_env(&base, &|p| p.exists(), &is_proxy).unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn env_of(pairs: &[(&str, &str)]) -> Env {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn present(files: &[&str]) -> impl Fn(&Path) -> bool {
        let set: HashSet<String> = files.iter().map(|f| f.to_string()).collect();
        move |p: &Path| set.contains(p.to_str().unwrap())
    }

    #[test]
    fn rustups_cargo_goes_first_on_path_ahead_of_a_homebrew_cargo_in_either_order() {
        let exists = present(&[
            "/h/.cargo/bin/rustup",
            "/h/.cargo/bin/cargo",
            "/opt/homebrew/bin/cargo",
        ]);
        for path in [
            "/opt/homebrew/bin:/h/.cargo/bin:/usr/bin",
            "/h/.cargo/bin:/opt/homebrew/bin:/usr/bin",
            "/opt/homebrew/bin:/usr/bin",
        ] {
            let got = rustup_env(&env_of(&[("HOME", "/h"), ("PATH", path)]), &exists, &|_| {
                true
            })
            .unwrap();
            let want: Vec<&str> = std::iter::once("/h/.cargo/bin")
                .chain(path.split(':').filter(|d| *d != "/h/.cargo/bin"))
                .collect();
            assert_eq!(got["PATH"].split(':').collect::<Vec<_>>(), want);
        }
        let got = rustup_env(
            &env_of(&[
                ("HOME", "/x"),
                ("CARGO_HOME", "/h/.cargo"),
                ("PATH", "/usr/bin"),
            ]),
            &exists,
            &|_| true,
        )
        .unwrap();
        assert_eq!(got["PATH"], "/h/.cargo/bin:/usr/bin");
    }

    #[test]
    fn what_cargo_run_sets_for_the_xtask_does_not_reach_exact() {
        let env = env_of(&[
            ("RUSTUP_TOOLCHAIN", "nightly"),
            ("DYLD_FALLBACK_LIBRARY_PATH", "/x"),
            ("EXACT_STRICT_LOCAL_INSETS", "1"),
            ("CARGO", "/c"),
            ("CARGO_MANIFEST_DIR", "/m"),
            ("CARGO_PKG_NAME", "pb-xtask"),
            ("CARGO_BIN_NAME", "xtask"),
            ("CARGO_HOME", "/h/.cargo"),
            ("CARGO_TARGET_DIR", "/t"),
            ("LD_LIBRARY_PATH", "/user"),
            ("PATH", "/usr/bin"),
        ]);
        let mut kept: Vec<String> = without_cargo_run_vars(env).into_keys().collect();
        kept.sort();
        assert_eq!(
            kept,
            ["CARGO_HOME", "CARGO_TARGET_DIR", "LD_LIBRARY_PATH", "PATH"]
        );
    }

    #[test]
    fn without_rustup_the_build_stops_with_the_install_hint() {
        let exists = present(&["/opt/homebrew/bin/cargo"]);
        assert_eq!(
            rustup_env(
                &env_of(&[("HOME", "/h"), ("PATH", "/opt/homebrew/bin")]),
                &exists,
                &|_| true
            ),
            Err(HINT.to_string())
        );
    }

    #[test]
    fn cargo_bin_is_prepended_even_when_rustup_is_not_installed_yet() {
        let got = with_cargo_bin_on_path(env_of(&[("HOME", "/h"), ("PATH", "/usr/bin")]));
        assert_eq!(got["PATH"], "/h/.cargo/bin:/usr/bin");
        let got = with_cargo_bin_on_path(env_of(&[
            ("HOME", "/x"),
            ("CARGO_HOME", "/h/.cargo"),
            ("PATH", "/usr/bin"),
        ]));
        assert_eq!(got["PATH"], "/h/.cargo/bin:/usr/bin");
    }

    #[test]
    fn a_rustup_next_to_a_different_cargo_is_not_taken_for_the_proxy() {
        let exists = |_: &Path| true;
        assert_eq!(
            rustup_env(
                &env_of(&[("HOME", "/h"), ("PATH", "/opt/homebrew/bin")]),
                &exists,
                &|_| false
            ),
            Err(HINT.to_string())
        );
    }
}
