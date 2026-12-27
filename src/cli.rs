//! Standalone command-line entry point for Weave operations.

use crate::filesystem::resolve_selected_directory;
use crate::operations::assets;
use crate::operations::assist;
use crate::operations::community::{
    CommunityCreationResult, CommunityModuleOptions, create_community_module,
};
use crate::operations::community_modules;
use crate::operations::install;
use crate::operations::project::{
    ProjectCreationResult, ProjectOptions, create_project_with_assets, validate_name,
};
use crate::operations::project_docs::fetch_project_docs;
use crate::operations::project_from::{FolderRequest, create_from_folder};
use crate::operations::project_options::{
    ShaderConflictPolicy, add_project_copy, apply_project_options, install_project_skill,
};
use crate::operations::project_refresh::{self, Difference};
use crate::operations::project_run_report::{RunReportOptions, run_project_report};
use crate::operations::project_validation::validate_project;
use crate::operations::skill::{SkillHost, bundled, fetch, registry};
use crate::operations::vscode;
use crate::paths;
use std::path::Path;
use std::process::ExitCode;

/// Runs one CLI command and reports its result through stdout or stderr.
pub fn run_cli(arguments: &[String]) -> ExitCode {
    if arguments[0] == "--license" {
        print!("{}", include_str!("../LICENSE.txt"));
        return ExitCode::SUCCESS;
    }
    if arguments[0] == "--package-info" {
        let mut info = serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "architecture": std::env::consts::ARCH,
            "platform": std::env::consts::OS,
            "resources": "embedded"
        });
        if cfg!(target_os = "windows") {
            info["architecture"] = "x64".into();
            info["minimumWindows"] = "10.0.19045".into();
            info["runtime"] = if cfg!(target_feature = "crt-static") {
                "static-msvc"
            } else {
                "dynamic-msvc"
            }
            .into();
        }
        println!("{info}");
        return ExitCode::SUCCESS;
    }
    // Only the two read only questions above are answered from a passing place.
    if let Some(reason) = crate::platform::unstable_location() {
        eprintln!("[Weave ERROR] {reason}");
        return ExitCode::FAILURE;
    }
    const COMMANDS: [&str; 6] = [
        "assist",
        "community",
        "install",
        "install-cli",
        "manage",
        "new",
    ];
    let help = |argument: &String| argument == "--help" || argument == "-h";
    if help(&arguments[0])
        || (COMMANDS.contains(&arguments[0].as_str()) && arguments[1..].iter().any(help))
    {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if arguments[0] == "assist" {
        return match run_assist(&arguments[1..]) {
            Ok(message) => {
                if !message.is_empty() {
                    println!("{message}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("[Weave ERROR] {error}");
                ExitCode::FAILURE
            }
        };
    }

    if arguments[0] == "install-cli" {
        if arguments.len() != 1 {
            eprintln!("Usage: Weave install-cli");
            return ExitCode::FAILURE;
        }
        return match crate::operations::cli_access::install() {
            Ok(access) => {
                println!("{}", access.message);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("[Weave ERROR] {error}");
                ExitCode::FAILURE
            }
        };
    }

    if arguments[0] == "install" {
        // The elevated Windows worker leaves this to the process that started it.
        let worker = arguments
            .iter()
            .any(|argument| argument.starts_with("--windows-install-pipe="));
        return match run_install(&arguments[1..]) {
            Ok(message) => {
                println!("{message}");
                if !worker {
                    keep_skill_current();
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("[Weave ERROR] {error}");
                ExitCode::FAILURE
            }
        };
    }

    if arguments[0] == "community" {
        return match run_community(&arguments[1..]) {
            Ok(result) => {
                println!("Community module created: {}", result.path.display());
                if let Some(warning) = result.git_warning {
                    eprintln!("[Weave WARNING] {warning}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("[Weave ERROR] {error}");
                ExitCode::FAILURE
            }
        };
    }

    if arguments[0] == "manage" {
        return match run_manage(&arguments[1..]) {
            Ok(()) => {
                keep_skill_current();
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("[Weave ERROR] {error}");
                ExitCode::FAILURE
            }
        };
    }

    if arguments[0] != "new" {
        eprintln!("Unknown command: {}", arguments[0]);
        print_usage();
        return ExitCode::FAILURE;
    }

    match run_new(&arguments[1..]) {
        Ok(created) => {
            let mut incomplete = false;
            for result in created.projects {
                println!("Project created: {}", result.path.display());
                if let Some(warning) = result.git_warning {
                    eprintln!("[Weave WARNING] {warning}");
                }
                if let Some(warning) = result.asset_warning {
                    eprintln!("[Weave ERROR] {warning}");
                    incomplete = true;
                }
                if created.assets_kept && result.path.join("assets.json").is_file() {
                    println!(
                        "Assets not fetched. To fetch them: Weave manage \"{}\" --fetch-project-assets assets.json",
                        result.path.display()
                    );
                }
                if let Some(docs) = result.docs {
                    let docs_complete = match docs {
                        Ok(report) => {
                            println!("{}", report.message());
                            report.complete()
                        }
                        Err(error) => {
                            eprintln!("[Weave ERROR] {error}");
                            false
                        }
                    };
                    if !docs_complete {
                        eprintln!(
                            "[Weave ERROR] Retry documentation with Weave manage <project-dir> --fetch-docs."
                        );
                        incomplete = true;
                    }
                }
            }
            if created.with_vscode {
                set_up_vscode_extension();
            }
            if created.skipped > 0 {
                println!(
                    "Skipped {} files in src and the shader folder that are not C++ sources or shaders.",
                    created.skipped
                );
            }
            if incomplete {
                ExitCode::FAILURE
            } else {
                keep_skill_current();
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("[Weave ERROR] {error}");
            ExitCode::FAILURE
        }
    }
}

/// A missing extension never fails the command: the project is complete without it.
fn set_up_vscode_extension() {
    let setup = vscode::set_up_extensions(&|line| println!("{line}"));
    match setup {
        vscode::ExtensionSetup::Installed | vscode::ExtensionSetup::AlreadyInstalled => {
            println!("{}", setup.message());
        }
        _ => eprintln!("[Weave WARNING] {}", setup.message()),
    }
}

fn run_install(arguments: &[String]) -> Result<String, String> {
    let mut channel = None;
    let mut replace_conflict = false;
    let mut install_cli_access = true;
    #[cfg(target_os = "windows")]
    let mut install_pipe = None;
    for argument in arguments {
        match argument.as_str() {
            "--replace-conflict" => replace_conflict = true,
            "--no-cli" => install_cli_access = false,
            #[cfg(target_os = "windows")]
            value if value.starts_with("--windows-install-pipe=") => {
                install_pipe = value.strip_prefix("--windows-install-pipe=")
            }
            value if value.starts_with('-') => return Err(format!("Unknown option: {value}")),
            value if channel.is_none() => channel = Some(value),
            value => return Err(format!("Unexpected argument: {value}")),
        }
    }
    let channel = channel.ok_or_else(|| {
        "Usage: Weave install <stable|development> [--replace-conflict] [--no-cli]".to_owned()
    })?;
    // Refused before CLI setup and the log, so a typo changes nothing.
    if !matches!(channel, "stable" | "development") {
        return Err(format!("Unsupported MayaFlux install channel: {channel}"));
    }
    #[cfg(target_os = "windows")]
    if let Some(pipe) = install_pipe {
        return crate::platform::install_windows_worker(channel, replace_conflict, pipe, &|line| {
            println!("{line}")
        })
        .map_err(|error| error.to_string());
    }
    let (record, log_path, weave) =
        install::open_log(channel, |line| eprintln!("[Weave WARNING] {line}"));
    let setup: &dyn Fn() -> Result<_, _> = &crate::operations::cli_access::install;
    let message = install::attempt::run(
        &record,
        &log_path,
        &weave,
        install_cli_access.then_some(setup),
        || {
            #[cfg(target_os = "linux")]
            let password = read_linux_install_password(channel, replace_conflict)?;
            #[cfg(not(target_os = "linux"))]
            let password: Option<String> = None;
            install::install_mayaflux(
                channel,
                replace_conflict,
                password.as_deref(),
                &record,
                |line| println!("{line}"),
            )
        },
        &|line| println!("{line}"),
    )
    .map_err(|error| error.to_string())?;
    Ok(message)
}

#[cfg(target_os = "linux")]
fn read_linux_install_password(
    channel: &str,
    replace_conflict: bool,
) -> Result<Option<String>, install::InstallError> {
    use std::io::{BufRead, IsTerminal, Write};
    use std::os::fd::AsRawFd;

    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        return Ok(None);
    }
    let conflict = install::check_mayaflux_conflict(channel)?;
    if let Some(installed_formula) = conflict
        && !replace_conflict
    {
        return Err(install::InstallError::Conflict { installed_formula });
    }

    struct RestoreEcho {
        fd: i32,
        original: libc::termios,
    }
    impl Drop for RestoreEcho {
        fn drop(&mut self) {
            unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.original) };
        }
    }

    let fd = stdin.as_raw_fd();
    let mut original = unsafe { std::mem::zeroed::<libc::termios>() };
    if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
        return Err(install::InstallError::Failed(format!(
            "Could not read terminal settings for installation password: {}",
            std::io::Error::last_os_error()
        )));
    }
    let mut hidden = original;
    hidden.c_lflag &= !libc::ECHO;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &hidden) } != 0 {
        return Err(install::InstallError::Failed(format!(
            "Could not hide installation password input: {}",
            std::io::Error::last_os_error()
        )));
    }
    let restore = RestoreEcho { fd, original };
    eprint!("Password for MayaFlux installation: ");
    std::io::stderr()
        .flush()
        .map_err(|error| error.to_string())?;
    let mut password = String::new();
    let result = stdin.lock().read_line(&mut password);
    drop(restore);
    eprintln!();
    let count = result.map_err(|error| format!("Could not read installation password: {error}"))?;
    if count == 0 {
        return Err(install::InstallError::Failed(
            "Installation password input ended before a password was entered.".to_owned(),
        ));
    }
    password.truncate(password.trim_end_matches(['\r', '\n']).len());
    if password.is_empty() {
        return Err(install::InstallError::Failed(
            "Installation password cannot be empty.".to_owned(),
        ));
    }
    Ok(Some(password))
}

