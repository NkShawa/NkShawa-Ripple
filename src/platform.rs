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

        // Linux optimization: limit glibc malloc arena bloat on multi-threaded workloads.
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            std::env::set_var("MALLOC_ARENA_MAX", "2");
        }
        // Linux optimization: auto-select software renderer when GPU render nodes are absent
        // or software GL is explicitly forced, avoiding EGL init crashes on VMs/headless hosts.
        let has_dri = std::fs::read_dir("/dev/dri")
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("renderD"));
        let existing = std::env::var("SLINT_BACKEND").ok();
        let sw_gl = std::env::var("LIBGL_ALWAYS_SOFTWARE").ok();
        if crate::linux_desktop::should_use_software_renderer(
            existing.as_deref(),
            sw_gl.as_deref(),
            has_dri,
        ) {
            std::env::set_var("SLINT_BACKEND", "winit-software");
        }
    }
    Ok(())
}
