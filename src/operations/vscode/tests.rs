use super::*;
use crate::filesystem::Temporary;
use crate::operations::project::{ProjectOptions, create_project};
use serde_json::Value;
use std::fs;
#[cfg(unix)]
use std::sync::Mutex;

fn project(temporary: &Temporary, with_vscode: bool) -> PathBuf {
    create_project(
        "PlayDemo",
        &temporary.0,
        ProjectOptions {
            with_vscode,
            ..ProjectOptions::default()
        },
    )
    .unwrap()
    .path
}

fn json(project: &Path, file: &str) -> Value {
    serde_json::from_slice(&fs::read(project.join(".vscode").join(file)).unwrap()).unwrap()
}

fn entries(value: &Value, key: &str) -> Vec<Value> {
    value[key].as_array().unwrap().clone()
}

#[test]
fn cmake_tools_is_left_nothing_to_ask() {
    let temporary = Temporary::create().unwrap();
    let project = project(&temporary, true);
    let settings = json(&project, "settings.json");
    // A preset or a compiler kit each open a question before the first build.
    assert_eq!(settings["cmake.useCMakePresets"], "never");
    assert_eq!(settings["cmake.enableAutomaticKitScan"], false);
    assert_eq!(settings["cmake.configureOnOpen"], true);
    assert_eq!(settings["cmake.generator"], "Ninja");
    // CMake Tools builds Debug unless told otherwise.
    let build_type = &settings["cmake.defaultVariants"]["buildType"];
    assert_eq!(build_type["default"], "release");
    for (choice, cmake) in [("release", "Release"), ("debug", "Debug")] {
        assert_eq!(build_type["choices"][choice]["buildType"], cmake);
    }
    assert!(settings.get("extensions.recommendations").is_none());
}

#[test]
fn run_entries_and_tasks_leave_the_work_to_cmake_tools() {
    let temporary = Temporary::create().unwrap();
    let project = project(&temporary, true);
    for entry in entries(&json(&project, "launch.json"), "configurations") {
        assert_eq!(entry["program"], "${command:cmake.launchTargetPath}");
    }
    for task in entries(&json(&project, "tasks.json"), "tasks") {
        // Naming a preset fails once presets are off.
        assert!(task.get("preset").is_none(), "{task}");
    }
    assert_eq!(
        json(&project, "extensions.json")["recommendations"],
        serde_json::json!(["ms-vscode.cpptools", "ms-vscode.cmake-tools"])
    );
}

#[test]
fn setup_adds_the_files_to_a_project_made_without_them_once() {
    let temporary = Temporary::create().unwrap();
    let project = project(&temporary, false);
    let first = write_project_files(&project).unwrap();
    assert_eq!(
        (first.added.len(), first.updated.len(), first.kept.len()),
        (4, 0, 0)
    );
    assert!(
        json(&project, "launch.json")
            .to_string()
            .contains("PlayDemo")
    );
    assert_eq!(
        write_project_files(&project).unwrap(),
        ProjectFiles::default()
    );
}

#[test]
fn setup_updates_untouched_old_files_and_keeps_edited_ones() {
    // A checkout on Windows turns the line endings of the embedded templates, and a
    // project may have been written by a build with either ending.
    let settings =
        include_str!("../../../resources/templates/project/vscode/previous/settings.json")
            .replace("\r\n", "\n");
    for written in [settings.clone(), settings.replace('\n', "\r\n")] {
        let temporary = Temporary::create().unwrap();
        let project = project(&temporary, false);
        let vscode = project.join(".vscode");
        fs::create_dir(&vscode).unwrap();
        fs::write(vscode.join("settings.json"), &written).unwrap();
        fs::write(vscode.join("tasks.json"), "{ \"mine\": true }").unwrap();

        let report = write_project_files(&project).unwrap();

        assert_eq!(report.updated, [PathBuf::from(".vscode/settings.json")]);
        assert_eq!(report.kept, [PathBuf::from(".vscode/tasks.json")]);
        assert_eq!(report.added.len(), 2);
        assert_eq!(
            fs::read_to_string(vscode.join("tasks.json")).unwrap(),
            "{ \"mine\": true }"
        );
        assert!(report.message().contains("tasks.json"));
        assert!(report.message().contains("Refresh"));
    }
}

