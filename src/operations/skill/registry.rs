//! The skills folders Weave was asked to write, kept so it can update them.

use super::fetch::{self, Get};
use super::write::{self, Outcome};
use super::{Bundle, bundled};
use crate::paths::{self, Env};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const DAY: u64 = 86_400;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct State {
    pub(super) folders: Vec<PathBuf>,
    pub(super) checked: u64,
}

fn file(env: Env) -> Result<PathBuf, String> {
    Ok(paths::state_dir(env)?.join("skills.json"))
}

pub(super) fn load(env: Env) -> State {
    file(env)
        .ok()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) fn save(env: Env, state: &State) -> Result<(), String> {
    let path = file(env)?;
    let fail = |error: std::io::Error| format!("Cannot write {}: {error}", path.display());
    let parent = path.parent().expect("the state file has a folder");
    fs::create_dir_all(parent).map_err(fail)?;
    let text = serde_json::to_vec_pretty(state).map_err(|error| error.to_string())?;
    crate::filesystem::atomic_write(&path, &text).map_err(fail)
}

/// The recorded folders that still hold the skill.
pub fn folders(env: Env) -> Vec<PathBuf> {
    load(env)
        .folders
        .into_iter()
        .filter(|folder| holds_skill(folder))
        .collect()
}

fn holds_skill(folder: &Path) -> bool {
    folder.join("mayaflux-weave").is_dir() || folder.join("mayaflux").is_dir()
}

pub fn remember(env: Env, folder: &Path) -> Result<(), String> {
    let folder = std::path::absolute(folder).map_err(|error| error.to_string())?;
    let mut state = load(env);
    if !state.folders.contains(&folder) {
        state.folders.push(folder);
        save(env, &state)?;
    }
    Ok(())
}

/// Whether a line only repeats that something was left as its owner had it.
pub fn is_reminder(message: &str) -> bool {
    message.starts_with("Kept")
}

/// Writes `bundles` into `folder`, one line for each that was written or kept.
/// It fails only when none of them could be written or left as it is.
pub fn write_all(folder: &Path, bundles: &[Bundle]) -> Result<Vec<String>, String> {
    let mut messages = Vec::new();
    let mut failures = Vec::new();
    for bundle in bundles {
        let place = folder.join(bundle.name);
        let outcome = match write::write(folder, bundle) {
            Ok(outcome) => outcome,
            Err(error) => {
                failures.push(error);
                continue;
            }
        };
        match outcome {
            Outcome::Installed => messages.push(format!("Added {}", place.display())),
            Outcome::Updated => messages.push(format!("Updated {}", place.display())),
            Outcome::Current => {}
            Outcome::Kept(files) if files.is_empty() => messages.push(format!(
                "Kept {}: it was not written by Weave.",
                place.display()
            )),
            Outcome::Kept(files) => {
                let names: Vec<_> = files
                    .iter()
                    .map(|file| file.display().to_string())
                    .collect();
                messages.push(format!(
                    "Kept your edited {} in {}",
                    names.join(", "),
                    place.display()
                ));
            }
        }
    }
    if failures.len() == bundles.len() {
        return Err(failures.join("\n"));
    }
    messages.extend(failures.into_iter().map(|error| format!("Kept: {error}")));
    Ok(messages)
}

/// Brings every recorded folder up to this build, dropping folders that are gone.
pub fn apply(env: Env, weave: &Path) -> Vec<String> {
    let mut state = load(env);
    if state.folders.is_empty() {
        return Vec::new();
    }
    let mut messages = Vec::new();
    let before = state.folders.len();
    state.folders.retain(|folder| {
        let held = holds_skill(folder);
        if !held {
            messages.push(format!(
                "{} no longer holds the skill, so it is not updated.",
                folder.display()
            ));
        }
        held
    });
    let bundles = bundled(weave);
    for folder in &state.folders {
        match write_all(folder, &bundles) {
            Ok(written) => messages.extend(written),
            Err(error) => messages.push(error),
        }
    }
    if state.folders.len() != before
        && let Err(error) = save(env, &state)
    {
        messages.push(error);
    }
    messages
}

