//! Project and community module creation from the desktop UI.

use super::asset_picker::AssetPicker;
use super::controller::GuiController;
use super::state::OperationKind;
use super::view::publish_result;
use crate::filesystem::resolve_selected_directory;
use crate::operations::community::{self, CommunityModuleOptions, create_community_module};
use crate::operations::project::{
    self, ProjectCreationError, ProjectCreationResult, ProjectOptions, create_project_with_assets,
};
use crate::operations::project_from::{self, FolderCreation, FolderRequest, create_from_folder};
use crate::operations::vscode::ExtensionSetup;
use crate::{AppScreen, MainWindow, ResultKind};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CreationField {
    ProjectName,
    Destination,
    ModuleName,
    ModuleVersion,
}

struct CreationFieldError {
    field: CreationField,
    message: String,
}

/// Validates the form and resolves the selected folder for the creation worker.
fn project_form_destination(name: &str, destination: &Path) -> Result<PathBuf, CreationFieldError> {
    project::validate_name(name).map_err(|error| CreationFieldError {
        field: CreationField::ProjectName,
        message: error.to_string(),
    })?;
    form_destination(destination)
}

/// Resolves the selected destination folder.
fn form_destination(destination: &Path) -> Result<PathBuf, CreationFieldError> {
    if destination.as_os_str().is_empty() {
        return Err(CreationFieldError {
            field: CreationField::Destination,
            message: "Choose a project destination.".to_owned(),
        });
    }

    resolve_selected_directory(destination).map_err(|message| CreationFieldError {
        field: CreationField::Destination,
        message,
    })
}

/// Returns the first module field the user can correct before creation.
fn community_form_error(
    name: &str,
    version: &str,
    destination: &Path,
) -> Option<CreationFieldError> {
    if let Err(error) = community::validate_name(name) {
        return Some(CreationFieldError {
            field: CreationField::ModuleName,
            message: error.to_string(),
        });
    }

    if let Err(error) = community::validate_min_version(if version.trim().is_empty() {
        "0.5.0"
    } else {
        version.trim()
    }) {
        return Some(CreationFieldError {
            field: CreationField::ModuleVersion,
            message: error.to_string(),
        });
    }

    destination
        .as_os_str()
        .is_empty()
        .then(|| CreationFieldError {
            field: CreationField::Destination,
            message: "Choose a community module destination.".to_owned(),
        })
}