#[test]
fn setup_refuses_a_folder_that_is_not_a_project_and_writes_nothing() {
    let temporary = Temporary::create().unwrap();
    assert!(write_project_files(&temporary.0).is_err());
    assert!(!temporary.0.join(".vscode").exists());
}

#[cfg(unix)]
#[test]
fn setup_never_writes_through_a_link() {
    let temporary = Temporary::create().unwrap();
    let project = project(&temporary, false);
    let outside = temporary.0.join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, project.join(".vscode")).unwrap();
    assert!(write_project_files(&project).is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_chosen_command_replaces_the_search_even_when_it_is_missing() {
    let temporary = Temporary::create().unwrap();
    let known = temporary.0.join("code");
    fs::write(&known, "").unwrap();
    let path = temporary.0.clone().into_os_string();
    assert_eq!(
        find_code_from(
            Some("nowhere".into()),
            Some(path.clone()),
            std::slice::from_ref(&known)
        ),
        None
    );
    assert_eq!(
        find_code_from(Some(known.clone().into()), None, &[]),
        Some(known.clone())
    );
    // An empty value is not a choice.
    assert_eq!(
        find_code_from(Some("".into()), None, std::slice::from_ref(&known)),
        Some(known)
    );
}

#[test]
fn the_command_is_found_on_path_first_then_where_vscode_installs() {
    let temporary = Temporary::create().unwrap();
    let name = if cfg!(windows) { "code.cmd" } else { "code" };
    let on_path = temporary.0.join("on path");
    let bundle = temporary.0.join("Visual Studio Code.app");
    fs::create_dir_all(&on_path).unwrap();
    fs::create_dir_all(&bundle).unwrap();
    let known = [bundle.join(name)];
    let path = Some(on_path.clone().into_os_string());
    assert_eq!(find_code_from(None, path.clone(), &known), None);
    fs::write(&known[0], "").unwrap();
    assert_eq!(
        find_code_from(None, path.clone(), &known),
        Some(known[0].clone())
    );
    fs::write(on_path.join(name), "").unwrap();
    assert_eq!(find_code_from(None, path, &known), Some(on_path.join(name)));
}

#[cfg(unix)]
mod install {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in for `code` that records its arguments.
    fn fake(temporary: &Temporary, body: &str) -> (PathBuf, PathBuf) {
        let directory = temporary.0.join("Visual Studio Code bin");
        fs::create_dir_all(&directory).unwrap();
        let log = directory.join("calls");
        let code = directory.join("code");
        fs::write(
            &code,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&code, fs::Permissions::from_mode(0o755)).unwrap();
        (code, log)
    }

    fn run(code: Option<&Path>, seconds: u64) -> (ExtensionSetup, String) {
        let lines = Mutex::new(String::new());
        let result = install_extensions(code, Duration::from_secs(seconds), &|line| {
            let mut lines = lines.lock().unwrap();
            lines.push_str(line);
            lines.push('\n');
        });
        (result, lines.into_inner().unwrap())
    }

    #[test]
    fn a_missing_vscode_is_reported_as_such() {
        let (result, _) = run(None, 5);
        assert_eq!(result, ExtensionSetup::CodeNotFound);
        assert!(result.message().contains("Manage Project"));
        assert!(result.message().contains("code.visualstudio.com"));
    }

    const BOTH: &str = "echo MS-VSCode.CPPTools; echo ms-vscode.cmake-tools";

    #[test]
    fn installed_extensions_are_not_downloaded_again() {
        let temporary = Temporary::create().unwrap();
        let (code, log) = fake(&temporary, BOTH);
        assert_eq!(run(Some(&code), 5).0, ExtensionSetup::AlreadyInstalled);
        assert_eq!(fs::read_to_string(log).unwrap(), "--list-extensions\n");
    }

    #[test]
    fn only_the_missing_extension_is_downloaded() {
        let temporary = Temporary::create().unwrap();
        // A sibling with a longer name is a different extension.
        let (code, log) = fake(
            &temporary,
            "[ \"$1\" = --list-extensions ] && { echo ms-vscode.cpptools-themes; echo ms-vscode.cmake-tools; }; echo unpacking",
        );
        let (result, progress) = run(Some(&code), 5);
        assert_eq!(result, ExtensionSetup::Installed);
        assert_eq!(
            fs::read_to_string(log).unwrap(),
            "--list-extensions\n--install-extension ms-vscode.cpptools\n"
        );
        assert!(progress.contains("Microsoft"), "{progress}");
        assert!(progress.contains("unpacking"), "{progress}");
    }

    #[test]
    fn a_fresh_vscode_gets_both_and_each_is_named() {
        let temporary = Temporary::create().unwrap();
        let (code, log) = fake(&temporary, "exit 0");
        let (result, progress) = run(Some(&code), 5);
        assert_eq!(result, ExtensionSetup::Installed);
        assert_eq!(
            fs::read_to_string(log).unwrap(),
            "--list-extensions\n--install-extension ms-vscode.cpptools\n--install-extension ms-vscode.cmake-tools\n"
        );
        assert!(progress.contains("C/C++"), "{progress}");
        assert!(progress.contains("CMake Tools"), "{progress}");
    }

    #[test]
    fn a_second_download_that_fails_is_still_a_failure() {
        let temporary = Temporary::create().unwrap();
        let (code, _) = fake(
            &temporary,
            "[ \"$2\" = ms-vscode.cmake-tools ] && exit 1; exit 0",
        );
        assert!(matches!(run(Some(&code), 5).0, ExtensionSetup::Failed(_)));
    }

    #[test]
    fn a_failed_download_keeps_what_vscode_said() {
        let temporary = Temporary::create().unwrap();
        let (code, _) = fake(
            &temporary,
            "[ \"$1\" = --install-extension ] && { echo 'getaddrinfo ENOTFOUND' >&2; exit 1; }; exit 0",
        );
        let (result, _) = run(Some(&code), 5);
        assert!(matches!(&result, ExtensionSetup::Failed(text) if text.contains("ENOTFOUND")));
        assert!(result.message().contains("Manage Project"));
    }

    #[test]
    fn a_listing_that_fails_does_not_stop_the_downloads() {
        let temporary = Temporary::create().unwrap();
        let (code, _) = fake(
            &temporary,
            "[ \"$1\" = --list-extensions ] && exit 1; exit 0",
        );
        assert_eq!(run(Some(&code), 5).0, ExtensionSetup::Installed);
    }

    #[test]
    fn a_hung_command_is_given_up_on() {
        let temporary = Temporary::create().unwrap();
        let (code, _) = fake(&temporary, "sleep 60");
        let started = std::time::Instant::now();
        let (result, _) = run(Some(&code), 1);
        assert!(matches!(&result, ExtensionSetup::Failed(text) if text.contains("did not finish")));
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn a_command_that_cannot_start_is_a_failure_not_a_crash() {
        let temporary = Temporary::create().unwrap();
        let code = temporary.0.join("code");
        fs::write(&code, "not executable").unwrap();
        assert!(matches!(run(Some(&code), 5).0, ExtensionSetup::Failed(_)));
    }
}

#[cfg(unix)]
#[test]
fn node_warnings_from_vscode_are_not_passed_on() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = Temporary::create().unwrap();
    let code = temporary.0.join("code");
    fs::write(
        &code,
        r#"#!/bin/sh
echo '(node:31033) [DEP0169] DeprecationWarning: `url.parse()` behavior is not standardized' >&2
echo '(Use `Code --trace-deprecation ...` to show where the warning was created)' >&2
echo "Installing extension"
[ "$1" = --install-extension ] && { echo '(node:1) ran out of disk' >&2; exit 1; }
exit 0
"#,
    )
    .unwrap();
    fs::set_permissions(&code, fs::Permissions::from_mode(0o755)).unwrap();
    let lines = Mutex::new(String::new());
    let result = install_extensions(Some(&code), Duration::from_secs(5), &|line| {
        lines.lock().unwrap().push_str(line);
        lines.lock().unwrap().push('\n');
    });
    let shown = lines.into_inner().unwrap();
    let ExtensionSetup::Failed(reason) = result else {
        panic!("expected a failure");
    };
    for text in [&shown, &reason] {
        assert!(!text.contains("Deprecation"), "{text}");
        assert!(!text.contains("--trace-deprecation"), "{text}");
        // Only warnings are dropped, not whatever else Node reports.
        assert!(text.contains("ran out of disk"), "{text}");
    }
    assert!(shown.contains("Installing extension"));
}
