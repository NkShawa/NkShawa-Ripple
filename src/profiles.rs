use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

static ID: OnceLock<String> = OnceLock::new();
pub fn id() -> &'static str {
    ID.get().map(String::as_str).unwrap_or("main")
}
fn local() -> io::Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound.into())
}
pub fn parent_dir() -> io::Result<PathBuf> {
    Ok(local()?.join("NkShawa/Profiles"))
}
pub fn path_for(key: &str) -> io::Result<PathBuf> {
    Ok(resolve(&local()?, key)?.join("NkShawa/Native8"))
}
static ACTIVE: OnceLock<PathBuf> = OnceLock::new();

fn resolve(base: &Path, id: &str) -> io::Result<PathBuf> {
    if id == "main" {
        return Ok(base.to_owned());
    }
    if !(1..=32).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid local profile ID",
        ));
    }
    Ok(base.join("NkShawa/Profiles").join(format!("p-{id}")))
}

// Resolve exactly once, before starting any workers. Preserve the OS environment for updates.
pub fn guest() -> bool {
    id() == "guest"
}
pub fn init() -> io::Result<Option<crate::guest::Guest>> {
    let base = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    let id = match env::var("NKSHAWA_PROFILE_ID") {
        Ok(s) => s,
        Err(env::VarError::NotPresent) => "main".into(),
        Err(_) => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let sessions = Path::new(&base).join("NkShawa/Guests");
    crate::guest::sweep(&sessions);
    let guard = if id == "guest" {
        Some(crate::guest::Guest::create(&sessions)?)
    } else {
        None
    };
    let root = match &guard {
        Some(g) => g.root().to_owned(),
        None => resolve(Path::new(&base), &id)?,
    };
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .recursive(true)
        .create(root.join("NkShawa/Native8"))?;
    ID.set(id).map_err(|_| io::ErrorKind::AlreadyExists)?;
    ACTIVE.set(root).map_err(|_| io::ErrorKind::AlreadyExists)?;
    Ok(guard)
}

fn root() -> PathBuf {
    ACTIVE
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(env::var_os("LOCALAPPDATA").expect("platform init")))
}
pub fn data() -> PathBuf {
    root().join("NkShawa/Native8")
}
fn with_root(exe: PathBuf, dir: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.env("LOCALAPPDATA", dir);
    cmd
}
pub fn worker(exe: PathBuf) -> Command {
    with_root(exe, &root())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_main() {
        let root = Path::new("local");
        assert_eq!(resolve(root, "main").unwrap(), root);
        assert_ne!(resolve(root, "one").unwrap(), resolve(root, "two").unwrap());
    }
    #[test]
    fn reject_path_and_case_aliases() {
        for id in [
            "",
            "MAIN",
            "../main",
            "x/y",
            "a.b",
            "C:",
            "name ",
            "a\\b",
            &"a".repeat(33),
        ] {
            assert!(resolve(Path::new("local"), id).is_err());
        }
    }
    #[test]
    fn child_only() {
        let old = env::var_os("LOCALAPPDATA");
        let dir = resolve(Path::new("local"), "test-2").unwrap();
        let cmd = with_root("python".into(), &dir);
        assert_eq!(cmd.get_envs().next().unwrap().1, Some(dir.as_os_str()));
        assert_eq!(old, env::var_os("LOCALAPPDATA"));
    }
}
