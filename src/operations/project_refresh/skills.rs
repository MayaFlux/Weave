//! Offers updates to the skill folders inside a project, keeping edited files.

use super::{Difference, RefreshFile, RefreshPreview};
use crate::filesystem::no_links;
use crate::operations::skill::write::{self, digest, key};
use crate::operations::skill::{Bundle, SkillHost, project_bundles};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const ENTRY: &str = "SKILL.md";

// Digests of the mayaflux-weave files shipped in v0.6.1-dev, v0.6.1 and
// v0.6.2-dev before folders carried a marker.
const PREVIOUS_STOCK: &[(&str, &[&str])] = &[
    (
        "SKILL.md",
        &[
            "3542556b6302c160cbb4580823c373f650a6d3ead2f082f59f41fa576d3ea3e7",
            "78a5936ee6bc813d9b2366dcb3f7c4718413f377494864f75d815524719cdcaf",
            "08cace56bfe1d1e9c810602450fe0ab309306fed5d624a011276c1d6292f7356",
            "9e34b4ad35675ca091f051789d9aba767cbe0f3fc2272171b1ecc39068ad9963",
        ],
    ),
    (
        "guide-snapshot/SKILL.md",
        &["6f0bac03678c25d65b104c82ac3d8723810a6abd5d25f95907cbefdc06a5684d"],
    ),
    (
        "guide-snapshot/SNAPSHOT.md",
        &["4ee1c3662924bdf3e916462c7145c299d7711e8c6075f5a9a30397e2a86bd7b9"],
    ),
    (
        "guide-snapshot/references/api-essentials.md",
        &["b477a3629e61c5e7858f4a09118ea7925060ea1274fee507f008dc463a6d9f36"],
    ),
    (
        "guide-snapshot/references/community-export.md",
        &["17488fa005058ef33b0181bf5f1d773ca8ca21380ed7466d4fe393795e2fb535"],
    ),
    (
        "guide-snapshot/references/community.md",
        &["a42f2a665393a4ad1c1d0093a33b08e9c35aed9c8973ee3b0f9e0e773108557b"],
    ),
    (
        "guide-snapshot/references/compute-and-analysis.md",
        &["f91a20159ead84e11f619e6a6d3f81e15d16c27326d811262d62c1eccbbc1045"],
    ),
    (
        "guide-snapshot/references/creative-projects.md",
        &["ff15594b4a51c8cd42d8fe817fe0a4d01cc3503b3aed2da6a10ccc029b47222f"],
    ),
    (
        "guide-snapshot/references/diagnostics-and-issues.md",
        &["8b9889d1f59bd53fea6ca94be51f78bfb2ca4957d1ed6db64768281993dc9e5e"],
    ),
    (
        "guide-snapshot/references/graphics.md",
        &["2ad68fa45d9144852abad26dd38cf2b9620dd7c91ea082fb6f5d332331863bc0"],
    ),
    (
        "guide-snapshot/references/input-interface-network.md",
        &["7716a1c475a8706eb58d16420fce2e2255cbf2789af2e42860de879cfa541792"],
    ),
    (
        "guide-snapshot/references/live-coding.md",
        &["db57a81a9c48e185fd8390ea3dade6ced2177ee1fb61dcd52ffc5b64f2036e4d"],
    ),
    (
        "guide-snapshot/references/mayaflux-guide.md",
        &["6176f521c34b9586efafea1c90372f46225f29792ea2596a2b2b093eb5ac764f"],
    ),
    (
        "guide-snapshot/references/project-context.md",
        &["b8531cf807d8e48041118338bfdea0e98d84a59c96a5fe82803f5e742488db85"],
    ),
    (
        "guide-snapshot/references/verifying-a-piece.md",
        &["f4104d6f0ff7ee4696a55c9e55972356088fdc8b363d93407d0117abeaf46dad"],
    ),
    (
        "guide-snapshot/scripts/measure_audio.py",
        &["08d379ac5b51ce1b58f3da0a8729a0803d9a46188a7eb2e8d737c7a22994328e"],
    ),
    (
        "references/host-setup.md",
        &["57bff3598c4b4fff5577e7ca586f29bc68872725e34478a133c05213d7b7e1b8"],
    ),
    (
        "references/mayaflux-guide.md",
        &[
            "de768cf51eef842be8bf450fe1da80c468f451109a8c73bcf70e6d4c718e29de",
            "45d8494eed858667059f09cee3d28c79640276fe79d32e8a4d720e9b71c35736",
        ],
    ),
    (
        "references/project-workflows.md",
        &[
            "c657ae2d2986e81a8e8586f57276b1bd64731a20433ac0f1002176116e0d524a",
            "14e584dfb558936bf9a71d5929ea55aa9eb9aaf970da29b36c6da7a58332179d",
            "20bdda4f3baaa831cd82e547e054d688a4a90f161d8182cc672bf0e2d130b79b",
        ],
    ),
    (
        "scripts/fetch-guide.ps1",
        &["8559cac702c107a645b200a0d5f85402f1d94ce7f02f454172b9cdc1667226f3"],
    ),
    (
        "scripts/fetch-guide.sh",
        &["3891123cf40fd6cbbf251e93ed18038404692e29286297d5ab47db40963f1dee"],
    ),
];

