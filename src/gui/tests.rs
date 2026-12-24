//! GUI state and presentation regression tests.

use super::create::project_creation_outcome;
use super::state::{GuiState, OperationKind};
use super::update::show_update_notice;
use crate::operations::project::{ProjectCreationResult, ProjectOptions, create_project};
use crate::operations::weave_release;
use crate::{MainWindow, ResultKind};
use slint::Model;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter, set_platform};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

#[test]
fn one_operation_owns_the_gui_until_its_matching_completion() {
    let mut state = GuiState::default();
    let first = state.begin(OperationKind::Validation).unwrap();
    assert!(state.begin(OperationKind::RunReport).is_none());
    assert!(!state.finish(first.id + 1));
    assert!(state.is_current(first.id));
    assert!(state.finish(first.id));
    assert!(!state.is_current(first.id));
    assert!(state.begin(OperationKind::RunReport).is_some());
}

#[test]
fn cancellation_only_targets_the_current_operation() {
    let mut state = GuiState::default();
    let first = state.begin(OperationKind::Validation).unwrap();
    assert!(state.cancel_active());
    assert!(first.cancellation.load(Ordering::Relaxed));
    assert!(state.finish(first.id));
    let second = state.begin(OperationKind::RunReport).unwrap();
    assert!(!second.cancellation.load(Ordering::Relaxed));
}

#[test]
fn stopping_a_run_requests_collection_without_forcing_termination() {
    let mut state = GuiState::default();
    let run = state.begin(OperationKind::RunReport).unwrap();

    assert!(state.stop_active_run());
    assert!(run.stop_requested.load(Ordering::Relaxed));
    assert!(!run.cancellation.load(Ordering::Relaxed));

    assert!(state.cancel_active());
    assert!(run.cancellation.load(Ordering::Relaxed));
}

#[test]
fn project_cancel_does_not_stop_an_installation() {
    let mut state = GuiState::default();
    let installation = state.begin(OperationKind::Install).unwrap();
    assert!(!state.cancel_active());
    assert!(!installation.cancellation.load(Ordering::Relaxed));
}

#[test]
fn selecting_a_new_project_discards_its_previous_refresh_preview() {
    let mut state = GuiState::default();
    state.select_project(PathBuf::from("first"));
    state.store_refresh_preview(crate::operations::project_refresh::RefreshPreview {
        skills: Vec::new(),
        project: PathBuf::from("first"),
        files: Vec::new(),
        notices: Vec::new(),
    });
    state.select_project(PathBuf::from("second"));
    assert_eq!(state.selected_project(), Some(Path::new("second")));
    assert!(state.refresh_preview().is_none());
}

pub(super) struct HeadlessPlatform;

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

