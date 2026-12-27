//! Embedded Weave resources and platform-independent deployment.
use crate::filesystem::{no_links, safe_directory, unique_id};
use std::{fs, io::Write, path::Path};

pub const WINDOWS_DRIVER_ADVISORY: &str =
    include_str!(concat!(env!("OUT_DIR"), "/graphics-driver-advisory.ps1"));
pub const WINDOWS_VALIDATION: &str = include_str!(concat!(env!("OUT_DIR"), "/validate.ps1"));
pub const RESOURCES: &[(&str, &str)] = &[
    (
        "validate.sh",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/scripts/linux/validate.sh"
        )),
    ),
    (
        "run-report.sh",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/scripts/linux/run-report.sh"
        )),
    ),
    (
        "validate-macos.sh",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/scripts/macos/validate-macos.sh"
        )),
    ),
    (
        "run-report-macos.sh",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/scripts/macos/run-report-macos.sh"
        )),
    ),
    (
        "CMakeLists.txt",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/CMakeLists.txt"
        )),
    ),
    (
        "CMakePresets.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/CMakePresets.json"
        )),
    ),
    (
        "main.cpp",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/main.cpp"
        )),
    ),
    (
        "user_project.hpp",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/user_project.hpp"
        )),
    ),
    (
        ".gitignore",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/.gitignore"
        )),
    ),
    ("validate.ps1", WINDOWS_VALIDATION),
    (
        "run-report.ps1",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/scripts/windows/run-report.ps1"
        )),
    ),
    (
        "cmake/mayaflux.cmake",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/cmake/mayaflux.cmake"
        )),
    ),
    (
        "cmake/runtime_dlls.cmake",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/cmake/runtime_dlls.cmake"
        )),
    ),
    (
        "cmake/shaders.cmake",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/cmake/shaders.cmake"
        )),
    ),
    (
        "cmake/build_community.cmake",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/cmake/build_community.cmake"
        )),
    ),
    (
        "community/module.cmake",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/community/module.cmake"
        )),
    ),
    (
        "community/community.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/community/community.json"
        )),
    ),
    (
        "community/CMakePresets.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/community/CMakePresets.json"
        )),
    ),
    (
        "community/test/CMakeLists.txt",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/community/test/CMakeLists.txt"
        )),
    ),
    (
        "vscode/settings.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/vscode/settings.json"
        )),
    ),
    (
        "vscode/tasks.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/vscode/tasks.json"
        )),
    ),
    (
        "vscode/extensions.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/vscode/extensions.json"
        )),
    ),
    (
        "vscode/launch.json",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/templates/project/vscode/launch.json"
        )),
    ),
];

pub(crate) const WEAVE_SKILL: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../resources/skills/mayaflux-weave/SKILL.md"),
    ),
    (
        "references/host-setup.md",
        include_str!("../resources/skills/mayaflux-weave/references/host-setup.md"),
    ),
    (
        "references/project-workflows.md",
        include_str!("../resources/skills/mayaflux-weave/references/project-workflows.md"),
    ),
];

pub(crate) const GUIDE_SKILL: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../resources/skills/mayaflux/SKILL.md"),
    ),
    (
        "references/api-essentials.md",
        include_str!("../resources/skills/mayaflux/references/api-essentials.md"),
    ),
    (
        "references/community.md",
        include_str!("../resources/skills/mayaflux/references/community.md"),
    ),
    (
        "references/community-export.md",
        include_str!("../resources/skills/mayaflux/references/community-export.md"),
    ),
    (
        "references/compute-and-analysis.md",
        include_str!("../resources/skills/mayaflux/references/compute-and-analysis.md"),
    ),
    (
        "references/creative-projects.md",
        include_str!("../resources/skills/mayaflux/references/creative-projects.md"),
    ),
    (
        "references/diagnostics-and-issues.md",
        include_str!("../resources/skills/mayaflux/references/diagnostics-and-issues.md"),
    ),
    (
        "references/graphics.md",
        include_str!("../resources/skills/mayaflux/references/graphics.md"),
    ),
    (
        "references/input-interface-network.md",
        include_str!("../resources/skills/mayaflux/references/input-interface-network.md"),
    ),
    (
        "references/live-coding.md",
        include_str!("../resources/skills/mayaflux/references/live-coding.md"),
    ),
    (
        "references/mayaflux-guide.md",
        include_str!("../resources/skills/mayaflux/references/mayaflux-guide.md"),
    ),
    (
        "references/project-context.md",
        include_str!("../resources/skills/mayaflux/references/project-context.md"),
    ),
    (
        "references/verifying-a-piece.md",
        include_str!("../resources/skills/mayaflux/references/verifying-a-piece.md"),
    ),
    (
        "scripts/measure_audio.py",
        include_str!("../resources/skills/mayaflux/scripts/measure_audio.py"),
    ),
    (
        "LICENSE-CODE",
        include_str!("../resources/skills/mayaflux/LICENSE-CODE"),
    ),
    (
        "LICENSE-TEXT",
        include_str!("../resources/skills/mayaflux/LICENSE-TEXT"),
    ),
];

