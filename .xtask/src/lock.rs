use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

const WAIT: Duration = Duration::from_millis(500);
const STALE: Duration = Duration::from_secs(60 * 60);

fn is_alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn age(lock: &Path) -> Duration {
    fs::metadata(lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or_default()
}

fn is_stale(lock: &Path) -> bool {
    match fs::read_to_string(lock.join("pid")) {
        Ok(pid) if pid.trim().is_empty() => age(lock) > WAIT * 20,
        Ok(pid) => !is_alive(pid.trim()) || age(lock) > STALE,
        Err(_) => age(lock) > WAIT * 20,
    }
}

pub fn with_lock<T>(lock: &Path, work: impl FnOnce() -> T) -> std::io::Result<T> {
    if let Some(parent) = lock.parent() {
        fs::create_dir_all(parent)?;
    }
    loop {
        match fs::create_dir(lock) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if is_stale(lock) {
                    let _ = fs::remove_dir_all(lock);
                } else {
                    sleep(WAIT);
                }
            }
            Err(e) => return Err(e),
        }
    }
    fs::write(lock.join("pid"), std::process::id().to_string())?;
    struct Release<'a>(&'a Path);
    impl Drop for Release<'_> {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0);
        }
    }
    let _release = Release(lock);
    Ok(work())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pbx-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_pid_file_still_being_written_is_not_taken_over() {
        let lock = temp("empty-pid").join(".lock");
        fs::create_dir_all(&lock).unwrap();
        fs::write(lock.join("pid"), "").unwrap();
        assert!(!is_stale(&lock));
        let _ = fs::remove_dir_all(lock.parent().unwrap());
    }

    #[test]
    fn the_install_lock_is_released_after_work_and_taken_over_from_a_dead_holder() {
        let lock = temp("lock").join(".lock");
        assert_eq!(with_lock(&lock, || "first").unwrap(), "first");
        assert!(!lock.exists());
        fs::create_dir_all(&lock).unwrap();
        fs::write(lock.join("pid"), "999999").unwrap();
        assert_eq!(
            with_lock(&lock, || "after a crash").unwrap(),
            "after a crash"
        );
        let panicked = std::panic::catch_unwind(|| with_lock(&lock, || panic!("boom")));
        assert!(panicked.is_err());
        assert_eq!(
            with_lock(&lock, || "released on error").unwrap(),
            "released on error"
        );
        let _ = fs::remove_dir_all(lock.parent().unwrap());
    }
}