#[test]
fn fake_release_turns_on_the_gui_update_banner() {
    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    assert!(!window.get_update_available());
    assert!(window.get_install_cli_access());

    let directory = std::env::temp_dir().join(format!(
        "weave-gui-update-{}",
        crate::filesystem::unique_id()
    ));
    let state_path = directory.join("update-check.json");

    let release = serde_json::json!({
        "tag_name": "v0.7.0", "draft": false, "prerelease": false,
        "html_url": "https://github.com/MayaFlux/Weave/releases/tag/v0.7.0"
    });
    let notice =
        weave_release::check_with(&state_path, 1_000_000, "0.6.0", || Some(release)).unwrap();
    show_update_notice(&window, notice);

    assert!(window.get_update_available());
    assert_eq!(window.get_update_version().as_str(), "0.7.0");
    assert_eq!(
        window.get_update_url().as_str(),
        "https://github.com/MayaFlux/Weave/releases/tag/v0.7.0"
    );

    for result in [Ok("Installed".into()), Err("Consent cancelled".into())] {
        let mut progress = crate::operations::install::progress::Progress::new(
            crate::operations::install::progress::Platform::Windows,
        );
        progress.receive(crate::operations::install::progress::Event::Advisory(
            crate::operations::install::progress::Advisory {
                vendor: "NVIDIA".into(),
                message: "Update the installed NVIDIA driver".into(),
                url: "https://www.nvidia.com/en-us/drivers/".into(),
            },
        ));
        progress.finish(result);
        super::install::sync_install_progress(&window, &progress);
        assert_eq!(window.get_install_advisories().row_count(), 1);
        assert_eq!(
            window.get_install_advisories().row_data(0).unwrap().vendor,
            "NVIDIA"
        );
    }
    super::install::sync_install_progress(
        &window,
        &crate::operations::install::progress::Progress::new(
            crate::operations::install::progress::Platform::Windows,
        ),
    );
    assert_eq!(window.get_install_advisories().row_count(), 0);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn project_creation_outcome_returns_to_projects_only_after_success() {
    let success = project_creation_outcome(Ok(ProjectCreationResult {
        asset_warning: None,
        docs: None,
        path: PathBuf::from("created project"),
        git_warning: None,
    }));
    let warning = project_creation_outcome(Ok(ProjectCreationResult {
        asset_warning: None,
        docs: None,
        path: PathBuf::from("created project with warning"),
        git_warning: Some("Git could not be initialized".to_owned()),
    }));
    let failure = project_creation_outcome(create_project(
        "invalid name",
        Path::new("."),
        ProjectOptions::default(),
    ));

    assert!(success.return_to_projects);
    assert!(warning.return_to_projects);
    assert!(!failure.return_to_projects);
    assert_eq!(failure.kind, ResultKind::Error);
}

#[test]
fn folder_creation_outcome_reports_one_or_several_projects_and_failures() {
    use crate::operations::project_from::FolderCreation;
    let made = |names: &[&str], warning: Option<&str>, skipped: usize| FolderCreation {
        projects: names
            .iter()
            .map(|name| ProjectCreationResult {
                asset_warning: warning.map(str::to_owned),
                docs: None,
                path: PathBuf::from(name),
                git_warning: None,
            })
            .collect(),
        skipped,
    };

    let one = super::create::folder_creation_outcome(Ok(made(&["one"], None, 2)));
    assert!(one.return_to_projects);
    assert_eq!(one.kind, ResultKind::Success);
    assert!(one.message.contains("one"));
    assert!(one.message.contains("Skipped 2 files"));

    let several = super::create::folder_creation_outcome(Ok(made(&["a", "b"], None, 0)));
    assert!(several.message.contains("Created 2 projects"));
    assert!(!several.message.contains("Skipped"));

    let warned =
        super::create::folder_creation_outcome(Ok(made(&["a", "b"], Some("fetch failed"), 0)));
    assert_eq!(warned.kind, ResultKind::Warning);
    assert!(warned.message.contains("fetch failed"));

    let failure = super::create::folder_creation_outcome(Err(
        crate::operations::project::ProjectCreationError::new("nope"),
    ));
    assert!(!failure.return_to_projects);
    assert_eq!(failure.kind, ResultKind::Error);
    assert_eq!(failure.message, "nope");
}

#[test]
fn example_summary_describes_a_folder_and_reports_a_bad_one() {
    let directory = std::env::temp_dir().join(format!(
        "weave-summary-test-{}",
        crate::filesystem::unique_id()
    ));
    for name in ["alpha", "beta"] {
        std::fs::create_dir_all(directory.join(name).join("src")).unwrap();
        std::fs::write(directory.join(name).join("src/user_project.hpp"), "//").unwrap();
    }
    let both = super::create::summarize_examples(&directory);
    assert_eq!(both.count, 2);
    assert!(both.text.contains("alpha, beta"));
    assert!(!both.has_assets);

    let one = super::create::summarize_examples(&directory.join("alpha"));
    assert_eq!(one.count, 1);
    assert_eq!(one.first_name.as_deref(), Some("alpha"));

    let bad = super::create::summarize_examples(&directory.join("missing"));
    assert_eq!(bad.count, 0);
    assert!(!bad.text.is_empty());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn asset_browser_scroll_keeps_the_header_and_actions_in_place() {
    use crate::{AppScreen, AssetChoice, AssetPickerState};
    use slint::{ComponentHandle, LogicalPosition, PhysicalSize, VecModel, platform::WindowEvent};

    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    let size = PhysicalSize::new(900, 760);
    window.window().set_size(size);
    window.show().unwrap();
    let rows = (0..32)
        .map(|index| AssetChoice {
            id: format!("asset_{index}").into(),
            description: format!("Project asset {index}").into(),
            size: "4 KiB".into(),
            available: true,
            availability: "Available".into(),
            selected: index == 0,
        })
        .collect::<Vec<_>>();
    window
        .global::<AssetPickerState>()
        .set_rows(Rc::new(VecModel::from(rows)).into());

    for screen in [AppScreen::ManageProject, AppScreen::CreateProject] {
        window.set_asset_browser_open(false);
        window.set_screen(screen);
        window.set_asset_browser_open(true);

        let before = window.window().take_snapshot().unwrap();
        window
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(320.0, 430.0),
                delta_x: 0.0,
                delta_y: -320.0,
            });
        let after = window.window().take_snapshot().unwrap();
        let stride = before.width() as usize * 4;
        let before = before.as_bytes();
        let after = after.as_bytes();

        assert_ne!(
            before[stride * 310..stride * 615],
            after[stride * 310..stride * 615]
        );
        assert_eq!(before[..stride * 160], after[..stride * 160]);
        assert_eq!(before[stride * 710..], after[stride * 710..]);
    }
}