/// Projects made by `new`, and what was left out of them.
struct CreatedProjects {
    projects: Vec<ProjectCreationResult>,
    /// Files in an example folder that were not read.
    skipped: usize,
    /// The example's asset list was kept in the project without being fetched.
    assets_kept: bool,
    with_vscode: bool,
}

fn run_new(arguments: &[String]) -> Result<CreatedProjects, String> {
    let mut name = None;
    let mut destination = None;
    let mut options = ProjectOptions::default();
    let mut asset_ids = Vec::new();
    let mut folder: Option<&String> = None;
    let mut chosen_name: Option<&String> = None;
    let mut no_assets = false;

    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--with-lila" => options.with_lila = true,
            "--with-skill" | "--with-agent-skill" => {
                read_skill(&mut options.skill, arguments.next())?
            }
            "--no-vscode" => options.with_vscode = false,
            "--copy-shader-sources" => options.copy_shader_sources = true,
            "--fetch-assets" => options.fetch_assets = true,
            "--fetch-docs" => options.fetch_docs = true,
            "--asset" => asset_ids.push(arguments.next().ok_or("Missing ID for --asset")?.clone()),
            "--from" => {
                if folder.is_some() {
                    return Err("Specify --from once.".to_owned());
                }
                folder = Some(arguments.next().ok_or("Missing folder for --from")?);
            }
            "--name" => {
                if chosen_name.is_some() {
                    return Err("Specify --name once.".to_owned());
                }
                chosen_name = Some(arguments.next().ok_or("Missing name for --name")?);
            }
            "--no-assets" => no_assets = true,
            value if value.starts_with('-') => return Err(format!("Unknown option: {value}")),
            value if name.is_none() => name = Some(value),
            value if destination.is_none() => destination = Some(value),
            value => return Err(format!("Unexpected argument: {value}")),
        }
    }

    if let Some(folder) = folder {
        return run_new_from(
            folder,
            chosen_name,
            name.or(destination).map(|value| value.to_string()).as_ref(),
            if name.is_some() && destination.is_some() {
                Some("Weave new --from <folder> [destination]: give at most one destination.")
            } else {
                None
            },
            options,
            &asset_ids,
            no_assets,
        );
    }
    if chosen_name.is_some() || no_assets {
        return Err("--name and --no-assets need --from <folder>.".to_owned());
    }

    let name = name.ok_or_else(|| {
        "Project name required: Weave new <name> [destination] [options]".to_owned()
    })?;
    let destination = match destination {
        Some(path) => Path::new(path).to_path_buf(),
        None => std::env::current_dir().map_err(|error| error.to_string())?,
    };
    let selected = selected_assets(options.fetch_assets, None, &asset_ids)?;
    validate_name(name).map_err(|error| error.to_string())?;
    let destination = resolve_selected_directory(&destination)?;
    create_project_with_assets(name, &destination, options, selected.as_deref())
        .map(|result| CreatedProjects {
            projects: vec![result],
            skipped: 0,
            assets_kept: false,
            with_vscode: options.with_vscode,
        })
        .map_err(|error| error.to_string())
}

