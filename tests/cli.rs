use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[test]
fn standalone_binary_exposes_its_license_and_package_metadata() {
    let temporary = TestDirectory::new();
    let license = weave_command()
        .arg("--license")
        .current_dir(&temporary.0)
        .output()
        .unwrap();
    assert!(license.status.success());
    assert_eq!(license.stdout, include_bytes!("../LICENSE.txt"));
    let info = weave_command()
        .arg("--package-info")
        .current_dir(&temporary.0)
        .output()
        .unwrap();
    assert!(info.status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(metadata["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(metadata["resources"], "embedded");
    #[cfg(target_os = "windows")]
    {
        assert_eq!(metadata["architecture"], "x64");
        assert_eq!(metadata["minimumWindows"], "10.0.19045");
        assert_eq!(
            metadata["runtime"],
            if cfg!(target_feature = "crt-static") {
                "static-msvc"
            } else {
                "dynamic-msvc"
            }
        );
    }
}

const EXAMPLE_ASSETS: &str = r#"{
  "schema_version": 1,
  "assets": [
    {
      "id": "sample_map",
      "description": "A colour map.",
      "source": {
        "kind": "git",
        "repo": "https://github.com/KhronosGroup/glTF-Sample-Assets",
        "ref": "6927e3f720516e33929f0361d564a2c075f4b3d2"
      },
      "files": [
        {
          "from": "Models/Avocado/glTF/Avocado_baseColor.png",
          "to": "textures/map.png",
          "sha256": "385dce948c3b9e8bc93e1c930d796e72b02cbd474b121a160d577de95ebbb48f",
          "size_bytes": 3158729
        },
        { "from": "Models/Avocado/LICENSE.md", "to": "licenses/map/LICENSE.md" }
      ],
      "license": { "spdx": "CC0-1.0", "notice": "licenses/map/LICENSE.md" }
    }
  ]
}"#;

fn make_example(root: &Path, relative: &str) {
    let source = root.join(relative).join("src");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("user_project.hpp"), format!("// {relative}\n")).unwrap();
}

/// The binary under test, unable to find the developer's own VS Code.
fn weave_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_weave"));
    command.env("WEAVE_VSCODE_CLI", "no-vscode-in-tests");
    // Nothing under test may read or write the developer's own state.
    command.env(
        "XDG_STATE_HOME",
        std::env::temp_dir().join("weave-cli-test-state"),
    );
    command.env("WEAVE_SKILL_OFFLINE", "1");
    command.env_remove("CLAUDE_CONFIG_DIR");
    // A test that reaches CLI setup or the install log must not find a real home.
    let home = std::env::temp_dir().join("weave-cli-test-home");
    command.env("HOME", &home).env("USERPROFILE", &home);
    command.env("LOCALAPPDATA", home.join("local"));
    command.env_remove("ZDOTDIR");
    command.env_remove("APPIMAGE").env_remove("APPDIR");
    command
}

/// A skill file as a project copy holds it.
fn project_copy(text: &str) -> String {
    text.replace("@WEAVE@", "Weave")
}

fn weave(arguments: &[&str], directory: &Path) -> std::process::Output {
    weave_command()
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap()
}

#[test]
fn new_from_a_folder_makes_a_project_for_each_example() {
    let temporary = TestDirectory::new();
    let examples = temporary.0.join("examples");
    make_example(&examples, "grains/grains_open");
    make_example(&examples, "grains/grains_cloud");
    fs::create_dir(temporary.0.join("out")).unwrap();

    let output = weave(&["new", "--from", "examples", "out"], &temporary.0);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.matches("Project created:").count(), 2);
    assert_eq!(
        fs::read_to_string(temporary.0.join("out/grains_open/src/user_project.hpp")).unwrap(),
        "// grains/grains_open\n"
    );
    assert!(
        temporary
            .0
            .join("out/grains_cloud/CMakeLists.txt")
            .is_file()
    );
}

#[test]
fn new_from_a_folder_names_one_example_and_keeps_an_unfetched_asset_list() {
    let temporary = TestDirectory::new();
    make_example(&temporary.0, "fx");
    fs::write(temporary.0.join("fx/assets.json"), EXAMPLE_ASSETS).unwrap();
    fs::write(temporary.0.join("fx/src/notes.txt"), "not code").unwrap();
    fs::create_dir(temporary.0.join("out")).unwrap();

    let output = weave(
        &[
            "new",
            "--from",
            "fx",
            "out",
            "--name",
            "Mine",
            "--no-assets",
        ],
        &temporary.0,
    );

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Assets not fetched"));
    assert!(text.contains("Skipped 1 files"));
    assert_eq!(
        fs::read_to_string(temporary.0.join("out/Mine/assets.json")).unwrap(),
        EXAMPLE_ASSETS
    );
    assert!(!temporary.0.join("out/Mine/data/textures").exists());
    assert!(!temporary.0.join("out/Mine/src/notes.txt").exists());
}

#[test]
fn new_from_a_folder_refuses_bad_input_and_leaves_nothing_behind() {
    let temporary = TestDirectory::new();
    make_example(&temporary.0, "examples/a");
    make_example(&temporary.0, "examples/b");
    fs::create_dir(temporary.0.join("out")).unwrap();
    let out = temporary.0.join("out");
    let cases: [&[&str]; 9] = [
        &["new", "--from", "missing", "out"],
        &["new", "--from"],
        &["new", "--from", "examples", "--from", "examples", "out"],
        &["new", "--from", "examples", "out", "--name", "Mine"],
        &["new", "--from", "examples", "out", "elsewhere"],
        &["new", "--from", "examples", "examples"],
        &["new", "--from", "examples/a", "out", "--name", "bad name"],
        &["new", "Mine", "out", "--no-assets"],
        &["new", "Mine", "out", "--name", "Other"],
    ];
    for arguments in cases {
        let output = weave(arguments, &temporary.0);
        assert!(!output.status.success(), "{arguments:?} should fail");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("[Weave ERROR]"),
            "{arguments:?}"
        );
        assert_eq!(
            fs::read_dir(&out).unwrap().count(),
            0,
            "{arguments:?} left output behind"
        );
    }
    assert!(!temporary.0.join("examples/examples").exists());
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        loop {
            let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("weave-cli-test-{}-{sequence}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!(
                    "Could not create test directory {}: {error}",
                    path.display()
                ),
            }
        }
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn create_manage_project(root: &Path) -> PathBuf {
    let project = root.join("Project with spaces");
    fs::create_dir_all(project.join("cmake")).unwrap();
    fs::create_dir_all(project.join("data/shaders")).unwrap();
    fs::write(project.join("CMakeLists.txt"), "project(ManageFixture)\n").unwrap();
    let cmake = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/resources/templates/project/cmake/mayaflux.cmake"
    ))
    .replace("@LILA_LINK_BLOCK@", "")
    .replace("@LILA_DEBUGGER_PATH@", "");
    fs::write(project.join("cmake/mayaflux.cmake"), cmake).unwrap();
    project
}

#[test]
fn cli_skill_is_opt_in_for_new_projects() {
    let temporary = TestDirectory::new();
    for (name, tool, flag, location) in [
        ("CodexProject", "codex", "--with-skill", ".agents/skills"),
        ("ClaudeProject", "claude", "--with-skill", ".claude/skills"),
        (
            "CopilotProject",
            "copilot",
            "--with-agent-skill",
            ".github/skills",
        ),
    ] {
        let output = weave_command()
            .args(["new", name, temporary.0.to_str().unwrap(), flag, tool])
            .current_dir(&temporary.0)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let skills = temporary.0.join(name).join(location);
        assert_eq!(
            fs::read_to_string(skills.join("mayaflux-weave/SKILL.md")).unwrap(),
            project_copy(include_str!("../resources/skills/mayaflux-weave/SKILL.md"))
        );
        for file in [
            "mayaflux-weave/.weave-skill.json",
            "mayaflux-weave/references/host-setup.md",
            "mayaflux-weave/references/project-workflows.md",
            "mayaflux/.weave-skill.json",
            "mayaflux/SKILL.md",
            "mayaflux/LICENSE-TEXT",
            "mayaflux/references/graphics.md",
            "mayaflux/scripts/measure_audio.py",
        ] {
            assert!(skills.join(file).is_file(), "{file}");
        }
    }

    let output = weave_command()
        .args(["new", "PlainProject", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let plain = temporary.0.join("PlainProject");
    for location in [".agents/skills", ".claude/skills", ".github/skills"] {
        assert!(!plain.join(location).exists());
    }
    let help = weave_command().arg("--help").output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("--with-skill") && !help.contains("--with-agent-skill"));
}

#[test]
fn cli_agent_skill_preserves_project_instructions_and_local_edits() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let instructions = project.join("AGENTS.md");
    fs::write(&instructions, "Project instructions").unwrap();
    let run = || {
        weave_command()
            .args([
                "manage",
                project.to_str().unwrap(),
                "--with-agent-skill",
                "codex",
            ])
            .current_dir(&temporary.0)
            .output()
            .unwrap()
    };
    let skill = project.join(".agents/skills/mayaflux-weave");
    let output = run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(run().status.success());
    assert_eq!(
        fs::read_to_string(instructions).unwrap(),
        "Project instructions"
    );

    let entry = skill.join("SKILL.md");
    let crlf = fs::read_to_string(&entry)
        .unwrap()
        .lines()
        .collect::<Vec<_>>()
        .join("\r\n");
    fs::write(&entry, &crlf).unwrap();
    assert!(run().status.success());
    assert_eq!(fs::read_to_string(&entry).unwrap(), crlf);

    let missing_reference = skill.join("references/host-setup.md");
    fs::remove_file(&missing_reference).unwrap();
    fs::write(skill.join("SKILL.md"), "My customized skill").unwrap();
    let output = run();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("SKILL.md"));
    assert_eq!(
        fs::read_to_string(skill.join("SKILL.md")).unwrap(),
        "My customized skill"
    );
    assert!(!missing_reference.exists());
}

