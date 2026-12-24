//! The skill folders Weave writes: what is in them and where they go.

pub mod fetch;
pub mod registry;
pub mod write;

use crate::paths::{self, Env};
use crate::resources::{GUIDE_REVISION, GUIDE_SKILL, WEAVE_SKILL};
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// A tool that reads skills, named by whoever asks for the skill.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillHost {
    Claude,
    Codex,
    Copilot,
}

impl FromStr for SkillHost {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "claude" => Ok(Self::Claude),
            "codex" => Ok(Self::Codex),
            "copilot" => Ok(Self::Copilot),
            _ => Err(format!(
                "Unknown tool {name:?}. Choose claude, codex, or copilot."
            )),
        }
    }
}

impl SkillHost {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Copilot];

    /// The folder read in every project on this machine.
    pub fn home_dir(self, env: Env) -> Result<PathBuf, String> {
        match self {
            Self::Claude => match env("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
            {
                Some(config) => Ok(config.join("skills")),
                None => Ok(paths::home(env)?.join(".claude/skills")),
            },
            Self::Codex | Self::Copilot => Ok(paths::home(env)?.join(".agents/skills")),
        }
    }

    /// The folder read inside one project, relative to it.
    pub fn project_dir(self) -> &'static str {
        match self {
            Self::Claude => ".claude/skills",
            Self::Codex => ".agents/skills",
            Self::Copilot => ".github/skills",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Bundled,
    Fetched,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    pub name: &'static str,
    pub source: Source,
    pub revision: Option<String>,
    /// UTC, `YYYY-MM-DDTHH:MM:SSZ`, so that text order is time order.
    pub date: String,
    pub files: Vec<(PathBuf, Vec<u8>)>,
}

/// The skills carried inside this build: Weave's own, then the MayaFlux guide.
pub fn bundled(weave: &Path) -> [Bundle; 2] {
    let weave = weave.display().to_string();
    let (revision, date) = GUIDE_REVISION
        .trim()
        .split_once(' ')
        .unwrap_or((GUIDE_REVISION.trim(), ""));
    [
        Bundle {
            name: "mayaflux-weave",
            source: Source::Bundled,
            revision: None,
            date: String::new(),
            files: WEAVE_SKILL
                .iter()
                .map(|(path, text)| {
                    (
                        PathBuf::from(path),
                        text.replace("@WEAVE@", &weave).into_bytes(),
                    )
                })
                .collect(),
        },
        Bundle {
            name: "mayaflux",
            source: Source::Bundled,
            revision: Some(revision.to_owned()),
            date: date.to_owned(),
            files: GUIDE_SKILL
                .iter()
                .map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec()))
                .collect(),
        },
    ]
}

/// Project copies are committed and read by others, so they name the command
/// rather than where this machine keeps it.
pub fn project_bundles() -> [Bundle; 2] {
    bundled(Path::new("Weave"))
}

/// The files a new project copy consists of, relative to the project.
pub(crate) fn project_files(host: SkillHost) -> Vec<(PathBuf, String, bool)> {
    project_bundles()
        .iter()
        .flat_map(|bundle| {
            let folder = Path::new(host.project_dir()).join(bundle.name);
            let marker = (
                folder.join(write::MARKER),
                write::marker_text(bundle),
                false,
            );
            bundle
                .files
                .iter()
                .map(move |(relative, contents)| {
                    let text = String::from_utf8_lossy(contents).into_owned();
                    (folder.join(relative), text, false)
                })
                .chain(std::iter::once(marker))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn environment(claude: Option<&'static str>) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |name: &str| match name {
            "HOME" | "USERPROFILE" => Some(std::env::temp_dir().into_os_string()),
            "CLAUDE_CONFIG_DIR" => claude.map(Into::into),
            _ => None,
        }
    }

    #[test]
    fn claude_config_dir_must_be_absolute() {
        let home = std::env::temp_dir().join(".claude/skills");
        for value in [None, Some(""), Some("rel")] {
            assert_eq!(
                SkillHost::Claude.home_dir(&environment(value)).unwrap(),
                home,
                "{value:?}"
            );
        }
        let absolute = if cfg!(windows) {
            r"C:\claude"
        } else {
            "/claude"
        };
        assert_eq!(
            SkillHost::Claude
                .home_dir(&environment(Some(absolute)))
                .unwrap(),
            Path::new(absolute).join("skills")
        );
    }

    #[test]
    fn each_tool_has_its_home_and_project_folder() {
        let env = environment(None);
        let agents = std::env::temp_dir().join(".agents/skills");
        assert_eq!(SkillHost::Codex.home_dir(&env).unwrap(), agents);
        assert_eq!(SkillHost::Copilot.home_dir(&env).unwrap(), agents);
        assert_eq!(SkillHost::Claude.project_dir(), ".claude/skills");
        assert_eq!(SkillHost::Codex.project_dir(), ".agents/skills");
        assert_eq!(SkillHost::Copilot.project_dir(), ".github/skills");
        assert!("gemini".parse::<SkillHost>().is_err());
    }

    #[test]
    fn the_bundles_name_this_weave_and_carry_the_guide() {
        let [weave, guide] = bundled(Path::new("/opt/Weave"));
        assert_eq!(weave.name, "mayaflux-weave");
        assert_eq!(guide.name, "mayaflux");
        assert_eq!(guide.source, Source::Bundled);
        assert!(guide.revision.is_some() && guide.date.ends_with('Z'));
        for (name, contents) in &weave.files {
            assert!(
                !String::from_utf8_lossy(contents).contains("@WEAVE@"),
                "{name:?}"
            );
        }
        for required in ["SKILL.md", "LICENSE-TEXT", "references/graphics.md"] {
            assert!(
                guide
                    .files
                    .iter()
                    .any(|(path, _)| path == &PathBuf::from(required)),
                "{required}"
            );
        }
        assert!(
            !guide
                .files
                .iter()
                .any(|(path, _)| path == Path::new("REVISION"))
        );
    }
}