/// Keeps recorded folders current: first with this build's copies, then with a
/// newer guide, asked for at most once a day unless `force`.
pub fn refresh(env: Env, weave: &Path, get: Get, now: u64, force: bool) -> Vec<String> {
    if load(env).folders.is_empty() {
        return Vec::new();
    }
    let mut messages = apply(env, weave);
    let checked = load(env).checked;
    let offline = env("WEAVE_SKILL_OFFLINE").is_some_and(|value| !value.is_empty());
    if offline || (!force && now.saturating_sub(checked) < DAY) {
        return messages;
    }
    let found = fetch::guide(get);
    // Read again: another run may have recorded a folder during the download.
    let mut state = load(env);
    match found {
        Ok(guide) => {
            let guide = [guide];
            for folder in &state.folders {
                match write_all(folder, &guide) {
                    Ok(written) => messages.extend(written),
                    Err(error) => messages.push(error),
                }
            }
        }
        // Being offline is ordinary; it is only worth saying when asked.
        Err(error) if force => {
            messages.push(format!("Could not check for a newer guide: {error}"));
        }
        Err(_) => {}
    }
    state.checked = now;
    if let Err(error) = save(env, &state) {
        messages.push(error);
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::Temporary;
    use crate::operations::skill::Source;
    use std::cell::Cell;

    const DAY: u64 = 86_400;
    const NOW: u64 = 1_000_000;

    fn environment(root: &Path, offline: bool) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        let root = root.to_path_buf();
        move |name: &str| match name {
            "XDG_STATE_HOME" => Some(root.join("state").into_os_string()),
            "WEAVE_SKILL_OFFLINE" => offline.then(|| "1".into()),
            _ => None,
        }
    }

    fn older() -> Bundle {
        Bundle {
            name: "mayaflux",
            source: Source::Bundled,
            revision: Some("old".into()),
            date: "2000-01-01T00:00:00Z".into(),
            files: vec![(PathBuf::from("SKILL.md"), b"old\n".to_vec())],
        }
    }

    fn skill_text(folder: &Path) -> String {
        fs::read_to_string(folder.join("mayaflux/SKILL.md")).unwrap()
    }

    #[test]
    fn refresh_offline_keeps_the_installed_guide() {
        let temporary = Temporary::create().unwrap();
        let env = environment(&temporary.0, false);
        let folder = temporary.0.join("skills");
        write_all(&folder, &bundled(Path::new("Weave"))).unwrap();
        remember(&env, &folder).unwrap();
        let before = skill_text(&folder);
        let get = |_: &str, _: u64| Err::<Vec<u8>, String>("offline".into());
        let messages = refresh(&env, Path::new("Weave"), &get, NOW, true);
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].contains("offline"));
        assert_eq!(skill_text(&folder), before);
        assert!(refresh(&env, Path::new("Weave"), &get, NOW + DAY + 1, false).is_empty());
    }

    #[test]
    fn refresh_checks_at_most_daily_unless_forced() {
        let temporary = Temporary::create().unwrap();
        let env = environment(&temporary.0, false);
        let folder = temporary.0.join("skills");
        write_all(&folder, &bundled(Path::new("Weave"))).unwrap();
        let calls = Cell::new(0);
        let get = |_: &str, _: u64| {
            calls.set(calls.get() + 1);
            Err::<Vec<u8>, String>("offline".into())
        };
        refresh(&env, Path::new("Weave"), &get, NOW, false);
        assert_eq!(
            calls.get(),
            0,
            "nothing was asked for, so nothing is checked"
        );
        remember(&env, &folder).unwrap();
        for (now, force, expected) in [
            (NOW, false, 1),
            (NOW + 3600, false, 1),
            (NOW + DAY + 1, false, 2),
            (NOW + DAY + 2, true, 3),
        ] {
            refresh(&env, Path::new("Weave"), &get, now, force);
            assert_eq!(calls.get(), expected, "at {now}");
        }
    }

    #[test]
    fn refresh_applies_a_newer_bundle_without_network() {
        let temporary = Temporary::create().unwrap();
        let env = environment(&temporary.0, true);
        let folder = temporary.0.join("skills");
        write_all(&folder, &[older()]).unwrap();
        remember(&env, &folder).unwrap();
        let get = |_: &str, _: u64| -> Result<Vec<u8>, String> { panic!("no network offline") };
        let messages = refresh(&env, Path::new("Weave"), &get, NOW, true);
        assert!(
            messages
                .iter()
                .any(|message| message.starts_with("Updated"))
        );
        assert_ne!(skill_text(&folder), "old\n");
    }

    #[test]
    fn a_folder_added_during_a_download_is_not_forgotten() {
        let temporary = Temporary::create().unwrap();
        let env = environment(&temporary.0, false);
        let first = temporary.0.join("first");
        let second = temporary.0.join("second");
        for folder in [&first, &second] {
            write_all(folder, &bundled(Path::new("Weave"))).unwrap();
        }
        remember(&env, &first).unwrap();
        // Another run records a folder while this one waits on the network.
        let get = |_: &str, _: u64| {
            remember(&env, &second).unwrap();
            Err::<Vec<u8>, String>("offline".into())
        };
        refresh(&env, Path::new("Weave"), &get, NOW, true);
        assert_eq!(folders(&env), [first, second]);
    }
}
