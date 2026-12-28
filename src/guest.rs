use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

// Only directories created by Guest with a valid lease marker are eligible for cleanup.
// An OS lock is released even if an instance crashes.
pub struct Guest {
    path: PathBuf,
    lease: File,
}
fn remove_owned(path: &Path, lock: &File) -> io::Result<()> {
    // Preserve the lease if a worker is still flushing a locked file.
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_name() == "guest.lock" {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?
        } else {
            fs::remove_file(entry.path())?
        }
    }
    lock.sync_all()?;
    fs::remove_file(path.join("guest.lock"))?;
    fs::remove_dir(path)
}
pub fn sweep(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let key = entry.file_name();
        let Some(id) = key.to_str().and_then(|n| n.strip_prefix("session-")) else {
            continue;
        };
        if !crate::profile_card::is_valid_profile_id(id)
            || !entry.file_type().is_ok_and(|t| t.is_dir())
        {
            continue;
        }
        let marker = entry.path().join("guest.lock");
        if !marker
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == 32)
        {
            continue;
        }
        let Ok(file) = File::options().read(true).write(true).open(&marker) else {
            continue;
        };
        if file.try_lock().is_err() {
            continue;
        }
        use std::io::Read;
        let mut buf = [0u8; 32];
        if (&file).read_exact(&mut buf).is_ok() && buf == id.as_bytes() {
            let _ = remove_owned(&entry.path(), &file);
        }
    }
}
impl Guest {
    pub fn create(parent: &Path) -> io::Result<Self> {
        use std::io::Write;
        fs::create_dir_all(parent)?;
        let id = crate::profile_card::generate_profile_id();
        let path = parent.join(format!("session-{id}"));
        #[cfg_attr(not(unix),allow(unused_mut))]
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path)?;
        let mut lease = File::create_new(path.join("guest.lock"))?;
        lease.try_lock().map_err(io::Error::from)?;
        lease.write_all(id.as_bytes())?;
        Ok(Self { path, lease })
    }
    pub fn root(&self) -> &Path {
        &self.path
    }
}
impl Drop for Guest {
    fn drop(&mut self) {
        let _ = remove_owned(&self.path, &self.lease);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_live_and_removes_abandoned() {
        let parent = std::env::temp_dir().join(crate::profile_card::generate_profile_id());
        let live = Guest::create(&parent).unwrap();
        fs::write(live.root().join("state.json"), b"temp").unwrap();
        let stale = parent.join(format!("session-{}", "b".repeat(32)));
        fs::create_dir(&stale).unwrap();
        fs::write(stale.join("guest.lock"), "b".repeat(32)).unwrap();
        fs::write(parent.join("keep"), b"leave alone").unwrap();
        sweep(&parent);
        assert!(live.root().join("state.json").is_file());
        assert!(!stale.exists());
        let path = live.root().to_owned();
        drop(live);
        assert!(!path.exists());
        assert!(parent.join("keep").exists());
        fs::remove_dir_all(parent).unwrap()
    }
}
