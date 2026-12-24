//! One install attempt: the CLI first, then MayaFlux, then where to get help.

use super::InstallError;
use super::log::InstallLog;
use crate::operations::cli_access::CliAccess;
use std::path::Path;

/// Runs CLI setup before the install so a failed install still leaves a CLI.
/// A failed install names the log and the command that explains it.
pub fn run(
    log: &InstallLog,
    log_path: &Path,
    weave: &Path,
    setup: Option<&dyn Fn() -> Result<CliAccess, String>>,
    install: impl FnOnce() -> Result<String, InstallError>,
    output: &(impl Fn(&str) + Sync),
) -> Result<String, InstallError> {
    let mut weave = weave.to_path_buf();
    let cli = setup.map(|setup| match setup() {
        Ok(access) => {
            log.line(&access.message);
            weave = access.executable;
            access.message
        }
        Err(error) => {
            let warning = format!("Weave CLI setup needs attention: {error}");
            log.line(&warning);
            output(&warning);
            warning
        }
    });
    match install() {
        Ok(message) => {
            log.mark("Install finished.");
            log.line(&message);
            Ok(match cli {
                Some(cli) => format!("{message}\n\n{cli}"),
                None => message,
            })
        }
        Err(error @ InstallError::Conflict { .. }) => {
            log.mark(&format!("Install paused: {error}"));
            Err(error)
        }
        Err(InstallError::Failed(message)) => {
            log.mark(&format!("Install failed: {message}"));
            let logged = if log_path.as_os_str().is_empty() {
                String::new()
            } else {
                format!("\nInstall log: {}", log_path.display())
            };
            Err(InstallError::Failed(format!(
                "{message}{logged}\nHelp: {} assist",
                crate::paths::command(&weave)
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::Temporary;
    use crate::operations::cli_access::CliAccess;
    use crate::operations::install::log::{InstallLog, Outcome, last_attempt};
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;

    #[test]
    fn cli_setup_runs_first_and_a_failure_points_at_assist() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("install.log");
        let log = InstallLog::open(&path, "stable", Path::new("/w/Weave")).unwrap();
        let order = Mutex::new(Vec::new());
        let setup = || {
            order.lock().unwrap().push("cli");
            Err("no PATH".to_owned())
        };
        let error = run(
            &log,
            &path,
            Path::new("/w/Weave"),
            Some(&setup),
            || {
                order.lock().unwrap().push("install");
                Err(InstallError::Failed("brew broke".into()))
            },
            &|_| {},
        )
        .unwrap_err()
        .to_string();
        assert_eq!(*order.lock().unwrap(), ["cli", "install"]);
        assert!(error.contains("brew broke"));
        assert!(error.contains(&format!("Install log: {}", path.display())));
        let weave = crate::paths::command(Path::new("/w/Weave"));
        assert!(error.contains(&format!("Help: {weave} assist")));
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("Weave CLI setup needs attention: no PATH"));
        assert_eq!(
            last_attempt(written.as_bytes()).unwrap().outcome,
            Outcome::Failed("brew broke".into())
        );
    }

    #[test]
    fn success_carries_the_cli_message_and_no_cli_skips_setup() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("install.log");
        let log = InstallLog::open(&path, "stable", Path::new("/w/Weave")).unwrap();
        let setup = || {
            Ok(CliAccess {
                executable: "/installed/Weave".into(),
                message: "CLI ready".into(),
            })
        };
        let message = run(
            &log,
            &path,
            Path::new("/w/Weave"),
            Some(&setup),
            || Ok("MayaFlux installed".to_owned()),
            &|_| {},
        )
        .unwrap();
        assert_eq!(message, "MayaFlux installed\n\nCLI ready");
        assert_eq!(
            last_attempt(&fs::read(&path).unwrap()).unwrap().outcome,
            Outcome::Finished
        );
        let message = run(
            &log,
            &path,
            Path::new("/w/Weave"),
            None,
            || Ok("MayaFlux installed".to_owned()),
            &|_| {},
        )
        .unwrap();
        assert_eq!(message, "MayaFlux installed");
    }

    #[test]
    fn a_stream_conflict_is_a_pause_and_is_returned_unchanged() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("install.log");
        let log = InstallLog::open(&path, "stable", Path::new("/w/Weave")).unwrap();
        let error = run(
            &log,
            &path,
            Path::new("/w/Weave"),
            None,
            || {
                Err(InstallError::Conflict {
                    installed_formula: "mayaflux-dev".into(),
                })
            },
            &|_| {},
        )
        .unwrap_err();
        assert!(matches!(error, InstallError::Conflict { .. }));
        assert!(matches!(
            last_attempt(&fs::read(&path).unwrap()).unwrap().outcome,
            Outcome::Paused(_)
        ));
    }

    #[test]
    fn a_failure_names_the_cli_that_setup_installed() {
        let temporary = Temporary::create().unwrap();
        let path = temporary.0.join("install.log");
        let log = InstallLog::open(&path, "stable", Path::new("/downloads/Weave")).unwrap();
        let setup = || {
            Ok(CliAccess {
                executable: "/installed/Weave".into(),
                message: "CLI ready".into(),
            })
        };
        let error = run(
            &log,
            &path,
            Path::new("/downloads/Weave"),
            Some(&setup),
            || Err(InstallError::Failed("brew broke".into())),
            &|_| {},
        )
        .unwrap_err()
        .to_string();
        let installed = crate::paths::command(Path::new("/installed/Weave"));
        assert!(
            error.contains(&format!("Help: {installed} assist")),
            "{error}"
        );
    }

    #[test]
    fn a_failure_without_a_log_names_no_log() {
        let error = run(
            &InstallLog::none(),
            Path::new(""),
            Path::new("/w/Weave"),
            None,
            || Err(InstallError::Failed("brew broke".into())),
            &|_| {},
        )
        .unwrap_err()
        .to_string();
        assert!(!error.contains("Install log:"), "{error}");
        assert!(error.contains("assist"), "{error}");
    }
}