/// Connects both creation forms to the shared operations.
/// Filesystem work runs on workers so the forms stay responsive.
pub(super) fn register(window: &MainWindow, controller: &GuiController, assets: &AssetPicker) {
    let browser = assets.clone();
    let weak = window.as_weak();
    window.on_load_create_assets(move || {
        if let Some(window) = weak.upgrade() {
            browser.load(&window, None);
        }
    });

    let weak_window_for_picker = window.as_weak();
    window.on_choose_destination(move || {
        let Some(window) = weak_window_for_picker.upgrade() else {
            return;
        };
        let current = window.get_destination().to_string();
        let mut picker = rfd::FileDialog::new();
        if !current.is_empty() {
            picker = picker.set_directory(current);
        }
        if let Some(destination) = picker.pick_folder() {
            window.set_destination(destination.display().to_string().into());
            window.set_destination_error("".into());
        }
    });

    let weak_window_for_examples = window.as_weak();
    window.on_choose_example_folder(move || {
        let Some(window) = weak_window_for_examples.upgrade() else {
            return;
        };
        let current = window.get_example_folder().to_string();
        let mut picker = rfd::FileDialog::new();
        if !current.is_empty() {
            picker = picker.set_directory(current);
        }
        let Some(folder) = picker.pick_folder() else {
            return;
        };
        let shown = folder.display().to_string();
        window.set_example_folder(shown.clone().into());
        window.set_example_summary("Reading the folder…".into());
        window.set_example_count(0);
        window.set_example_has_assets(false);
        let weak = window.as_weak();
        std::thread::spawn(move || {
            let summary = summarize_examples(&folder);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                if window.get_example_folder().as_str() != shown {
                    return;
                }
                window.set_example_summary(summary.text.into());
                window.set_example_count(summary.count);
                window.set_example_has_assets(summary.has_assets);
                if summary.count == 1 && window.get_project_name().is_empty() {
                    window.set_project_name(summary.first_name.unwrap_or_default().into());
                }
            });
        });
    });

    let weak_window_for_clear = window.as_weak();
    window.on_clear_example_folder(move || {
        if let Some(window) = weak_window_for_clear.upgrade() {
            window.set_example_folder("".into());
            window.set_example_summary("".into());
            window.set_example_count(0);
            window.set_example_has_assets(false);
        }
    });

    let creation = controller.clone();
    let browser = assets.clone();
    window.on_create_project(move || {
        creation.with_window(|window| {
            if window.get_busy() {
                return;
            }

            window.set_project_name_error("".into());
            window.set_destination_error("".into());

            let Some(ticket) = creation.begin(OperationKind::CreateProject) else {
                return;
            };

            let name = window.get_project_name().to_string();
            let destination = window.get_destination().to_string();
            let folder = window.get_example_folder().to_string();
            let fetch_listed = window.get_fetch_listed_assets();
            // With several examples the name is not used; with one, a typed name replaces the folder's.
            let folder_name = (window.get_example_count() == 1 && !name.trim().is_empty())
                .then(|| name.trim().to_owned());
            let (selected, _) = browser.download(false);
            let options = ProjectOptions {
                with_lila: window.get_with_lila(),
                with_vscode: window.get_with_vscode(),
                copy_shader_sources: window.get_copy_shader_sources(),
                fetch_assets: !selected.is_empty(),
                fetch_docs: window.get_fetch_docs(),
                agent_skill: None,
            };

            let worker = creation.clone();
            std::thread::spawn(move || {
                let checked = match (folder.is_empty(), folder_name.as_deref()) {
                    (true, _) => project_form_destination(&name, Path::new(&destination)),
                    (false, Some(chosen)) => {
                        project_form_destination(chosen, Path::new(&destination))
                    }
                    (false, None) => form_destination(Path::new(&destination)),
                };
                let destination = match checked {
                    Ok(destination) => destination,
                    Err(error) => {
                        worker.complete(ticket.id, move |window| match error.field {
                            CreationField::ProjectName => {
                                window.set_project_name_error(error.message.into());
                            }
                            CreationField::Destination => {
                                window.set_destination_error(error.message.into());
                            }
                            _ => unreachable!(),
                        });
                        return;
                    }
                };

                let mut outcome = if folder.is_empty() {
                    project_creation_outcome(create_project_with_assets(
                        &name,
                        &destination,
                        options,
                        Some(&selected),
                    ))
                } else {
                    folder_creation_outcome(create_from_folder(FolderRequest {
                        folder: Path::new(&folder),
                        name: folder_name.as_deref(),
                        destination: &destination,
                        options,
                        fetch_listed,
                        installed: selected,
                    }))
                };
                let mut extension = None;
                if options.with_vscode && outcome.return_to_projects {
                    let started = outcome.message.clone();
                    worker.post(ticket.id, move |window| {
                        publish_result(window, ResultKind::Success, "Setting up VS Code", started);
                        window.set_result_busy(true);
                    });
                    let setup = super::vscode::extension(&worker, ticket.id);
                    outcome.message = format!("{}\n{}", outcome.message, setup.message());
                    if !matches!(
                        setup,
                        ExtensionSetup::Installed | ExtensionSetup::AlreadyInstalled
                    ) {
                        outcome.kind = ResultKind::Warning;
                    }
                    extension = Some(setup);
                }
                worker.complete(ticket.id, move |window| {
                    if outcome.return_to_projects {
                        window.set_screen(AppScreen::Projects);
                    }
                    publish_result(window, outcome.kind, outcome.title, outcome.message);
                    if let Some(setup) = &extension {
                        super::vscode::offer_download(window, setup);
                    }
                });
            });
        });
    });

    let community = controller.clone();
    window.on_create_community_module(move || {
        community.with_window(|window| {
            if window.get_busy() {
                return;
            }

            window.set_module_name_error("".into());
            window.set_module_min_version_error("".into());
            window.set_destination_error("".into());

            let name = window.get_module_name().to_string();
            let version = window.get_module_min_version().to_string();
            let destination = window.get_destination().to_string();
            if let Some(error) = community_form_error(&name, &version, Path::new(&destination)) {
                match error.field {
                    CreationField::ModuleName => window.set_module_name_error(error.message.into()),
                    CreationField::ModuleVersion => {
                        window.set_module_min_version_error(error.message.into())
                    }
                    CreationField::Destination => {
                        window.set_destination_error(error.message.into())
                    }
                    _ => unreachable!(),
                }
                return;
            }

            let Some(ticket) = community.begin(OperationKind::CreateCommunityModule) else {
                return;
            };

            let options = CommunityModuleOptions {
                description: window.get_module_description().to_string(),
                min_version: version,
                needs_lila: window.get_community_needs_lila(),
                use_gtest: window.get_community_use_gtest(),
            };

            let worker = community.clone();
            std::thread::spawn(move || {
                let (kind, title, message) =
                    match create_community_module(&name, Path::new(&destination), &options) {
                        Ok(result) => match result.git_warning {
                            Some(warning) => (
                                ResultKind::Warning,
                                "Module created with a warning",
                                format!("Created at:\n{}\n\n{warning}", result.path.display()),
                            ),
                            None => (
                                ResultKind::Success,
                                "Community module created",
                                format!("Created at:\n{}", result.path.display()),
                            ),
                        },
                        Err(error) => (
                            ResultKind::Error,
                            "Could not create community module",
                            error.to_string(),
                        ),
                    };
                worker.complete(ticket.id, move |window| {
                    publish_result(window, kind, title, message);
                });
            });
        });
    });
}

