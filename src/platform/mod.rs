use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
mod validation;
#[cfg(target_os = "windows")]
pub(crate) mod windows;
pub(crate) use validation::{
    run_project_process, run_validation_command, validation_interpreter, validation_script_path,
};

#[cfg(target_os = "windows")]
pub fn install_windows(
    channel: &str,
    replace_conflict: bool,
    log: &(impl Fn(&str) + Sync),
) -> Result<String, crate::operations::install::InstallError> {
    windows::install_windows(channel, replace_conflict, log)
}

#[cfg(target_os = "windows")]
pub fn install_windows_worker(
    channel: &str,
    replace_conflict: bool,
    pipe: &str,
    log: &(impl Fn(&str) + Sync),
) -> Result<String, crate::operations::install::InstallError> {
    windows::install_windows_worker(channel, replace_conflict, Some(pipe), log)
}

#[cfg(target_os = "macos")]
pub fn install_macos(
    channel: &str,
    replace_conflict: bool,
    log: &(impl Fn(&str) + Sync),
) -> Result<String, crate::operations::install::InstallError> {
    macos::install_macos(channel, replace_conflict, log)
}

#[cfg(target_os = "linux")]
pub fn install_linux(
    channel: &str,
    replace_conflict: bool,
    password: Option<&str>,
    log: &(impl Fn(&str) + Sync),
) -> Result<String, crate::operations::install::InstallError> {
    linux::install_linux(channel, replace_conflict, password, log)
}

#[cfg(target_os = "linux")]
pub fn check_linux_conflict(
    channel: &str,
) -> Result<Option<String>, crate::operations::install::InstallError> {
    linux::check_linux_conflict(channel)
}

/// Opens a text file in the system's editor or viewer.
pub(crate) fn open_text_file(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("/usr/bin/open");
        command.arg("-t");
        command
    };
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("notepad.exe");
    command
        .arg(path)
        .spawn()
        .map(drop)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

/// Why Weave should stop instead of running from where it is, if it should.
pub(crate) fn unstable_location() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    if macos::disk_image::running_from_one() {
        return Some(
            "Weave is running from a disk image, or from a temporary copy macOS made of it. That place moves or disappears, so nothing set up from here would keep working. Drag Weave.app to Applications and open it from there.",
        );
    }
    None
}

pub(crate) fn mayaflux_prefixes() -> Vec<PathBuf> {
    if let Some(root) = std::env::var_os("MAYAFLUX_ROOT").filter(|root| !root.is_empty()) {
        return vec![PathBuf::from(root)];
    }
    #[cfg(target_os = "linux")]
    let roots = vec![PathBuf::from("/usr/local"), PathBuf::from("/usr")];
    #[cfg(target_os = "windows")]
    let roots = vec![PathBuf::from(r"C:\MayaFlux")];
    #[cfg(target_os = "macos")]
    let roots = macos::mayaflux_prefixes();
    roots
}

/// Resolves the SDK data directory, including Homebrew's opt and shared-data aliases.
/// Callers still check paths inside this directory and within their project.
pub(crate) fn mayaflux_data_root(prefix: &Path) -> std::io::Result<PathBuf> {
    prefix.join("share/MayaFlux").canonicalize()
}

pub fn shader_source_root() -> Result<PathBuf, String> {
    if let Some(root) = std::env::var_os("MAYAFLUX_ROOT").filter(|root| !root.is_empty()) {
        let prefix = PathBuf::from(root);
        let data = mayaflux_data_root(&prefix).map_err(|error| {
            format!(
                "Could not resolve MayaFlux data from {}: {error}",
                prefix.display()
            )
        })?;
        return Ok(data.join("src/shaders"));
    }

    #[cfg(target_os = "linux")]
    if let Some(root) = linux::shader_source_root() {
        return Ok(root);
    }

    #[cfg(target_os = "macos")]
    if let Some(root) = macos::shader_source_root() {
        return Ok(root);
    }

    #[cfg(target_os = "windows")]
    if let Some(root) = windows::shader_source_root() {
        return Ok(root);
    }

    Err("MayaFlux shader sources could not be located. Set MAYAFLUX_ROOT or omit --copy-shader-sources.".to_owned())
}

#[cfg(target_os = "windows")]
pub(crate) use windows::filesystem as native_filesystem;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(crate) use unix::filesystem as native_filesystem;