/// `Weave new --from <folder> [destination]`: a project for each example in the folder.
fn run_new_from(
    folder: &str,
    name: Option<&String>,
    destination: Option<&String>,
    extra_destination: Option<&str>,
    options: ProjectOptions,
    asset_ids: &[String],
    no_assets: bool,
) -> Result<CreatedProjects, String> {
    if let Some(message) = extra_destination {
        return Err(message.to_owned());
    }
    let destination = match destination {
        Some(path) => Path::new(path).to_path_buf(),
        None => std::env::current_dir().map_err(|error| error.to_string())?,
    };
    let destination = resolve_selected_directory(&destination)?;
    let installed = selected_assets(options.fetch_assets, None, asset_ids)?.unwrap_or_default();
    let made = create_from_folder(FolderRequest {
        folder: Path::new(folder),
        name: name.map(String::as_str),
        destination: &destination,
        options,
        fetch_listed: !no_assets,
        installed,
    })
    .map_err(|error| error.to_string())?;
    Ok(CreatedProjects {
        projects: made.projects,
        skipped: made.skipped,
        assets_kept: no_assets,
        with_vscode: options.with_vscode,
    })
}

const ASSIST_USAGE: &str = "Usage: Weave assist [report]\n       Weave assist skill <claude|codex|copilot> [--project <folder>]\n       Weave assist skill --to <folder>\n       Weave assist skill --update";

