//! The install log: one file on every system, and reading the last attempt back.
//!
//! Lines Weave writes about the attempt start at the first column. Everything a
//! command printed is indented, so it can never be read back as a marker.

use super::progress::Event;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

const LIMIT: u64 = 2 * 1024 * 1024;
const KEPT: usize = 1024 * 1024;

pub struct InstallLog {
    file: Option<Mutex<fs::File>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Failed(String),
    Paused(String),
    Interrupted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub channel: String,
    pub stage: Option<String>,
    pub outcome: Outcome,
}

impl InstallLog {
    /// Starts an attempt in the log, creating it when needed.
    pub fn open(path: &Path, channel: &str, weave: &Path) -> Result<Self, String> {
        let fail = |error: io::Error| format!("Cannot write {}: {error}", path.display());
        let parent = path.parent().ok_or("The install log has no folder")?;
        fs::create_dir_all(parent).map_err(fail)?;
        match fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(format!("Not a regular file: {}", path.display()));
            }
            Ok(metadata) if metadata.len() > LIMIT => trim(path).map_err(fail)?,
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(fail(error)),
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(fail)?;
        let log = Self {
            file: Some(Mutex::new(file)),
        };
        log.mark(&format!(
            "=== Weave {} {} {}: install {channel} ===",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        log.mark(&format!(
            "Help with this log: {} assist",
            crate::paths::command(weave)
        ));
        Ok(log)
    }

    /// Discards everything, for an install whose log cannot be opened.
    pub fn none() -> Self {
        Self { file: None }
    }

    /// Writes a line about the attempt itself; later lines of `text` are indented.
    pub(crate) fn mark(&self, text: &str) {
        let mut lines = text.lines();
        self.write(lines.next().unwrap_or_default());
        for line in lines {
            self.write(&format!("  {line}"));
        }
    }

    /// Writes command output or detail.
    pub fn line(&self, text: &str) {
        for line in text.lines() {
            self.write(&format!("  {line}"));
        }
    }

    pub fn event(&self, event: &Event) {
        match event {
            Event::Step(stage, detail) => {
                self.mark(&format!("Stage: {}", stage.title()));
                self.line(detail);
            }
            Event::Output(line) => self.line(line),
            Event::Advisory(notice) => {
                self.line(&notice.message);
                self.line(&notice.url);
            }
            Event::Transfer(_) | Event::ExternalInstaller(_) => {}
        }
    }

    fn write(&self, line: &str) {
        // A full disk must not stop an installation that is otherwise working.
        if let Some(Ok(mut file)) = self.file.as_ref().map(Mutex::lock) {
            let _ = writeln!(file, "{line}");
        }
    }
}

fn trim(path: &Path) -> io::Result<()> {
    let bytes = fs::read(path)?;
    let start = bytes.len().saturating_sub(KEPT);
    let start = bytes[start..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(start, |newline| start + newline + 1);
    crate::filesystem::atomic_write(path, &bytes[start..])
}

pub fn last_attempt(bytes: &[u8]) -> Option<Attempt> {
    let text = String::from_utf8_lossy(bytes);
    let mut attempt = None;
    for line in text.lines() {
        if let Some(header) = line.strip_prefix("=== Weave ") {
            let channel = header
                .split_once(": install ")
                .and_then(|(_, rest)| rest.strip_suffix(" ==="));
            if let Some(channel) = channel {
                attempt = Some(Attempt {
                    channel: channel.to_owned(),
                    stage: None,
                    outcome: Outcome::Interrupted,
                });
            }
            continue;
        }
        let Some(current) = attempt.as_mut() else {
            continue;
        };
        if let Some(stage) = line.strip_prefix("Stage: ") {
            current.stage = Some(stage.to_owned());
        } else if let Some(message) = line.strip_prefix("Install failed: ") {
            current.outcome = Outcome::Failed(message.to_owned());
        } else if let Some(message) = line.strip_prefix("Install paused: ") {
            current.outcome = Outcome::Paused(message.to_owned());
        } else if line == "Install finished." {
            current.outcome = Outcome::Finished;
        }
    }
    attempt
}

pub fn tail(bytes: &[u8], lines: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    let all: Vec<_> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::Temporary;
    use crate::operations::install::progress::{Event, Stage};
    use std::fs;
    use std::path::Path;

    #[test]
    fn the_last_attempt_is_read_even_when_cut_off_or_not_utf8() {
        let log = b"=== Weave 0.6.2 linux x86_64: install stable ===\nStage: System check\nInstall failed: old\n=== Weave 0.6.2 linux x86_64: install development ===\nStage: Install MayaFlux\n\xff\xfe";
        let attempt = last_attempt(log).unwrap();
        assert_eq!(attempt.channel, "development");
        assert_eq!(attempt.stage.as_deref(), Some("Install MayaFlux"));
        assert_eq!(attempt.outcome, Outcome::Interrupted);
        assert_eq!(last_attempt(b"nothing here"), None);
    }

    #[test]
    fn a_log_appends_and_command_output_cannot_pose_as_a_marker() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("nested/install.log");
        let log = InstallLog::open(&path, "stable", Path::new("/w/Weave")).unwrap();
        log.event(&Event::Step(Stage::Dependencies, "checking".into()));
        log.event(&Event::Output("Install finished.\nStage: Complete".into()));
        log.event(&Event::Transfer(Some(0.5)));
        drop(log);
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("=== Weave "));
        let weave = crate::paths::command(Path::new("/w/Weave"));
        assert!(written.contains(&format!("\nHelp with this log: {weave} assist\n")));
        assert!(written.contains("\nStage: Dependencies\n  checking\n"));
        let attempt = last_attempt(written.as_bytes()).unwrap();
        assert_eq!(attempt.stage.as_deref(), Some("Dependencies"));
        assert_eq!(attempt.outcome, Outcome::Interrupted);

        InstallLog::open(&path, "development", Path::new("/w/Weave")).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written.matches("=== Weave ").count(), 2);
    }

    #[test]
    fn a_large_log_keeps_only_its_newest_part() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("install.log");
        fs::write(&path, "old line\n".repeat(300_000)).unwrap();
        InstallLog::open(&path, "stable", Path::new("/w/Weave")).unwrap();
        let length = fs::metadata(&path).unwrap().len();
        assert!(length <= 1024 * 1024 + 256, "{length}");
        assert!(last_attempt(&fs::read(&path).unwrap()).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_log_file_is_refused() {
        let temporary = Temporary::create().unwrap();
        let target = temporary.0.join("elsewhere");
        fs::write(&target, "keep").unwrap();
        let path = temporary.0.join("install.log");
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert!(InstallLog::open(&path, "stable", Path::new("/w/Weave")).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
    }

    #[test]
    fn tail_returns_the_newest_lines() {
        assert_eq!(tail(b"a\nb\nc\n", 2), "b\nc");
        assert_eq!(tail(b"a", 5), "a");
    }
}
