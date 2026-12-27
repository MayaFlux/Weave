use super::{ProjectOptionError, resolve_project};
use crate::filesystem::no_links;
use crate::operations::skill::{Bundle, SkillHost, project_bundles, write};
use std::fs;
use std::path::Path;

/// Adds the skill to a project. An existing copy is only checked: project
/// copies change through Refresh.
pub(crate) fn install_project_skill(
    project_path: &Path,
    host: SkillHost,
) -> Result<bool, ProjectOptionError> {
    let project = resolve_project(project_path)?;
    let skills = project.join(host.project_dir());
    no_links(&skills).map_err(ProjectOptionError::Failure)?;
    add_project_copy(&skills)
}

/// Writes the two folders into `skills` unless they are there already.
pub(crate) fn add_project_copy(skills: &Path) -> Result<bool, ProjectOptionError> {
    let [weave, guide] = project_bundles();
    let entry = skills.join(weave.name);
    let mut added = false;
    if fs::symlink_metadata(&entry).is_ok() {
        verify_installed(&entry, &weave)?;
    } else {
        write::write(skills, &weave).map_err(ProjectOptionError::Failure)?;
        added = true;
    }
    // An existing guide folder may hold a newer copy, or the person's own.
    if fs::symlink_metadata(skills.join(guide.name)).is_err() {
        write::write(skills, &guide).map_err(ProjectOptionError::Failure)?;
        added = true;
    }
    Ok(added)
}

fn verify_installed(directory: &Path, bundle: &Bundle) -> Result<(), ProjectOptionError> {
    for (relative, contents) in &bundle.files {
        let file = directory.join(relative);
        no_links(&file).map_err(ProjectOptionError::Failure)?;
        let matches_bundle = fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file())
            && write::digest(&fs::read(&file)?) == write::digest(contents);
        if !matches_bundle {
            return Err(ProjectOptionError::Failure(format!(
                "Existing skill file differs, is missing, or is not a regular file: {}. Review stock skill updates with Weave manage <project> --refresh, or move the existing skill folder aside to install a fresh copy.",
                file.display(),
            )));
        }
    }
    Ok(())
}
