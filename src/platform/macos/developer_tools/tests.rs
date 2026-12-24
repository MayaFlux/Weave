use super::{ToolsHost, ensure_selected, files_present_under, with_tools_recovery};
use crate::operations::install::progress::Event;
use std::fs;
use std::sync::Mutex;

/// Each field is a script indexed by the number of pauses so far.
struct Mac {
    pauses: usize,
    selected: fn(usize) -> bool,
    files: fn(usize) -> bool,
    running: fn(usize) -> bool,
    request: Result<bool, &'static str>,
    requests: usize,
    shown: usize,
    software_update: usize,
}

impl Mac {
    /// A fresh Mac whose user installs the tools after five polls.
    fn fresh() -> Self {
        Self {
            pauses: 0,
            selected: |n| n >= 5,
            files: |n| n >= 5,
            running: |n| n >= 1,
            request: Ok(true),
            requests: 0,
            shown: 0,
            software_update: 0,
        }
    }

    /// A Mac with working tools.
    fn ready() -> Self {
        Self {
            selected: |_| true,
            files: |_| true,
            running: |_| false,
            ..Self::fresh()
        }
    }
}

impl ToolsHost for Mac {
    fn selected(&mut self) -> Result<bool, String> {
        Ok((self.selected)(self.pauses))
    }
    fn files_present(&mut self) -> bool {
        (self.files)(self.pauses)
    }
    fn installer_running(&mut self) -> bool {
        (self.running)(self.pauses)
    }
    fn request_installer(&mut self) -> Result<bool, String> {
        self.requests += 1;
        self.request.map_err(str::to_owned)
    }
    fn show_installer(&mut self) {
        self.shown += 1;
    }
    fn open_software_update(&mut self) {
        self.software_update += 1;
    }
    fn pause(&mut self) {
        self.pauses += 1;
        assert!(self.pauses < 100_000, "waiting never ends");
    }
}

fn run(mac: &mut Mac) -> (Result<(), String>, Vec<Event>) {
    let events = Mutex::new(Vec::new());
    let result = ensure_selected(mac, &|line| {
        events.lock().unwrap().push(Event::decode(line))
    });
    (result, events.into_inner().unwrap())
}

fn waiting_states(events: &[Event]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::ExternalInstaller(waiting) => Some(*waiting),
            _ => None,
        })
        .collect()
}

#[test]
fn working_tools_open_nothing() {
    let mut mac = Mac::ready();
    let (result, events) = run(&mut mac);
    result.unwrap();
    assert_eq!((mac.requests, mac.shown, mac.pauses), (0, 0, 0));
    assert!(waiting_states(&events).is_empty());
}

#[test]
fn xcode_without_separate_tools_is_not_interrupted() {
    let mut mac = Mac {
        files: |_| false,
        ..Mac::ready()
    };
    run(&mut mac).0.unwrap();
    assert_eq!(mac.requests, 0);
}

#[test]
fn missing_tools_open_apple_installer_once_and_wait_for_them() {
    let mut mac = Mac::fresh();
    let (result, events) = run(&mut mac);
    result.unwrap();
    assert_eq!((mac.requests, mac.shown, mac.pauses), (1, 1, 5));
    assert_eq!(waiting_states(&events), [true, false]);
    assert!(events.iter().any(|event| {
        let text = event.text();
        text.contains("from Apple") && text.contains("close that window")
    }));
}

#[test]
fn a_very_slow_download_is_never_timed_out() {
    let mut mac = Mac {
        selected: |n| n >= 20_000,
        files: |n| n >= 20_000,
        ..Mac::fresh()
    };
    run(&mut mac).0.unwrap();
    assert_eq!(mac.shown, 1);
}

#[test]
fn an_installer_already_open_is_reused() {
    let mut mac = Mac {
        running: |_| true,
        request: Err("must not be called"),
        ..Mac::fresh()
    };
    run(&mut mac).0.unwrap();
    assert_eq!((mac.requests, mac.shown), (0, 1));
}

#[test]
fn a_late_installer_window_is_still_picked_up() {
    let mut mac = Mac {
        selected: |n| n >= 20,
        files: |n| n >= 20,
        running: |n| n >= 10,
        ..Mac::fresh()
    };
    run(&mut mac).0.unwrap();
    assert_eq!(mac.shown, 1);
}

#[test]
fn an_installer_that_never_appears_is_reported_instead_of_waited_for() {
    let mut mac = Mac {
        selected: |_| false,
        files: |_| false,
        running: |_| false,
        ..Mac::fresh()
    };
    let (result, events) = run(&mut mac);
    let error = result.unwrap_err();
    assert!(error.contains("did not appear"), "{error}");
    assert!(error.contains("Software Update"), "{error}");
    assert!(mac.pauses <= 60);
    assert_ne!(waiting_states(&events).last(), Some(&true));
}

#[test]
fn a_refused_request_fails_at_once_with_a_way_out() {
    let mut mac = Mac {
        selected: |_| false,
        files: |_| true,
        running: |_| false,
        request: Ok(false),
        ..Mac::fresh()
    };
    let error = run(&mut mac).0.unwrap_err();
    assert!(error.contains("xcode-select --reset"), "{error}");
    assert_eq!(mac.pauses, 0);
}

