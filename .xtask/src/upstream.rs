use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub struct Upstream {
    pub dir: PathBuf,
    pub reference: String,
}

pub struct Output {
    pub target: PathBuf,
    pub header: String,
    pub body: String,
}

impl Upstream {
    pub fn from_env(root: &Path) -> Upstream {
        let dir = env::var_os("PUSH_FE")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("../push-fe"));
        Upstream {
            dir,
            reference: env::var("PUSH_FE_REF").unwrap_or_else(|_| "origin/develop".into()),
        }
    }

    fn git_in(dir: &Path, args: &[&str]) -> Result<String, String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(format!(
                "git {} failed in {}: {}",
                args.join(" "),
                dir.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    pub fn show(&self, path: &str) -> Result<String, String> {
        Self::git_in(&self.dir, &["show", &format!("{}:{path}", self.reference)])
    }

    pub fn commit(&self) -> Result<String, String> {
        Ok(Self::git_in(&self.dir, &["rev-parse", &self.reference])?
            .trim()
            .to_string())
    }

    pub fn submodule_commit(&self, path: &str) -> Result<String, String> {
        let listing = Self::git_in(&self.dir, &["ls-tree", &self.reference, path])?;
        listing
            .split_whitespace()
            .nth(2)
            .map(String::from)
            .ok_or_else(|| format!("{path} is not a submodule at push-fe {}", self.reference))
    }

    pub fn show_submodule(&self, path: &str, file: &str) -> Result<String, String> {
        let sha = self.submodule_commit(path)?;
        Self::git_in(&self.dir.join(path), &["show", &format!("{sha}:{file}")])
    }
}

fn without_header(text: &str, header: &str) -> String {
    let lines = header.split('\n').count() - 1;
    text.split('\n').skip(lines).collect::<Vec<_>>().join("\n")
}

pub fn with_icons(root: &Path, body: String) -> String {
    let current = fs::read_to_string(root.join("src/theme/app.forma")).unwrap_or_default();
    let icons = current.find("\nicons\n").map_or("", |at| &current[at..]);
    body + icons
}

pub fn write_or_check(outputs: &[Output], write: bool, reference: &str) -> ExitCode {
    let mut drift = 0;
    for Output {
        target,
        header,
        body,
    } in outputs
    {
        if write {
            if let Err(error) = fs::write(target, format!("{header}{body}")) {
                eprintln!("{}: {error}", target.display());
                return ExitCode::FAILURE;
            }
            println!("wrote    {}", target.display());
            continue;
        }
        let current = fs::read_to_string(target)
            .ok()
            .map(|text| without_header(&text, header));
        if current.as_deref() == Some(body.as_str()) {
            println!("in sync  {}", target.display());
        } else {
            drift += 1;
            println!(
                "drifted  {}: push-fe {reference} differs; run with --write and review the diff",
                target.display()
            );
        }
    }
    if drift > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_is_cut_by_its_line_count() {
        assert_eq!(without_header("a\nb\nbody\nmore", "a\nb\n"), "body\nmore");
        assert_eq!(without_header("body", ""), "body");
    }
}
