use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::bun;
use crate::lock::with_lock;
use crate::rustup::{setup_child_env, Env};

const READY: &str = ".push-bot-ready";

pub const SETUP_HINT: &str = "The Exact checkout is missing, and package.json links @exact/clipboard from it. Run `bun run setup` (checkout, then bun install) instead of a bare `bun install`.";

pub fn pinned_commit(launcher: &str) -> Result<String, String> {
    launcher
        .lines()
        .find_map(|line| {
            let hex = line
                .strip_prefix("const commit = \"")?
                .strip_suffix("\";")?;
            (hex.len() == 40
                && hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
            .then(|| hex.to_string())
        })
        .ok_or_else(|| "exact.mjs records no Exact commit".to_string())
}

struct Cache {
    app: PathBuf,
    repo: String,
    root: PathBuf,
}

impl Cache {
    fn new(app: &Path) -> Cache {
        let home = env::var("HOME").unwrap_or_default();
        let root = env::var("EXACT_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(home).join(".cache/push-bot/exact"));
        let root = std::path::absolute(&root).unwrap_or(root);
        Cache {
            app: app.to_path_buf(),
            repo: env::var("EXACT_REPO")
                .unwrap_or_else(|_| "https://github.com/expo/exact.git".into()),
            root,
        }
    }
    fn mirror(&self) -> PathBuf {
        self.root.join("mirror.git")
    }
    fn lock(&self) -> PathBuf {
        self.root.join(".lock")
    }
}

fn run(command: &str, args: &[&str], cwd: &Path, extra: &[(&str, &str)]) -> Result<(), String> {
    println!("$ {command} {}", args.join(" "));
    let mut env: Env = setup_child_env();
    env.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let status = Command::new(command)
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .envs(&env)
        .status()
        .map_err(|e| format!("{command}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{command} {} exited {}",
            args.join(" "),
            status.code().map_or("?".into(), |c| c.to_string())
        ))
    }
}

fn git_out(cwd: &Path, args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn is_ready(dir: &Path, commit: &str) -> bool {
    fs::read_to_string(dir.join(READY)).is_ok_and(|s| s.trim() == commit)
        && git_out(dir, &["rev-parse", "HEAD"]) == commit
}

fn fetch_mirror(cache: &Cache) -> Result<(), String> {
    let mirror = cache.mirror();
    if !mirror.exists() {
        run(
            "git",
            &[
                "clone",
                "--quiet",
                "--mirror",
                &cache.repo,
                &mirror.to_string_lossy(),
            ],
            &cache.root,
            &[],
        )
    } else {
        run(
            "git",
            &["fetch", "--quiet", "--prune", "origin"],
            &mirror,
            &[],
        )
    }
}

fn resolve_commit(cache: &Cache, target: &str) -> Result<String, String> {
    let name = target.strip_prefix("origin/").unwrap_or(target);
    let commit = git_out(
        &cache.mirror(),
        &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
    );
    if commit.len() == 40
        && commit
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        Ok(commit)
    } else {
        Err(format!("no Exact commit {target}"))
    }
}

fn build(cache: &Cache, commit: &str, setup: bool) -> Result<PathBuf, String> {
    let dir = cache.root.join(commit);
    if is_ready(&dir, commit) {
        return Ok(dir);
    }
    if git_out(&cache.mirror(), &["cat-file", "-t", commit]).is_empty() {
        fetch_mirror(cache)?;
    }
    let staging = PathBuf::from(format!("{}.partial", dir.display()));
    let _ = fs::remove_dir_all(&staging);
    let staging_s = staging.to_string_lossy().into_owned();
    run(
        "git",
        &[
            "clone",
            "--quiet",
            "--no-checkout",
            &cache.mirror().to_string_lossy(),
            &staging_s,
        ],
        &cache.root,
        &[],
    )?;
    run(
        "git",
        &["remote", "set-url", "origin", &cache.repo],
        &staging,
        &[],
    )?;
    run(
        "git",
        &["checkout", "--quiet", "--detach", commit],
        &staging,
        &[],
    )?;
    let _ = fs::remove_dir_all(&dir);
    fs::rename(&staging, &dir).map_err(|e| e.to_string())?;
    if setup {
        run(&bun::path(), &["install"], &dir, &[])?;
        run(
            &bun::path(),
            &["scripts/exact.mjs", "setup", "--platform", "web"],
            &dir,
            &[],
        )?;
    }
    fs::write(dir.join(READY), format!("{commit}\n")).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn ensure(cache: &Cache, commit: &str, setup: bool) -> Result<PathBuf, String> {
    let dir = cache.root.join(commit);
    if is_ready(&dir, commit) {
        return Ok(dir);
    }
    with_lock(&cache.lock(), || {
        if !cache.mirror().exists() {
            fetch_mirror(cache)?;
        }
        build(cache, commit, setup)
    })
    .map_err(|e| e.to_string())?
}

fn link(cache: &Cache, dir: &Path, commit: &str) -> Result<(), String> {
    if !is_ready(dir, commit) {
        return Err(format!("{} is not Exact {commit}", dir.display()));
    }
    run(
        &bun::path(),
        &["exact.mjs", "--help"],
        &cache.app,
        &[("EXACT", &dir.to_string_lossy())],
    )
}

fn launcher_commit(app: &Path) -> Result<String, String> {
    pinned_commit(&fs::read_to_string(app.join("exact.mjs")).map_err(|e| e.to_string())?)
}

fn install(cache: &Cache, setup: bool) -> Result<(), String> {
    let commit = launcher_commit(&cache.app)?;
    let dir = ensure(cache, &commit, setup)?;
    link(cache, &dir, &commit)?;
    println!(
        "Exact {commit} at {}, linked as .exact/checkout",
        dir.display()
    );
    Ok(())
}

fn bump(cache: &Cache, target: &str, setup: bool) -> Result<(), String> {
    let commit = with_lock(&cache.lock(), || {
        fetch_mirror(cache)?;
        resolve_commit(cache, target)
    })
    .map_err(|e| e.to_string())??;
    let dir = ensure(cache, &commit, setup)?;
    link(cache, &dir, &commit)?;
    let extra = [("EXACT", dir.to_string_lossy().into_owned())];
    let extra: Vec<(&str, &str)> = extra.iter().map(|(k, v)| (*k, v.as_str())).collect();
    run(&bun::path(), &["exact.mjs", "update"], &cache.app, &extra)?;
    run(
        &bun::path(),
        &["exact.mjs", "contract", "migrate", "app.contract"],
        &cache.app,
        &extra,
    )?;
    if launcher_commit(&cache.app)? != commit {
        return Err(format!("exact.mjs update did not pin {commit}"));
    }
    println!("\nexact.mjs now pins {commit} ({}). Other worktrees keep their own pinned checkout. Next, in one PR of its own:", dir.display());
    println!("  bun exact.mjs contract build app.contract --json --errors-only");
    println!("  bun run test:web && bun run check");
    println!("  record why this commit in README \"Exact 고정 커밋\"");
    Ok(())
}

pub fn require_checkout(app: &Path) -> ExitCode {
    if app.join(".exact/checkout/packages/clipboard").exists() {
        return ExitCode::SUCCESS;
    }
    eprintln!("{SETUP_HINT}");
    ExitCode::FAILURE
}

pub fn run_verb(app: &Path, args: &[&str]) -> ExitCode {
    let cache = Cache::new(app);
    let (verb, rest) = args.split_first().map_or(("", &[][..]), |(v, r)| (*v, r));
    let setup = !args.contains(&"--no-setup");
    let result = match verb {
        "install" => install(&cache, setup),
        "setup" => install(&cache, setup).and_then(|()| {
            let bun_args: Vec<&str> = rest
                .iter()
                .copied()
                .filter(|a| *a != "--no-setup")
                .collect();
            let mut all = vec!["install"];
            all.extend(bun_args);
            run(&bun::path(), &all, app, &[])
        }),
        "check" => return require_checkout(app),
        "bump" => bump(
            &cache,
            rest.first()
                .copied()
                .filter(|a| !a.starts_with("--"))
                .unwrap_or("origin/main"),
            setup,
        ),
        _ => {
            println!("usage: bun run xtask setup [bun install args] | install [--no-setup] | check | bump [<commit>|origin/main] [--no-setup]");
            return if verb.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_exact_commit_is_read_from_the_generated_launcher() {
        let hex = "a".repeat(40);
        assert_eq!(
            pinned_commit(&format!(
                "const seed = \"../exact\";\nconst commit = \"{hex}\";\n"
            )),
            Ok(hex)
        );
        assert!(pinned_commit("const commit = \"main\";").is_err());
        assert!(pinned_commit(&format!("  const commit = \"{}\";", "a".repeat(40))).is_err());
        assert!(pinned_commit(&format!("const commit = \"{}\";", "A".repeat(40))).is_err());
    }

    #[test]
    fn a_relative_exact_home_is_taken_from_where_the_command_runs_like_the_script_did() {
        env::set_var("EXACT_HOME", "rel-cache");
        let cache = Cache::new(Path::new("/app"));
        env::remove_var("EXACT_HOME");
        assert!(cache.root.is_absolute() && cache.root.ends_with("rel-cache"));
    }

    #[test]
    fn a_bare_install_without_the_checkout_stops_with_the_setup_hint() {
        let dir = std::env::temp_dir().join(format!("pbx-nocheckout-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            format!("{:?}", require_checkout(&dir)),
            format!("{:?}", ExitCode::FAILURE)
        );
        assert!(SETUP_HINT.contains("bun run setup"));
        let _ = fs::remove_dir_all(&dir);
    }
}
