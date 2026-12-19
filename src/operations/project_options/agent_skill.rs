use super::{ProjectOptionError, resolve_project};
use crate::filesystem::{no_links, unique_id};
use crate::resources::AGENT_SKILL_RESOURCES;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Clone, Copy, Debug)]
pub enum AgentSkill {
    Codex,
    Claude,
    Copilot,
}

impl FromStr for AgentSkill {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "codex" => Ok(Self::Codex),
            "claude" => Ok(Self::Claude),
            "copilot" => Ok(Self::Copilot),
            _ => Err(format!(
                "Unknown agent {name:?}. Choose codex, claude, or copilot."
            )),
        }
    }
}

impl AgentSkill {
    pub(crate) const ALL: [Self; 3] = [Self::Codex, Self::Claude, Self::Copilot];

    pub(crate) fn directory(self) -> PathBuf {
        let location = match self {
            Self::Codex => ".agents",
            Self::Claude => ".claude",
            Self::Copilot => ".github",
        };
        Path::new(location).join("skills/mayaflux-weave")
    }

    pub(crate) fn files(self) -> impl Iterator<Item = (PathBuf, &'static str)> {
        let directory = self.directory();
        AGENT_SKILL_RESOURCES
            .iter()
            .map(move |(relative, contents)| (directory.join(relative), *contents))
    }
}

pub(crate) fn install_agent_skill(
    project_path: &Path,
    skill: AgentSkill,
) -> Result<bool, ProjectOptionError> {
    let project = resolve_project(project_path)?;
    let destination = project.join(skill.directory());
    no_links(&destination).map_err(ProjectOptionError::Failure)?;
    if fs::symlink_metadata(&destination).is_ok() {
        return verify_installed(&destination);
    }

    let parent = destination.parent().expect("skill has a parent directory");
    fs::create_dir_all(parent)?;
    no_links(parent).map_err(ProjectOptionError::Failure)?;
    // Stage a complete bundle so another invocation sees either a whole skill or no skill.
    let staging = parent.join(format!(
        ".weave-skill-{}-{}",
        std::process::id(),
        unique_id()
    ));
    fs::create_dir(&staging)?;
    let result = (|| {
        for (relative, contents) in AGENT_SKILL_RESOURCES {
            let file = staging.join(relative);
            fs::create_dir_all(file.parent().expect("skill file has a parent directory"))?;
            fs::write(file, contents)?;
        }
        no_links(&destination).map_err(ProjectOptionError::Failure)?;
        if fs::symlink_metadata(&destination).is_ok() {
            return verify_installed(&destination);
        }
        match fs::rename(&staging, &destination) {
            Ok(()) => Ok(true),
            Err(_) if fs::symlink_metadata(&destination).is_ok() => verify_installed(&destination),
            Err(error) => Err(error.into()),
        }
    })();
    if !matches!(result, Ok(true)) {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

fn verify_installed(directory: &Path) -> Result<bool, ProjectOptionError> {
    for (relative, contents) in AGENT_SKILL_RESOURCES {
        let file = directory.join(relative);
        no_links(&file).map_err(ProjectOptionError::Failure)?;
        let matches_bundle = fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file())
            && fs::read_to_string(&file)?.lines().eq(contents.lines());
        if !matches_bundle {
            return Err(ProjectOptionError::Failure(format!(
                "Existing skill file differs, is missing, or is not a regular file: {}. Review stock skill updates with Weave manage <project> --refresh, or move the existing skill folder aside to install a fresh copy.",
                file.display(),
            )));
        }
    }
    Ok(false)
}
