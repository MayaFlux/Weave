//! Entry point for Weave's Slint desktop UI.

mod asset_picker;
mod controller;
mod create;
mod install;
mod manage;
mod state;
mod update;
mod view;
mod vscode;

use crate::MainWindow;
use controller::GuiController;
use slint::ComponentHandle;

/// Creates the desktop window and connects each GUI workflow.
/// The standalone CLI calls shared operations without constructing this window.
pub fn run_gui() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(reason) = crate::platform::unstable_location() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Move Weave to Applications")
            .set_description(reason)
            .show();
        return Ok(());
    }
    let window = MainWindow::new()?;
    window.set_weave_version(env!("CARGO_PKG_VERSION").into());
    window.set_install_available(true);
    #[cfg(target_os = "windows")]
    window.set_windows_install(true);
    #[cfg(target_os = "linux")]
    window.set_linux_install(true);
    window.set_destination(
        create::default_gui_destination()
            .display()
            .to_string()
            .into(),
    );

    let controller = GuiController::new(&window);
    let assets = asset_picker::AssetPicker::default();
    assets.register(&window);
    update::register(&window);
    create::register(&window, &controller, &assets);
    install::register(&window, &controller);
    manage::register(&window, &controller, &assets);
    vscode::register(&window, &controller);
    keep_skill_current_in_background();
    window.run()?;
    Ok(())
}

/// Updates the skill folders asked for earlier without holding up the window.
fn keep_skill_current_in_background() {
    std::thread::spawn(|| {
        use crate::operations::skill::{fetch, registry};
        let env: crate::paths::Env = &crate::paths::process_env;
        if registry::folders(env).is_empty() {
            return;
        }
        let weave = crate::operations::cli_access::stable_executable();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        for message in registry::refresh(env, &weave, &fetch::curl, now, false)
            .into_iter()
            .filter(|message| !registry::is_reminder(message))
        {
            println!("{message}");
        }
    });
}

#[cfg(test)]
mod tests;
