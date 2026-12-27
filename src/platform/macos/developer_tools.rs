//! Apple's Command Line Tools: Weave opens Apple's own installer and waits for it.

use crate::operations::install::progress::Event;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const TOOLS_ROOT: &str = "/Library/Developer/CommandLineTools";
const INSTALLER_APP: &str = "/System/Library/CoreServices/Install Command Line Developer Tools.app";
const SOFTWARE_UPDATE: &str =
    "x-apple.systempreferences:com.apple.Software-Update-Settings.extension";
/// Homebrew prints this command whenever it needs the tools or newer ones.
const BREW_HINT: &str = "xcode-select --install";
const POLL: Duration = Duration::from_secs(2);
/// How long the installer window has to appear.
const APPEAR_POLLS: usize = 30;
/// Consecutive checks without the installer before it counts as closed.
const CLOSED_POLLS: usize = 3;

/// Host effects, so the waiting and recovery rules can run without a Mac.
pub(crate) trait ToolsHost {
    /// `xcode-select -p` succeeds: some developer directory is usable.
    fn selected(&mut self) -> Result<bool, String>;
    /// The Command Line Tools themselves are on disk, not only Xcode.
    fn files_present(&mut self) -> bool;
    fn installer_running(&mut self) -> bool;
    fn request_installer(&mut self) -> Result<bool, String>;
    fn show_installer(&mut self);
    fn open_software_update(&mut self);
    fn pause(&mut self);
}

pub(crate) struct SystemTools;

impl ToolsHost for SystemTools {
    fn selected(&mut self) -> Result<bool, String> {
        succeeds("/usr/bin/xcode-select", &["-p"])
    }

    fn files_present(&mut self) -> bool {
        files_present_under(Path::new(TOOLS_ROOT))
    }

    fn installer_running(&mut self) -> bool {
        succeeds(
            "/usr/bin/pgrep",
            &[
                "-f",
                "Install Command Line Developer Tools.app/Contents/MacOS/",
            ],
        )
        .unwrap_or(false)
    }

    fn request_installer(&mut self) -> Result<bool, String> {
        succeeds("/usr/bin/xcode-select", &["--install"])
    }

    fn show_installer(&mut self) {
        // Opening a running application brings it to the front. Opening it when it
        // is not running would start an installer nothing asked for.
        if self.installer_running() {
            let _ = succeeds("/usr/bin/open", &[INSTALLER_APP]);
        }
    }

    fn open_software_update(&mut self) {
        let _ = succeeds("/usr/bin/open", &[SOFTWARE_UPDATE]);
    }

    fn pause(&mut self) {
        std::thread::sleep(POLL);
    }
}

fn succeeds(program: &str, arguments: &[&str]) -> Result<bool, String> {
    Command::new(program)
        .args(arguments)
        .output()
        .map(|output| output.status.success())
        .map_err(|error| format!("Could not run {program}: {error}"))
}

pub(crate) fn files_present_under(root: &Path) -> bool {
    root.join("usr/bin/clang").is_file()
        && root.join("usr/bin/git").is_file()
        && root.join("SDKs/MacOSX.sdk").is_dir()
}

/// Returns once a developer directory is usable, installing the tools if none is.
/// Xcode on its own is enough here.
pub(crate) fn ensure_selected(
    host: &mut impl ToolsHost,
    log: &impl Fn(&str),
) -> Result<(), String> {
    if host.selected()? {
        return Ok(());
    }
    install_and_wait(host, log)
}

fn installed(host: &mut impl ToolsHost) -> bool {
    host.files_present() && host.selected().unwrap_or(false)
}

/// Opens Apple's installer and waits, without a time limit, while its window is
/// open. Closing that window is how the user cancels.
fn install_and_wait(host: &mut impl ToolsHost, log: &impl Fn(&str)) -> Result<(), String> {
    if installed(host) {
        return Ok(());
    }
    log("Apple's Command Line Tools are not installed. Opening Apple's installer…");
    if !host.installer_running() && !host.request_installer()? {
        return Err("Apple's installer could not be opened. Install the Command Line Tools from Software Update in System Settings, then retry. If they are already installed, run `sudo xcode-select --reset` in Terminal first.".into());
    }
    let mut polls = 0;
    while !host.installer_running() {
        if installed(host) {
            return Ok(());
        }
        if polls == APPEAR_POLLS {
            return Err("Apple's installer window did not appear. Retry at the Mac itself, not over a remote shell, or install the Command Line Tools from Software Update in System Settings.".into());
        }
        host.pause();
        polls += 1;
    }
    host.show_installer();
    signal(log, true);
    log(
        "Waiting for Apple's installer. Click Install in its window. The download comes from Apple, not from MayaFlux, and its progress is shown in that window. To cancel, close that window.",
    );
    let result = wait_for_installer(host);
    signal(log, false);
    if result.is_ok() {
        log("Apple's Command Line Tools are installed.");
    }
    result
}

fn wait_for_installer(host: &mut impl ToolsHost) -> Result<(), String> {
    let mut missed = 0;
    loop {
        if installed(host) {
            return Ok(());
        }
        if host.installer_running() {
            missed = 0;
        } else {
            missed += 1;
            if missed == CLOSED_POLLS {
                return Err("Apple's installer was closed before the Command Line Tools were installed. To try again, retry the installation and complete Apple's installer.".into());
            }
        }
        host.pause();
    }
}

fn signal(log: &impl Fn(&str), waiting: bool) {
    if let Some(line) = Event::ExternalInstaller(waiting).encode() {
        log(&line);
    }
}

/// Runs a Homebrew action, and deals with Homebrew asking for the tools: install
/// them and run it once more, or send outdated ones to Software Update.
pub(crate) fn with_tools_recovery(
    host: &mut impl ToolsHost,
    log: &(impl Fn(&str) + Sync),
    mut action: impl FnMut(&(dyn Fn(&str) + Sync)) -> Result<(), String>,
) -> Result<(), String> {
    let asked = AtomicBool::new(false);
    let result = action(&|line: &str| {
        if line.contains(BREW_HINT) {
            asked.store(true, Ordering::Relaxed);
        }
        log(line);
    });
    let Err(error) = result else {
        return Ok(());
    };
    if !asked.load(Ordering::Relaxed) {
        return Err(error);
    }
    if host.files_present() {
        host.open_software_update();
        return Err(format!(
            "{error}\nApple's Command Line Tools on this Mac are too old. Software Update has been opened: install the Command Line Tools update there, then retry. If none is listed, follow the instructions in the Homebrew output."
        ));
    }
    install_and_wait(host, log)?;
    log("Running Homebrew again…");
    action(&|line: &str| log(line))
}

/// True only when the check ran and found no developer directory.
pub(crate) fn missing() -> bool {
    matches!(SystemTools.selected(), Ok(false))
}

pub(crate) fn show_installer() {
    SystemTools.show_installer();
}

#[cfg(test)]
mod tests;