/// Tells the form whether creation succeeded and which notice to show.
pub(super) struct ProjectCreationOutcome {
    pub return_to_projects: bool,
    pub kind: ResultKind,
    pub title: &'static str,
    pub message: String,
}

/// Returns to Projects only after a successful creation.
pub(super) fn project_creation_outcome(
    result: Result<ProjectCreationResult, ProjectCreationError>,
) -> ProjectCreationOutcome {
    match result {
        Ok(result) => {
            let mut message = format!("Created at:\n{}", result.path.display());
            let mut warning = false;
            for text in [result.git_warning, result.asset_warning]
                .into_iter()
                .flatten()
            {
                warning = true;
                message.push_str(&format!("\n\n{text}"));
            }
            if let Some(docs) = result.docs {
                let (complete, text) = match docs {
                    Ok(report) => (report.complete(), report.message()),
                    Err(error) => (false, error),
                };
                message.push_str(&format!("\n\n{text}"));
                if !complete {
                    warning = true;
                    message.push_str("\nUse Fetch Docs in Manage Project to retry.");
                }
            }
            let (kind, title) = if warning {
                (ResultKind::Warning, "Project created with a warning")
            } else {
                (ResultKind::Success, "Project created")
            };
            ProjectCreationOutcome {
                return_to_projects: true,
                kind,
                title,
                message,
            }
        }
        Err(error) => ProjectCreationOutcome {
            return_to_projects: false,
            kind: ResultKind::Error,
            title: "Could not create project",
            message: error.to_string(),
        },
    }
}

/// What the Create screen shows once a folder of examples has been read.
pub(super) struct ExampleSummary {
    pub text: String,
    pub count: i32,
    pub has_assets: bool,
    pub first_name: Option<String>,
}

