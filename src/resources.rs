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

pub(crate) const AGENT_SKILL_RESOURCES: &[(&str, &str)] = &[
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
    (
        "scripts/fetch-guide.sh",
        include_str!("../resources/skills/mayaflux-weave/scripts/fetch-guide.sh"),
    ),
    (
        "scripts/fetch-guide.ps1",
        include_str!("../resources/skills/mayaflux-weave/scripts/fetch-guide.ps1"),
    ),
    (
        "guide-snapshot/SKILL.md",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/SKILL.md"),
    ),
    (
        "guide-snapshot/SNAPSHOT.md",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/SNAPSHOT.md"),
    ),
    (
        "guide-snapshot/references/api-essentials.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/api-essentials.md"
        ),
    ),
    (
        "guide-snapshot/references/community.md",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/references/community.md"),
    ),
    (
        "guide-snapshot/references/community-export.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/community-export.md"
        ),
    ),
    (
        "guide-snapshot/references/compute-and-analysis.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/compute-and-analysis.md"
        ),
    ),
    (
        "guide-snapshot/references/creative-projects.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/creative-projects.md"
        ),
    ),
    (
        "guide-snapshot/references/diagnostics-and-issues.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/diagnostics-and-issues.md"
        ),
    ),
    (
        "guide-snapshot/references/graphics.md",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/references/graphics.md"),
    ),
    (
        "guide-snapshot/references/input-interface-network.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/input-interface-network.md"
        ),
    ),
    (
        "guide-snapshot/references/live-coding.md",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/references/live-coding.md"),
    ),
    (
        "guide-snapshot/references/mayaflux-guide.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/mayaflux-guide.md"
        ),
    ),
    (
        "guide-snapshot/references/project-context.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/project-context.md"
        ),
    ),
    (
        "guide-snapshot/references/verifying-a-piece.md",
        include_str!(
            "../resources/skills/mayaflux-weave/guide-snapshot/references/verifying-a-piece.md"
        ),
    ),
    (
        "guide-snapshot/scripts/measure_audio.py",
        include_str!("../resources/skills/mayaflux-weave/guide-snapshot/scripts/measure_audio.py"),
    ),
];

pub fn verify_embedded() -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for (relative, contents) in AGENT_SKILL_RESOURCES {
        crate::filesystem::validate_relative(Path::new(relative))?;
        if contents.is_empty() || !seen.insert(relative) {
            return Err(format!(
                "Bundled agent skill resource is empty or duplicated: {relative}."
            ));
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
