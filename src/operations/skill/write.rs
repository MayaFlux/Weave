//! Writing a skill folder without losing anything its owner changed.

use super::{Bundle, Source};
use crate::filesystem::{atomic_write, numeric_version, unique_id, validate_relative};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const MARKER: &str = ".weave-skill.json";
/// Written by the fetch script of earlier builds, which owned the folder.
pub(crate) const FETCH_SCRIPT_MARKER: &str = ".guide-revision";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    Updated,
    Current,
    /// Files left as their owner had them. Empty means the whole folder.
    Kept(Vec<PathBuf>),
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Marker {
    schema: u32,
    pub(crate) weave: String,
    source: String,
    revision: Option<String>,
    pub(crate) date: String,
    pub(crate) files: BTreeMap<String, String>,
}

impl Marker {
    /// Whether this folder was written from something later than `bundle`.
    pub(crate) fn is_newer_than(&self, bundle: &Bundle) -> bool {
        if bundle.name == "mayaflux-weave" {
            numeric_version(&self.weave) > numeric_version(env!("CARGO_PKG_VERSION"))
        } else {
            self.date > bundle.date
        }
    }
}

pub(crate) fn read_marker(folder: &Path) -> Result<Option<Marker>, String> {
    Ok(read(folder, Path::new(MARKER))?.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

/// The marker a new copy of `bundle` carries, for writers that lay the files
/// down themselves.
pub(crate) fn marker_text(bundle: &Bundle) -> String {
    serde_json::to_string_pretty(&marker_for(bundle)).expect("a marker is serializable")
}

/// Records what `folder` now holds, with the digests to compare against later.
pub(crate) fn record(
    folder: &Path,
    bundle: &Bundle,
    files: BTreeMap<String, String>,
) -> Result<(), String> {
    write_marker(
        folder,
        &Marker {
            files,
            ..marker_for(bundle)
        },
    )
}

/// Digest of a file as Weave compares it, so line endings alone are no edit.
pub(crate) fn digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            for line in text.lines() {
                hasher.update(line.as_bytes());
                hasher.update(b"\n");
            }
        }
        Err(_) => hasher.update(bytes),
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn marker_for(bundle: &Bundle) -> Marker {
    Marker {
        schema: 1,
        weave: env!("CARGO_PKG_VERSION").to_owned(),
        source: match bundle.source {
            Source::Bundled => "bundled",
            Source::Fetched => "fetched",
        }
        .to_owned(),
        revision: bundle.revision.clone(),
        date: bundle.date.clone(),
        files: bundle
            .files
            .iter()
            .map(|(path, contents)| (key(path), digest(contents)))
            .collect(),
    }
}

pub(crate) fn key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Writes `bundle` as `<skills_dir>/<name>`. The skills folder may be reached
/// through links; nothing inside the skill folder may be one.
pub fn write(skills_dir: &Path, bundle: &Bundle) -> Result<Outcome, String> {
    let fail = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    for (relative, _) in &bundle.files {
        validate_relative(relative)?;
    }
    fs::create_dir_all(skills_dir).map_err(|error| fail(skills_dir, error))?;
    let skills = fs::canonicalize(skills_dir).map_err(|error| fail(skills_dir, error))?;
    let target = skills.join(bundle.name);
    match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == ErrorKind::NotFound => install(&skills, &target, bundle),
        Err(error) => Err(fail(&target, error)),
        Ok(metadata) if crate::platform::native_filesystem::is_link(&metadata) => Err(format!(
            "{} is a link, so it was left alone",
            target.display()
        )),
        Ok(metadata) if !metadata.is_dir() => Err(format!("{} is not a folder", target.display())),
        Ok(_) => update(&target, bundle),
    }
}

fn install(skills: &Path, target: &Path, bundle: &Bundle) -> Result<Outcome, String> {
    let staging = skills.join(format!(
        ".weave-skill-{}-{}",
        std::process::id(),
        unique_id()
    ));
    let result = (|| {
        fs::create_dir(&staging).map_err(|error| error.to_string())?;
        for (relative, contents) in &bundle.files {
            write_file(&staging, relative, contents)?;
        }
        write_marker(&staging, &marker_for(bundle))?;
        fs::rename(&staging, target).map_err(|error| error.to_string())
    })();
    match result {
        Ok(()) => Ok(Outcome::Installed),
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            // Another run may have written the folder while this one staged it.
            if target.is_dir() {
                update(target, bundle)
            } else {
                Err(format!("{}: {error}", target.display()))
            }
        }
    }
}