#[cfg(unix)]
#[test]
fn managed_project_stays_resolved_until_the_user_selects_another_folder() {
    use super::controller::GuiController;
    use crate::operations::project_refresh::preview;
    use std::{fs, os::unix::fs::symlink};

    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    let controller = GuiController::new(&window);
    let temporary = crate::filesystem::Temporary::create().unwrap();
    let first = temporary.0.join("first project");
    let second = temporary.0.join("second project");
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();

    let alias = temporary.0.join("project alias");
    symlink(&first, &alias).unwrap();
    let selected = controller.select_project(&alias).unwrap();
    assert_eq!(selected, first.canonicalize().unwrap());
    fs::remove_file(&alias).unwrap();
    symlink(&second, &alias).unwrap();
    assert_eq!(controller.selected_project(), Some(selected.clone()));

    fs::rename(&first, temporary.0.join("moved first")).unwrap();
    symlink(&second, &first).unwrap();
    assert!(preview(&selected).unwrap_err().contains("symbolic link"));

    let reselected = controller.select_project(&alias).unwrap();
    assert_eq!(reselected, second.canonicalize().unwrap());
    assert_eq!(controller.selected_project(), Some(reselected));
}

#[test]
fn installing_without_apple_tools_asks_before_anything_starts() {
    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    let controller = super::controller::GuiController::new(&window);
    super::install::register(&window, &controller);

    assert!(!super::install::ask_before_apple_tools(
        &window, "stable", false, false
    ));
    assert!(!window.get_tools_confirmation_open());

    assert!(super::install::ask_before_apple_tools(
        &window,
        "development",
        true,
        true
    ));
    assert!(window.get_tools_confirmation_open());
    assert_eq!(window.get_pending_install_channel(), "development");
    assert!(window.get_install_replace_confirmed());
    assert!(!window.get_busy());
    assert!(!window.get_install_progress_open());

    window.invoke_cancel_apple_tools();
    assert!(!window.get_tools_confirmation_open());
    assert!(!window.get_install_replace_confirmed());
    assert!(!window.get_busy());
    assert!(window.get_result_open());
}

