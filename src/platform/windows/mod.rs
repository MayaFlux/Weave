//! Windows adapters contain only native mechanisms and installation requirements.
mod authorization;
mod discovery;
pub(crate) mod environment;
pub(crate) mod filesystem;
pub(crate) mod graphics_drivers;
mod install;
pub(crate) mod process;
pub use authorization::{install_windows, install_windows_worker};
pub fn shader_source_root() -> Option<std::path::PathBuf> {
    super::mayaflux_data_root(std::path::Path::new(r"C:\MayaFlux"))
        .ok()
        .map(|data| data.join("src/shaders"))
}
