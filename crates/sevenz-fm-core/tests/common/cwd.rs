use std::path::{Path, PathBuf};
pub struct CwdGuard {
    previous: PathBuf,
    lock: PathBuf,
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.previous);
        let _ = std::fs::remove_dir(&self.lock);
    }
}

pub fn in_temp_cwd(root: &Path) -> CwdGuard {
    let lock = std::env::temp_dir().join("sevenz-fm-core-cwd-lock");
    for _ in 0..1000 {
        match std::fs::create_dir(&lock) {
            Ok(()) => {
                let previous = std::env::current_dir().expect("current dir");
                let guard = CwdGuard {
                    previous,
                    lock: lock.clone(),
                };
                std::env::set_current_dir(root).expect("cd into temp dir");
                return guard;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(error) => panic!("cwd lock: {error}"),
        }
    }
    panic!("cwd lock timed out; a previous test left the shared lock behind");
}
