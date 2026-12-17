//! Refreshes the two project-local MayaFlux documentation snapshots independently.

use super::assets::{AssetTransport, HostTransport, valid_path};
use crate::filesystem::{self, Temporary};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const DOCS: &str = "docs";
const MANIFEST: &str = ".weave-docs.json";
const SITE: &str = "https://mayaflux.org/";
const INDEX: &str = "https://mayaflux.org/llms.txt";
const MAX_INDEX: u64 = 256 * 1024;
const MAX_PAGE: u64 = 2 * 1024 * 1024;
const MAX_PAGES: usize = 128;
const MAX_CORPUS: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct DocsReport {
    root: PathBuf,
    installed: Result<Snapshot, String>,
    website: Result<Snapshot, String>,
}

impl DocsReport {
    pub fn complete(&self) -> bool {
        self.installed.is_ok() && self.website.is_ok()
    }

    pub fn has_updates(&self) -> bool {
        self.installed.is_ok() || self.website.is_ok()
    }

    pub fn message(&self) -> String {
        let mut lines = vec![format!("MayaFlux docs in {}", self.root.display())];
        for (label, result) in [
            ("Installed guides", &self.installed),
            ("Website Markdown", &self.website),
        ] {
            lines.push(match result {
                Ok(snapshot) => {
                    let version = snapshot
                        .version
                        .as_deref()
                        .map_or(String::new(), |version| format!(" (MayaFlux {version})"));
                    format!("{label}: refreshed {} files{version}.", snapshot.files)
                }
                Err(error) => format!("{label}: {error}"),
            });
        }
        lines.join("\n")
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct Snapshot {
    source: String,
    files: usize,
    version: Option<String>,
    commit: Option<String>,
}

pub fn fetch_project_docs(project: &Path) -> Result<DocsReport, String> {
    fetch_project_docs_using(project, installed_prefix, |url, limit| {
        HostTransport
            .download(url, limit)
            .map_err(|error| error.to_string())
    })
}

fn fetch_project_docs_using(
    project: &Path,
    find_prefix: impl FnOnce(&Path) -> Result<PathBuf, String>,
    download: impl Fn(&str, u64) -> Result<Vec<u8>, String>,
) -> Result<DocsReport, String> {
    filesystem::no_links(project)?;
    let project = fs::canonicalize(project)
        .map_err(|error| format!("Could not open project {}: {error}", project.display()))?;
    let cmake = project.join("CMakeLists.txt");
    filesystem::no_links(&cmake)?;
    if !cmake.is_file() {
        return Err(format!("Not a CMake project: {}", project.display()));
    }

    let root = project.join(DOCS);
    filesystem::no_links(&root)?;
    fs::create_dir_all(&root).map_err(|error| {
        format!(
            "Could not create documentation directory {}: {error}",
            root.display()
        )
    })?;
    let lock_path = root.join(".weave-docs.lock");
    filesystem::no_links(&lock_path)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|error| format!("Could not open the documentation refresh lock: {error}"))?;
    lock.try_lock().map_err(|error| {
        format!(
            "Could not lock documentation for refresh. Retry when the other fetch finishes: {error}"
        )
    })?;

    let installed = refresh_snapshot(&root, "installed", |staged| {
        copy_installed(&find_prefix(&project)?, staged)
    });
    let website = refresh_snapshot(&root, "website", |staged| fetch_website(staged, &download));
    Ok(DocsReport {
        root,
        installed,
        website,
    })
}

fn refresh_snapshot(
    root: &Path,
    name: &str,
    populate: impl FnOnce(&Path) -> Result<Snapshot, String>,
) -> Result<Snapshot, String> {
    let destination = root.join(name);
    filesystem::no_links(&destination)?;
    let manifest = destination.join(MANIFEST);
    filesystem::no_links(&manifest)?;
    let previous = match fs::symlink_metadata(&destination) {
        Ok(metadata) if metadata.is_dir() => {
            if !read_snapshot(&manifest) {
                return Err(format!(
                    "{} is not a Weave snapshot. Move it before refreshing.",
                    destination.display()
                ));
            }
            true
        }
        Ok(_) => return Err(format!("{} is not a directory.", destination.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(error.to_string()),
    };

    let staged = root.join(format!(".weave-docs-{name}-{}", filesystem::unique_id()));
    fs::create_dir(&staged).map_err(|error| error.to_string())?;
    let staged = Temporary(staged);
    let snapshot = populate(&staged.0).map_err(|error| {
        if previous {
            format!("{error} The previous snapshot is still available.")
        } else {
            error
        }
    })?;
    let metadata = serde_json::to_vec_pretty(&snapshot).map_err(|error| error.to_string())?;
    fs::write(staged.0.join(MANIFEST), metadata).map_err(|error| error.to_string())?;

    if !previous {
        fs::rename(&staged.0, destination).map_err(|error| error.to_string())?;
        return Ok(snapshot);
    }
    let backup = root.join(format!(
        ".weave-docs-{name}-previous-{}",
        filesystem::unique_id()
    ));
    fs::rename(&destination, &backup).map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&staged.0, &destination) {
        return match fs::rename(&backup, &destination) {
            Ok(()) => Err(format!(
                "Could not replace {name}: {error}. The previous snapshot is still available."
            )),
            Err(restore) => Err(format!(
                "Could not replace {name}: {error}. The previous snapshot is at {}. Could not restore it: {restore}",
                backup.display()
            )),
        };
    }
    fs::remove_dir_all(&backup).map_err(|error| {
        format!(
            "Refreshed {name}, but could not remove the previous snapshot at {}: {error}",
            backup.display()
        )
    })?;
    Ok(snapshot)
}

fn read_snapshot(path: &Path) -> bool {
    fs::read(path)
        .ok()
        .is_some_and(|bytes| serde_json::from_slice::<Snapshot>(&bytes).is_ok())
}

fn installed_prefix(project: &Path) -> Result<PathBuf, String> {
    let cache = project.join("build/CMakeCache.txt");
    filesystem::no_links(&cache)?;
    match fs::read_to_string(&cache) {
        Ok(contents) => {
            if let Some(directory) = contents.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.split_once(':')?.0 == "MayaFlux_DIR" && !value.ends_with("-NOTFOUND"))
                    .then_some(Path::new(value))
            }) {
                if directory.is_absolute()
                    && directory.ends_with("cmake/MayaFlux")
                    && let Some(prefix) = directory.ancestors().nth(3)
                {
                    return Ok(prefix.to_path_buf());
                }
                return Err(format!(
                    "Could not determine the installed guides from MayaFlux_DIR in {}. Check the selected MayaFlux package.",
                    cache.display()
                ));
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not read {}: {error}", cache.display())),
    }

    let prefixes = crate::platform::mayaflux_prefixes();
    prefixes
        .into_iter()
        .find(|prefix| prefix.join("share/MayaFlux/guides").is_dir())
        .ok_or_else(|| {
            "No installed MayaFlux guides were found. Install a MayaFlux package with guides or set MAYAFLUX_ROOT, then retry.".to_owned()
        })
}

fn copy_installed(prefix: &Path, destination: &Path) -> Result<Snapshot, String> {
    // A Homebrew package prefix may be an opt alias to its installed keg.
    let prefix = fs::canonicalize(prefix).map_err(|error| {
        format!(
            "Could not resolve MayaFlux at {}: {error}",
            prefix.display()
        )
    })?;
    let source = prefix.join("share/MayaFlux/guides");
    let mut files = Vec::new();
    filesystem::collect_files(&source, &source, &mut files).map_err(|error| {
        format!(
            "Could not read installed MayaFlux guides at {}: {error}.",
            source.display()
        )
    })?;
    if !files
        .iter()
        .any(|path| path.extension().is_some_and(|extension| extension == "md"))
    {
        return Err(format!(
            "No Markdown guides were found at {}.",
            source.display()
        ));
    }

    for file in &files {
        let from = source.join(file);
        if !from.is_file() || file == Path::new(MANIFEST) {
            return Err(format!(
                "Unsupported installed guide file: {}",
                from.display()
            ));
        }
        let target = destination.join(file);
        write_parent(&target)?;
        let copy = || -> std::io::Result<()> {
            std::io::copy(&mut fs::File::open(&from)?, &mut fs::File::create(&target)?)?;
            Ok(())
        };
        copy().map_err(|error| format!("Could not copy {}: {error}", from.display()))?;
    }
    let marker = prefix.join("share/MayaFlux/.version");
    let metadata: Option<serde_json::Value> = filesystem::no_links(&marker)
        .ok()
        .and_then(|()| fs::read(&marker).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let field = |key: &str| metadata.as_ref()?.get(key)?.as_str().map(str::to_owned);
    Ok(Snapshot {
        source: source.display().to_string(),
        files: files.len(),
        version: field("version").or_else(|| cmake_version(&prefix)),
        commit: field("commit"),
    })
}

fn cmake_version(prefix: &Path) -> Option<String> {
    ["lib", "lib64"].iter().find_map(|lib| {
        let path = prefix
            .join(lib)
            .join("cmake/MayaFlux/MayaFluxConfigVersion.cmake");
        filesystem::no_links(&path).ok()?;
        fs::read_to_string(path).ok()?.lines().find_map(|line| {
            line.trim()
                .strip_prefix("set(PACKAGE_VERSION \"")?
                .strip_suffix("\")")
                .map(str::to_owned)
        })
    })
}

fn fetch_website(
    destination: &Path,
    download: &impl Fn(&str, u64) -> Result<Vec<u8>, String>,
) -> Result<Snapshot, String> {
    let index = download(INDEX, MAX_INDEX)?;
    let index = std::str::from_utf8(&index)
        .map_err(|_| "The MayaFlux documentation index is not UTF-8.")?;
    let pages = parse_index(index)?;
    let mut total = 0;
    for (url, relative) in &pages {
        let contents = download(url, MAX_PAGE)?;
        total += contents.len();
        if total > MAX_CORPUS {
            return Err("The MayaFlux website corpus exceeds its download limit.".into());
        }
        let text = std::str::from_utf8(&contents)
            .map_err(|_| format!("The response was not UTF-8 Markdown: {url}"))?;
        if !text.trim_start().starts_with("# ") {
            return Err(format!("Expected MayaFlux Markdown at {url}."));
        }
        let path = destination.join(relative);
        write_parent(&path)?;
        fs::write(&path, contents)
            .map_err(|error| format!("Could not save {}: {error}", path.display()))?;
    }
    fs::write(destination.join("llms.txt"), index).map_err(|error| error.to_string())?;
    Ok(Snapshot {
        source: INDEX.to_owned(),
        files: pages.len(),
        version: None,
        commit: None,
    })
}

fn parse_index(index: &str) -> Result<Vec<(&str, &str)>, String> {
    if index.lines().next() != Some("# MayaFlux") {
        return Err(
            "Expected the MayaFlux Markdown index at https://mayaflux.org/llms.txt.".into(),
        );
    }
    let mut paths = HashSet::new();
    let mut pages = Vec::new();
    for line in index.lines().filter_map(|line| line.strip_prefix("- [")) {
        let (url, _) = line
            .split_once("](")
            .and_then(|(_, rest)| rest.split_once(')'))
            .ok_or("Invalid link in the MayaFlux documentation index.")?;
        let relative = url
            .strip_prefix(SITE)
            .filter(|relative| {
                relative.ends_with("/index.md")
                    && relative
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"/_.-".contains(&byte))
            })
            .ok_or_else(|| {
                format!("Invalid MayaFlux Markdown URL in the documentation index: {url}")
            })?;
        valid_path(relative).map_err(|error| error.to_string())?;
        if !paths.insert(relative.to_ascii_lowercase()) {
            return Err(format!(
                "Duplicate Markdown path in the documentation index: {relative}"
            ));
        }
        pages.push((url, relative));
        if pages.len() > MAX_PAGES {
            return Err("The MayaFlux documentation index exceeds its page limit.".into());
        }
    }
    if pages.is_empty() {
        return Err("The MayaFlux documentation index lists no Markdown pages.".into());
    }
    Ok(pages)
}

fn write_parent(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path.parent().expect("documentation file has a parent"))
        .map_err(|error| format!("Could not create the parent of {}: {error}", path.display()))
}

#[cfg(test)]
mod tests;