/// What one skill folder held unedited when it was previewed.
#[derive(Clone, Debug)]
pub(crate) struct SkillRecord {
    folder: PathBuf,
    bundle: Bundle,
    stock: BTreeMap<String, String>,
}

struct Inspection {
    record: SkillRecord,
    updates: Vec<RefreshFile>,
    edited: Vec<PathBuf>,
    customized_entry: bool,
    managed: bool,
    newer: bool,
}

/// Reads only regular, unlinked files and distinguishes absent ones.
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

fn previously_shipped(bundle: &Bundle, name: &str, found: &str) -> bool {
    bundle.name == "mayaflux-weave"
        && PREVIOUS_STOCK
            .iter()
            .any(|(path, digests)| *path == name && digests.contains(&found))
}

fn inspect(project: &Path, folder: PathBuf, bundle: Bundle) -> Result<Inspection, String> {
    let root = project.join(&folder);
    no_links(&root)?;
    let exists = fs::symlink_metadata(&root).is_ok();
    let marker = if exists {
        write::read_marker(&root)?
    } else {
        None
    };
    let adopted = marker.is_none() && root.join(write::FETCH_SCRIPT_MARKER).is_file();
    let shipped = |name: &str, found: &str| {
        adopted
            || marker
                .as_ref()
                .is_some_and(|marker| marker.files.get(name).is_some_and(|old| old == found))
            || previously_shipped(&bundle, name, found)
    };

    let mut updates = Vec::new();
    let mut stock = BTreeMap::new();
    let mut edited = Vec::new();
    let mut customized_entry = false;
    for (relative, contents) in &bundle.files {
        let name = key(relative);
        let original = read_resource(&root.join(relative))?;
        let difference = match &original {
            None => Difference::Missing,
            Some(bytes) => {
                let found = digest(bytes);
                if found == digest(contents) {
                    stock.insert(name, found);
                    continue;
                }
                if !shipped(&name, &found) {
                    customized_entry |= name == ENTRY;
                    edited.push(folder.join(relative));
                    continue;
                }
                stock.insert(name, found);
                Difference::Changed
            }
        };
        updates.push(RefreshFile {
            relative: folder.join(relative),
            difference,
            original,
            replacement: contents.clone(),
            executable: false,
        });
    }

    // Files an earlier bundle shipped that this one no longer has.
    let mut departed: Vec<String> = marker
        .iter()
        .flat_map(|marker| marker.files.keys().cloned())
        .collect();
    if bundle.name == "mayaflux-weave" {
        departed.extend(PREVIOUS_STOCK.iter().map(|(path, _)| (*path).to_owned()));
    }
    departed.sort();
    departed.dedup();
    for name in departed {
        let relative = PathBuf::from(&name);
        if bundle.files.iter().any(|(path, _)| key(path) == name)
            || crate::filesystem::validate_relative(&relative).is_err()
        {
            continue;
        }
        let Some(bytes) = read_resource(&root.join(&relative))? else {
            continue;
        };
        let found = digest(&bytes);
        if !shipped(&name, &found) {
            edited.push(folder.join(&relative));
            continue;
        }
        stock.insert(name, found);
        updates.push(RefreshFile {
            relative: folder.join(&relative),
            difference: Difference::Removed,
            original: Some(bytes),
            replacement: Vec::new(),
            executable: false,
        });
    }

    let managed = !exists || adopted || marker.is_some() || !stock.is_empty();
    let newer = marker
        .as_ref()
        .is_some_and(|marker| marker.is_newer_than(&bundle));
    // The entry point is written last, so an interrupted refresh still loads.
    updates.sort_by_key(|file| file.relative.ends_with(ENTRY));
    Ok(Inspection {
        record: SkillRecord {
            folder,
            bundle,
            stock,
        },
        updates,
        edited,
        customized_entry,
        managed,
        newer,
    })
}