/// Reads a chosen folder without creating anything, for the Create screen.
pub(super) fn summarize_examples(folder: &Path) -> ExampleSummary {
    match project_from::discover(folder) {
        Ok(examples) => {
            let names: Vec<&str> = examples
                .iter()
                .map(|example| example.name.as_str())
                .collect();
            let text = if names.len() == 1 {
                format!("1 example: {}", names[0])
            } else {
                let shown = names.iter().take(6).copied().collect::<Vec<_>>().join(", ");
                let more = if names.len() > 6 { ", …" } else { "" };
                format!(
                    "{} examples, one project each, named after their folders: {shown}{more}",
                    names.len()
                )
            };
            ExampleSummary {
                text,
                count: names.len() as i32,
                has_assets: examples.iter().any(|example| example.has_assets()),
                first_name: names.first().map(|name| (*name).to_owned()),
            }
        }
        Err(error) => ExampleSummary {
            text: error.to_string(),
            count: 0,
            has_assets: false,
            first_name: None,
        },
    }
}

/// Tells the form how creating projects from a folder went.
pub(super) fn folder_creation_outcome(
    result: Result<FolderCreation, ProjectCreationError>,
) -> ProjectCreationOutcome {
    let made = match result {
        Ok(made) => made,
        Err(error) => {
            return ProjectCreationOutcome {
                return_to_projects: false,
                kind: ResultKind::Error,
                title: "Could not create projects",
                message: error.to_string(),
            };
        }
    };
    let skipped = made.skipped;
    let mut outcome = if made.projects.len() == 1 {
        project_creation_outcome(Ok(made.projects.into_iter().next().unwrap()))
    } else {
        let mut message = format!("Created {} projects:", made.projects.len());
        let mut warning = false;
        for project in made.projects {
            message.push_str(&format!("\n{}", project.path.display()));
            for text in [project.git_warning, project.asset_warning]
                .into_iter()
                .flatten()
            {
                warning = true;
                message.push_str(&format!("\n  {text}"));
            }
        }
        ProjectCreationOutcome {
            return_to_projects: true,
            kind: if warning {
                ResultKind::Warning
            } else {
                ResultKind::Success
            },
            title: if warning {
                "Projects created with a warning"
            } else {
                "Projects created"
            },
            message,
        }
    };
    if skipped > 0 {
        outcome.message.push_str(&format!(
            "\n\nSkipped {skipped} files in src and the shader folder that are not C++ sources or shaders."
        ));
    }
    outcome
}

/// Chooses a familiar starting folder for the creation picker.
pub(super) fn default_gui_destination() -> std::path::PathBuf {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);

    if let Some(home) = home.filter(|path| path.is_dir()) {
        #[cfg(windows)]
        let preferred = home.join("Documents");
        #[cfg(not(windows))]
        let preferred = home.join("Projects");
        if preferred.is_dir() {
            return preferred;
        }
        return home;
    }

    std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
}

#[cfg(test)]
mod form_tests {
    use super::{CreationField, community_form_error, project_form_destination};
    use std::path::Path;

    #[test]
    fn project_form_reports_invalid_name_and_destination() {
        let destination = std::env::temp_dir();
        assert_eq!(
            project_form_destination("bad name", &destination)
                .err()
                .map(|error| error.field),
            Some(CreationField::ProjectName)
        );

        let missing = destination.join(format!(
            "weave-missing-form-destination-{}",
            crate::filesystem::unique_id()
        ));
        assert_eq!(
            project_form_destination("GoodName", &missing)
                .err()
                .map(|error| error.field),
            Some(CreationField::Destination)
        );
        assert!(project_form_destination("GoodName", &destination).is_ok());
    }

    #[test]
    fn community_form_identifies_invalid_name_and_version() {
        assert_eq!(
            community_form_error("Bad Name", "0.5.0", Path::new(".")).map(|error| error.field),
            Some(CreationField::ModuleName)
        );
        assert_eq!(
            community_form_error("good_name", "latest", Path::new(".")).map(|error| error.field),
            Some(CreationField::ModuleVersion)
        );
        assert!(community_form_error("good_name", "", Path::new(".")).is_none());
    }
}
