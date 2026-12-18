//! Creates projects from a folder of example sources.
//!
//! An example is a folder that holds `src/` with C++ sources, optionally
//! `shaders/` or `data/shaders/` with shader files, and optionally an
//! `assets.json` project asset list. A folder that is not itself an example is
//! searched for examples, and each one becomes its own project named after its
//! folder. Only those three kinds of files are read; nothing else in the folder
//! is copied, so a folder cannot replace the project's build files.

use super::assets::{self, Asset, fetch_selected_project_assets};
use super::project::{
    ProjectCreationError, ProjectCreationResult, ProjectOptions, SHADER_EXTENSIONS,
    create_project_with_assets, resolve_destination, validate_name,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// File name of an example's project asset list, at the root of its folder.
pub const ASSET_LIST: &str = "assets.json";

const SOURCE_EXTENSIONS: &[&str] = &[
    "cpp", "cc", "cxx", "h", "hh", "hpp", "hxx", "inl", "ipp", "tpp", "tcc",
];

/// Bounds on what one folder may ask Weave to read.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub files: usize,
    pub file_bytes: u64,
    pub total_bytes: u64,
    pub examples: usize,
    /// How deep below the chosen folder examples are looked for.
    pub search_depth: usize,
    /// How deep below `src/` or `shaders/` files are looked for.
    pub tree_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            files: 2_000,
            file_bytes: 16 * 1024 * 1024,
            total_bytes: 64 * 1024 * 1024,
            examples: 200,
            search_depth: 4,
            tree_depth: 8,
        }
    }
}

/// An example's asset list: the file as written, and what it parses to.
type Manifest = (Vec<u8>, Vec<Asset>);

/// One example read from a folder, ready to become a project.
#[derive(Debug)]
pub struct Example {
    pub name: String,
    sources: Vec<(PathBuf, Vec<u8>)>,
    shaders: Vec<(PathBuf, Vec<u8>)>,
    manifest: Option<Manifest>,
    /// Files in `src/` and the shader folder that are not C++ sources or shaders.
    pub skipped: usize,
}

impl Example {
    pub fn has_assets(&self) -> bool {
        self.manifest
            .as_ref()
            .is_some_and(|(_, assets)| !assets.is_empty())
    }
}

/// What to build from a folder.
pub struct FolderRequest<'a> {
    pub folder: &'a Path,
    /// Names the project when the folder is one example. Not allowed for several.
    pub name: Option<&'a str>,
    pub destination: &'a Path,
    pub options: ProjectOptions,
    /// Fetch the assets the example's `assets.json` lists.
    pub fetch_listed: bool,
    /// Assets chosen from the installed MayaFlux list, fetched with the listed ones.
    pub installed: Vec<Asset>,
}

#[derive(Debug)]
pub struct FolderCreation {
    pub projects: Vec<ProjectCreationResult>,
    pub skipped: usize,
}

fn fail(message: impl Into<String>) -> ProjectCreationError {
    ProjectCreationError::new(message)
}

/// Running totals checked against the limits while a folder is read.
struct Budget {
    limits: Limits,
    files: usize,
    bytes: u64,
}

impl Budget {
    fn take(&mut self, path: &Path, length: u64) -> Result<(), ProjectCreationError> {
        if length > self.limits.file_bytes {
            return Err(fail(format!(
                "{} is larger than the {} MiB allowed for one file.",
                path.display(),
                self.limits.file_bytes / (1024 * 1024)
            )));
        }
        self.files += 1;
        self.bytes += length;
        if self.files > self.limits.files {
            return Err(fail(format!(
                "The folder holds more than {} files to read. Choose a smaller folder.",
                self.limits.files
            )));
        }
        if self.bytes > self.limits.total_bytes {
            return Err(fail(format!(
                "The folder holds more than {} MiB of sources. Choose a smaller folder.",
                self.limits.total_bytes / (1024 * 1024)
            )));
        }
        Ok(())
    }
}

/// Finds the examples in `folder` and reads them. Nothing is written.
pub fn discover(folder: &Path) -> Result<Vec<Example>, ProjectCreationError> {
    discover_with(folder, Limits::default())
}

pub fn discover_with(folder: &Path, limits: Limits) -> Result<Vec<Example>, ProjectCreationError> {
    let root = crate::filesystem::resolve_selected_directory(folder).map_err(fail)?;
    let mut budget = Budget {
        limits,
        files: 0,
        bytes: 0,
    };
    let mut examples = Vec::new();
    find_examples(&root, 0, &mut budget, &mut examples)?;
    if examples.is_empty() {
        return Err(fail(format!(
            "No example found in {}. An example is a folder with C++ files in src/.",
            root.display()
        )));
    }
    Ok(examples)
}