#[test]
fn cli_agent_skill_concurrent_installs_leave_one_complete_skill() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let launch = || {
        weave_command()
            .args([
                "manage",
                project.to_str().unwrap(),
                "--with-agent-skill",
                "codex",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = launch();
    let second = launch();
    for process in [first, second] {
        let output = process.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let installed = project.join(".agents/skills/mayaflux-weave");
    assert!(installed.join("SKILL.md").is_file());
    assert!(installed.join("references/host-setup.md").is_file());
    assert!(installed.join("references/project-workflows.md").is_file());
}

#[test]
fn cli_agent_skill_rejects_unknown_agent_before_creating_a_project() {
    let temporary = TestDirectory::new();
    let output = weave_command()
        .args([
            "new",
            "Typo",
            temporary.0.to_str().unwrap(),
            "--with-agent-skill",
            "unknown",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Unknown tool"));
    assert!(!temporary.0.join("Typo").exists());
}

fn write_tagged_project_assets(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let asset = |id: &str| {
        let target = format!("{id}/LICENSE");
        serde_json::json!({
            "id": id, "description": format!("{id} fixture"),
            "source": {"kind": "url", "url": "https://example.invalid/LICENSE"},
            "files": [{"to": target, "size_bytes": 5,
                "sha256": "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"}],
            "license": {"spdx": "MIT", "notice": target}
        })
    };
    let mut first = asset("voice");
    first["tags"] = serde_json::json!(["audio", "speech"]);
    let second = asset("untagged");
    fs::write(
        path,
        serde_json::json!({"schema_version": 1, "assets": [first, second]}).to_string(),
    )
    .unwrap();
}

#[test]
fn cli_lists_project_assets_by_tag_without_fetching() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let prefix = temporary.0.join("MayaFlux");
    write_tagged_project_assets(&prefix.join("share/MayaFlux/assets/assets.json"));
    let list = |extra: &[&str]| {
        let output = weave_command()
            .args(["manage", project.to_str().unwrap(), "--list-assets"])
            .args(extra)
            .env("MAYAFLUX_ROOT", &prefix)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let all = list(&[]);
    assert!(all.contains("voice"));
    assert!(all.contains("untagged"));
    let filtered = list(&["--tag", "speech"]);
    assert!(filtered.contains("voice"));
    assert!(!filtered.contains("untagged"));
    assert!(list(&["--tag", "vision"]).is_empty());
    assert!(!project.join("data/voice").exists());
}

#[test]
fn cli_fetches_only_requested_assets_from_project_manifest() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let manifest = temporary.0.join("tested assets.json");
    write_tagged_project_assets(&manifest);
    let existing = project.join("data/voice/LICENSE");
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(existing, "hello").unwrap();
    let run = |extra: &[&str]| {
        weave_command()
            .args([
                "manage",
                project.to_str().unwrap(),
                "--fetch-project-assets",
                manifest.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let selected = run(&["--asset", "voice", "--asset", "voice"]);
    assert!(
        selected.status.success(),
        "{}",
        String::from_utf8_lossy(&selected.stderr)
    );
    let report = String::from_utf8(selected.stdout).unwrap();
    assert_eq!(report.matches("voice").count(), 1);
    assert!(!report.contains("untagged"));
    assert!(!project.join("data/untagged").exists());

    let unknown = run(&["--with-lila", "--asset", "missing"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("Unknown asset"));
    assert!(
        !fs::read_to_string(project.join("cmake/mayaflux.cmake"))
            .unwrap()
            .contains("MayaFlux::MayaFluxHost")
    );
}

#[test]
fn cli_fetch_assets_uses_installed_manifest_for_new_and_manage() {
    let temporary = TestDirectory::new();
    let installed = temporary.0.join("MayaFlux prefix");
    let manifest = installed.join("share/MayaFlux/assets/assets.json");
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(&manifest, r#"{"schema_version":1,"assets":[]}"#).unwrap();
    let created = weave_command()
        .args([
            "new",
            "AssetDemo",
            temporary.0.to_str().unwrap(),
            "--fetch-assets",
        ])
        .env("MAYAFLUX_ROOT", &installed)
        .output()
        .unwrap();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let managed = weave_command()
        .args([
            "manage",
            temporary.0.join("AssetDemo").to_str().unwrap(),
            "--fetch-assets",
        ])
        .env("MAYAFLUX_ROOT", &installed)
        .output()
        .unwrap();
    assert!(
        managed.status.success(),
        "{}",
        String::from_utf8_lossy(&managed.stderr)
    );
}

#[test]
fn cli_fetch_project_assets_reads_selected_manifest_and_keeps_conflicts() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let target = project.join("data/models/LICENSE");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "custom").unwrap();
    let manifest = temporary.0.join("my assets.json");
    fs::write(
        &manifest,
        r#"{"schema_version":1,"assets":[{"id":"license","description":"Test notice","source":{"kind":"url","url":"https://example.org/LICENSE"},"files":[{"to":"models/LICENSE","sha256":"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","size_bytes":5}],"license":{"spdx":"MIT","notice":"models/LICENSE"}}]}"#,
    )
    .unwrap();

    let result = weave_command()
        .args([
            "manage",
            project.to_str().unwrap(),
            "--fetch-project-assets",
            manifest.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("differs"));
    assert_eq!(fs::read(target).unwrap(), b"custom");
}

#[cfg(target_os = "linux")]
#[test]
fn cli_fetch_project_assets_downloads_missing_verified_file() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let manifest = temporary.0.join("project-assets.json");
    fs::write(
        &manifest,
        r#"{"schema_version":1,"assets":[{"id":"license","description":"Test notice","source":{"kind":"url","url":"https://example.org/LICENSE"},"files":[{"to":"models/LICENSE","sha256":"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","size_bytes":5}],"license":{"spdx":"MIT","notice":"models/LICENSE"}}]}"#,
    )
    .unwrap();
    let bin = temporary.0.join("fake-bin");
    fs::create_dir(&bin).unwrap();
    write_fake_tool(
        &bin,
        "curl",
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\n  if [ \"$1\" = \"--output\" ]; then\n    shift\n    printf hello > \"$1\"\n    exit 0\n  fi\n  shift\ndone\nexit 2\n",
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let result = weave_command()
        .args([
            "manage",
            project.to_str().unwrap(),
            "--fetch-project-assets",
            manifest.to_str().unwrap(),
        ])
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read(project.join("data/models/LICENSE")).unwrap(),
        b"hello"
    );
}

#[test]
fn failed_creation_asset_fetch_keeps_project_for_manage_retry() {
    let temporary = TestDirectory::new();
    let installed = temporary.0.join("Missing MayaFlux assets");
    fs::create_dir(&installed).unwrap();
    let first = weave_command()
        .args([
            "new",
            "RetryDemo",
            temporary.0.to_str().unwrap(),
            "--fetch-assets",
        ])
        .env("MAYAFLUX_ROOT", &installed)
        .output()
        .unwrap();
    assert!(!first.status.success());
    let project = temporary.0.join("RetryDemo");
    assert!(project.join("CMakeLists.txt").is_file());
    assert!(String::from_utf8_lossy(&first.stderr).contains("Retry in Manage Project"));
    let manifest = installed.join("share/MayaFlux/assets/assets.json");
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(&manifest, r#"{"schema_version":1,"assets":[]}"#).unwrap();
    let second = weave_command()
        .args(["manage", project.to_str().unwrap(), "--fetch-assets"])
        .env("MAYAFLUX_ROOT", &installed)
        .output()
        .unwrap();
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn cli_manage_fetch_repairs_differing_mayaflux_asset() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let target = project.join("data/models/LICENSE");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "custom").unwrap();

    let installed = temporary.0.join("MayaFlux prefix");
    let manifest = installed.join("share/MayaFlux/assets/assets.json");
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(
        &manifest,
        r#"{"schema_version":1,"assets":[{"id":"license","description":"Test notice","source":{"kind":"url","url":"https://example.org/LICENSE"},"files":[{"to":"models/LICENSE","sha256":"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","size_bytes":5}],"license":{"spdx":"MIT","notice":"models/LICENSE"}}]}"#,
    )
    .unwrap();
    let bin = temporary.0.join("fake-bin");
    fs::create_dir(&bin).unwrap();
    write_fake_tool(
        &bin,
        "curl",
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\n  if [ \"$1\" = \"--output\" ]; then\n    shift\n    printf hello > \"$1\"\n    exit 0\n  fi\n  shift\ndone\nexit 2\n",
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let result = weave_command()
        .args(["manage", project.to_str().unwrap(), "--fetch-assets"])
        .env("MAYAFLUX_ROOT", &installed)
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(target).unwrap(), b"hello");
}

#[cfg(target_os = "linux")]
fn write_fake_tool(bin: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = bin.join(name);
    fs::write(&path, script).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn cli_creates_a_project_with_requested_options_and_platform_scripts() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .args([
            "new",
            "CliDemo",
            temporary.0.to_str().unwrap(),
            "--with-lila",
            "--no-vscode",
        ])
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let project = temporary.0.join("CliDemo");
    assert!(project.join("src/main.cpp").is_file());
    assert!(project.join("cmake/mayaflux.cmake").is_file());
    if Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        let git_root = Command::new("git")
            .args([
                "-C",
                project.to_str().unwrap(),
                "rev-parse",
                "--show-toplevel",
            ])
            .output()
            .unwrap();
        assert!(git_root.status.success());
        let staged = Command::new("git")
            .args([
                "-C",
                project.to_str().unwrap(),
                "diff",
                "--cached",
                "--name-only",
            ])
            .output()
            .unwrap();
        assert!(staged.status.success());
        assert!(!String::from_utf8_lossy(&staged.stdout).trim().is_empty());
    }
    assert!(!project.join(".vscode").exists());
    assert!(
        fs::read_to_string(project.join("cmake/mayaflux.cmake"))
            .unwrap()
            .contains("MayaFlux::MayaFluxHost")
    );

    #[cfg(target_os = "windows")]
    for script in [
        "validate.ps1",
        "run-report.ps1",
        "validate.bat",
        "run-report.bat",
    ] {
        assert!(project.join(script).is_file());
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    for script in ["validate.sh", "run-report.sh"] {
        assert!(project.join(script).is_file());
    }
}

#[test]
fn cli_rejects_unsafe_project_names_without_writing_files() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .args(["new", "../escape", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Project name"));
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);
}

#[test]
fn cli_does_not_overwrite_an_existing_project() {
    let temporary = TestDirectory::new();
    let project = temporary.0.join("CliDemo");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("keep.txt"), "preserve").unwrap();

    let result = weave_command()
        .args(["new", "CliDemo", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(!result.status.success());
    assert_eq!(
        fs::read_to_string(project.join("keep.txt")).unwrap(),
        "preserve"
    );
}

#[test]
fn cli_help_exposes_project_and_install_operations() {
    let result = weave_command().arg("--help").output().unwrap();
    assert!(result.status.success());
    let help = String::from_utf8_lossy(&result.stdout);
    assert!(help.contains("Weave new"));
    assert!(help.contains("Weave manage"));
    assert!(!help.contains("weave update"));
    assert!(help.contains("--with-lila             Add Lila live-coding integration"));
    assert!(help.contains("--replace-shader-conflicts"));
    assert!(help.contains("Weave community"));
    assert!(help.contains("Weave install <stable|development>"));
    assert!(!help.contains("  weave "));
}

#[test]
fn manage_refresh_lists_differences_and_skips_selected_file() {
    let temporary = TestDirectory::new();
    let created = weave_command()
        .args(["new", "RefreshDemo"])
        .arg(&temporary.0)
        .output()
        .unwrap();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let project = temporary.0.join("RefreshDemo");
    fs::write(project.join("src/main.cpp"), "custom main").unwrap();
    fs::remove_file(project.join("CMakePresets.json")).unwrap();
    let preview = weave_command()
        .arg("manage")
        .arg(&project)
        .arg("--refresh")
        .output()
        .unwrap();
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let listing = String::from_utf8_lossy(&preview.stdout);
    assert!(listing.contains("Changed: src/main.cpp"));
    assert!(listing.contains("Missing: CMakePresets.json"));
    assert!(!listing.contains("community.cmake"));
    let applied = weave_command()
        .arg("manage")
        .arg(&project)
        .args(["--refresh-apply", "--refresh-skip", "src/main.cpp"])
        .output()
        .unwrap();
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert!(project.join("CMakePresets.json").is_file());
    assert_eq!(
        fs::read(project.join("src/main.cpp")).unwrap(),
        b"custom main"
    );
}

#[test]
fn cli_rejects_invalid_install_channel_without_starting_an_install() {
    let result = weave_command()
        .args(["install", "nightly", "--no-cli"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    #[cfg(target_os = "macos")]
    assert!(error.contains("Unsupported MayaFlux install channel: nightly"));
    #[cfg(target_os = "linux")]
    assert!(error.contains("Unsupported MayaFlux install channel: nightly"));
    #[cfg(target_os = "windows")]
    assert!(error.contains("Unsupported MayaFlux install channel: nightly"));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_setup_leaves_shell_file_alone_when_local_bin_is_on_path() {
    let temporary = TestDirectory::new();
    let local_bin = temporary.0.join(".local/bin");
    fs::create_dir_all(&local_bin).unwrap();

    let bashrc = temporary.0.join(".bashrc");
    let original = "export USER_VALUE=yes\n";
    fs::write(&bashrc, original).unwrap();

    let result = weave_command()
        .arg("install-cli")
        .env_remove("APPIMAGE")
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .env(
            "PATH",
            std::env::join_paths([&local_bin, Path::new("/usr/bin")]).unwrap(),
        )
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(local_bin.join("Weave").is_file());
    assert_eq!(fs::read_to_string(&bashrc).unwrap(), original);
}

#[cfg(target_os = "linux")]
#[test]
fn source_build_can_install_cli_without_reinstalling_mayaflux() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .arg("install-cli")
        .env_remove("APPIMAGE")
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let installed = temporary.0.join(".local/bin/Weave");
    assert_eq!(
        fs::read(&installed).unwrap(),
        fs::read(env!("CARGO_BIN_EXE_weave")).unwrap()
    );
    assert!(
        Command::new(installed)
            .arg("--help")
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[cfg(target_os = "linux")]
#[test]
fn source_build_writes_zsh_path_to_resolved_zdotdir() {
    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    let zdotdir = temporary.0.join("zsh-config");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&zdotdir).unwrap();
    write_fake_tool(&bin, "zsh", "#!/bin/sh\nprintf '%s' \"$ZDOTDIR\"\n");
    let result = weave_command()
        .arg("install-cli")
        .env_remove("APPIMAGE")
        .env("HOME", &temporary.0)
        .env("SHELL", bin.join("zsh"))
        .env("ZDOTDIR", &zdotdir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read_to_string(zdotdir.join(".zshenv"))
            .unwrap()
            .contains("$HOME/.local/bin")
    );
    assert!(!temporary.0.join(".zshenv").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn cli_installs_on_ubuntu_with_fake_package_tools_only() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let log = temporary.0.join("commands.log");
    let state = temporary.0.join("installed");
    let appimage = temporary.0.join("Weave.AppImage");
    fs::write(&appimage, b"release one").unwrap();
    // APPIMAGE counts only for a program running from inside APPDIR.
    let appdir = Path::new(env!("CARGO_BIN_EXE_weave")).parent().unwrap();
    fs::create_dir_all(temporary.0.join(".local/bin")).unwrap();
    let texlive_cli = temporary.0.join(".local/bin/weave");
    fs::write(&texlive_cli, b"TeX Live weave").unwrap();
    for (name, script) in [
        ("sudo", "#!/bin/sh\nexec \"$@\"\n"),
        (
            "apt-get",
            "#!/bin/sh\nprintf '%s\\n' \"apt-get $*\" >> \"$WEAVE_TEST_LOG\"\nif [ \"$1\" = install ]; then printf installed > \"$WEAVE_TEST_STATE\"; fi\n",
        ),
        (
            "add-apt-repository",
            "#!/bin/sh\nprintf '%s\\n' \"add-apt-repository $*\" >> \"$WEAVE_TEST_LOG\"\n",
        ),
        (
            "dpkg-query",
            "#!/bin/sh\nif [ \"$3\" = mayaflux ] && [ -f \"$WEAVE_TEST_STATE\" ]; then printf 'install ok installed'; else exit 1; fi\n",
        ),
    ] {
        let path = bin.join(name);
        fs::write(&path, script).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).unwrap();
    }
    let result = weave_command()
        .args(["install", "stable"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .env("WEAVE_TEST_STATE", &state)
        .env("APPIMAGE", &appimage)
        .env("APPDIR", appdir)
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("mayaflux installed and verified"));
    let installed_cli = temporary.0.join(".local/bin/Weave");
    assert_eq!(fs::read(&installed_cli).unwrap(), b"release one");
    assert_eq!(fs::read(&texlive_cli).unwrap(), b"TeX Live weave");
    assert!(
        fs::read_to_string(temporary.0.join(".bashrc"))
            .unwrap()
            .contains("$HOME/.local/bin")
    );
    fs::write(&appimage, b"release two").unwrap();
    let skipped = weave_command()
        .args(["install", "stable", "--no-cli"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .env("WEAVE_TEST_STATE", &state)
        .env("APPIMAGE", &appimage)
        .env("APPDIR", appdir)
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .output()
        .unwrap();
    assert!(
        skipped.status.success(),
        "{}",
        String::from_utf8_lossy(&skipped.stderr)
    );
    assert_eq!(fs::read(&installed_cli).unwrap(), b"release one");
    let replaced = weave_command()
        .args(["install", "stable"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .env("WEAVE_TEST_STATE", &state)
        .env("APPIMAGE", &appimage)
        .env("APPDIR", appdir)
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .output()
        .unwrap();
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_eq!(fs::read(&installed_cli).unwrap(), b"release two");
    assert_eq!(fs::read(&texlive_cli).unwrap(), b"TeX Live weave");
    assert_eq!(
        fs::read_to_string(temporary.0.join(".bashrc"))
            .unwrap()
            .matches("# Weave CLI")
            .count(),
        1
    );
    let source_build = weave_command()
        .args(["install", "stable"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .env("WEAVE_TEST_STATE", &state)
        .env_remove("APPIMAGE")
        .env("HOME", &temporary.0)
        .env("SHELL", "/bin/bash")
        .output()
        .unwrap();
    assert!(
        source_build.status.success(),
        "{}",
        String::from_utf8_lossy(&source_build.stderr)
    );
    assert!(String::from_utf8_lossy(&source_build.stdout).contains("Weave CLI installed at"));
    assert_eq!(
        fs::read(&installed_cli).unwrap(),
        fs::read(env!("CARGO_BIN_EXE_weave")).unwrap()
    );
    assert!(
        Command::new(&installed_cli)
            .arg("--help")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(
        fs::read_to_string(log).unwrap(),
        "add-apt-repository -y ppa:mayaflux/mayaflux\napt-get update\napt-get install -y mayaflux\n".repeat(4)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn cli_fedora_requires_conflict_approval_then_removes_and_installs() {
    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let log = temporary.0.join("commands.log");
    let state = temporary.0.join("installed");
    fs::write(&state, "mayaflux-dev").unwrap();
    write_fake_tool(&bin, "sudo", "#!/bin/sh\nexec \"$@\"\n");
    write_fake_tool(
        &bin,
        "rpm",
        "#!/bin/sh\nread -r installed < \"$WEAVE_TEST_STATE\"\n[ \"$1\" = -q ] && [ \"$2\" = \"$installed\" ]\n",
    );
    write_fake_tool(
        &bin,
        "dnf",
        "#!/bin/sh\nprintf 'dnf %s\\n' \"$*\" >> \"$WEAVE_TEST_LOG\"\nif [ \"$1\" = \"$WEAVE_FAIL\" ]; then exit 9; fi\nif [ \"$1\" = remove ]; then : > \"$WEAVE_TEST_STATE\"; fi\nif [ \"$1\" = install ]; then printf '%s' \"$3\" > \"$WEAVE_TEST_STATE\"; fi\n",
    );
    let run = |replace: bool, fail_step: &str| {
        let mut command = weave_command();
        command
            .args(["install", "stable", "--no-cli"])
            .env("PATH", &bin)
            .env("WEAVE_TEST_LOG", &log)
            .env("WEAVE_TEST_STATE", &state)
            .env("WEAVE_FAIL", fail_step);
        if replace {
            command.arg("--replace-conflict");
        }
        command.output().unwrap()
    };
    let refused = run(false, "");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("mayaflux-dev"));
    assert_eq!(fs::read_to_string(&state).unwrap(), "mayaflux-dev");
    assert!(!log.exists());

    let failed = run(true, "copr");
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("restore"));
    assert_eq!(fs::read_to_string(&state).unwrap(), "");

    let approved = run(true, "");
    assert!(
        approved.status.success(),
        "{}",
        String::from_utf8_lossy(&approved.stderr)
    );
    assert_eq!(fs::read_to_string(&state).unwrap(), "mayaflux");
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "dnf remove -y mayaflux-dev\ndnf copr enable -y ranjithshegde/spirv-cross\ndnf copr enable -y ranjithshegde/spirv-cross\ndnf copr enable -y ranjithshegde/asio-standalone\ndnf copr enable -y ranjithshegde/mayaflux\ndnf install -y mayaflux\n"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn cli_arch_install_reads_terminal_password_without_echoing_it() {
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let answer = temporary.0.join("answer");
    let state = temporary.0.join("installed");
    write_fake_tool(&bin, "sudo", "#!/bin/sh\nexit 0\n");
    write_fake_tool(
        &bin,
        "pacman",
        "#!/bin/sh\n[ \"$1\" = -Qq ] || exit 1\nread -r installed < \"$WEAVE_TEST_STATE\" || exit 1\n[ \"$2\" = \"$installed\" ] && printf '%s\\n' \"$2\"\n",
    );
    write_fake_tool(&bin, "git", "#!/bin/sh\nexit 0\n");
    write_fake_tool(
        &bin,
        "makepkg",
        "#!/bin/sh\nprintf '%s' \"$SUDO_PROMPT\"; read -r password; printf '%s' \"$password\" > \"$WEAVE_TEST_ANSWER\"; [ \"$password\" = secret ] || exit 1\nprintf 'mayaflux-dev-bin\\n' > \"$WEAVE_TEST_STATE\"\n",
    );

    let mut master_fd = -1;
    let mut slave_fd = -1;
    assert_eq!(
        unsafe {
            libc::openpty(
                &mut master_fd,
                &mut slave_fd,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
            )
        },
        0
    );
    let mut master = unsafe { fs::File::from_raw_fd(master_fd) };
    let slave = unsafe { fs::File::from_raw_fd(slave_fd) };
    let mut child = weave_command()
        .args(["install", "development", "--no-cli"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_ANSWER", &answer)
        .env("WEAVE_TEST_STATE", &state)
        .stdin(Stdio::from(slave.try_clone().unwrap()))
        .stdout(Stdio::from(slave.try_clone().unwrap()))
        .stderr(Stdio::from(slave.try_clone().unwrap()))
        .spawn()
        .unwrap();
    drop(slave);
    let mut output = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut sent = false;
    let status = loop {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "Timed out waiting for CLI password prompt: {}",
                String::from_utf8_lossy(&output)
            );
        }
        let mut poll_fd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut poll_fd, 1, 100) } > 0 {
            let mut bytes = [0; 4096];
            if let Ok(count) = master.read(&mut bytes) {
                output.extend_from_slice(&bytes[..count]);
            }
        }
        if !sent && String::from_utf8_lossy(&output).contains("Password for MayaFlux installation:")
        {
            master.write_all(b"secret\n").unwrap();
            sent = true;
        }
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
    };
    loop {
        let mut poll_fd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut poll_fd, 1, 0) } <= 0 {
            break;
        }
        let mut bytes = [0; 4096];
        match master.read(&mut bytes) {
            Ok(0) | Err(_) => break,
            Ok(count) => output.extend_from_slice(&bytes[..count]),
        }
    }
    assert!(status.success(), "{}", String::from_utf8_lossy(&output));
    assert!(sent, "{}", String::from_utf8_lossy(&output));
    assert_eq!(fs::read_to_string(answer).unwrap(), "secret");
    assert!(!String::from_utf8_lossy(&output).contains("secret"));
    let mut terminal = unsafe { std::mem::zeroed::<libc::termios>() };
    assert_eq!(
        unsafe { libc::tcgetattr(master.as_raw_fd(), &mut terminal) },
        0
    );
    assert_ne!(terminal.c_lflag & libc::ECHO, 0);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_arch_uses_fresh_checkout_and_cleans_it_after_install() {
    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let log = temporary.0.join("commands.log");
    let state = temporary.0.join("installed");
    fs::write(&state, "mayaflux-dev-bin").unwrap();
    write_fake_tool(&bin, "sudo", "#!/bin/sh\nexec \"$@\"\n");
    write_fake_tool(
        &bin,
        "pacman",
        "#!/bin/sh\nread -r installed < \"$WEAVE_TEST_STATE\"\nif [ \"$1\" = -Qq ]; then [ \"$2\" = \"$installed\" ] && printf '%s\\n' \"$2\"; exit; fi\nprintf 'pacman %s\\n' \"$*\" >> \"$WEAVE_TEST_LOG\"\n: > \"$WEAVE_TEST_STATE\"\n",
    );
    write_fake_tool(
        &bin,
        "git",
        "#!/bin/sh\nprintf 'git %s\\n' \"$*\" >> \"$WEAVE_TEST_LOG\"\n[ -d \"$3\" ]\n",
    );
    write_fake_tool(
        &bin,
        "makepkg",
        "#!/bin/sh\nprintf 'makepkg %s\\n' \"$*\" >> \"$WEAVE_TEST_LOG\"\n[ -d \"$2\" ] || exit 3\nprintf mayaflux-bin > \"$WEAVE_TEST_STATE\"\n",
    );
    let result = weave_command()
        .args(["install", "stable", "--replace-conflict", "--no-cli"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .env("WEAVE_TEST_STATE", &state)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read_to_string(&state).unwrap(), "mayaflux-bin");
    let commands = fs::read_to_string(&log).unwrap();
    let lines: Vec<_> = commands.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "pacman -R --noconfirm mayaflux-dev-bin");
    assert!(lines[1].starts_with("git clone https://aur.archlinux.org/mayaflux-bin.git "));
    let checkout = Path::new(lines[1].split_whitespace().last().unwrap());
    assert!(lines[2].starts_with(&format!(
        "makepkg --dir {} -si --noconfirm",
        checkout.display()
    )));
    assert!(!checkout.exists());
}

#[cfg(target_os = "linux")]
#[test]
fn cli_reports_missing_host_tool_before_package_query_or_change() {
    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let log = temporary.0.join("commands.log");
    for name in ["sudo", "apt-get", "dpkg-query"] {
        write_fake_tool(
            &bin,
            name,
            "#!/bin/sh\nprintf 'called\\n' >> \"$WEAVE_TEST_LOG\"\n",
        );
    }
    let result = weave_command()
        .args(["install", "stable", "--replace-conflict"])
        .env("PATH", &bin)
        .env("WEAVE_TEST_LOG", &log)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("add-apt-repository"));
    assert!(!log.exists());
}

#[test]
fn cli_reports_project_manage_validation_errors_without_network_access() {
    let temporary = TestDirectory::new();
    let old_command = weave_command().arg("update").output().unwrap();
    assert!(!old_command.status.success());
    assert!(String::from_utf8_lossy(&old_command.stderr).contains("Unknown command: update"));

    let missing = weave_command().arg("manage").output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("Usage: Weave manage"));

    let unsafe_name = weave_command()
        .args(["manage", temporary.0.to_str().unwrap(), "../escape"])
        .output()
        .unwrap();
    assert!(!unsafe_name.status.success());
    assert!(String::from_utf8_lossy(&unsafe_name.stderr).contains("Invalid module name"));
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);

    let invalid_project = weave_command()
        .args(["manage", temporary.0.to_str().unwrap(), "terrain_field"])
        .output()
        .unwrap();
    assert!(!invalid_project.status.success());
    assert!(String::from_utf8_lossy(&invalid_project.stderr).contains("Not a MayaFlux project"));
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);
}

#[test]
fn cli_manage_validation_uses_the_project_script_and_returns_findings_status() {
    let temporary = TestDirectory::new();
    let project = temporary.0.join("Project with spaces");
    fs::create_dir_all(&project).unwrap();
    #[cfg(target_os = "windows")]
    let script = project.join("validate.ps1");
    #[cfg(not(target_os = "windows"))]
    let script = project.join("validate.sh");

    #[cfg(target_os = "windows")]
    fs::write(
        &script,
        "Write-Output '[FIX] fixture finding'; Write-Output '1 item(s) need attention.'; exit 1\n",
    )
    .unwrap();
    #[cfg(not(target_os = "windows"))]
    fs::write(
        &script,
        "printf '[FIX] fixture finding\\n1 item(s) need attention.\\n'; exit 1\n",
    )
    .unwrap();

    let result = weave_command()
        .args(["manage", project.to_str().unwrap(), "--validate"])
        .output()
        .unwrap();

    assert!(!result.status.success());
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.contains("[FIX] fixture finding"));
    assert!(output.contains("Project validation completed with findings"));
}

#[test]
fn cli_validation_refreshes_only_legacy_optional_file_checks() {
    let temporary = TestDirectory::new();
    let project = temporary.0.join("Legacy Project");
    fs::create_dir_all(&project).unwrap();
    #[cfg(target_os = "windows")]
    let script = project.join("validate.ps1");
    #[cfg(not(target_os = "windows"))]
    let script = project.join("validate.sh");

    #[cfg(target_os = "windows")]
    fs::write(
        &script,
        "function Write-ValidationResult { param($Status, $Message, $Detail) Write-Output \"[$Status] $Message\" }\nWrite-ValidationResult 'WARN' 'community.cmake is missing.' 'No modules will be discovered through the standard project module list.'\nWrite-ValidationResult 'OK' 'No mayaflux.json in the project.' 'Engine defaults apply.'\nexit 0\n",
    )
    .unwrap();
    #[cfg(not(target_os = "windows"))]
    fs::write(
        &script,
        "custom user validation\nfor relative in CMakeLists.txt src/user_project.hpp community.cmake .gitignore; do\n  :\ndone\nprintf 'validation complete\\n'\nexit 0\n",
    )
    .unwrap();

    let result = weave_command()
        .args(["manage", project.to_str().unwrap(), "--validate"])
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8_lossy(&result.stdout);
    assert!(output.contains("Updated only the known optional-file checks"));
    let script = fs::read_to_string(&script).unwrap();
    #[cfg(target_os = "windows")]
    assert!(script.contains("function Write-ValidationResult"));
    #[cfg(not(target_os = "windows"))]
    assert!(script.contains("custom user validation"));
    assert!(!script.contains("src/user_project.hpp community.cmake .gitignore"));
    assert!(!script.contains("'WARN' 'community.cmake is missing.'"));
}

#[test]
fn cli_manage_runs_the_report_script_and_prints_report_locations() {
    let temporary = TestDirectory::new();
    let project = temporary.0.join("Built Project with spaces");
    fs::create_dir_all(&project).unwrap();
    let executable = project.join("build/Custom App");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "fixture executable").unwrap();
    let mayaflux_root = temporary.0.join("MayaFlux Install");
    fs::create_dir(&mayaflux_root).unwrap();
    #[cfg(target_os = "windows")]
    fs::write(
        project.join("run-report.ps1"),
        "Write-Output 'Application exit code: 0'; Write-Output \"Console log: $((Get-Location).Path)\\mayaflux_run.txt\"; Write-Output \"Application report: $((Get-Location).Path)\\data\\log\\mayaflux_report.log\"; exit 0\n",
    )
    .unwrap();
    #[cfg(not(target_os = "windows"))]
    fs::write(
        project.join("run-report.sh"),
        "printf 'Application exit code: 0\\nConsole log: %s/mayaflux_run.txt\\nApplication report: %s/data/log/mayaflux_report.log\\n' \"$PWD\" \"$PWD\"; exit 0\n",
    )
    .unwrap();

    let result = weave_command()
        .args([
            "manage",
            project.to_str().unwrap(),
            "--run-report",
            "--configuration",
            "Release",
            "--executable",
            executable.to_str().unwrap(),
            "--mayaflux-root",
            mayaflux_root.to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8_lossy(&result.stdout);
    assert!(output.contains("Application exit code: 0"));
    assert!(output.contains("Console log:"));
    assert!(output.contains("Application report:"));
    assert!(output.contains("mayaflux_run.txt"));
    assert!(output.contains("mayaflux_report.log"));
}

#[cfg(target_os = "windows")]
#[test]
fn bundled_windows_run_report_executes_a_fixture_and_preserves_reports() {
    let temporary = TestDirectory::new();
    let weave = std::env::var_os("WEAVE_TEST_EXECUTABLE")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_weave").into());
    let created = Command::new(&weave)
        .env("WEAVE_VSCODE_CLI", "no-vscode-in-tests")
        .env("WEAVE_SKILL_OFFLINE", "1")
        .env("XDG_STATE_HOME", temporary.0.join("state"))
        .args(["new", "ReportFixture", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let project = temporary.0.join("ReportFixture");
    let install = temporary.0.join("MayaFlux install with spaces");
    let configuration = install.join("share/MayaFlux/report/mayaflux.report.json");
    fs::create_dir_all(configuration.parent().unwrap()).unwrap();
    fs::write(&configuration, "{}\n").unwrap();
    let source = temporary.0.join("report_fixture.rs");
    fs::write(
        &source,
        r#"
fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0], "--config");
    assert!(std::path::Path::new(&arguments[1]).is_file());
    std::fs::create_dir_all("data/log").unwrap();
    std::fs::write("data/log/mayaflux_report.log", "fixture application report").unwrap();
    println!("fixture stdout");
    eprintln!("fixture stderr");
    let code = std::fs::read_to_string("fixture-exit-code").unwrap();
    std::process::exit(code.parse().unwrap());
}
"#,
    )
    .unwrap();
    let executable = project.join("custom build/Fixture App.exe");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    let compiled = Command::new("rustc")
        .arg(&source)
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    fs::create_dir_all(project.join("data/log")).unwrap();
    fs::write(project.join("mayaflux_run.txt"), "previous console log").unwrap();
    fs::write(
        project.join("data/log/mayaflux_report.log"),
        "previous application report",
    )
    .unwrap();
    for code in [0, 7] {
        fs::write(project.join("fixture-exit-code"), code.to_string()).unwrap();
        let result = Command::new(&weave)
            .arg("manage")
            .arg(&project)
            .arg("--run-report")
            .arg("--executable")
            .arg(&executable)
            .arg("--mayaflux-root")
            .arg(&install)
            .output()
            .unwrap();
        let output = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.status.success(), code == 0, "{output}");
        for expected in [
            "fixture stdout",
            "fixture stderr",
            "Previous log saved:",
            "Console log:",
            "Application report:",
        ] {
            assert!(output.contains(expected), "{output}");
        }
        assert!(
            output.contains(&format!("Application exit code: {code}")),
            "{output}"
        );
        let log = fs::read_to_string(project.join("mayaflux_run.txt")).unwrap();
        assert!(log.contains("fixture stdout") && log.contains("fixture stderr"));
        assert_eq!(
            fs::read_to_string(project.join("data/log/mayaflux_report.log")).unwrap(),
            "fixture application report"
        );
    }
}

#[test]
fn cli_manage_adds_lila_idempotently_to_project_paths_with_spaces() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    for _ in 0..2 {
        let result = weave_command()
            .args(["manage", project.to_str().unwrap(), "--with-lila"])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let cmake = fs::read_to_string(project.join("cmake/mayaflux.cmake")).unwrap();
    assert_eq!(cmake.matches("MayaFlux::MayaFluxHost)").count(), 1);
    assert!(cmake.contains("$<TARGET_FILE_DIR:MayaFlux::MayaFluxHost>"));
    assert!(cmake.contains("runtime_dlls.cmake"));
    assert!(!cmake.contains("MayaFluxHost.dll"));
}

#[test]
fn cli_manage_copies_shader_sources_from_a_controlled_installation() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let install = temporary
        .0
        .join("fake MayaFlux")
        .join("share/MayaFlux/src/shaders");
    fs::create_dir_all(install.join("nested")).unwrap();
    fs::write(install.join("nested/effect.frag"), "installed shader").unwrap();
    fs::write(project.join("data/shaders/custom.frag"), "user shader").unwrap();

    let result = weave_command()
        .args(["manage", project.to_str().unwrap(), "--copy-shader-sources"])
        .env("MAYAFLUX_ROOT", temporary.0.join("fake MayaFlux"))
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read(project.join("data/shaders/nested/effect.frag")).unwrap(),
        b"installed shader"
    );
    assert_eq!(
        fs::read(project.join("data/shaders/custom.frag")).unwrap(),
        b"user shader"
    );
}

#[test]
fn cli_manage_requires_explicit_shader_conflict_replacement() {
    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let install = temporary
        .0
        .join("fake MayaFlux")
        .join("share/MayaFlux/src/shaders");
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("effect.frag"), "installed shader").unwrap();
    let destination = project.join("data/shaders/effect.frag");
    fs::write(&destination, "user shader").unwrap();
    let install_root = temporary.0.join("fake MayaFlux");

    let refused = weave_command()
        .args(["manage", project.to_str().unwrap(), "--copy-shader-sources"])
        .env("MAYAFLUX_ROOT", &install_root)
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("explicit replacement choice"));
    assert_eq!(fs::read(&destination).unwrap(), b"user shader");

    let replaced = weave_command()
        .args([
            "manage",
            project.to_str().unwrap(),
            "--copy-shader-sources",
            "--replace-shader-conflicts",
        ])
        .env("MAYAFLUX_ROOT", install_root)
        .output()
        .unwrap();
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_eq!(fs::read(destination).unwrap(), b"installed shader");
}

#[test]
fn cli_creates_a_community_module_from_embedded_templates() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .args([
            "community",
            "audio_tools",
            temporary.0.to_str().unwrap(),
            "--description",
            "Audio \"helpers\"",
            "--min-version",
            "0.6.0",
            "--with-lila",
        ])
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let module = temporary.0.join("audio_tools");
    assert!(module.join("src").is_dir());
    assert!(!module.join("src/audio_tools.cpp").exists());
    assert!(module.join("CMakeLists.txt").is_file());
    assert!(module.join("README.md").is_file());
    assert!(module.join("test/test_audio_tools.cpp").is_file());
    assert!(module.join("audio_tools.cmake").is_file());
    if Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        let git_root = Command::new("git")
            .args([
                "-C",
                module.to_str().unwrap(),
                "rev-parse",
                "--show-toplevel",
            ])
            .output()
            .unwrap();
        assert!(git_root.status.success());
        let staged = Command::new("git")
            .args([
                "-C",
                module.to_str().unwrap(),
                "diff",
                "--cached",
                "--name-only",
            ])
            .output()
            .unwrap();
        assert!(staged.status.success());
        assert!(!String::from_utf8_lossy(&staged.stdout).trim().is_empty());
    }
    let manifest_text = fs::read_to_string(module.join("community.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_text).unwrap();
    assert_eq!(manifest["name"], "audio_tools");
    assert_eq!(manifest["min_version"], "0.6.0");
    assert_eq!(manifest["needs_lila"], true);
    assert_eq!(manifest["description"], "Audio \"helpers\"");
    let cmake = fs::read_to_string(module.join("audio_tools.cmake")).unwrap();
    assert!(cmake.contains("set(MF_NEEDS_LILA ON)"));
    assert!(cmake.contains("set(MF_MIN_VERSION \"0.6.0\")"));
    let test_cmake = fs::read_to_string(module.join("test/CMakeLists.txt")).unwrap();
    assert!(test_cmake.contains("set(MF_NEEDS_LILA ON)"));
    assert!(test_cmake.contains("set(MF_MIN_VERSION \"0.6.0\")"));
    assert!(
        fs::read_to_string(module.join("CMakeLists.txt"))
            .unwrap()
            .contains("add_subdirectory(test)")
    );
    assert!(
        fs::read_to_string(module.join("README.md"))
            .unwrap()
            .contains("Audio \"helpers\"")
    );
    assert!(!manifest_text.contains("@MODULE_NAME@"));

    let default_result = weave_command()
        .args(["community", "default_module", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        default_result.status.success(),
        "{}",
        String::from_utf8_lossy(&default_result.stderr)
    );
    let default_module = temporary.0.join("default_module");
    let default_manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(default_module.join("community.json")).unwrap()).unwrap();
    assert_eq!(default_manifest["min_version"], "0.5.0");
    assert_eq!(default_manifest["needs_lila"], false);
    assert!(
        fs::read_to_string(default_module.join("default_module.cmake"))
            .unwrap()
            .contains("set(MF_NEEDS_LILA OFF)")
    );
}

#[test]
fn cli_rejects_invalid_community_names_without_writing_files() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .args(["community", "Bad-Name", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Module name"));
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);
}

#[test]
fn cli_rejects_invalid_community_minimum_versions_without_writing_files() {
    let temporary = TestDirectory::new();
    let result = weave_command()
        .args([
            "community",
            "audio_tools",
            temporary.0.to_str().unwrap(),
            "--min-version",
            "01.2.3",
        ])
        .output()
        .unwrap();

    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("major.minor.patch"));
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);
}

#[test]
fn cli_rejects_existing_community_module_without_overwriting_user_files() {
    let temporary = TestDirectory::new();
    let module = temporary.0.join("audio_tools");
    fs::create_dir(&module).unwrap();
    fs::write(module.join("keep.txt"), "user content").unwrap();
    let result = weave_command()
        .args(["community", "audio_tools", temporary.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("already exists"));
    assert_eq!(
        fs::read_to_string(module.join("keep.txt")).unwrap(),
        "user content"
    );
}

fn link_directory(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();

    #[cfg(windows)]
    {
        let result = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType Junction -Path $env:WEAVE_TEST_LINK -Target $env:WEAVE_TEST_TARGET -ErrorAction Stop | Out-Null",
            ])
            .env("WEAVE_TEST_LINK", link)
            .env("WEAVE_TEST_TARGET", target)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
}

#[test]
fn cli_creates_and_manages_projects_through_directory_aliases() {
    let temporary = TestDirectory::new();
    let workspace = temporary.0.join("real workspace");
    let projects = workspace.join("projects");
    fs::create_dir_all(&projects).unwrap();
    let workspace_alias = temporary.0.join("workspace alias");
    link_directory(&workspace, &workspace_alias);

    let run = |args: &[&str]| {
        weave_command()
            .current_dir(&temporary.0)
            .args(args)
            .output()
            .unwrap()
    };
    let created = run(&["new", "LinkedDemo", "workspace alias/projects"]);
    assert!(created.status.success(), "{created:?}");
    let project = projects.join("LinkedDemo");
    assert!(project.join("CMakeLists.txt").is_file());

    let alias = temporary.0.join("project alias");
    link_directory(&project, &alias);
    link_directory(&temporary.0, &project.join("unrelated link"));

    let managed = run(&["manage", "project alias", "--with-lila"]);
    assert!(managed.status.success(), "{managed:?}");
    assert!(
        fs::read_to_string(project.join("cmake/mayaflux.cmake"))
            .unwrap()
            .contains("MayaFlux::MayaFluxHost")
    );
    let preview = run(&["manage", "workspace alias/projects/LinkedDemo", "--refresh"]);
    assert!(preview.status.success(), "{preview:?}");
    assert!(project.join("unrelated link").is_dir());
}

#[test]
fn cli_rejects_linked_outputs_inside_an_aliased_project() {
    let temporary = TestDirectory::new();
    let created = weave_command()
        .current_dir(&temporary.0)
        .args(["new", "LinkedDemo"])
        .output()
        .unwrap();
    assert!(created.status.success(), "{created:?}");
    let project = temporary.0.join("LinkedDemo");
    let alias = temporary.0.join("project alias");
    link_directory(&project, &alias);
    let outside = temporary.0.join("shared directory");
    fs::create_dir(&outside).unwrap();
    let sentinel = outside.join("keep.md");
    fs::write(&sentinel, "outside content").unwrap();

    let manage = |args: &[&str]| {
        let result = weave_command()
            .arg("manage")
            .arg(&alias)
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("symbolic link"), "{error}");
        error.into_owned()
    };
    let readme = project.join("README.md");
    fs::write(&readme, "local content").unwrap();
    link_directory(&outside, &project.join(".weave-refresh-backups"));
    assert!(manage(&["--refresh-apply"]).contains(".weave-refresh-backups"));
    assert_eq!(fs::read_to_string(readme).unwrap(), "local content");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);

    let manifest = temporary.0.join("assets.json");
    write_tagged_project_assets(&manifest);
    fs::rename(project.join("data"), temporary.0.join("original data")).unwrap();
    link_directory(&outside, &project.join("data"));
    // Matching contents would allow this asset to be accepted without an HTTP request.
    let asset = outside.join("voice/LICENSE");
    fs::create_dir(asset.parent().unwrap()).unwrap();
    fs::write(&asset, "hello").unwrap();
    assert!(
        manage(&[
            "--fetch-project-assets",
            manifest.to_str().unwrap(),
            "--asset",
            "voice"
        ])
        .contains("data")
    );
    assert_eq!(fs::read_to_string(asset).unwrap(), "hello");
    assert_eq!(fs::read_to_string(sentinel).unwrap(), "outside content");
}

#[cfg(unix)]
#[test]
fn cli_rejects_dangling_cyclic_and_file_aliases_and_preserves_linked_child_paths() {
    use std::os::unix::fs::symlink;

    let temporary = TestDirectory::new();
    let target = temporary.0.join("target");
    fs::create_dir(&target).unwrap();
    let alias = temporary.0.join("target alias");
    symlink(&target, &alias).unwrap();
    let notes = temporary.0.join("notes.txt");
    fs::write(&notes, "keep").unwrap();
    symlink("missing", temporary.0.join("dangling")).unwrap();
    symlink("cycle", temporary.0.join("cycle")).unwrap();
    symlink(&notes, temporary.0.join("file alias")).unwrap();
    symlink("absent", target.join("Occupied")).unwrap();

    let run = |args: &[&str]| {
        let result = weave_command()
            .current_dir(&temporary.0)
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
        String::from_utf8(result.stderr).unwrap()
    };
    for bad_alias in ["dangling", "cycle", "file alias"] {
        assert!(run(&["manage", bad_alias, "--refresh"]).contains(bad_alias));
        assert!(run(&["new", "Demo", bad_alias]).contains(bad_alias));
    }
    assert!(run(&["new", "Occupied", "target alias"]).contains("symbolic link"));
    assert_eq!(
        fs::read_link(target.join("Occupied")).unwrap(),
        Path::new("absent")
    );
    assert_eq!(fs::read_to_string(notes).unwrap(), "keep");
    assert_eq!(fs::read_dir(target).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn cli_rejects_a_linked_validation_script_inside_an_aliased_project() {
    use std::os::unix::fs::symlink;

    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let alias = temporary.0.join("project alias");
    link_directory(&project, &alias);
    let outside = temporary.0.join("validate.sh");
    fs::write(
        &outside,
        "printf '%s\n' 'outside script ran'
",
    )
    .unwrap();
    symlink(&outside, project.join("validate.sh")).unwrap();

    let result = weave_command()
        .arg("manage")
        .arg(alias)
        .arg("--validate")
        .output()
        .unwrap();
    assert!(!result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("symbolic link"));
    assert!(!String::from_utf8_lossy(&result.stdout).contains("outside script ran"));
}

#[test]
fn manage_fetch_docs_accepts_the_flag_and_validates_the_project() {
    let temporary = TestDirectory::new();
    let output = weave_command()
        .arg("manage")
        .arg(&temporary.0)
        .arg("--fetch-docs")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Not a CMake project"));
    assert!(!temporary.0.join("docs").exists());
}

#[cfg(unix)]
#[test]
fn new_and_manage_fetch_docs_into_the_same_project() {
    use std::os::unix::fs::PermissionsExt;

    let temporary = TestDirectory::new();
    let bin = temporary.0.join("bin");
    let prefix = temporary.0.join("test SDK");
    let guides = prefix.join("share/MayaFlux/guides");
    fs::create_dir(&bin).unwrap();
    fs::create_dir_all(&guides).unwrap();
    fs::write(guides.join("Settings.md"), "# Installed settings").unwrap();
    let brew = temporary.0.join("homebrew");
    fs::create_dir_all(brew.join("share")).unwrap();
    std::os::unix::fs::symlink(prefix.join("share/MayaFlux"), brew.join("share/MayaFlux")).unwrap();

    let index = temporary.0.join("llms.txt");
    fs::write(
        &index,
        "# MayaFlux\n\n- [Foundations](https://mayaflux.org/foundations/index.md)\n",
    )
    .unwrap();
    let page = temporary.0.join("page.md");
    fs::write(&page, "# Online foundations").unwrap();
    let curl = bin.join("curl");
    fs::write(
        &curl,
        r#"#!/bin/sh
for argument do
    target="$url"
    url="$argument"
done
case "$url" in
    https://mayaflux.org/llms.txt) /bin/cp "$WEAVE_DOCS_TEST_INDEX" "$target";;
    https://mayaflux.org/foundations/index.md) /bin/cp "$WEAVE_DOCS_TEST_PAGE" "$target";;
    *) exit 1;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();

    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let run = |arguments: &[&str]| {
        weave_command()
            .current_dir(&temporary.0)
            .args(arguments)
            .env("MAYAFLUX_ROOT", &brew)
            .env("WEAVE_DOCS_TEST_INDEX", &index)
            .env("WEAVE_DOCS_TEST_PAGE", &page)
            .env("PATH", &path)
            .output()
            .unwrap()
    };
    let new = run(&["new", "DocsDemo", "--fetch-docs"]);
    assert!(new.status.success(), "{new:?}");
    let docs = temporary.0.join("DocsDemo/docs");
    assert_eq!(
        fs::read_to_string(docs.join("installed/Settings.md")).unwrap(),
        "# Installed settings"
    );
    assert_eq!(
        fs::read_to_string(docs.join("website/foundations/index.md")).unwrap(),
        "# Online foundations"
    );

    fs::write(&page, "# Revised foundations").unwrap();
    link_directory(
        &temporary.0.join("DocsDemo"),
        &temporary.0.join("Docs alias"),
    );
    let manage = run(&["manage", "Docs alias", "--fetch-docs"]);
    assert!(manage.status.success(), "{manage:?}");
    assert_eq!(
        fs::read_to_string(docs.join("website/foundations/index.md")).unwrap(),
        "# Revised foundations"
    );

    fs::remove_file(&page).unwrap();
    let partial = run(&["new", "PartialDocs", "--fetch-docs"]);
    assert!(!partial.status.success(), "{partial:?}");
    assert!(temporary.0.join("PartialDocs/CMakeLists.txt").is_file());
    assert!(
        temporary
            .0
            .join("PartialDocs/docs/installed/Settings.md")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn cli_uses_a_linked_mayaflux_installation_for_assets_and_shaders() {
    use std::os::unix::fs::symlink;

    let temporary = TestDirectory::new();
    let project = create_manage_project(&temporary.0);
    let prefix = temporary.0.join("Cellar/mayaflux/0.6.0");
    let manifest = prefix.join("share/MayaFlux/assets/assets.json");
    write_tagged_project_assets(&manifest);
    let shader = prefix.join("share/MayaFlux/src/shaders/demo.frag");
    fs::create_dir_all(shader.parent().unwrap()).unwrap();
    fs::write(&shader, "#version 450").unwrap();
    let opt = temporary.0.join("opt");
    fs::create_dir(&opt).unwrap();
    let alias = opt.join("mayaflux");
    symlink("../Cellar/mayaflux/0.6.0", &alias).unwrap();
    let shared = temporary.0.join("homebrew");
    fs::create_dir_all(shared.join("share")).unwrap();
    symlink(prefix.join("share/MayaFlux"), shared.join("share/MayaFlux")).unwrap();

    let manage = |root: &Path, options: &[&str]| {
        weave_command()
            .arg("manage")
            .arg(&project)
            .args(options)
            .env("MAYAFLUX_ROOT", root)
            .output()
            .unwrap()
    };
    for root in [&alias, &shared] {
        let listed = manage(root, &["--list-assets", "--tag", "speech"]);
        assert!(listed.status.success(), "{listed:?}");
        let rows = String::from_utf8(listed.stdout).unwrap();
        assert!(rows.contains("voice fixture"));
        assert!(!rows.contains("untagged"));
    }

    let installed_asset = project.join("data/voice/LICENSE");
    fs::create_dir_all(installed_asset.parent().unwrap()).unwrap();
    fs::write(&installed_asset, "hello").unwrap();
    let fetched = manage(&shared, &["--asset", "voice", "--copy-shader-sources"]);
    assert!(fetched.status.success(), "{fetched:?}");
    assert!(String::from_utf8_lossy(&fetched.stdout).contains("voice"));
    assert_eq!(
        fs::read_to_string(project.join("data/shaders/demo.frag")).unwrap(),
        "#version 450"
    );

    let outside = temporary.0.join("outside.json");
    fs::rename(&manifest, &outside).unwrap();
    symlink(&outside, &manifest).unwrap();
    let rejected = manage(&shared, &["--list-assets"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let error = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        error.contains("symbolic link") && error.contains("assets.json"),
        "{error}"
    );
}

#[test]
fn cli_refresh_upgrades_a_stock_skill_and_keeps_edited_and_extra_files() {
    let temporary = TestDirectory::new();
    let output = weave_command()
        .current_dir(&temporary.0)
        .args(["new", "SkillDemo", "--with-skill", "codex"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let project = temporary.0.join("SkillDemo");
    let skills = project.join(".agents/skills");
    let skill = skills.join("mayaflux-weave");

    // Make it what 0.6.2-dev left: one folder, a snapshot, no marker.
    fs::remove_dir_all(skills.join("mayaflux")).unwrap();
    fs::remove_file(skill.join(".weave-skill.json")).unwrap();
    let older = include_bytes!("fixtures/skills/v0.6.2-dev/SKILL.md");
    let entry = skill.join("SKILL.md");
    fs::write(&entry, older).unwrap();
    fs::create_dir_all(skill.join("guide-snapshot/references")).unwrap();
    fs::create_dir_all(skill.join("scripts")).unwrap();
    for (name, contents) in [
        (
            "guide-snapshot/SKILL.md",
            &include_bytes!("fixtures/skills/v0.6.2-dev/guide-snapshot/SKILL.md")[..],
        ),
        (
            "guide-snapshot/SNAPSHOT.md",
            include_bytes!("fixtures/skills/v0.6.2-dev/guide-snapshot/SNAPSHOT.md"),
        ),
        (
            "scripts/fetch-guide.sh",
            include_bytes!("fixtures/skills/v0.6.2-dev/scripts/fetch-guide.sh"),
        ),
    ] {
        fs::write(skill.join(name), contents).unwrap();
    }
    let edited_snapshot = skill.join("guide-snapshot/references/live-coding.md");
    fs::write(&edited_snapshot, "My snapshot notes").unwrap();
    let edited = skill.join("references/host-setup.md");
    fs::write(&edited, "Local design guidance").unwrap();
    let extra = skill.join("my-notes.md");
    fs::write(&extra, "Local notes").unwrap();

    let run = |flag: &str| {
        let output = weave_command()
            .arg("manage")
            .arg(&project)
            .arg(flag)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let preview = run("--refresh");
    assert!(preview.contains("Removed") && preview.contains("guide-snapshot"));
    assert!(preview.contains("locally edited skill file"));
    assert_eq!(fs::read(&entry).unwrap(), older);
    assert!(!skills.join("mayaflux").exists());

    run("--refresh-apply");
    assert_eq!(
        fs::read_to_string(&entry).unwrap(),
        project_copy(include_str!("../resources/skills/mayaflux-weave/SKILL.md"))
    );
    assert!(skills.join("mayaflux/SKILL.md").is_file());
    assert!(skills.join("mayaflux/.weave-skill.json").is_file());
    assert!(skill.join(".weave-skill.json").is_file());
    assert!(!skill.join("guide-snapshot/SKILL.md").exists());
    assert!(!skill.join("scripts").exists());
    assert_eq!(
        fs::read_to_string(&edited_snapshot).unwrap(),
        "My snapshot notes"
    );
    assert_eq!(
        fs::read_to_string(&edited).unwrap(),
        "Local design guidance"
    );
    assert_eq!(fs::read_to_string(&extra).unwrap(), "Local notes");
    let backups = project.join(".weave-refresh-backups");
    assert!(fs::read_dir(backups).unwrap().flatten().any(|candidate| {
        fs::read(
            candidate
                .path()
                .join(".agents/skills/mayaflux-weave/guide-snapshot/SNAPSHOT.md"),
        )
        .is_ok()
    }));

    let updated = run("--refresh");
    assert!(
        updated.contains("No bundled project file updates are pending"),
        "{updated}"
    );
    assert!(updated.contains("locally edited skill file"));
}

#[cfg(unix)]
#[test]
fn vscode_setup_installs_the_extension_on_new_and_manage() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = TestDirectory::new();
    let calls = temporary.0.join("calls");
    let code = temporary.0.join("code");
    fs::write(
        &code,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n",
            calls.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&code, fs::Permissions::from_mode(0o755)).unwrap();
    let run = |arguments: &[&str]| {
        let output = weave_command()
            .env("WEAVE_VSCODE_CLI", &code)
            .args(arguments)
            .current_dir(&temporary.0)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{text}");
        text
    };
    let installs = || {
        fs::read_to_string(&calls)
            .unwrap_or_default()
            .matches("--install-extension ms-vscode.cpptools")
            .count()
            .min(
                fs::read_to_string(&calls)
                    .unwrap_or_default()
                    .matches("--install-extension ms-vscode.cmake-tools")
                    .count(),
            )
    };

    let created = run(&["new", "Plays"]);
    assert!(created.contains("Microsoft"), "{created}");
    assert_eq!(installs(), 1);

    run(&["new", "Plain", "--no-vscode"]);
    assert_eq!(installs(), 1);

    let managed = run(&["manage", "Plain", "--vscode-setup"]);
    assert!(managed.contains(".vscode/launch.json"), "{managed}");
    assert_eq!(installs(), 2);
}

#[test]
fn a_missing_vscode_still_leaves_a_complete_project_and_says_what_to_do() {
    let temporary = TestDirectory::new();
    let output = weave(&["new", "NoEditor"], &temporary.0);
    assert!(output.status.success());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(warning.contains("code.visualstudio.com"), "{warning}");
    assert!(warning.contains("--vscode-setup"), "{warning}");
    assert!(temporary.0.join("NoEditor/.vscode/launch.json").is_file());
    let help = weave(&["--help"], &temporary.0);
    assert!(String::from_utf8_lossy(&help.stdout).contains("--vscode-setup"));
}

/// Runs Weave with a home, state folder and SDK location of its own.
fn isolated(temporary: &TestDirectory, arguments: &[&str]) -> std::process::Output {
    weave_command()
        .args(arguments)
        .current_dir(&temporary.0)
        .env("HOME", &temporary.0)
        .env("USERPROFILE", &temporary.0)
        .env("LOCALAPPDATA", temporary.0.join("local"))
        .env("XDG_STATE_HOME", temporary.0.join("state"))
        .env("MAYAFLUX_ROOT", temporary.0.join("sdk"))
        .output()
        .unwrap()
}

fn printed(output: std::process::Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn isolated_log(temporary: &TestDirectory) -> PathBuf {
    if cfg!(target_os = "windows") {
        temporary.0.join("local").join("weave_install.log")
    } else if cfg!(target_os = "macos") {
        temporary.0.join("Library/Logs/Weave/install.log")
    } else {
        temporary.0.join("state/weave/install.log")
    }
}

fn write_failed_install(temporary: &TestDirectory) {
    let log = isolated_log(temporary);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(
        log,
        "=== Weave 0.6.2 macos aarch64: install stable ===\nStage: Install MayaFlux\n  brew said no\nInstall failed: brew broke\n",
    )
    .unwrap();
}

#[test]
fn help_leads_with_the_log_and_assist() {
    let temporary = TestDirectory::new();
    let help = printed(isolated(&temporary, &["--help"]));
    let mut lines = help.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!(
            "Install failed? The log is at {}",
            isolated_log(&temporary).display()
        )
    );
    assert_eq!(
        lines.next().unwrap(),
        "Weave assist    See what went wrong, and add the Weave and MayaFlux skill"
    );
}

#[test]
fn every_subcommand_answers_help() {
    let temporary = TestDirectory::new();
    for arguments in [
        &["install", "--help"][..],
        &["install-cli", "--help"],
        &["new", "--help"],
        &["manage", "--help"],
        &["community", "-h"],
        &["assist", "--help"],
        &["assist", "skill", "--help"],
    ] {
        let help = printed(isolated(&temporary, arguments));
        assert!(help.contains("Usage:"), "{arguments:?}");
    }
    assert_eq!(fs::read_dir(&temporary.0).unwrap().count(), 0);
}

#[test]
fn assist_reports_a_failed_install() {
    let temporary = TestDirectory::new();
    write_failed_install(&temporary);
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(status.contains("MayaFlux: not installed"), "{status}");
    assert!(status.contains("Last install: stable, failed at Install MayaFlux: brew broke"));
    assert!(status.contains(&format!(
        "Install log: {}",
        isolated_log(&temporary).display()
    )));
    assert!(status.contains("install stable"));
    let report = printed(isolated(&temporary, &["assist", "report"]));
    assert!(
        report.contains("System: ") && report.contains("brew said no"),
        "{report}"
    );
}

#[test]
fn assist_without_a_log_says_none_recorded() {
    let temporary = TestDirectory::new();
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(status.starts_with(concat!("Weave ", env!("CARGO_PKG_VERSION"), ": ")));
    assert!(status.contains("Last install: none recorded"), "{status}");
    assert!(status.contains("Skill: not added"));
    assert!(status.contains("assist skill <claude|codex|copilot>"));
}

#[test]
fn assist_names_an_installed_mayaflux() {
    let temporary = TestDirectory::new();
    let data = temporary.0.join("sdk/share/MayaFlux");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join(".version"), r#"{"version":"0.6.0"}"#).unwrap();
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(status.contains("MayaFlux: 0.6.0 at "), "{status}");
    assert!(status.contains("new <name>"));
}

#[test]
fn assist_skill_claude_uses_the_config_folder() {
    let temporary = TestDirectory::new();
    let config = temporary.0.join("config");
    let output = weave_command()
        .args(["assist", "skill", "claude"])
        .env("HOME", &temporary.0)
        .env("USERPROFILE", &temporary.0)
        .env("XDG_STATE_HOME", temporary.0.join("state"))
        .env("CLAUDE_CONFIG_DIR", &config)
        .output()
        .unwrap();
    printed(output);
    assert!(config.join("skills/mayaflux-weave/SKILL.md").is_file());
    assert!(config.join("skills/mayaflux/SKILL.md").is_file());
    assert!(!temporary.0.join(".claude").exists());
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(
        status.contains("config") && !status.contains("Skill: not added"),
        "{status}"
    );
}

#[test]
fn assist_skill_writes_home_project_and_named_folders() {
    let temporary = TestDirectory::new();
    printed(isolated(
        &temporary,
        &["assist", "skill", "codex", "--project", "."],
    ));
    assert!(
        temporary
            .0
            .join(".agents/skills/mayaflux-weave/SKILL.md")
            .is_file()
    );
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(
        status.contains("Skill: not added"),
        "a project copy is not recorded: {status}"
    );

    printed(isolated(&temporary, &["assist", "skill", "--to", "other"]));
    assert!(temporary.0.join("other/mayaflux/SKILL.md").is_file());
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(status.contains("other"), "{status}");

    printed(isolated(&temporary, &["assist", "skill", "copilot"]));
    assert!(
        temporary
            .0
            .join(".agents/skills/mayaflux/SKILL.md")
            .is_file()
    );
}

#[test]
fn assist_skill_update_keeps_edits_and_drops_deleted_folders() {
    let temporary = TestDirectory::new();
    printed(isolated(&temporary, &["assist", "skill", "--to", "kept"]));
    printed(isolated(&temporary, &["assist", "skill", "--to", "gone"]));
    fs::write(temporary.0.join("kept/mayaflux-weave/SKILL.md"), "mine").unwrap();
    fs::remove_dir_all(temporary.0.join("gone")).unwrap();
    let update = printed(isolated(&temporary, &["assist", "skill", "--update"]));
    assert!(
        update.contains("Kept") && update.contains("SKILL.md"),
        "{update}"
    );
    assert!(
        update.contains("gone") && update.contains("no longer"),
        "{update}"
    );
    assert!(!temporary.0.join("gone").exists());
    let again = printed(isolated(&temporary, &["assist", "skill", "--update"]));
    assert!(!again.contains("gone"), "{again}");
    assert_eq!(
        fs::read_to_string(temporary.0.join("kept/mayaflux-weave/SKILL.md")).unwrap(),
        "mine"
    );
}

#[test]
fn assist_refuses_what_it_does_not_know() {
    let temporary = TestDirectory::new();
    for arguments in [
        &["assist", "bogus"][..],
        &["assist", "skill", "gemini"],
        &["assist", "skill", "--to"],
        &["assist", "skill", "claude", "--to", "x"],
        &["assist", "skill", "claude", "--project"],
        &["assist", "skill", "claude", "--project", "missing"],
    ] {
        let output = isolated(&temporary, arguments);
        assert!(!output.status.success(), "{arguments:?} {output:?}");
    }
    let names = printed(isolated(&temporary, &["assist", "skill"]));
    for name in ["claude", "codex", "copilot"] {
        assert!(names.contains(name), "{names}");
    }
}

#[test]
fn no_help_or_message_says_ai_or_agent() {
    let temporary = TestDirectory::new();
    write_failed_install(&temporary);
    for arguments in [
        &["--help"][..],
        &["assist"],
        &["assist", "report"],
        &["assist", "skill"],
        &["assist", "skill", "claude"],
    ] {
        let text = printed(isolated(&temporary, arguments)).to_lowercase();
        let words = text.split(|character: char| !character.is_alphanumeric());
        for word in words {
            assert!(word != "ai" && word != "agent", "{arguments:?}: {text}");
        }
    }
}

#[test]
fn an_install_with_a_typo_records_nothing() {
    let temporary = TestDirectory::new();
    write_failed_install(&temporary);
    let before = fs::read(isolated_log(&temporary)).unwrap();
    let output = isolated(&temporary, &["install", "stabel"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("stabel"));
    assert_eq!(fs::read(isolated_log(&temporary)).unwrap(), before);
    for touched in [".local", ".zshenv", ".profile", ".bashrc"] {
        assert!(!temporary.0.join(touched).exists(), "{touched}");
    }
}

#[test]
fn assist_report_names_the_system_and_the_command() {
    let temporary = TestDirectory::new();
    write_failed_install(&temporary);
    printed(isolated(&temporary, &["assist", "skill", "--to", "skills"]));
    let report = printed(isolated(&temporary, &["assist", "report"]));
    let system = report
        .lines()
        .find(|line| line.starts_with("System: "))
        .unwrap();
    assert!(system.len() > "System: ".len(), "{system}");
    let help = report
        .lines()
        .find(|line| line.starts_with("Help: "))
        .unwrap();
    assert!(help.ends_with(" assist"), "{help}");
}

#[test]
fn assist_does_not_invite_a_second_install_while_one_may_be_running() {
    let temporary = TestDirectory::new();
    let log = isolated_log(&temporary);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(
        &log,
        "=== Weave 0.6.2 macos aarch64: install stable ===\nStage: Install MayaFlux\n",
    )
    .unwrap();
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(
        status.contains("stopped at Install MayaFlux, or is still running"),
        "{status}"
    );
    assert!(
        status.contains("Next: if no install is running"),
        "{status}"
    );
}

#[cfg(unix)]
#[test]
fn assist_answers_before_it_asks_the_network() {
    use std::io::BufRead;
    use std::os::unix::fs::PermissionsExt;

    let temporary = TestDirectory::new();
    printed(isolated(&temporary, &["assist", "skill", "--to", "skills"]));
    let tools = temporary.0.join("tools");
    fs::create_dir(&tools).unwrap();
    let curl = tools.join("curl");
    fs::write(&curl, "#!/bin/sh\nexec /bin/sleep 6\n").unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();

    let started = std::time::Instant::now();
    let mut child = weave_command()
        .arg("assist")
        .current_dir(&temporary.0)
        .env("HOME", &temporary.0)
        .env("XDG_STATE_HOME", temporary.0.join("state"))
        .env("MAYAFLUX_ROOT", temporary.0.join("sdk"))
        .env("PATH", &tools)
        .env_remove("WEAVE_SKILL_OFFLINE")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    let answered = started.elapsed();
    let _ = child.kill();
    let _ = child.wait();
    assert!(first.starts_with("Weave "), "{first}");
    assert!(answered < std::time::Duration::from_secs(4), "{answered:?}");
}

#[test]
fn assist_skill_project_leaves_an_existing_copy_to_refresh() {
    let temporary = TestDirectory::new();
    let arguments = ["assist", "skill", "codex", "--project", "."];
    printed(isolated(&temporary, &arguments));
    let again = printed(isolated(&temporary, &arguments));
    assert!(again.contains("already"), "{again}");
    let entry = temporary.0.join(".agents/skills/mayaflux-weave/SKILL.md");
    let reference = temporary
        .0
        .join(".agents/skills/mayaflux-weave/references/host-setup.md");
    fs::write(&entry, "an older copy").unwrap();
    fs::remove_file(&reference).unwrap();
    let output = isolated(&temporary, &arguments);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--refresh"));
    assert_eq!(fs::read_to_string(&entry).unwrap(), "an older copy");
    assert!(!reference.exists());
}

#[cfg(unix)]
#[test]
fn a_linked_guide_folder_is_kept_and_the_rest_is_still_added() {
    let temporary = TestDirectory::new();
    let elsewhere = temporary.0.join("guide-checkout");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir(temporary.0.join("skills")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, temporary.0.join("skills/mayaflux")).unwrap();
    let added = printed(isolated(&temporary, &["assist", "skill", "--to", "skills"]));
    assert!(added.contains("Kept") && added.contains("link"), "{added}");
    assert!(temporary.0.join("skills/mayaflux-weave/SKILL.md").is_file());
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(
        status.contains("skills") && !status.contains("Skill: not added"),
        "{status}"
    );
}

#[test]
fn assist_skill_refuses_a_flag_where_a_folder_belongs() {
    let temporary = TestDirectory::new();
    for arguments in [
        &["assist", "skill", "--to", "--update"][..],
        &["assist", "skill", "claude", "--project", "--update"],
    ] {
        let output = isolated(&temporary, arguments);
        assert!(!output.status.success(), "{arguments:?} {output:?}");
    }
    assert!(!temporary.0.join("--update").exists());
}

#[test]
fn an_edited_copy_is_mentioned_by_assist_and_not_by_other_commands() {
    let temporary = TestDirectory::new();
    printed(isolated(&temporary, &["assist", "skill", "--to", "skills"]));
    fs::write(temporary.0.join("skills/mayaflux-weave/SKILL.md"), "mine").unwrap();
    let new = printed(isolated(&temporary, &["new", "Quiet", "."]));
    assert!(!new.contains("Kept"), "{new}");
    let status = printed(isolated(&temporary, &["assist"]));
    assert!(status.contains("Kept your edited SKILL.md"), "{status}");
    let update = printed(isolated(&temporary, &["assist", "skill", "--update"]));
    assert!(update.contains("Kept your edited SKILL.md"), "{update}");
}
