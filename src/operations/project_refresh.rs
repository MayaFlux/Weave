//! Compare a project with Weave's current templates and replace selected files.
mod skills;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::project::{ProjectOptions, project_template_files};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    Missing,
    Changed,
    Removed,
}

#[derive(Clone, Debug)]
pub struct RefreshFile {
    pub relative: PathBuf,
    pub difference: Difference,
    original: Option<Vec<u8>>,
    replacement: Vec<u8>,
    executable: bool,
}

#[derive(Clone, Debug)]
pub struct RefreshPreview {
    pub project: PathBuf,
    pub files: Vec<RefreshFile>,
    pub notices: Vec<String>,
    pub(crate) skills: Vec<skills::SkillRecord>,
}

#[derive(Debug)]
pub struct RefreshResult {
    pub replaced: usize,
    pub backup: Option<PathBuf>,
}

/// Checks that a folder is a MayaFlux project and reads its CMake project name.
pub(crate) fn open_project(project: &Path) -> Result<(PathBuf, String), String> {
    crate::filesystem::no_links(project)?;
    let project =
        fs::canonicalize(project).map_err(|error| format!("Could not open project: {error}"))?;
    if !project.is_dir()
        || (!project.join("CMakeLists.txt").is_file()
            && !project.join("cmake/mayaflux.cmake").is_file())
    {
        return Err(format!("Not a MayaFlux project: {}", project.display()));
    }
    crate::filesystem::no_links(&project)?;
    let cmake = match fs::read_to_string(project.join("CMakeLists.txt")) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("Could not read CMakeLists.txt: {error}")),
    };
    if !cmake.contains("include(cmake/mayaflux)") && !project.join("cmake/mayaflux.cmake").is_file()
    {
        return Err(format!("Not a MayaFlux project: {}", project.display()));
    }
    let name = cmake
        .lines()
        .find_map(|line| {
            line.trim_start()
                .strip_prefix("project(")
                .and_then(|rest| rest.split_whitespace().next())
                .map(str::to_owned)
        })
        .or_else(|| {
            project
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .ok_or("Could not determine project name")?;
    super::project::validate_name(&name).map_err(|error| error.to_string())?;
    Ok((project, name))
}

pub fn preview(project: &Path) -> Result<RefreshPreview, String> {
    let (project, name) = open_project(project)?;
    let lila_path = project.join("cmake/mayaflux.cmake");
    crate::filesystem::no_links(&lila_path)?;
    let with_lila = match fs::read_to_string(&lila_path) {
        Ok(contents) => contents.contains(super::project::lila_link_block()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(format!("Could not read {}: {error}", lila_path.display())),
    };
    let options = ProjectOptions {
        fetch_assets: false,
        fetch_docs: false,
        skill: None,
        with_lila,
        with_vscode: true,
        copy_shader_sources: false,
    };
    let mut files = Vec::new();
    for (relative, replacement, executable) in project_template_files(&name, options) {
        // Preserve user-owned files instead of replacing them with starter content.
        if relative == Path::new("community.cmake") || relative == Path::new("src/user_project.hpp")
        {
            continue;
        }
        let path = project.join(&relative);
        crate::filesystem::no_links(&path)?;
        let original = match fs::read(&path) {
            Ok(contents) => Some(contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
        };
        let replacement = replacement.into_bytes();
        if original.as_ref() == Some(&replacement) {
            continue;
        }
        let difference = if original.is_some() {
            Difference::Changed
        } else {
            Difference::Missing
        };
        files.push(RefreshFile {
            relative,
            difference,
            original,
            replacement,
            executable,
        });
    }
    let mut notices = Vec::new();
    let skills = skills::append_updates(&project, &mut files, &mut notices);
    Ok(RefreshPreview {
        project,
        files,
        notices,
        skills,
    })
}

pub fn apply(preview: &RefreshPreview, selected: &[PathBuf]) -> Result<RefreshResult, String> {
    if selected.is_empty() {
        return Ok(RefreshResult {
            replaced: 0,
            backup: None,
        });
    }
    let mut changes = Vec::new();
    for relative in selected {
        crate::filesystem::validate_relative(relative)?;
        if changes
            .iter()
            .any(|file: &&RefreshFile| &file.relative == relative)
        {
            return Err(format!(
                "Duplicate refresh selection: {}",
                relative.display()
            ));
        }
        let file = preview
            .files
            .iter()
            .find(|file| &file.relative == relative)
            .ok_or_else(|| format!("File is not in the refresh preview: {}", relative.display()))?;
        changes.push(file);
    }
    verify_current(preview, &changes)?;
    let backup_root = preview.project.join(".weave-refresh-backups");
    crate::filesystem::no_links(&backup_root)?;
    fs::create_dir_all(&backup_root).map_err(|error| error.to_string())?;
    let _lock = crate::filesystem::FileLock::try_acquire(&backup_root.join(".refresh.lock"))
        .map_err(|error| {
            format!("Could not lock the project for refresh. Retry after the other refresh completes: {error}")
        })?;
    verify_current(preview, &changes)?;
    let backup = backup_root.join(format!(
        "{}-{}",
        std::process::id(),
        crate::filesystem::unique_id()
    ));
    crate::filesystem::no_links(&backup)?;
    let mut completed: Vec<&RefreshFile> = Vec::new();
    for file in &changes {
        let target = preview.project.join(&file.relative);
        let saved = backup.join(&file.relative);
        let mut moved_original = false;
        let result: io::Result<()> = (|| {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            if file.original.is_some() {
                if let Some(parent) = saved.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&target, &saved)?;
                moved_original = true;
            }
            if file.difference == Difference::Removed {
                return Ok(());
            }
            crate::filesystem::atomic_write(&target, &file.replacement)?;
            #[cfg(unix)]
            if file.executable {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut restore_errors = Vec::new();
            if moved_original || file.original.is_none() {
                if let Err(error) = fs::remove_file(&target) {
                    if error.kind() != io::ErrorKind::NotFound {
                        restore_errors.push(error.to_string());
                    }
                }
            }
            if moved_original {
                if let Err(error) = fs::rename(&saved, &target) {
                    restore_errors.push(error.to_string());
                }
            }
            for done in completed.iter().rev() {
                let path = preview.project.join(&done.relative);
                if let Err(error) = fs::remove_file(&path) {
                    if error.kind() != io::ErrorKind::NotFound {
                        restore_errors.push(error.to_string());
                    }
                }
                if done.original.is_some() {
                    if let Err(error) = fs::rename(backup.join(&done.relative), &path) {
                        restore_errors.push(error.to_string());
                    }
                }
            }
            let mut message = format!("Could not refresh {}: {error}", file.relative.display());
            if !restore_errors.is_empty() {
                message.push_str(&format!(
                    ". Could not fully restore previous files: {}. Check {}",
                    restore_errors.join("; "),
                    backup.display()
                ));
            }
            return Err(message);
        }
        completed.push(file);
    }
    skills::record(&preview.project, &preview.skills, &completed).map_err(|error| {
        format!("The files were refreshed, but the skill could not be recorded: {error}")
    })?;
    Ok(RefreshResult {
        replaced: completed.len(),
        backup: changes
            .iter()
            .any(|file| file.original.is_some())
            .then_some(backup),
    })
}

fn verify_current(preview: &RefreshPreview, changes: &[&RefreshFile]) -> Result<(), String> {
    crate::filesystem::no_links(&preview.project)?;
    for file in changes {
        let path = preview.project.join(&file.relative);
        crate::filesystem::no_links(&path)?;
        let current = match fs::read(&path) {
            Ok(contents) => Some(contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
        };
        if current != file.original {
            return Err(format!(
                "{} changed since preview. Reopen Refresh Project Files.",
                file.relative.display()
            ));
        }
    }
    skills::verify_entry_dependencies(preview, changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::project::create_project;

    #[test]
    fn refresh_preserves_modified_and_missing_user_project_headers() {
        let root =
            std::env::temp_dir().join(format!("weave-refresh-{}", crate::filesystem::unique_id()));
        fs::create_dir(&root).unwrap();
        let project = create_project("RefreshDemo", &root, ProjectOptions::default())
            .unwrap()
            .path;
        let header = project.join("src/user_project.hpp");

        for contents in [Some(b"custom user code".as_slice()), None] {
            match contents {
                Some(contents) => fs::write(&header, contents).unwrap(),
                None => fs::remove_file(&header).unwrap(),
            }
            fs::remove_file(project.join("CMakePresets.json")).unwrap();
            let before = preview(&project).unwrap();
            assert!(
                before
                    .files
                    .iter()
                    .all(|file| file.relative != Path::new("src/user_project.hpp"))
            );
            let selected: Vec<PathBuf> = before
                .files
                .iter()
                .map(|file| file.relative.clone())
                .collect();
            let result = apply(&before, &selected).unwrap();
            assert_eq!(result.replaced, 1);
            assert!(project.join("CMakePresets.json").is_file());
            assert_eq!(fs::read(&header).ok().as_deref(), contents);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preview_shows_only_missing_and_changed_files_and_apply_respects_selection() {
        let root =
            std::env::temp_dir().join(format!("weave-refresh-{}", crate::filesystem::unique_id()));
        fs::create_dir(&root).unwrap();
        let project = create_project("RefreshDemo", &root, ProjectOptions::default())
            .unwrap()
            .path;
        fs::write(project.join("src/main.cpp"), "custom main").unwrap();
        fs::remove_file(project.join("CMakePresets.json")).unwrap();
        let before = preview(&project).unwrap();
        assert_eq!(before.files.len(), 2);
        assert!(
            before
                .files
                .iter()
                .any(|file| file.relative == Path::new("src/main.cpp")
                    && file.difference == Difference::Changed)
        );
        assert!(
            before
                .files
                .iter()
                .any(|file| file.relative == Path::new("CMakePresets.json")
                    && file.difference == Difference::Missing)
        );
        let result = apply(&before, &[PathBuf::from("src/main.cpp")]).unwrap();
        assert_eq!(result.replaced, 1);
        assert_eq!(
            fs::read(result.backup.unwrap().join("src/main.cpp")).unwrap(),
            b"custom main"
        );
        assert!(!project.join("CMakePresets.json").exists());
        let after = preview(&project).unwrap();
        assert_eq!(after.files.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn apply_rejects_files_changed_after_preview() {
        let root =
            std::env::temp_dir().join(format!("weave-refresh-{}", crate::filesystem::unique_id()));
        fs::create_dir(&root).unwrap();
        let project = create_project("RefreshDemo", &root, ProjectOptions::default())
            .unwrap()
            .path;
        fs::write(project.join("src/main.cpp"), "first edit").unwrap();
        let before = preview(&project).unwrap();
        fs::write(project.join("src/main.cpp"), "second edit").unwrap();
        assert!(apply(&before, &[PathBuf::from("src/main.cpp")]).is_err());
        assert_eq!(
            fs::read(project.join("src/main.cpp")).unwrap(),
            b"second edit"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn apply_rejects_a_link_replacing_a_file_after_preview() {
        use std::os::unix::fs::symlink;

        let temporary = crate::filesystem::Temporary::create().unwrap();
        let project = create_project("RefreshDemo", &temporary.0, ProjectOptions::default())
            .unwrap()
            .path;
        let relative = PathBuf::from("README.md");
        let readme = project.join(&relative);
        fs::write(&readme, "shared contents").unwrap();
        let before = preview(&project).unwrap();
        let outside = temporary.0.join("shared.md");
        fs::rename(&readme, &outside).unwrap();
        symlink(&outside, &readme).unwrap();

        let error = apply(&before, &[relative]).unwrap_err();
        assert!(error.contains("symbolic link"), "{error}");
        assert_eq!(fs::read_link(&readme).unwrap(), outside);
        assert_eq!(fs::read_to_string(outside).unwrap(), "shared contents");
        assert!(!project.join(".weave-refresh-backups").exists());
    }

    #[test]
    fn refresh_preserves_a_custom_entry_and_can_restore_a_missing_stock_entry() {
        use crate::operations::skill::SkillHost;

        let temporary = crate::filesystem::Temporary::create().unwrap();
        let project = create_project(
            "SkillDemo",
            &temporary.0,
            ProjectOptions {
                skill: Some(SkillHost::Claude),
                ..ProjectOptions::default()
            },
        )
        .unwrap()
        .path;
        let entry = project.join(".claude/skills/mayaflux-weave/SKILL.md");
        let reference = project.join(".claude/skills/mayaflux-weave/references/host-setup.md");
        fs::write(&entry, "My own skill entry").unwrap();
        fs::remove_file(&reference).unwrap();
        let custom = preview(&project).unwrap();
        assert!(custom.files.is_empty());
        assert!(
            custom
                .notices
                .iter()
                .any(|message| message.contains("customized"))
        );
        assert_eq!(fs::read_to_string(&entry).unwrap(), "My own skill entry");
        assert!(!reference.exists());

        // A missing entry with recognizable stock references can be restored.
        fs::remove_file(&entry).unwrap();
        let missing = preview(&project).unwrap();
        assert_eq!(missing.files.len(), 2);
        assert!(missing.notices.is_empty());
        let selected: Vec<PathBuf> = missing
            .files
            .iter()
            .map(|file| file.relative.clone())
            .collect();
        apply(&missing, &selected).unwrap();
        assert!(entry.is_file() && reference.is_file());
        assert!(preview(&project).unwrap().files.is_empty());
    }

    #[test]
    fn skill_refresh_rejects_a_concurrent_apply_and_a_stale_preview() {
        use crate::operations::skill::SkillHost;

        let temporary = crate::filesystem::Temporary::create().unwrap();
        let project = create_project(
            "SkillDemo",
            &temporary.0,
            ProjectOptions {
                skill: Some(SkillHost::Codex),
                ..ProjectOptions::default()
            },
        )
        .unwrap()
        .path;
        let entry = project.join(".agents/skills/mayaflux-weave/SKILL.md");
        let older = include_bytes!("../../tests/fixtures/skills/v0.6.2-dev/SKILL.md");
        fs::write(&entry, older).unwrap();
        let before = preview(&project).unwrap();
        assert_eq!(before.files.len(), 1);
        let selected = vec![before.files[0].relative.clone()];
        let backup_root = project.join(".weave-refresh-backups");
        fs::create_dir(&backup_root).unwrap();
        let lock = fs::File::create(backup_root.join(".refresh.lock")).unwrap();
        lock.try_lock().unwrap();
        assert!(apply(&before, &selected).unwrap_err().contains("lock"));
        assert_eq!(fs::read(&entry).unwrap(), older);
        drop(lock);

        fs::write(&entry, "edited after preview").unwrap();
        assert!(
            apply(&before, &selected)
                .unwrap_err()
                .contains("changed since preview")
        );
        assert_eq!(fs::read_to_string(&entry).unwrap(), "edited after preview");
    }

    #[test]
    fn skill_entry_update_requires_its_missing_references_to_be_selected() {
        use crate::operations::skill::SkillHost;

        let temporary = crate::filesystem::Temporary::create().unwrap();
        let project = create_project(
            "SkillDemo",
            &temporary.0,
            ProjectOptions {
                skill: Some(SkillHost::Codex),
                ..ProjectOptions::default()
            },
        )
        .unwrap()
        .path;
        let entry = PathBuf::from(".agents/skills/mayaflux-weave/SKILL.md");
        let reference = PathBuf::from(".agents/skills/mayaflux/SKILL.md");
        let older = include_bytes!("../../tests/fixtures/skills/v0.6.2-dev/SKILL.md");
        fs::write(project.join(&entry), older).unwrap();
        fs::remove_file(project.join(&reference)).unwrap();

        let before = preview(&project).unwrap();
        let error = apply(&before, std::slice::from_ref(&entry)).unwrap_err();
        assert!(
            error.replace('\\', "/").contains("mayaflux/SKILL.md"),
            "{error}"
        );
        assert_eq!(fs::read(project.join(&entry)).unwrap(), older);
        assert!(!project.join(&reference).exists());
        assert_eq!(
            apply(&before, &[reference.clone(), entry])
                .unwrap()
                .replaced,
            2
        );
        assert!(project.join(reference).is_file());
    }

    #[cfg(unix)]
    #[test]
    fn refresh_keeps_a_linked_skill_and_still_restores_other_project_files() {
        use std::os::unix::fs::symlink;

        let temporary = crate::filesystem::Temporary::create().unwrap();
        let project = create_project("SkillDemo", &temporary.0, ProjectOptions::default())
            .unwrap()
            .path;
        let external = temporary.0.join("shared skill");
        fs::create_dir(&external).unwrap();
        let older = include_bytes!("../../tests/fixtures/skills/v0.6.2-dev/SKILL.md");
        fs::write(external.join("SKILL.md"), older).unwrap();
        fs::create_dir_all(project.join(".agents/skills")).unwrap();
        symlink(&external, project.join(".agents/skills/mayaflux-weave")).unwrap();
        fs::remove_file(project.join("CMakePresets.json")).unwrap();

        let before = preview(&project).unwrap();
        assert!(
            before
                .notices
                .iter()
                .any(|message| message.contains("symbolic link"))
        );
        assert_eq!(before.files.len(), 1);
        apply(&before, &[PathBuf::from("CMakePresets.json")]).unwrap();
        assert_eq!(fs::read(external.join("SKILL.md")).unwrap(), older);
        assert_eq!(fs::read_dir(&external).unwrap().count(), 1);
    }

    #[test]
    fn refresh_can_restore_a_missing_cmake_lists_file() {
        let root =
            std::env::temp_dir().join(format!("weave-refresh-{}", crate::filesystem::unique_id()));
        fs::create_dir(&root).unwrap();
        let project = create_project("RefreshDemo", &root, ProjectOptions::default())
            .unwrap()
            .path;
        fs::remove_file(project.join("CMakeLists.txt")).unwrap();
        let before = preview(&project).unwrap();
        let file = before
            .files
            .iter()
            .find(|file| file.relative == Path::new("CMakeLists.txt"))
            .unwrap();
        assert_eq!(file.difference, Difference::Missing);
        apply(&before, &[PathBuf::from("CMakeLists.txt")]).unwrap();
        assert!(
            fs::read_to_string(project.join("CMakeLists.txt"))
                .unwrap()
                .contains("project(RefreshDemo")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preview_rejects_an_unrelated_cmake_project() {
        let root =
            std::env::temp_dir().join(format!("weave-refresh-{}", crate::filesystem::unique_id()));
        fs::create_dir(&root).unwrap();
        fs::write(
            root.join("CMakeLists.txt"),
            "project(Unrelated LANGUAGES CXX)\n",
        )
        .unwrap();
        assert!(preview(&root).is_err());
        assert!(!root.join(".weave-refresh-backups").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