fn find_examples(
    directory: &Path,
    depth: usize,
    budget: &mut Budget,
    examples: &mut Vec<Example>,
) -> Result<(), ProjectCreationError> {
    if is_directory(&directory.join("src"))? {
        if examples.len() >= budget.limits.examples {
            return Err(fail(format!(
                "The folder holds more than {} examples.",
                budget.limits.examples
            )));
        }
        examples.push(read_example(directory, budget)?);
        return Ok(());
    }
    if depth >= budget.limits.search_depth {
        return Ok(());
    }
    let mut children = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        crate::filesystem::no_links(&path).map_err(fail)?;
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        if !hidden && path.is_dir() {
            children.push(path);
        }
    }
    children.sort();
    for child in children {
        find_examples(&child, depth + 1, budget, examples)?;
    }
    Ok(())
}

/// True for a real directory; false when absent. A link is an error, not a directory.
fn is_directory(path: &Path) -> Result<bool, ProjectCreationError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if crate::platform::native_filesystem::is_link(&metadata) => Err(fail(
            format!("{} is a link. Weave does not follow links.", path.display()),
        )),
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(fail(format!("Could not read {}: {error}", path.display()))),
    }
}

fn read_example(directory: &Path, budget: &mut Budget) -> Result<Example, ProjectCreationError> {
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| fail(format!("{} has no usable name.", directory.display())))?
        .to_owned();
    let mut skipped = 0;

    let sources = read_tree(
        &directory.join("src"),
        SOURCE_EXTENSIONS,
        budget,
        &mut skipped,
    )?;
    if sources.is_empty() {
        return Err(fail(format!(
            "{} has a src folder with no C++ files in it.",
            directory.display()
        )));
    }

    let beside = directory.join("shaders");
    let under_data = directory.join("data").join("shaders");
    let shaders = match (is_directory(&beside)?, is_directory(&under_data)?) {
        (true, true) => {
            return Err(fail(format!(
                "{} has both shaders/ and data/shaders/. Keep one.",
                directory.display()
            )));
        }
        (true, false) => read_tree(&beside, SHADER_EXTENSIONS, budget, &mut skipped)?,
        (false, true) => read_tree(&under_data, SHADER_EXTENSIONS, budget, &mut skipped)?,
        (false, false) => Vec::new(),
    };

    let manifest = read_manifest(&directory.join(ASSET_LIST), budget)?;
    Ok(Example {
        name,
        sources,
        shaders,
        manifest,
        skipped,
    })
}

/// Reads the files of `root` whose extension is listed, keeping their paths below `root`.
fn read_tree(
    root: &Path,
    extensions: &[&str],
    budget: &mut Budget,
    skipped: &mut usize,
) -> Result<Vec<(PathBuf, Vec<u8>)>, ProjectCreationError> {
    let mut files = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = pending.pop() {
        let mut entries = fs::read_dir(&directory)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort();
        for path in entries {
            let metadata = fs::symlink_metadata(&path)?;
            if crate::platform::native_filesystem::is_link(&metadata) {
                return Err(fail(format!(
                    "{} is a link. Weave does not follow links.",
                    path.display()
                )));
            }
            if metadata.is_dir() {
                if depth + 1 > budget.limits.tree_depth {
                    return Err(fail(format!(
                        "{} is nested deeper than {} folders.",
                        path.display(),
                        budget.limits.tree_depth
                    )));
                }
                pending.push((path, depth + 1));
            } else if metadata.is_file() {
                let wanted = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        extensions.contains(&extension.to_ascii_lowercase().as_str())
                    });
                if !wanted {
                    *skipped += 1;
                    continue;
                }
                budget.take(&path, metadata.len())?;
                let relative = path
                    .strip_prefix(root)
                    .map_err(|error| fail(error.to_string()))?
                    .to_path_buf();
                files.push((relative, fs::read(&path)?));
            } else {
                *skipped += 1;
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files)
}

fn read_manifest(
    path: &Path,
    budget: &mut Budget,
) -> Result<Option<Manifest>, ProjectCreationError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(fail(format!("Could not read {}: {error}", path.display()))),
    };
    if crate::platform::native_filesystem::is_link(&metadata) {
        return Err(fail(format!(
            "{} is a link. Weave does not follow links.",
            path.display()
        )));
    }
    if !metadata.is_file() {
        return Err(fail(format!("{} is not a file.", path.display())));
    }
    budget.take(path, metadata.len())?;
    let bytes = fs::read(path)?;
    let source = std::str::from_utf8(&bytes)
        .map_err(|_| fail(format!("{} is not UTF-8 text.", path.display())))?;
    let assets = assets::parse_asset_list(source, assets::AssetContext::Shipped)
        .map_err(|error| fail(format!("{}: {error}", path.display())))?;
    Ok(Some((bytes, assets)))
}