fn update(target: &Path, bundle: &Bundle) -> Result<Outcome, String> {
    let previous = read_marker(target)?;
    let adopted = previous.is_none() && target.join(FETCH_SCRIPT_MARKER).is_file();
    if previous.is_none() && !adopted {
        return Ok(Outcome::Kept(Vec::new()));
    }
    let previous = previous.unwrap_or_default();
    if previous.is_newer_than(bundle) {
        return Ok(Outcome::Current);
    }

    // Every path is checked before the first one is changed.
    let mut writes = Vec::new();
    let mut removals = Vec::new();
    let mut kept = Vec::new();
    for (relative, contents) in &bundle.files {
        match read(target, relative)? {
            None => writes.push((relative, contents)),
            Some(found) if digest(&found) == digest(contents) => {}
            Some(found)
                if adopted || previous.files.get(&key(relative)) == Some(&digest(&found)) =>
            {
                writes.push((relative, contents));
            }
            Some(_) => kept.push(relative.clone()),
        }
    }
    for (name, shipped) in &previous.files {
        let relative = PathBuf::from(name);
        if bundle.files.iter().any(|(path, _)| key(path) == *name)
            || validate_relative(&relative).is_err()
        {
            continue;
        }
        match read(target, &relative)? {
            Some(found) if digest(&found) == *shipped => removals.push(relative),
            Some(_) => kept.push(relative),
            None => {}
        }
    }

    let changed = !writes.is_empty() || !removals.is_empty() || adopted;
    for (relative, contents) in writes {
        write_file(target, relative, contents)?;
    }
    for relative in removals {
        let path = target.join(&relative);
        fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        // Folders that held only shipped files go with them.
        for parent in path
            .ancestors()
            .skip(1)
            .take_while(|parent| *parent != target)
        {
            if fs::remove_dir(parent).is_err() {
                break;
            }
        }
    }
    write_marker(target, &marker_for(bundle))?;
    if adopted {
        let _ = fs::remove_file(target.join(FETCH_SCRIPT_MARKER));
    }
    Ok(if !kept.is_empty() {
        Outcome::Kept(kept)
    } else if changed {
        Outcome::Updated
    } else {
        Outcome::Current
    })
}