fn run_assist(arguments: &[String]) -> Result<String, String> {
    let env: paths::Env = &paths::process_env;
    let weave = crate::operations::cli_access::stable_executable();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let written = |messages: Vec<String>| {
        if messages.is_empty() {
            "The skill is current.".to_owned()
        } else {
            messages.join("\n")
        }
    };
    // A home or named folder is recorded, so later runs keep it current.
    let add = |folder: &Path| {
        let messages = registry::write_all(folder, &bundled(&weave))?;
        registry::remember(env, folder)?;
        Ok::<_, String>(written(messages))
    };
    match arguments.as_slice() {
        [] => {
            // Printed first: diagnosis must not wait on a network that may be the fault.
            println!("{}", assist::status(env, &weave));
            Ok(refresh_skill(false).join("\n"))
        }
        ["report"] => Ok(assist::report(env, &weave)),
        ["skill"] => Ok(skill_folders(env)),
        ["skill", "--update"] => Ok(written(refresh_skill(true))),
        ["skill", "--to", folder] if !folder.starts_with('-') => add(Path::new(folder)),
        ["skill", name] if !name.starts_with('-') => {
            add(&name.parse::<SkillHost>()?.home_dir(env)?)
        }
        ["skill", name, "--project", project] if !project.starts_with('-') => {
            let host = name.parse::<SkillHost>()?;
            let project = resolve_selected_directory(Path::new(project))?;
            let folder = project.join(host.project_dir());
            crate::filesystem::no_links(&folder)?;
            let added = add_project_copy(&folder).map_err(|error| error.to_string())?;
            Ok(if added {
                format!("Added the MayaFlux skill to {}", folder.display())
            } else {
                format!("The MayaFlux skill is already in {}", folder.display())
            })
        }
        _ => Err(ASSIST_USAGE.to_owned()),
    }
}

fn skill_folders(env: paths::Env) -> String {
    let mut lines = vec!["Weave assist skill <name> adds the skill for every project:".to_owned()];
    for (name, host) in ["claude", "codex", "copilot"].iter().zip(SkillHost::ALL) {
        let folder = host
            .home_dir(env)
            .map_or_else(|error| error, |folder| folder.display().to_string());
        lines.push(format!("  {name:<8} {folder}"));
    }
    lines.push(
        "Add --project <folder> for one project, or use --to <folder> for any other skills folder."
            .to_owned(),
    );
    lines.join("\n")
}

/// Updates the skill folders asked for earlier; says only what changed.
fn refresh_skill(force: bool) -> Vec<String> {
    let env: paths::Env = &paths::process_env;
    if registry::folders(env).is_empty() {
        return Vec::new();
    }
    let weave = crate::operations::cli_access::stable_executable();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    registry::refresh(env, &weave, &fetch::curl, now, force)
}

/// After other commands only changes are worth a line; `assist` also reminds.
fn keep_skill_current() {
    for message in refresh_skill(false)
        .into_iter()
        .filter(|message| !registry::is_reminder(message))
    {
        println!("{message}");
    }
}

