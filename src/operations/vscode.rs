//! VS Code setup: the project's run entries and the C/C++ extension.

use std::ffi::OsString;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const DOWNLOAD_PAGE: &str = "https://code.visualstudio.com/";
/// Names the `code` command to use instead of searching for one.
pub const CODE_OVERRIDE: &str = "WEAVE_VSCODE_CLI";

#[derive(Debug, PartialEq)]
pub enum ExtensionSetup {
    Installed,
    AlreadyInstalled,
    CodeNotFound,
    Failed(String),
}

/// What setup did to the project's `.vscode` files.
#[derive(Debug, Default, PartialEq)]
pub struct ProjectFiles {
    pub added: Vec<PathBuf>,
    pub updated: Vec<PathBuf>,
    pub kept: Vec<PathBuf>,
}

/// CMake Tools configures, builds and runs; C/C++ completes and debugs.
const EXTENSIONS: [(&str, &str); 2] = [
    ("ms-vscode.cpptools", "C/C++"),
    ("ms-vscode.cmake-tools", "CMake Tools"),
];
const AGAIN: &str =
    "choose VS Code Setup in Manage Project, or run `Weave manage <project-dir> --vscode-setup`";
/// Generous for a large download on a slow connection, but not forever.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// Current template, and what earlier Weave versions wrote if it has changed.
const FILES: [(&str, &str, Option<&str>); 4] = [
    (
        ".vscode/settings.json",
        include_str!("../../resources/templates/project/vscode/settings.json"),
        Some(include_str!(
            "../../resources/templates/project/vscode/previous/settings.json"
        )),
    ),
    (
        ".vscode/tasks.json",
        include_str!("../../resources/templates/project/vscode/tasks.json"),
        Some(include_str!(
            "../../resources/templates/project/vscode/previous/tasks.json"
        )),
    ),
    (
        ".vscode/launch.json",
        include_str!("../../resources/templates/project/vscode/launch.json"),
        None,
    ),
    (
        ".vscode/extensions.json",
        include_str!("../../resources/templates/project/vscode/extensions.json"),
        None,
    ),
];

impl ExtensionSetup {
    pub fn message(&self) -> String {
        match self {
            Self::Installed => {
                "The VS Code C/C++ and CMake Tools extensions are installed.".to_owned()
            }
            Self::AlreadyInstalled => {
                "The VS Code C/C++ and CMake Tools extensions were already installed.".to_owned()
            }
            Self::CodeNotFound => {
                format!("VS Code was not found. Install it from {DOWNLOAD_PAGE}, then {AGAIN}.")
            }
            Self::Failed(reason) => format!(
                "The VS Code extensions could not be installed. Check the connection, then {AGAIN}.\n{reason}"
            ),
        }
    }
}

impl ProjectFiles {
    pub fn message(&self) -> String {
        let list = |files: &[PathBuf]| {
            files
                .iter()
                .map(|file| file.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut lines = Vec::new();
        if !self.added.is_empty() {
            lines.push(format!("Added {}.", list(&self.added)));
        }
        if !self.updated.is_empty() {
            lines.push(format!("Updated {}.", list(&self.updated)));
        }
        if !self.kept.is_empty() {
            lines.push(format!(
                "Kept your edited {}. Refresh Project Files can replace them, with a backup.",
                list(&self.kept)
            ));
        }
        if lines.is_empty() {
            lines.push("The VS Code project files are already current.".to_owned());
        }
        lines.join("\n")
    }
}

pub(crate) fn templates(name: &str) -> Vec<(&'static str, String)> {
    FILES
        .iter()
        .map(|(path, current, _)| (*path, current.replace("@PROJECT_NAME@", name)))
        .collect()
}

/// Adds the project's VS Code files and brings untouched older ones up to date.
/// Files the user edited are left as they are.
pub fn write_project_files(project: &Path) -> Result<ProjectFiles, String> {
    let (project, name) = super::project_refresh::open_project(project)?;
    let mut report = ProjectFiles::default();
    let mut writes = Vec::new();
    let unix = |text: &str| text.replace("\r\n", "\n");
    // Check every file before writing any.
    for (relative, current, previous) in FILES {
        let path = project.join(relative);
        crate::filesystem::no_links(&path)?;
        let wanted = current.replace("@PROJECT_NAME@", &name);
        let found = match fs::read_to_string(&path) {
            Ok(found) => Some(unix(&found)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => Some(String::new()),
            Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
        };
        let list = match found {
            None => &mut report.added,
            Some(found) if found == unix(&wanted) => continue,
            Some(found)
                if previous
                    .is_some_and(|old| found == unix(&old.replace("@PROJECT_NAME@", &name))) =>
            {
                &mut report.updated
            }
            Some(_) => {
                report.kept.push(relative.into());
                continue;
            }
        };
        list.push(relative.into());
        writes.push((path, wanted));
    }
    for (path, contents) in writes {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }
        crate::filesystem::atomic_write(&path, contents.as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    }
    Ok(report)
}

/// The `code` command, which is often not on `PATH` even when VS Code is installed.
pub fn find_code() -> Option<PathBuf> {
    find_code_from(
        std::env::var_os(CODE_OVERRIDE),
        std::env::var_os("PATH"),
        &known_locations(),
    )
}

fn find_code_from(
    chosen: Option<OsString>,
    path: Option<OsString>,
    known: &[PathBuf],
) -> Option<PathBuf> {
    if let Some(chosen) = chosen.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(chosen)).filter(|code| code.is_file());
    }
    let name = if cfg!(windows) { "code.cmd" } else { "code" };
    path.iter()
        .flat_map(std::env::split_paths)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(name))
        .chain(known.iter().cloned())
        .find(|code| code.is_file())
}