/// The path inside the skill folder, refused when any part of it is a link.
fn unlinked(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut path = root.to_path_buf();
    for part in relative.components() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if crate::platform::native_filesystem::is_link(&metadata) => {
                return Err(format!(
                    "{} is a link, so the skill was left alone",
                    path.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    Ok(path)
}

fn read(root: &Path, relative: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = unlinked(root, relative)?;
    match fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn write_file(root: &Path, relative: &Path, contents: &[u8]) -> Result<(), String> {
    let path = unlinked(root, relative)?;
    let fail = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(fail)?;
    }
    atomic_write(&path, contents).map_err(fail)
}

fn write_marker(root: &Path, marker: &Marker) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(marker).map_err(|error| error.to_string())?;
    write_file(root, Path::new(MARKER), &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::Temporary;
    use crate::operations::skill::{Bundle, Source};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn bundle(date: &str, files: &[(&str, &str)]) -> Bundle {
        Bundle {
            name: "mayaflux",
            source: Source::Bundled,
            revision: Some("abc".into()),
            date: date.into(),
            files: files
                .iter()
                .map(|(name, text)| (PathBuf::from(name), text.as_bytes().to_vec()))
                .collect(),
        }
    }

    fn first() -> Bundle {
        bundle(
            "2026-01-01T00:00:00Z",
            &[("SKILL.md", "one\n"), ("references/a.md", "a\n")],
        )
    }

    fn second() -> Bundle {
        bundle(
            "2026-02-01T00:00:00Z",
            &[("SKILL.md", "two\n"), ("references/a.md", "b\n")],
        )
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn installs_then_reports_current() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.join("skills");
        assert_eq!(write(&skills, &first()).unwrap(), Outcome::Installed);
        assert_eq!(write(&skills, &first()).unwrap(), Outcome::Current);
        let marker: serde_json::Value =
            serde_json::from_str(&read(&skills.join("mayaflux/.weave-skill.json"))).unwrap();
        assert_eq!(marker["schema"], 1);
        assert_eq!(marker["weave"], env!("CARGO_PKG_VERSION"));
        assert_eq!(marker["source"], "bundled");
        assert_eq!(marker["revision"], "abc");
        assert_eq!(marker["files"].as_object().unwrap().len(), 2);
        assert_eq!(
            fs::read_dir(&skills).unwrap().count(),
            1,
            "staging left behind"
        );
    }

    #[test]
    fn keeps_edited_files_and_updates_the_rest() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        write(&skills, &first()).unwrap();
        fs::write(skills.join("mayaflux/SKILL.md"), "mine\n").unwrap();
        assert_eq!(
            write(&skills, &second()).unwrap(),
            Outcome::Kept(vec![PathBuf::from("SKILL.md")])
        );
        assert_eq!(read(&skills.join("mayaflux/SKILL.md")), "mine\n");
        assert_eq!(read(&skills.join("mayaflux/references/a.md")), "b\n");
        assert_eq!(
            write(&skills, &second()).unwrap(),
            Outcome::Kept(vec![PathBuf::from("SKILL.md")])
        );
    }

    #[test]
    fn line_endings_alone_are_not_an_edit() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        write(&skills, &first()).unwrap();
        fs::write(skills.join("mayaflux/SKILL.md"), "one\r\n").unwrap();
        assert_eq!(write(&skills, &second()).unwrap(), Outcome::Updated);
        assert_eq!(read(&skills.join("mayaflux/SKILL.md")), "two\n");
    }

    #[test]
    fn removes_an_unchanged_file_that_left_the_bundle() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        write(&skills, &first()).unwrap();
        let next = bundle("2026-02-01T00:00:00Z", &[("SKILL.md", "one\n")]);
        assert_eq!(write(&skills, &next).unwrap(), Outcome::Updated);
        assert!(!skills.join("mayaflux/references").exists());
    }

    #[test]
    fn keeps_an_edited_file_that_left_the_bundle() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        write(&skills, &first()).unwrap();
        fs::write(skills.join("mayaflux/references/a.md"), "mine\n").unwrap();
        let next = bundle("2026-02-01T00:00:00Z", &[("SKILL.md", "one\n")]);
        assert_eq!(
            write(&skills, &next).unwrap(),
            Outcome::Kept(vec![PathBuf::from("references/a.md")])
        );
        assert_eq!(read(&skills.join("mayaflux/references/a.md")), "mine\n");
        assert_eq!(write(&skills, &next).unwrap(), Outcome::Current);
    }

    #[test]
    fn leaves_an_unmarked_folder_alone() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        fs::create_dir(skills.join("mayaflux")).unwrap();
        fs::write(skills.join("mayaflux/SKILL.md"), "mine\n").unwrap();
        assert_eq!(write(&skills, &first()).unwrap(), Outcome::Kept(Vec::new()));
        assert_eq!(read(&skills.join("mayaflux/SKILL.md")), "mine\n");
        assert!(!skills.join("mayaflux/references").exists());
    }

    #[test]
    fn adopts_a_folder_the_fetch_script_made() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        fs::create_dir(skills.join("mayaflux")).unwrap();
        fs::write(skills.join("mayaflux/SKILL.md"), "old\n").unwrap();
        fs::write(skills.join("mayaflux/.guide-revision"), "abc\n").unwrap();
        assert_eq!(write(&skills, &first()).unwrap(), Outcome::Updated);
        assert_eq!(read(&skills.join("mayaflux/SKILL.md")), "one\n");
        assert!(!skills.join("mayaflux/.guide-revision").exists());
        assert!(skills.join("mayaflux/.weave-skill.json").is_file());
    }

    #[test]
    fn never_downgrades() {
        let temporary = Temporary::create().unwrap();
        let skills = temporary.0.clone();
        write(&skills, &second()).unwrap();
        assert_eq!(write(&skills, &first()).unwrap(), Outcome::Current);
        assert_eq!(read(&skills.join("mayaflux/SKILL.md")), "two\n");

        let weave = |text: &str| Bundle {
            name: "mayaflux-weave",
            ..bundle("", &[("SKILL.md", text)])
        };
        write(&skills, &weave("newer\n")).unwrap();
        let marker = skills.join("mayaflux-weave/.weave-skill.json");
        let newer = read(&marker).replace(env!("CARGO_PKG_VERSION"), "99.0.0");
        fs::write(&marker, newer).unwrap();
        assert_eq!(write(&skills, &weave("older\n")).unwrap(), Outcome::Current);
        assert_eq!(read(&skills.join("mayaflux-weave/SKILL.md")), "newer\n");
    }

    #[cfg(unix)]
    #[test]
    fn writes_through_a_linked_skills_folder_but_not_a_linked_skill() {
        let temporary = Temporary::create().unwrap();
        let real = temporary.0.join("dotfiles");
        fs::create_dir(&real).unwrap();
        let linked = temporary.0.join("skills");
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        assert_eq!(write(&linked, &first()).unwrap(), Outcome::Installed);
        assert!(real.join("mayaflux/SKILL.md").is_file());

        let elsewhere = temporary.0.join("elsewhere");
        fs::rename(real.join("mayaflux"), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, real.join("mayaflux")).unwrap();
        assert!(write(&linked, &second()).is_err());
        assert_eq!(read(&elsewhere.join("SKILL.md")), "one\n");

        fs::remove_file(real.join("mayaflux")).unwrap();
        fs::rename(&elsewhere, real.join("mayaflux")).unwrap();
        let outside = temporary.0.join("outside.md");
        fs::write(&outside, "one\n").unwrap();
        fs::remove_file(real.join("mayaflux/SKILL.md")).unwrap();
        std::os::unix::fs::symlink(&outside, real.join("mayaflux/SKILL.md")).unwrap();
        assert!(write(&linked, &second()).is_err());
        assert_eq!(read(&outside), "one\n");
    }
}
