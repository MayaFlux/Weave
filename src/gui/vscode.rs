//! VS Code setup from Create Project and Manage Project.

use super::controller::GuiController;
use super::state::OperationKind;
use super::view::publish_result;
use crate::operations::vscode::{self, ExtensionSetup};
use crate::{MainWindow, ResultKind};
use slint::ComponentHandle;
use std::path::Path;

/// Explains how to get VS Code when it could not be found.
pub(super) fn offer_download(window: &MainWindow, setup: &ExtensionSetup) {
    if *setup == ExtensionSetup::CodeNotFound {
        window.set_vscode_missing_open(true);
    }
}

pub(super) fn register(window: &MainWindow, controller: &GuiController) {
    let weak = window.as_weak();
    window.on_open_vscode_download(move || {
        if let Some(window) = weak.upgrade() {
            window.set_vscode_missing_open(false);
        }
        std::thread::spawn(|| {
            let _ = webbrowser::open(vscode::DOWNLOAD_PAGE);
        });
    });

    let weak = window.as_weak();
    window.on_dismiss_vscode_missing(move || {
        if let Some(window) = weak.upgrade() {
            window.set_vscode_missing_open(false);
        }
    });

    let controller = controller.clone();
    window.on_setup_vscode(move || {
        controller.with_window(|window| {
            let Some(project) = controller.selected_project() else {
                return;
            };
            let Some(ticket) = controller.begin(OperationKind::VsCodeSetup) else {
                return;
            };
            publish_result(
                window,
                ResultKind::Success,
                "Setting up VS Code",
                "Adding the project's run entries.".to_owned(),
            );
            window.set_result_busy(true);
            let worker = controller.clone();
            std::thread::spawn(move || set_up_project(&worker, ticket.id, &project));
        });
    });
}

fn set_up_project(controller: &GuiController, ticket: u64, project: &Path) {
    let files = match vscode::write_project_files(project) {
        Ok(files) => files.message(),
        Err(error) => {
            controller.complete(ticket, move |window| {
                publish_result(window, ResultKind::Error, "Could not set up VS Code", error);
            });
            return;
        }
    };
    append(controller, ticket, files);
    let setup = extension(controller, ticket);
    controller.complete(ticket, move |window| {
        let (kind, title) = match setup {
            ExtensionSetup::Installed | ExtensionSetup::AlreadyInstalled => {
                (ResultKind::Success, "VS Code is set up")
            }
            _ => (ResultKind::Warning, "VS Code setup is incomplete"),
        };
        let message = format!("{}\n{}", window.get_result_message(), setup.message());
        publish_result(window, kind, title, message);
        offer_download(window, &setup);
    });
}

/// Installs the extensions, showing what VS Code reports in the open result view.
pub(super) fn extension(controller: &GuiController, ticket: u64) -> ExtensionSetup {
    vscode::set_up_extensions(&|line| append(controller, ticket, line.to_owned()))
}

fn append(controller: &GuiController, ticket: u64, line: String) {
    controller.post(ticket, move |window| {
        let shown = window.get_result_message();
        window.set_result_message(format!("{shown}\n{line}").into());
    });
}