fn known_locations() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let inside = "Visual Studio Code.app/Contents/Resources/app/bin/code";
        let mut roots = vec![PathBuf::from("/Applications")];
        roots.extend(std::env::var_os("HOME").map(|home| Path::new(&home).join("Applications")));
        roots.into_iter().map(|root| root.join(inside)).collect()
    }
    #[cfg(target_os = "windows")]
    {
        [
            ("LOCALAPPDATA", "Programs/Microsoft VS Code/bin/code.cmd"),
            ("ProgramFiles", "Microsoft VS Code/bin/code.cmd"),
        ]
        .iter()
        .filter_map(|(root, rest)| Some(PathBuf::from(std::env::var_os(root)?).join(rest)))
        .collect()
    }
    #[cfg(target_os = "linux")]
    {
        [
            "/usr/bin/code",
            "/usr/share/code/bin/code",
            "/snap/bin/code",
        ]
        .map(PathBuf::from)
        .to_vec()
    }
}

/// The extension step for this machine's VS Code.
pub fn set_up_extensions(log: &(impl Fn(&str) + Sync)) -> ExtensionSetup {
    install_extensions(find_code().as_deref(), INSTALL_TIMEOUT, log)
}

/// Installs whichever of the two extensions VS Code does not already have.
pub fn install_extensions(
    code: Option<&Path>,
    timeout: Duration,
    log: &(impl Fn(&str) + Sync),
) -> ExtensionSetup {
    let Some(code) = code else {
        return ExtensionSetup::CodeNotFound;
    };
    // A failed listing is not decisive: installing again is harmless.
    let installed = run_code(code, &["--list-extensions"], timeout, &|_| {}).unwrap_or_default();
    let missing: Vec<_> = EXTENSIONS
        .into_iter()
        .filter(|(id, _)| {
            !installed
                .lines()
                .any(|line| line.trim().eq_ignore_ascii_case(id))
        })
        .collect();
    if missing.is_empty() {
        return ExtensionSetup::AlreadyInstalled;
    }
    for (id, name) in missing {
        log(&format!(
            "Downloading the {name} extension for VS Code from Microsoft's Visual Studio Marketplace…"
        ));
        if let Err(error) = run_code(code, &["--install-extension", id], timeout, log) {
            return ExtensionSetup::Failed(error);
        }
    }
    ExtensionSetup::Installed
}

/// VS Code's own Node runtime warns about its code, which reads like a failed install.
fn node_noise(line: &str) -> bool {
    (line.starts_with("(node:") && line.contains("Warning:"))
        || (line.starts_with("(Use `") && line.contains("--trace-"))
}

/// Runs `code`, passing on each line. It returns all output, and never waits on
/// processes the command may leave holding its pipes.
fn run_code(
    code: &Path,
    arguments: &[&str],
    timeout: Duration,
    log: &(impl Fn(&str) + Sync),
) -> Result<String, String> {
    let mut command = Command::new(code);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not run {}: {error}", code.display()))?;
    let (sender, lines) = mpsc::channel();
    let pipes: [Box<dyn io::Read + Send>; 2] = [
        Box::new(child.stdout.take().expect("stdout was piped")),
        Box::new(child.stderr.take().expect("stderr was piped")),
    ];
    for pipe in pipes {
        let sender = sender.clone();
        std::thread::spawn(move || {
            for line in io::BufReader::new(pipe).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
    }
    drop(sender);
    let started = Instant::now();
    let mut output = String::new();
    let mut take = |line: String| {
        if node_noise(&line) {
            return;
        }
        log(&line);
        output.push_str(&line);
        output.push('\n');
    };
    let status = loop {
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => take(line),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "VS Code did not finish within {} seconds.",
                timeout.as_secs()
            ));
        }
    };
    while let Ok(line) = lines.recv_timeout(Duration::from_millis(200)) {
        take(line);
    }
    if status.success() {
        Ok(output)
    } else {
        Err(format!("VS Code exited with {status}: {}", output.trim()))
    }
}

#[cfg(test)]
mod tests;
