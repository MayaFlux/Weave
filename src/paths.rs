//! Where Weave keeps its own files.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Environment lookup, passed in so tests never read the real home folder.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

pub fn process_env(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

fn absolute(env: Env, name: &str) -> Option<PathBuf> {
    env(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// An executable written so that it runs when pasted into a terminal.
pub fn command(executable: &Path) -> String {
    quoted(executable, cfg!(target_os = "windows"))
}

fn quoted(executable: &Path, windows: bool) -> String {
    let text = executable.display().to_string();
    match (windows, text.contains(char::is_whitespace)) {
        // A bare path runs in both Command Prompt and PowerShell.
        (true, false) => text,
        // PowerShell treats a quoted path as a string without the call operator.
        (true, true) => format!("& \"{text}\""),
        (false, _) => format!("\"{text}\""),
    }
}

pub fn home(env: Env) -> Result<PathBuf, String> {
    let variable = if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    };
    absolute(env, variable).ok_or_else(|| format!("Could not determine user home from {variable}"))
}

/// The XDG state folder for Weave, on every system.
pub fn state_dir(env: Env) -> Result<PathBuf, String> {
    match absolute(env, "XDG_STATE_HOME") {
        Some(base) => Ok(base.join("weave")),
        None => Ok(home(env)?.join(".local/state/weave")),
    }
}

pub fn install_log(env: Env) -> Result<PathBuf, String> {
    if cfg!(target_os = "windows") {
        absolute(env, "LOCALAPPDATA")
            .map(|local| local.join("weave_install.log"))
            .ok_or_else(|| "LOCALAPPDATA was not found".to_owned())
    } else if cfg!(target_os = "macos") {
        Ok(home(env)?.join("Library/Logs/Weave/install.log"))
    } else {
        Ok(state_dir(env)?.join("install.log"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_only(name: &str) -> Option<OsString> {
        matches!(name, "HOME" | "USERPROFILE").then(|| std::env::temp_dir().into_os_string())
    }

    #[test]
    fn state_dir_prefers_an_absolute_xdg_value() {
        let relative = |name: &str| match name {
            "XDG_STATE_HOME" => Some("relative".into()),
            other => home_only(other),
        };
        assert_eq!(
            state_dir(&relative).unwrap(),
            std::env::temp_dir().join(".local/state/weave")
        );
        let absolute = |name: &str| match name {
            "XDG_STATE_HOME" => Some(std::env::temp_dir().join("xdg").into_os_string()),
            other => home_only(other),
        };
        assert_eq!(
            state_dir(&absolute).unwrap(),
            std::env::temp_dir().join("xdg/weave")
        );
    }

    #[test]
    fn a_printed_command_can_be_pasted_into_its_shell() {
        let spaced = Path::new(r"C:\Users\A B\Weave.exe");
        let plain = Path::new(r"C:\Users\ab\Weave.exe");
        assert_eq!(quoted(spaced, true), r#"& "C:\Users\A B\Weave.exe""#);
        assert_eq!(quoted(plain, true), r"C:\Users\ab\Weave.exe");
        assert_eq!(quoted(Path::new("/a b/Weave"), false), "\"/a b/Weave\"");
    }

    #[test]
    fn a_missing_or_relative_home_is_an_error() {
        assert!(home(&|_| None).is_err());
        assert!(home(&|_| Some("somewhere".into())).is_err());
        assert!(home(&|_| Some(OsString::new())).is_err());
    }

    #[test]
    fn the_install_log_has_its_native_place() {
        let env = |name: &str| match name {
            "LOCALAPPDATA" => Some(std::env::temp_dir().join("local").into_os_string()),
            other => home_only(other),
        };
        let expected = if cfg!(target_os = "windows") {
            std::env::temp_dir().join("local/weave_install.log")
        } else if cfg!(target_os = "macos") {
            std::env::temp_dir().join("Library/Logs/Weave/install.log")
        } else {
            std::env::temp_dir().join(".local/state/weave/install.log")
        };
        assert_eq!(install_log(&env).unwrap(), expected);
    }
}