fn read_skill(selected: &mut Option<SkillHost>, argument: Option<&String>) -> Result<(), String> {
    if selected.is_some() {
        return Err("Specify --with-skill once.".to_owned());
    }
    *selected = Some(argument.ok_or("Missing name for --with-skill")?.parse()?);
    Ok(())
}

fn selected_assets(
    fetch_all: bool,
    manifest: Option<&Path>,
    ids: &[String],
) -> Result<Option<Vec<assets::Asset>>, String> {
    if ids.is_empty() {
        return Ok(None);
    }
    if fetch_all {
        return Err("Choose --fetch-assets or individual --asset IDs.".to_owned());
    }
    let assets = assets::load_project_assets(manifest).map_err(|error| error.to_string())?;
    assets::select_project_assets(assets, ids)
        .map(Some)
        .map_err(|error| error.to_string())
}

fn run_manage(arguments: &[String]) -> Result<(), String> {
    let Some(project_path) = arguments.first().map(Path::new) else {
        return Err("Usage: Weave manage <project-dir> [module-name,...] [options]".to_owned());
    };

    let mut module_names = Vec::new();
    let mut with_lila = false;
    let mut copy_shader_sources = false;
    let mut fetch_assets = false;
    let mut fetch_docs = false;
    let mut asset_ids = Vec::new();
    let mut list_assets = false;
    let mut asset_tag = None;
    let mut skill = None;
    let mut project_asset_manifest = None;
    let mut replace_shader_conflicts = false;
    let mut validate = false;
    let mut run_report = false;
    let mut refresh_preview = false;
    let mut refresh_apply = false;
    let mut refresh_skip = Vec::new();
    let mut report_options = RunReportOptions::default();
    let mut vscode_setup = false;

    let mut arguments = arguments[1..].iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--validate" => validate = true,
            "--vscode-setup" => vscode_setup = true,
            "--run-report" => run_report = true,
            "--refresh" => refresh_preview = true,
            "--refresh-apply" => refresh_apply = true,
            "--refresh-skip" => refresh_skip.push(
                Path::new(arguments.next().ok_or("Missing value for --refresh-skip")?)
                    .to_path_buf(),
            ),
            "--with-lila" => with_lila = true,
            "--with-skill" | "--with-agent-skill" => read_skill(&mut skill, arguments.next())?,
            "--copy-shader-sources" => copy_shader_sources = true,
            "--fetch-assets" => fetch_assets = true,
            "--fetch-docs" => fetch_docs = true,
            "--asset" => asset_ids.push(arguments.next().ok_or("Missing ID for --asset")?.clone()),
            "--list-assets" => list_assets = true,
            "--tag" => {
                asset_tag = Some(arguments.next().ok_or("Missing value for --tag")?.as_str())
            }
            "--fetch-project-assets" => {
                project_asset_manifest = Some(
                    arguments
                        .next()
                        .ok_or("Missing manifest path for --fetch-project-assets")?
                        .to_owned(),
                );
            }
            "--replace-shader-conflicts" => replace_shader_conflicts = true,
            "--configuration" => {
                report_options.configuration = Some(
                    arguments
                        .next()
                        .ok_or_else(|| "Missing value for --configuration".to_owned())?
                        .to_string(),
                );
            }
            "--executable" => {
                report_options.executable = Some(
                    Path::new(
                        arguments
                            .next()
                            .ok_or_else(|| "Missing value for --executable".to_owned())?,
                    )
                    .to_path_buf(),
                );
            }
            "--mayaflux-root" => {
                report_options.mayaflux_root = Some(
                    Path::new(
                        arguments
                            .next()
                            .ok_or_else(|| "Missing value for --mayaflux-root".to_owned())?,
                    )
                    .to_path_buf(),
                );
            }
            value if value.starts_with('-') => {
                return Err(format!("Unknown manage option: {value}"));
            }
            value => module_names.push(value.to_owned()),
        }
    }

    if !run_report
        && (report_options.configuration.is_some()
            || report_options.executable.is_some()
            || report_options.mayaflux_root.is_some())
    {
        return Err("Run-report options require --run-report.".to_owned());
    }

    let manifest_path = project_asset_manifest.as_deref().map(Path::new);
    if list_assets {
        if !module_names.is_empty()
            || with_lila
            || copy_shader_sources
            || fetch_assets
            || fetch_docs
            || !asset_ids.is_empty()
            || skill.is_some()
            || validate
            || run_report
            || refresh_preview
            || refresh_apply
            || !refresh_skip.is_empty()
            || replace_shader_conflicts
            || vscode_setup
        {
            return Err(
                "Run --list-assets separately from actions that change or run the project."
                    .to_owned(),
            );
        }
        let assets =
            assets::load_project_assets(manifest_path).map_err(|error| error.to_string())?;
        for asset in assets
            .iter()
            .filter(|asset| asset_tag.is_none_or(|tag| asset.tags.iter().any(|value| value == tag)))
        {
            let size = asset
                .declared_size()
                .map_or_else(|| "unknown size".to_owned(), |bytes| format!("{bytes} B"));
            let availability = if asset.available_on_host() {
                "available"
            } else {
                "unavailable"
            };
            println!(
                "{}\t{}\t{}\t{}\t{}",
                asset.id,
                asset.description,
                asset.tags.join(","),
                size,
                availability
            );
        }
        return Ok(());
    }
    if asset_tag.is_some() {
        return Err("--tag requires --list-assets.".to_owned());
    }

    // Refresh has its own preview and apply flow, separate from the other actions.
    if refresh_preview || refresh_apply {
        if !module_names.is_empty()
            || with_lila
            || copy_shader_sources
            || fetch_assets
            || fetch_docs
            || !asset_ids.is_empty()
            || skill.is_some()
            || project_asset_manifest.is_some()
            || validate
            || run_report
            || vscode_setup
            || (refresh_preview && refresh_apply)
        {
            return Err("Run project refresh separately from other Manage actions.".to_owned());
        }
        if !refresh_apply && !refresh_skip.is_empty() {
            return Err("--refresh-skip requires --refresh-apply.".to_owned());
        }
        let project = resolve_selected_directory(project_path)?;
        let preview = project_refresh::preview(&project)?;
        for notice in &preview.notices {
            println!("{notice}");
        }
        if preview.files.is_empty() {
            if preview.notices.is_empty() {
                println!("All refreshable project files match the current Weave templates.");
            } else {
                println!("No bundled project file updates are pending.");
            }
            return Ok(());
        }
        for file in &preview.files {
            println!(
                "{}: {}",
                match file.difference {
                    Difference::Missing => "Missing",
                    Difference::Changed => "Changed",
                    Difference::Removed => "Removed",
                },
                file.relative.display()
            );
        }
        if refresh_apply {
            for skip in &refresh_skip {
                if !preview.files.iter().any(|file| &file.relative == skip) {
                    return Err(format!(
                        "File is not in the refresh preview: {}",
                        skip.display()
                    ));
                }
            }
            let selected = preview
                .files
                .iter()
                .filter(|file| !refresh_skip.contains(&file.relative))
                .map(|file| file.relative.clone())
                .collect::<Vec<_>>();
            let result = project_refresh::apply(&preview, &selected)?;
            println!("Refreshed {} project file(s).", result.replaced);
            if let Some(backup) = result.backup {
                println!("Original files: {}", backup.display());
            }
        }
        return Ok(());
    }

    if !refresh_skip.is_empty() {
        return Err("--refresh-skip requires --refresh-apply.".to_owned());
    }
    if module_names.is_empty()
        && !with_lila
        && !copy_shader_sources
        && !fetch_assets
        && !fetch_docs
        && asset_ids.is_empty()
        && skill.is_none()
        && project_asset_manifest.is_none()
        && !validate
        && !run_report
        && !vscode_setup
    {
        return Err("Usage: Weave manage <project-dir> [module-name,...] [options]".to_owned());
    }

    let selected = selected_assets(fetch_assets, manifest_path, &asset_ids)?;
    let project = resolve_selected_directory(project_path)?;

    if vscode_setup {
        println!("{}", vscode::write_project_files(&project)?.message());
        set_up_vscode_extension();
    }

    if let Some(host) = skill {
        if install_project_skill(&project, host).map_err(|error| error.to_string())? {
            println!("Added the MayaFlux skill to the project.");
        } else {
            println!("The MayaFlux skill is already in the project.");
        }
    }

    if with_lila || copy_shader_sources {
        for message in apply_project_options(
            &project,
            with_lila,
            copy_shader_sources,
            if replace_shader_conflicts {
                ShaderConflictPolicy::Replace
            } else {
                ShaderConflictPolicy::Reject
            },
        )
        .map_err(|error| error.to_string())?
        {
            println!("{message}");
        }
    }

    if fetch_assets {
        assets::fetch_project_assets(&project, &mut |message| println!("{message}"))
            .map_err(|error| error.to_string())?;
    }

    if let Some(assets) = selected {
        assets::fetch_selected_project_assets(
            &project,
            &assets,
            manifest_path.is_none(),
            &mut |message| println!("{message}"),
        )
        .map_err(|error| error.to_string())?;
    } else if let Some(manifest) = manifest_path {
        assets::fetch_project_assets_from_file(&project, manifest, &mut |message| {
            println!("{message}")
        })
        .map_err(|error| error.to_string())?;
    }

    if !module_names.is_empty() {
        community_modules::add_to_project(
            &project,
            &module_names,
            confirm_community_url,
            |message| println!("{message}"),
        )
        .map_err(|error| error.to_string())?;
    }

    if validate {
        let cancellation = std::sync::atomic::AtomicBool::new(false);
        let result = validate_project(&project, &cancellation, &|line| println!("{line}"))
            .map_err(|error| format!("Project validation could not run: {error}"))?;
        if result.findings {
            return Err("Project validation completed with findings. Review the [FIX] entries above, then run `Weave manage <project-dir> --validate` again.".to_owned());
        }
    }

    if run_report {
        let cancellation = std::sync::atomic::AtomicBool::new(false);
        let result = run_project_report(&project, &report_options, None, &cancellation, &|line| {
            println!("{line}")
        })
        .map_err(|error| format!("Run & Report could not start: {error}"))?;
        if result.application_exit_code != 0 {
            return Err(format!(
                "The project exited with code {}. Console log: {}. Application report: {}",
                result.application_exit_code,
                result.console_log.as_deref().unwrap_or("not reported"),
                result
                    .application_report
                    .as_deref()
                    .unwrap_or("not reported")
            ));
        }
    }

    if fetch_docs {
        let report = fetch_project_docs(&project)?;
        println!("{}", report.message());
        if !report.complete() {
            return Err("Documentation fetch was incomplete. Review the source results and retry --fetch-docs.".to_owned());
        }
    }

    Ok(())
}