#[test]
fn a_request_that_cannot_run_keeps_its_cause() {
    let mut mac = Mac {
        running: |_| false,
        request: Err("Could not run xcode-select: denied"),
        ..Mac::fresh()
    };
    assert!(run(&mut mac).0.unwrap_err().contains("denied"));
}

#[test]
fn closing_apple_installer_cancels_and_stops_waiting() {
    let mut mac = Mac {
        selected: |_| false,
        files: |_| false,
        running: |n| (1..8).contains(&n),
        ..Mac::fresh()
    };
    let (result, events) = run(&mut mac);
    let error = result.unwrap_err();
    assert!(error.contains("closed before"), "{error}");
    assert!(error.contains("retry"), "{error}");
    assert_eq!(waiting_states(&events), [true, false]);
}

#[test]
fn one_missed_process_check_is_not_a_cancellation() {
    let mut mac = Mac {
        selected: |n| n >= 12,
        files: |n| n >= 12,
        running: |n| n >= 1 && n % 3 != 0,
        ..Mac::fresh()
    };
    run(&mut mac).0.unwrap();
}

#[test]
fn tools_arriving_as_the_window_closes_count_as_installed() {
    let mut mac = Mac {
        selected: |n| n >= 8,
        files: |n| n >= 8,
        running: |n| (1..6).contains(&n),
        ..Mac::fresh()
    };
    run(&mut mac).0.unwrap();
}

#[test]
fn a_half_written_install_is_not_accepted() {
    let root = crate::filesystem::Temporary::create().unwrap();
    let root = &root.0;
    assert!(!files_present_under(root));
    fs::create_dir_all(root.join("usr/bin")).unwrap();
    fs::write(root.join("usr/bin/clang"), "").unwrap();
    fs::write(root.join("usr/bin/git"), "").unwrap();
    assert!(!files_present_under(root), "no SDK yet");
    fs::create_dir_all(root.join("SDKs/MacOSX.sdk")).unwrap();
    assert!(files_present_under(root));
    fs::remove_file(root.join("usr/bin/clang")).unwrap();
    assert!(!files_present_under(root));
}

const MISSING: &str = "  xcode-select --install";
const OUTDATED: &str = "  sudo xcode-select --install";

/// Runs a brew stand-in that prints `outputs[n]` and fails while it is non-empty.
fn brew(mac: &mut Mac, outputs: &[(&str, bool)]) -> (Result<(), String>, usize) {
    let mut runs = 0;
    let result = with_tools_recovery(mac, &|_| {}, |log| {
        let (line, succeeds) = outputs[runs.min(outputs.len() - 1)];
        runs += 1;
        log(line);
        if succeeds {
            Ok(())
        } else {
            Err("command exited with 1".into())
        }
    });
    (result, runs)
}

#[test]
fn a_successful_brew_run_ignores_the_tools_hint() {
    let mut mac = Mac::fresh();
    let (result, runs) = brew(&mut mac, &[(MISSING, true)]);
    result.unwrap();
    assert_eq!((runs, mac.requests, mac.software_update), (1, 0, 0));
}

#[test]
fn an_unrelated_brew_failure_is_passed_through_unchanged() {
    let mut mac = Mac::fresh();
    let (result, runs) = brew(&mut mac, &[("Error: network unreachable", false)]);
    assert_eq!(result.unwrap_err(), "command exited with 1");
    assert_eq!((runs, mac.requests, mac.software_update), (1, 0, 0));
}

#[test]
fn brew_asking_for_missing_tools_installs_them_and_retries() {
    let mut mac = Mac {
        selected: |_| true,
        ..Mac::fresh()
    };
    let (result, runs) = brew(&mut mac, &[(MISSING, false), ("done", true)]);
    result.unwrap();
    assert_eq!((runs, mac.requests), (2, 1));
}

#[test]
fn brew_still_asking_after_the_retry_does_not_loop() {
    let mut mac = Mac {
        selected: |_| true,
        ..Mac::fresh()
    };
    let (result, runs) = brew(&mut mac, &[(MISSING, false)]);
    assert!(result.is_err());
    assert_eq!((runs, mac.requests), (2, 1));
}

#[test]
fn a_cancelled_tools_install_does_not_rerun_brew() {
    let mut mac = Mac {
        files: |_| false,
        running: |n| (1..4).contains(&n),
        ..Mac::fresh()
    };
    let (result, runs) = brew(&mut mac, &[(MISSING, false)]);
    assert!(result.unwrap_err().contains("closed before"));
    assert_eq!(runs, 1);
}

#[test]
fn outdated_tools_open_software_update_and_remove_nothing() {
    let mut mac = Mac::ready();
    let (result, runs) = brew(&mut mac, &[(OUTDATED, false)]);
    let error = result.unwrap_err();
    assert!(error.contains("too old"), "{error}");
    assert!(error.contains("Software Update"), "{error}");
    assert!(error.contains("command exited with 1"), "{error}");
    assert_eq!((runs, mac.requests, mac.software_update), (1, 0, 1));
}