pub(crate) const GUIDE_REVISION: &str = include_str!("../resources/skills/mayaflux/REVISION");

pub fn verify_embedded() -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for skill in [WEAVE_SKILL, GUIDE_SKILL] {
        seen.clear();
        for (relative, contents) in skill {
            crate::filesystem::validate_relative(Path::new(relative))?;
            if contents.is_empty() || !seen.insert(relative) {
                return Err(format!(
                    "Bundled skill resource is empty or duplicated: {relative}."
                ));
            }
        }
    }
    seen.clear();
    for (relative, contents) in RESOURCES {
        crate::filesystem::validate_relative(Path::new(relative))?;
        if contents.is_empty() || !seen.insert(relative) {
            return Err(format!(
                "Bundled resource is empty or duplicated: {relative}. Restore the Weave package and retry."
            ));
        }
    }
    Ok(())
}

pub fn deploy_resources(root: &Path) -> Result<(), String> {
    verify_embedded()?;
    safe_directory(root)?;
    let templates = root.join("share/weave/templates");
    for (relative, contents) in RESOURCES {
        if contents.is_empty() {
            return Err(format!("Packaged template is empty: {relative}"));
        }
        no_links(&templates.join(relative))?;
    }
    for (relative, contents) in RESOURCES {
        let target = templates.join(relative);
        no_links(&target)?;
        fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        let temporary =
            target.with_extension(format!("weave-{}-{}.tmp", std::process::id(), unique_id()));
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(contents.as_bytes())?;
            file.sync_all()?;
            drop(file);
            no_links(&target).map_err(std::io::Error::other)?;
            fs::rename(&temporary, &target)
        })();
        if let Err(error) = result {
            let cleanup = fs::remove_file(&temporary);
            return Err(format!(
                "Could not install {}: {error}. Temporary file: {} (cleanup: {cleanup:?})",
                target.display(),
                temporary.display()
            ));
        }
    }
    for (relative, contents) in RESOURCES {
        if fs::read(templates.join(relative)).map_err(|e| e.to_string())? != contents.as_bytes() {
            return Err(format!(
                "Installed template verification failed: {relative}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod guide_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_bundled_guide_file_is_listed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/skills/mayaflux");
        let mut pending = vec![root.clone()];
        let mut found = BTreeSet::new();
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let relative = path.strip_prefix(&root).unwrap();
                    found.insert(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        assert!(found.remove("REVISION"));
        let listed: BTreeSet<String> = GUIDE_SKILL
            .iter()
            .map(|(path, _)| path.to_string())
            .collect();
        assert_eq!(listed, found);
    }
}

#[cfg(test)]
mod weave_skill_tests {
    use super::*;

    fn resolves(from: &str, link: &str) -> bool {
        let mut parts: Vec<&str> = ["mayaflux-weave"]
            .into_iter()
            .chain(from.split('/'))
            .collect();
        parts.pop();
        for part in link.split('/') {
            match part {
                ".." => {
                    parts.pop();
                }
                "." => {}
                part => parts.push(part),
            }
        }
        let Some((skill, file)) = parts.split_first() else {
            return false;
        };
        let bundle = match *skill {
            "mayaflux-weave" => WEAVE_SKILL,
            "mayaflux" => GUIDE_SKILL,
            _ => return false,
        };
        let file = file.join("/");
        bundle.iter().any(|(path, _)| *path == file)
    }

    #[test]
    fn only_windows_is_said_to_read_releases_from_github() {
        let (_, setup) = WEAVE_SKILL
            .iter()
            .find(|(path, _)| *path == "references/host-setup.md")
            .unwrap();
        let releases = setup.find("repos/MayaFlux/MayaFlux/releases").unwrap();
        let windows = setup.find("### Windows").unwrap();
        assert!(
            releases > windows,
            "macOS and Linux use their package managers"
        );
    }

    #[test]
    fn the_weave_skill_is_self_contained() {
        let entry = WEAVE_SKILL[0].1;
        let description = entry
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .unwrap();
        assert!(description.contains("install fails"), "{description}");
        assert!(!description.contains(": "), "unquoted YAML value");
        assert!(entry.contains("\"@WEAVE@\" assist"));
        for (path, text) in WEAVE_SKILL {
            for word in text.split(|character: char| !character.is_alphanumeric()) {
                let word = word.to_lowercase();
                assert!(word != "ai" && word != "agent", "{path} says {word}");
            }
            for stale in ["guide-snapshot", "fetch-guide", "with-agent-skill"] {
                assert!(!text.contains(stale), "{path} mentions {stale}");
            }
            for link in text.split("](").skip(1) {
                let link = link.split(')').next().unwrap();
                if !link.starts_with("http") {
                    let link = link.split('#').next().unwrap();
                    assert!(resolves(path, link), "{path} links to {link}");
                }
            }
        }
    }
}