fn confirm_community_url(url: &str) -> bool {
    use std::io::{IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        return false;
    }
    eprint!("Open community URL in your browser?\n{url}\n[y/N]: ");
    if std::io::stderr().flush().is_err() {
        return false;
    }
    let mut answer = String::new();
    std::io::stdin()
        .read_line(&mut answer)
        .is_ok_and(|bytes| bytes > 0 && answer.trim().eq_ignore_ascii_case("y"))
}

fn run_community(arguments: &[String]) -> Result<CommunityCreationResult, String> {
    let mut name = None;
    let mut destination = None;
    let mut options = CommunityModuleOptions::default();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--with-lila" => options.needs_lila = true,
            "--with-gtest" => options.use_gtest = true,
            "--description" => {
                options.description = arguments
                    .next()
                    .ok_or_else(|| "Missing value for --description".to_owned())?
                    .to_string();
            }
            "--min-version" => {
                options.min_version = arguments
                    .next()
                    .ok_or_else(|| "Missing value for --min-version".to_owned())?
                    .to_string();
            }
            value if value.starts_with('-') => return Err(format!("Unknown option: {value}")),
            value if name.is_none() => name = Some(value),
            value if destination.is_none() => destination = Some(value),
            value => return Err(format!("Unexpected argument: {value}")),
        }
    }
    let name = name.ok_or_else(|| {
        "Module name required: Weave community <module-name> [destination-dir] [options]".to_owned()
    })?;
    let destination = match destination {
        Some(path) => Path::new(path).to_path_buf(),
        None => std::env::current_dir().map_err(|error| error.to_string())?,
    };
    create_community_module(name, &destination, &options).map_err(|error| error.to_string())
}

