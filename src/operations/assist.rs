//! What happened to an install, and what to do next, in plain text.

use crate::operations::install::log::{self, Attempt, Outcome};
use crate::operations::skill::registry;
use crate::paths::{self, Env};
use std::fs;
use std::path::{Path, PathBuf};

const REPORT_LINES: usize = 200;

struct MayaFlux {
    version: String,
    prefix: PathBuf,
}

fn installed() -> Option<MayaFlux> {
    crate::platform::mayaflux_prefixes()
        .into_iter()
        .find_map(|prefix| {
            let data = crate::platform::mayaflux_data_root(&prefix).ok()?;
            let text = fs::read(data.join(".version")).ok()?;
            let marker: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let version = marker.get("version")?.as_str()?.to_owned();
            Some(MayaFlux { version, prefix })
        })
}

fn describe(attempt: &Attempt) -> String {
    let stage = attempt.stage.as_deref().unwrap_or("before the first step");
    let outcome = match &attempt.outcome {
        Outcome::Finished => "finished".to_owned(),
        Outcome::Failed(message) => format!("failed at {stage}: {message}"),
        Outcome::Paused(_) => "waiting for a decision".to_owned(),
        Outcome::Interrupted => format!("stopped at {stage}, or is still running"),
    };
    format!("{}, {outcome}", attempt.channel)
}

/// The system and its version, as a bug report needs it.
fn system_name() -> String {
    #[cfg(target_os = "linux")]
    let found = fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|text| pretty_name(&text));
    #[cfg(target_os = "macos")]
    let found = output("/usr/bin/sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}"));
    #[cfg(target_os = "windows")]
    let found = output("cmd", &["/c", "ver"]);
    found.unwrap_or_else(|| std::env::consts::OS.to_owned())
}

#[cfg(not(target_os = "linux"))]
fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let result = std::process::Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|result| result.status.success())?;
    let text = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[cfg(any(target_os = "linux", test))]
fn pretty_name(os_release: &str) -> Option<String> {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|value| value.trim_matches(['"', '\'']).to_owned())
        .filter(|value| !value.is_empty())
}

/// Where things stand on this machine, and the commands that apply.
pub fn status(env: Env, weave: &Path) -> String {
    let mayaflux = installed();
    let log_path = paths::install_log(env);
    let attempt = log_path
        .as_ref()
        .ok()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| log::last_attempt(&bytes));
    let skills = registry::folders(env);
    let run = paths::command(weave);

    let mut lines = vec![format!(
        "Weave {}: {}",
        env!("CARGO_PKG_VERSION"),
        weave.display()
    )];
    lines.push(match &mayaflux {
        Some(found) => format!("MayaFlux: {} at {}", found.version, found.prefix.display()),
        None => "MayaFlux: not installed".to_owned(),
    });
    lines.push(match &attempt {
        Some(attempt) => format!("Last install: {}", describe(attempt)),
        None => "Last install: none recorded".to_owned(),
    });
    lines.push(match &log_path {
        Ok(path) => format!("Install log: {}", path.display()),
        Err(error) => format!("Install log: unavailable, {error}"),
    });
    lines.push(if skills.is_empty() {
        "Skill: not added".to_owned()
    } else {
        let folders: Vec<_> = skills.iter().map(|f| f.display().to_string()).collect();
        format!("Skill: {}", folders.join(", "))
    });

    let unfinished = attempt
        .as_ref()
        .filter(|attempt| attempt.outcome != Outcome::Finished);
    if let Some(attempt) = unfinished {
        let channel = &attempt.channel;
        lines.push(match attempt.outcome {
            Outcome::Paused(_) => format!(
                "Next: to replace the other MayaFlux edition, {run} install {channel} --replace-conflict"
            ),
            Outcome::Interrupted => format!(
                "Next: if no install is running, read the log, correct the cause, then {run} install {channel}"
            ),
            _ => format!("Next: read the log, correct the cause, then {run} install {channel}"),
        });
    }
    if skills.is_empty() {
        lines.push(format!("Next: {run} assist skill <claude|codex|copilot>"));
    }
    if unfinished.is_none() {
        lines.push(match mayaflux {
            Some(_) => format!("Next: {run} new <name>"),
            None => format!("Next: {run} install stable"),
        });
    }
    lines.join("\n")
}

/// The status with the machine and the end of the log, to hand to someone else.
pub fn report(env: Env, weave: &Path) -> String {
    let log = paths::install_log(env)
        .ok()
        .and_then(|path| fs::read(path).ok())
        .map(|bytes| log::tail(&bytes, REPORT_LINES))
        .unwrap_or_else(|| "No install log.".to_owned());
    format!(
        "{}\nSystem: {} {}\nHelp: {} assist\n\nEnd of the install log:\n{log}",
        status(env, weave),
        system_name(),
        std::env::consts::ARCH,
        paths::command(weave)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linux_distribution_is_named_from_os_release() {
        assert_eq!(
            pretty_name("ID=x\nPRETTY_NAME=\"Ubuntu 26.04 LTS\"\n").as_deref(),
            Some("Ubuntu 26.04 LTS")
        );
        assert_eq!(pretty_name("ID=x\n"), None);
    }
}