pub(super) fn append_updates(
    project: &Path,
    files: &mut Vec<RefreshFile>,
    notices: &mut Vec<String>,
) -> Vec<SkillRecord> {
    let mut records = Vec::new();
    for host in SkillHost::ALL {
        let [weave, guide] = project_bundles();
        let skills = PathBuf::from(host.project_dir());
        let entry = skills.join(weave.name);
        match fs::symlink_metadata(project.join(&entry)) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                notices.push(format!("Kept {}: cannot inspect: {error}", entry.display()));
                continue;
            }
            Ok(_) => {}
        }
        let weave = match inspect(project, entry.clone(), weave) {
            Ok(inspection) => inspection,
            Err(error) => {
                notices.push(format!("Kept {}: {error}", entry.display()));
                continue;
            }
        };
        if !weave.managed || weave.customized_entry {
            notices.push(format!(
                "Kept {}: the skill or its entry point is customized.",
                entry.display()
            ));
            continue;
        }
        if weave.newer {
            notices.push(format!(
                "Kept {}: written by a newer Weave.",
                entry.display()
            ));
            continue;
        }
        offer(weave, files, notices, &mut records);

        let folder = skills.join(guide.name);
        match inspect(project, folder.clone(), guide) {
            Ok(guide) if !guide.managed => {
                notices.push(format!("Kept {}: not written by Weave.", folder.display()))
            }
            Ok(guide) if guide.newer => {}
            Ok(guide) => offer(guide, files, notices, &mut records),
            Err(error) => notices.push(format!("Kept {}: {error}", folder.display())),
        }
    }
    records
}

fn offer(
    inspection: Inspection,
    files: &mut Vec<RefreshFile>,
    notices: &mut Vec<String>,
    records: &mut Vec<SkillRecord>,
) {
    for path in &inspection.edited {
        notices.push(format!(
            "Kept {}: locally edited skill file.",
            path.display()
        ));
    }
    if !inspection.updates.is_empty() {
        files.extend(inspection.updates);
        records.push(inspection.record);
    }
}

/// Writes the marker of every skill folder a refresh changed.
pub(super) fn record(
    project: &Path,
    records: &[SkillRecord],
    completed: &[&RefreshFile],
) -> Result<(), String> {
    for record in records {
        let changed: Vec<_> = completed
            .iter()
            .filter(|file| file.relative.starts_with(&record.folder))
            .collect();
        if changed.is_empty() {
            continue;
        }
        let root = project.join(&record.folder);
        for file in changed
            .iter()
            .filter(|file| file.difference == Difference::Removed)
        {
            let path = project.join(&file.relative);
            // Folders that held only shipped files go with them.
            for parent in path
                .ancestors()
                .skip(1)
                .take_while(|parent| *parent != root)
            {
                if fs::remove_dir(parent).is_err() {
                    break;
                }
            }
        }
        // A stock file the person did not select stays recognisable as stock.
        let mut digests = BTreeMap::new();
        for (relative, contents) in &record.bundle.files {
            let name = key(relative);
            let shipped = digest(contents);
            let held = read_resource(&root.join(relative))?.map(|bytes| digest(&bytes));
            let value = match held {
                Some(held) if record.stock.get(&name) == Some(&held) => held,
                _ => shipped,
            };
            digests.insert(name, value);
        }
        for (name, old) in &record.stock {
            if !digests.contains_key(name)
                && read_resource(&root.join(name))?.is_some_and(|bytes| digest(&bytes) == *old)
            {
                digests.insert(name.clone(), old.clone());
            }
        }
        write::record(&root, &record.bundle, digests)?;
    }
    Ok(())
}

/// An upgraded entry point must be able to load everything it points at.
pub(super) fn verify_entry_dependencies(
    preview: &RefreshPreview,
    changes: &[&RefreshFile],
) -> Result<(), String> {
    let selected = |path: &Path| changes.iter().any(|file| file.relative == path);
    for host in SkillHost::ALL {
        let skills = Path::new(host.project_dir());
        let entry = skills.join("mayaflux-weave").join(ENTRY);
        let replaced = preview.files.iter().any(|file| file.relative == entry);
        let removing = changes.iter().any(|file| {
            file.difference == Difference::Removed && file.relative.starts_with(skills)
        });
        if removing && replaced && !selected(&entry) {
            return Err(format!(
                "Select {} with the files it replaces.",
                entry.display()
            ));
        }
        if !selected(&entry) {
            continue;
        }
        if let Some(missing) = preview.files.iter().find(|file| {
            file.difference == Difference::Missing
                && file.relative.starts_with(skills)
                && !selected(&file.relative)
        }) {
            return Err(format!(
                "Select {} with the skill entry point, or keep SKILL.md unselected until its references are available.",
                missing.relative.display()
            ));
        }
    }
    Ok(())
}
