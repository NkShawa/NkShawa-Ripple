#[cfg(windows)]
pub use std::os::windows::process::CommandExt;
#[cfg(not(windows))]
pub trait CommandExt {
    fn creation_flags(&mut self, _: u32) -> &mut Self { self }
}
#[cfg(not(windows))]
impl CommandExt for std::process::Command {}

pub const PYTHON: &str = if cfg!(windows) { "runtime/python.exe" } else { "runtime/python" };
pub const OPEN: &str = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };

pub fn init() -> std::io::Result<()> {
    #[cfg(target_os="linux")]
    {
        use std::os::unix::fs::DirBuilderExt;
        let home = std::env::var_os("HOME").ok_or(std::io::ErrorKind::NotFound)?;
        let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute()).unwrap_or_else(||std::path::PathBuf::from(home).join(".local/share"));
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(base.join("NkShawa/Native8"))?;
        std::env::set_var("LOCALAPPDATA", base);
    }
    Ok(())
}