/// Creates a project for every example in the request's folder.
///
/// Everything that can be checked is checked before the first project is made, so a
/// bad name, an existing project or a bad asset list leaves nothing behind.
pub fn create_from_folder(
    request: FolderRequest<'_>,
) -> Result<FolderCreation, ProjectCreationError> {
    let mut examples = discover(request.folder)?;
    if let Some(name) = request.name {
        if examples.len() != 1 {
            return Err(fail(format!(
                "The folder holds {} examples, so a project name cannot be given. Each project is named after its folder.",
                examples.len()
            )));
        }
        examples[0].name = name.to_owned();
    }

    let mut seen = HashSet::new();
    for example in &examples {
        validate_name(&example.name)
            .map_err(|error| fail(format!("Example folder {:?}: {error}", example.name)))?;
        if !seen.insert(example.name.to_ascii_lowercase()) {
            return Err(fail(format!(
                "Two examples would both become the project {:?}.",
                example.name
            )));
        }
    }

    let destination = resolve_destination(request.destination)?;
    let source = crate::filesystem::resolve_selected_directory(request.folder).map_err(fail)?;
    if destination.starts_with(&source) {
        return Err(fail(format!(
            "The destination {} is inside the folder being read. Choose a destination outside {}.",
            destination.display(),
            source.display()
        )));
    }

    let existing: Vec<String> = examples
        .iter()
        .filter(|example| fs::symlink_metadata(destination.join(&example.name)).is_ok())
        .map(|example| destination.join(&example.name).display().to_string())
        .collect();
    if !existing.is_empty() {
        return Err(fail(format!(
            "Project destination already exists: {}",
            existing.join(", ")
        )));
    }

    let mut installed = request.installed;
    if request.options.fetch_assets && installed.is_empty() {
        installed = assets::load_project_assets(None).map_err(|error| fail(error.to_string()))?;
    }
    let mut options = request.options;
    options.fetch_assets = false;

    let mut projects: Vec<ProjectCreationResult> = Vec::new();
    let mut skipped = 0;
    for example in examples {
        skipped += example.skipped;
        let created = create_project_with_assets(&example.name, &destination, options, None)
            .map_err(|error| with_progress(error, &projects))?;
        if let Err(error) = overlay(&created.path, &example) {
            let cleanup = remove_incomplete(&created.path);
            return Err(with_progress(
                fail(format!("Could not fill {}: {error}{cleanup}", example.name)),
                &projects,
            ));
        }

        let mut wanted: Vec<Asset> = Vec::new();
        if request.fetch_listed
            && let Some((_, listed)) = &example.manifest
        {
            wanted.extend(listed.iter().cloned());
        }
        for asset in &installed {
            if !wanted.iter().any(|listed| listed.id == asset.id) {
                wanted.push(asset.clone());
            }
        }
        let mut result = created;
        if !wanted.is_empty() {
            result.asset_warning = fetch_selected_project_assets(
                &result.path,
                &wanted,
                true,
                &mut |_| {},
            )
            .err()
            .map(|error| {
                format!(
                    "Asset fetch failed: {error}. The project remains at {}. Retry in Manage Project.",
                    result.path.display()
                )
            });
        }
        projects.push(result);
    }
    Ok(FolderCreation { projects, skipped })
}

fn overlay(project: &Path, example: &Example) -> Result<(), ProjectCreationError> {
    for (relative, contents) in &example.sources {
        write_below(&project.join("src"), relative, contents)?;
    }
    for (relative, contents) in &example.shaders {
        write_below(&project.join("data").join("shaders"), relative, contents)?;
    }
    if let Some((contents, _)) = &example.manifest {
        fs::write(project.join(ASSET_LIST), contents)?;
    }
    Ok(())
}

fn write_below(root: &Path, relative: &Path, contents: &[u8]) -> Result<(), ProjectCreationError> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)?;
    Ok(())
}

fn remove_incomplete(project: &Path) -> String {
    match fs::remove_dir_all(project) {
        Ok(()) => String::new(),
        Err(error) => format!(
            ". The incomplete project could not be removed: {}: {error}",
            project.display()
        ),
    }
}

fn with_progress(
    error: ProjectCreationError,
    made: &[ProjectCreationResult],
) -> ProjectCreationError {
    if made.is_empty() {
        return error;
    }
    let paths: Vec<String> = made
        .iter()
        .map(|project| project.path.display().to_string())
        .collect();
    fail(format!(
        "{error}\nAlready created before this failed: {}",
        paths.join(", ")
    ))
}

#[cfg(test)]
mod tests;
