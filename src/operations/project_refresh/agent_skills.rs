//! Refresh resources identified as stock while preserving edited project skills.

use super::{Difference, RefreshFile};
use crate::filesystem::no_links;
use crate::operations::project_options::AgentSkill;
use crate::resources::AGENT_SKILL_RESOURCES;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

// These digests identify the bundles shipped in v0.6.1-dev, v0.6.1 and
// v0.6.2-dev. Include previous shipped digests when revising bundled content.
const PREVIOUS_STOCK: &[(&str, &[&str])] = &[
    (
        "SKILL.md",
        &[
            "08cace56bfe1d1e9c810602450fe0ab309306fed5d624a011276c1d6292f7356",
            "78a5936ee6bc813d9b2366dcb3f7c4718413f377494864f75d815524719cdcaf",
            "3542556b6302c160cbb4580823c373f650a6d3ead2f082f59f41fa576d3ea3e7",
        ],
    ),
    (
        "references/host-setup.md",
        &["57bff3598c4b4fff5577e7ca586f29bc68872725e34478a133c05213d7b7e1b8"],
    ),
    (
        "references/project-workflows.md",
        &[
            "14e584dfb558936bf9a71d5929ea55aa9eb9aaf970da29b36c6da7a58332179d",
            "c657ae2d2986e81a8e8586f57276b1bd64731a20433ac0f1002176116e0d524a",
        ],
    ),
    (
        "references/mayaflux-guide.md",
        &[
            "45d8494eed858667059f09cee3d28c79640276fe79d32e8a4d720e9b71c35736",
            "de768cf51eef842be8bf450fe1da80c468f451109a8c73bcf70e6d4c718e29de",
        ],
    ),
];

fn current_contents(bytes: &[u8], replacement: &str) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|text| text.lines().eq(replacement.lines()))
}

fn known_contents(relative: &str, bytes: &[u8], replacement: &str) -> bool {
    if current_contents(bytes, replacement) {
        return true;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let Some((_, accepted)) = PREVIOUS_STOCK.iter().find(|(path, _)| *path == relative) else {
        return false;
    };
    // Match the line-ending behavior of install_agent_skill.
    let mut digest = Sha256::new();
    for line in text.lines() {
        digest.update(line.as_bytes());
        digest.update(b"\n");
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    accepted.contains(&digest.as_str())
}

/// Reads only regular, unlinked files and distinguishes absent resources.
fn read_resource(path: &Path) -> Result<Option<Vec<u8>>, String> {
    no_links(path)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => fs::read(path)
            .map(Some)
            .map_err(|error| format!("Could not read {}: {error}", path.display())),
        Ok(_) => Err(format!("Expected a skill file at {}", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Could not inspect {}: {error}", path.display())),
    }
}

pub(super) fn append_updates(
    project: &Path,
    files: &mut Vec<RefreshFile>,
    notices: &mut Vec<String>,
) {
    for skill in AgentSkill::ALL {
        let directory = skill.directory();
        let destination = project.join(&directory);
        match fs::symlink_metadata(&destination) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                notices.push(format!(
                    "Kept {}: cannot inspect: {error}",
                    directory.display()
                ));
                continue;
            }
            Ok(_) => {}
        }
        if let Err(error) = no_links(&destination) {
            notices.push(format!("Kept {}: {error}", directory.display()));
            continue;
        }
        let originals = AGENT_SKILL_RESOURCES
            .iter()
            .map(|(relative, replacement)| {
                let bytes = read_resource(&destination.join(relative))?;
                Ok((*relative, *replacement, bytes))
            })
            .collect::<Result<Vec<_>, String>>();
        let originals = match originals {
            Ok(originals) => originals,
            Err(error) => {
                notices.push(format!("Kept {}: {error}", directory.display()));
                continue;
            }
        };

        let has_stock_resource = originals.iter().any(|(relative, replacement, bytes)| {
            bytes
                .as_ref()
                .is_some_and(|bytes| known_contents(relative, bytes, replacement))
        });
        let has_custom_entry = originals.iter().any(|(relative, replacement, bytes)| {
            *relative == "SKILL.md"
                && bytes
                    .as_ref()
                    .is_some_and(|bytes| !known_contents(relative, bytes, replacement))
        });
        if !has_stock_resource || has_custom_entry {
            notices.push(format!(
                "Kept {}: the skill bundle or its entry point is customized.",
                directory.display()
            ));
            continue;
        }

        // References are written first. An interrupted refresh can be
        // completed from a mixture of recognized stock versions.
        let mut updates = Vec::new();
        for (relative, replacement, original) in originals {
            if let Some(bytes) = &original {
                if current_contents(bytes, replacement) {
                    continue;
                }
                if !known_contents(relative, bytes, replacement) {
                    notices.push(format!(
                        "Kept {}: locally edited skill file.",
                        directory.join(relative).display()
                    ));
                    continue;
                }
            }
            let difference = if original.is_some() {
                Difference::Changed
            } else {
                Difference::Missing
            };
            updates.push(RefreshFile {
                relative: directory.join(relative),
                difference,
                original,
                replacement: replacement.as_bytes().to_vec(),
                executable: false,
            });
        }
        updates.sort_by_key(|file| file.relative.ends_with("SKILL.md"));
        files.extend(updates);
    }
}

/// An upgraded entry point must be able to load all of its bundled references.
pub(super) fn verify_entry_dependencies(
    project: &Path,
    changes: &[&RefreshFile],
) -> Result<(), String> {
    for skill in AgentSkill::ALL {
        let directory = skill.directory();
        if !changes
            .iter()
            .any(|file| file.relative == directory.join("SKILL.md"))
        {
            continue;
        }
        for (resource, _) in AGENT_SKILL_RESOURCES {
            let relative = directory.join(resource);
            if changes.iter().any(|file| file.relative == relative) {
                continue;
            }
            if read_resource(&project.join(&relative))?.is_none() {
                return Err(format!(
                    "Select {} with the skill entry point, or keep SKILL.md unselected until its references are available.",
                    relative.display()
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_bundles_allow_normalized_line_endings_and_detect_edits() {
        let older = include_str!("../../../tests/fixtures/skills/v0.6.2-dev/SKILL.md");
        let entry = AGENT_SKILL_RESOURCES[0].1;
        assert!(known_contents("SKILL.md", older.as_bytes(), entry));
        let crlf = older.lines().collect::<Vec<_>>().join("\r\n");
        assert!(known_contents("SKILL.md", crlf.as_bytes(), entry));
        assert!(!known_contents("SKILL.md", b"custom instructions", entry));
        assert!(!known_contents(
            "references/creative-projects.md",
            older.as_bytes(),
            ""
        ));
    }
}