fn print_usage() {
    println!("{}", usage_text());
}

fn usage_text() -> String {
    let log = paths::install_log(&paths::process_env).map_or_else(
        |_| String::new(),
        |path| format!("Install failed? The log is at {}\n", path.display()),
    );
    format!(
        "{log}Weave assist    See what went wrong, and add the Weave and MayaFlux skill\n\n{USAGE}"
    )
}

const USAGE: &str = "Weave: MayaFlux project tool\n\nUsage:\n  Weave                 Open the Projects screen\n  Weave new <name> [destination] [options]\n  Weave new --from <folder> [destination] [options]\n  Weave manage <project-dir> [module-name,...] [options]\n  Weave community <module-name> [destination-dir] [options]\n  Weave install <stable|development> [--replace-conflict] [--no-cli]\n  Weave install-cli         Make the CLI available without installing MayaFlux\n  Weave assist [report]     Show what happened with the install\n  Weave assist skill <claude|codex|copilot> [--project <folder>]\n  Weave assist skill --to <folder> | --update\n  Weave --help\n  Weave --license         Show the embedded license\n  Weave --package-info    Show build and package metadata\n\nOptions for 'new':\n  --with-lila             Enable Live Coding\n  --with-skill <name>     Add the skill to the project for claude, codex, or copilot\n  --no-vscode             Skip VS Code setup (project files and extensions)\n  --copy-shader-sources   Copy installed MayaFlux shader sources\n  --fetch-docs            Copy installed guides and fetch the website Markdown\n  --fetch-assets          Fetch all assets from installed MayaFlux\n  --asset <id>            Fetch a selected asset (repeatable)\n  --from <folder>         Make a project from an example folder, or one for each example in it\n  --name <name>           Name the project when the folder is one example (default: its folder name)\n  --no-assets             Keep the folder's assets.json but do not fetch what it lists\n\nOptions for 'manage':\n  --with-lila             Add Lila live-coding integration\n  --with-skill <name>     Add the skill to the project for claude, codex, or copilot\n  --copy-shader-sources   Copy installed MayaFlux shader sources\n  --replace-shader-conflicts Replace same-path project shader files\n  --fetch-docs            Copy installed guides and fetch the website Markdown\n  --fetch-assets          Fetch all assets from installed MayaFlux\n  --asset <id>            Fetch a selected asset (repeatable)\n  --fetch-project-assets <file> Use a project asset manifest\n  --list-assets           List assets without fetching them\n  --tag <tag>             Show only assets with this tag in --list-assets\n  --refresh               List missing or changed template files\n  --refresh-apply         Refresh all listed files\n  --refresh-skip <path>   Keep this file when refreshing (repeatable)\n  --vscode-setup          Add VS Code settings and install its C/C++ and CMake extensions\n  --validate              Run the project's validation script\n  --run-report            Run a built project and collect diagnostics\n  --configuration <name>  Select a build configuration for --run-report\n  --executable <path>     Select a custom project executable for --run-report\n  --mayaflux-root <path>  Select MayaFlux for --run-report\n\nOptions for 'community':\n  --description <text>    Module description\n  --min-version <version> Minimum MayaFlux version (default 0.5.0)\n  --with-lila             Mark the module as requiring Lila\n  --with-gtest            Use GoogleTest for module tests";