#[test]
fn waiting_for_apple_installer_is_shown_only_while_it_lasts() {
    use crate::operations::install::progress::{Event, Platform, Progress};

    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    let mut progress = Progress::new(Platform::Macos);
    for waiting in [true, false, true] {
        progress.receive(Event::ExternalInstaller(waiting));
        super::install::sync_install_progress(&window, &progress);
        assert_eq!(window.get_install_waiting_external(), waiting);
    }
    progress.finish(Err("Closed".into()));
    super::install::sync_install_progress(&window, &progress);
    assert!(!window.get_install_waiting_external());
}

#[test]
fn a_missing_vscode_opens_a_popup_and_other_results_do_not() {
    use crate::operations::vscode::ExtensionSetup;

    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    for quiet in [
        ExtensionSetup::Installed,
        ExtensionSetup::AlreadyInstalled,
        ExtensionSetup::Failed("offline".into()),
    ] {
        super::vscode::offer_download(&window, &quiet);
        assert!(!window.get_vscode_missing_open());
    }
    super::vscode::offer_download(&window, &ExtensionSetup::CodeNotFound);
    assert!(window.get_vscode_missing_open());
}

/// Headless, with the clipboard kept where a test can read it.
struct ClipboardPlatform(Rc<std::cell::RefCell<String>>);

impl Platform for ClipboardPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }

    fn set_clipboard_text(&self, text: &str, clipboard: slint::platform::Clipboard) {
        if matches!(clipboard, slint::platform::Clipboard::DefaultClipboard) {
            *self.0.borrow_mut() = text.to_owned();
        }
    }
}

#[test]
fn a_failed_install_offers_a_report_that_can_be_copied() {
    use super::install::show_install_outcome;
    use crate::operations::install::progress::{Platform as Stages, Progress};

    let copied = Rc::new(std::cell::RefCell::new(String::new()));
    set_platform(Box::new(ClipboardPlatform(Rc::clone(&copied)))).unwrap();
    let window = MainWindow::new().unwrap();
    let report =
        "Last install: stable, failed at Install MayaFlux: brew broke\nInstall log: /x/install.log";

    let mut progress = Progress::new(Stages::current());
    show_install_outcome(&window, &mut progress, Err("brew broke".into()), || {
        report.to_owned()
    });
    assert!(window.get_install_failed());
    assert_eq!(window.get_install_report(), report);
    window.invoke_copy_report();
    assert_eq!(*copied.borrow(), report);

    show_install_outcome(&window, &mut progress, Ok("done".into()), || {
        panic!("a successful install needs no report")
    });
    assert!(!window.get_install_failed());
    assert!(window.get_install_report().is_empty());
}

#[test]
fn linux_sets_up_the_cli_before_its_package_check() {
    use super::install::check_after_cli_setup;
    use std::cell::RefCell;

    let order = RefCell::new(Vec::new());
    let found = check_after_cli_setup(
        true,
        || order.borrow_mut().push("cli"),
        || {
            order.borrow_mut().push("check");
            7
        },
    );
    assert_eq!(found, 7);
    assert_eq!(*order.borrow(), ["cli", "check"]);
    check_after_cli_setup(false, || panic!("the box is unticked"), || ());
}

#[test]
fn leaving_apples_tools_question_does_not_claim_nothing_changed() {
    set_platform(Box::new(HeadlessPlatform)).unwrap();
    let window = MainWindow::new().unwrap();
    let controller = super::controller::GuiController::new(&window);
    super::install::register(&window, &controller);

    window.invoke_cancel_apple_tools();
    let message = window.get_result_message();
    assert!(message.contains("MayaFlux was not installed"), "{message}");
    assert!(message.contains("command line"), "{message}");

    window.set_install_cli_access(false);
    window.invoke_cancel_apple_tools();
    assert_eq!(
        window.get_result_message(),
        "Nothing was installed or changed."
    );
}