#[cfg(test)]
mod tests {
    use super::{run_community, usage_text};

    #[test]
    fn usage_advertises_manage_instead_of_update() {
        let usage = usage_text();
        assert!(usage.contains("Weave manage <project-dir> [module-name,...] [options]"));
        assert!(usage.contains("--validate              Run the project's validation script"));
        assert!(
            usage.contains("--run-report            Run a built project and collect diagnostics")
        );
        assert!(!usage.contains("Weave update"));
    }

    #[test]
    fn community_gtest_flag_generates_discovered_tests() {
        let destination = std::env::temp_dir().join(format!(
            "weave-gtest-cli-{}",
            crate::filesystem::unique_id()
        ));
        std::fs::create_dir(&destination).unwrap();
        let arguments = [
            "audio_tools".to_owned(),
            destination.to_string_lossy().into_owned(),
            "--with-gtest".to_owned(),
        ];
        let result = run_community(&arguments);
        let generated = result.as_ref().ok().map(|created| created.path.clone());
        let cmake = generated
            .as_ref()
            .map(|path| std::fs::read_to_string(path.join("test/CMakeLists.txt")).unwrap());
        let source = generated
            .as_ref()
            .map(|path| std::fs::read_to_string(path.join("test/test_audio_tools.cpp")).unwrap());
        std::fs::remove_dir_all(&destination).unwrap();

        assert!(result.is_ok(), "{result:?}");
        let cmake = cmake.unwrap();
        assert!(cmake.contains("find_package(GTest QUIET)"));
        assert!(cmake.contains("FetchContent_MakeAvailable(googletest)"));
        assert!(cmake.contains("gtest_discover_tests(test_audio_tools DISCOVERY_MODE PRE_TEST)"));
        assert!(cmake.contains("GTest::gtest"));
        let source = source.unwrap();
        assert!(source.contains("#include <gtest/gtest.h>"));
        assert!(source.contains("TEST("));
    }
}
