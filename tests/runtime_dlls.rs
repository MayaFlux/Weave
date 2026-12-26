//! Builds a generated project against a stand-in MayaFlux package made of small DLLs,
//! then runs it with only Windows on PATH. Needs CMake and the MSVC C++ tools.
#![cfg(target_os = "windows")]

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// Release value: shared 1, hidden 2, media filter 4.
const RELEASE_VALUE: i32 = 7;

/// The DLLs a project without Lila loads, one of them never declared by the package.
const RUNTIME: [&str; 5] = [
    "MayaFluxLib.dll",
    "mfhidden.dll",
    "mfmedia.dll",
    "mfmedia_filter.dll",
    "mfshared.dll",
];

const FIXTURE: &str = r#"cmake_minimum_required(VERSION 3.31)
project(fixture LANGUAGES CXX)

function(fixture_dll target name folder body)
    file(WRITE "${CMAKE_BINARY_DIR}/${target}.cpp" "${body}")
    add_library(${target} SHARED "${CMAKE_BINARY_DIR}/${target}.cpp")
    target_link_libraries(${target} PRIVATE ${ARGN})
    set_target_properties(${target} PROPERTIES
        OUTPUT_NAME ${name}
        RUNTIME_OUTPUT_DIRECTORY "$<1:${PACKAGE}/${folder}>"
        ARCHIVE_OUTPUT_DIRECTORY "$<1:${PACKAGE}/lib/${target}>")
endfunction()

set(out "extern \"C\" __declspec(dllexport) int")
set(in "extern \"C\" __declspec(dllimport) int")

fixture_dll(shared mfshared bin "${out} mf_shared() { return 1; }")
fixture_dll(shared_debug mfshared debug/bin "${out} mf_shared() { return 100; }")
fixture_dll(hidden mfhidden bin "${out} mf_hidden() { return 2; }")
fixture_dll(hidden_next mfhidden next "${out} mf_hidden() { return 8; }")
fixture_dll(filter mfmedia_filter ffmpeg/bin "${out} mf_filter() { return 4; }")
fixture_dll(media mfmedia ffmpeg/bin
    "${in} mf_filter(); ${out} mf_media() { return mf_filter(); }" filter)
fixture_dll(framework MayaFluxLib bin
    "${in} mf_shared(); ${in} mf_hidden(); ${in} mf_media(); ${out} mf_value() { return mf_shared() + mf_hidden() + mf_media(); }"
    shared hidden media)
fixture_dll(lila Lila bin "${out} mf_lila() { return 16; }")
fixture_dll(host MayaFluxHost bin
    "${in} mf_lila(); ${out} mf_host() { return mf_lila(); }" lila)
"#;

/// Declared the way the real package is: `mfshared` has a debug copy, the media library
/// is only an import library, and `mfhidden` and `Lila` are not mentioned at all.
const PACKAGE_CONFIG: &str = r#"get_filename_component(_root "${CMAKE_CURRENT_LIST_DIR}/../../.." ABSOLUTE)
set(MayaFlux_VERSION 0.0.0)
set(MayaFlux_PCH_FILE "${_root}/include/pch.h")

add_library(MayaFlux::shared SHARED IMPORTED)
set_target_properties(MayaFlux::shared PROPERTIES
    IMPORTED_CONFIGURATIONS "RELEASE;DEBUG"
    IMPORTED_LOCATION_RELEASE "${_root}/bin/mfshared.dll"
    IMPORTED_IMPLIB_RELEASE "${_root}/lib/shared/mfshared.lib"
    IMPORTED_LOCATION_DEBUG "${_root}/debug/bin/mfshared.dll"
    IMPORTED_IMPLIB_DEBUG "${_root}/lib/shared_debug/mfshared.lib")

add_library(MayaFlux::media UNKNOWN IMPORTED)
set_target_properties(MayaFlux::media PROPERTIES
    IMPORTED_LOCATION "${_root}/lib/media/mfmedia.lib")

add_library(MayaFlux::MayaFluxLib SHARED IMPORTED)
set_target_properties(MayaFlux::MayaFluxLib PROPERTIES
    IMPORTED_LOCATION "${_root}/bin/MayaFluxLib.dll"
    IMPORTED_IMPLIB "${_root}/lib/framework/MayaFluxLib.lib"
    INTERFACE_LINK_LIBRARIES "MayaFlux::shared;MayaFlux::media")

add_library(MayaFlux::MayaFluxHost SHARED IMPORTED)
set_target_properties(MayaFlux::MayaFluxHost PROPERTIES
    IMPORTED_LOCATION "${_root}/bin/MayaFluxHost.dll"
    IMPORTED_IMPLIB "${_root}/lib/host/MayaFluxHost.lib"
    INTERFACE_LINK_LIBRARIES MayaFlux::MayaFluxLib)
"#;

/// Exits with the value the DLLs add up to, after waiting if given any argument.
const PROGRAM: &str = r#"#include <chrono>
#include <cstdio>
#include <thread>

extern "C" __declspec(dllimport) int mf_value();
#ifdef WITH_HOST
extern "C" __declspec(dllimport) int mf_host();
#endif

int main(int count, char**)
{
    int value = mf_value();
#ifdef WITH_HOST
    value += mf_host();
#endif
    if (count > 1) {
        std::puts("ready");
        std::fflush(stdout);
        std::this_thread::sleep_for(std::chrono::minutes(2));
    }
    return value;
}
"#;

#[test]
fn a_project_runs_from_its_own_folder_with_only_windows_on_the_path() {
    let fixture = Fixture::new(&[]);
    let ffmpeg = fixture.ffmpeg();

    fixture.build("Release", &ffmpeg);

    assert_eq!(fixture.dlls("Release"), RUNTIME);
    assert_eq!(fixture.run("Release"), RELEASE_VALUE);
}

#[test]
fn an_updated_dependency_is_copied_although_nothing_relinks() {
    let fixture = Fixture::new(&[]);
    let ffmpeg = fixture.ffmpeg();
    fixture.build("Release", &ffmpeg);
    let linked = modified(&fixture.program("Release"));

    let installed = fixture.package.join("bin/mfhidden.dll");
    fs::copy(fixture.package.join("next/mfhidden.dll"), &installed).unwrap();
    // Files unpacked from a release keep the dates they were built on.
    let earlier = SystemTime::now() - Duration::from_secs(60 * 60 * 24 * 30);
    fs::File::options()
        .write(true)
        .open(&installed)
        .unwrap()
        .set_modified(earlier)
        .unwrap();
    fixture.build("Release", &ffmpeg);

    assert_eq!(modified(&fixture.program("Release")), linked);
    assert_eq!(fixture.run("Release"), RELEASE_VALUE + 6);
}

#[test]
fn a_debug_build_keeps_the_release_copy_its_framework_was_built_against() {
    let fixture = Fixture::new(&[]);
    let ffmpeg = fixture.ffmpeg();

    fixture.build("Debug", &ffmpeg);

    assert_eq!(fixture.dlls("Debug"), RUNTIME);
    assert_eq!(fixture.run("Debug"), RELEASE_VALUE);
}

#[test]
fn a_running_debug_program_does_not_stop_the_next_build() {
    let fixture = Fixture::new(&[]);
    let ffmpeg = fixture.ffmpeg();
    fixture.build("Debug", &ffmpeg);
    let _running = Running::start(&fixture.program("Debug"));

    fixture.build("Debug", &ffmpeg);
}

#[test]
fn a_missing_ffmpeg_is_named_and_everything_else_is_still_copied() {
    let fixture = Fixture::new(&[]);

    let output = fixture.build("Release", &fixture.root.0.join("removed"));

    assert!(output.contains("mfmedia.dll"), "{output}");
    assert_eq!(
        fixture.dlls("Release"),
        ["MayaFluxLib.dll", "mfhidden.dll", "mfshared.dll"]
    );
}

#[test]
fn lila_brings_the_dlls_behind_the_host() {
    let fixture = Fixture::new(&["--with-lila"]);
    let ffmpeg = fixture.ffmpeg();

    fixture.build("Release", &ffmpeg);

    let mut expected = RUNTIME.to_vec();
    expected.extend(["Lila.dll", "MayaFluxHost.dll"]);
    expected.sort_unstable();
    assert_eq!(fixture.dlls("Release"), expected);
    assert_eq!(fixture.run("Release"), RELEASE_VALUE + 16);
}

/// A stand-in MayaFlux package and a project Weave generated to use it.
struct Fixture {
    root: TestDirectory,
    package: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new(options: &[&str]) -> Self {
        // A space, brackets and an accent, as found in real user folders.
        let root = TestDirectory::new("weave runtime (é)");
        let package = root.0.join("MayaFlux");
        let source = root.0.join("fixture");
        write(&source.join("CMakeLists.txt"), FIXTURE);
        write(
            &package.join("lib/cmake/MayaFlux/MayaFluxConfig.cmake"),
            PACKAGE_CONFIG,
        );
        write(&package.join("include/pch.h"), "#pragma once\n");

        let build = source.join("build");
        succeed(
            Command::new("cmake")
                .arg("-S")
                .arg(&source)
                .arg("-B")
                .arg(&build)
                .arg(format!("-DPACKAGE={}", slashed(&package))),
        );
        succeed(
            Command::new("cmake")
                .arg("--build")
                .arg(&build)
                .args(["--config", "Release"]),
        );

        let home = root.0.join("home");
        succeed(
            Command::new(env!("CARGO_BIN_EXE_weave"))
                .args(["new", "app", "--no-vscode"])
                .args(options)
                .current_dir(&root.0)
                .env("WEAVE_VSCODE_CLI", "no-vscode-in-tests")
                .env("WEAVE_SKILL_OFFLINE", "1")
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .env("LOCALAPPDATA", home.join("local")),
        );
        let project = root.0.join("app");
        fs::remove_file(project.join("src/user_project.hpp")).unwrap();
        let program = if options.contains(&"--with-lila") {
            format!("#define WITH_HOST\n{PROGRAM}")
        } else {
            PROGRAM.to_owned()
        };
        write(&project.join("src/main.cpp"), &program);

        Self {
            root,
            package,
            project,
        }
    }

    fn ffmpeg(&self) -> PathBuf {
        self.package.join("ffmpeg")
    }

    /// Configures and builds one configuration, returning everything CMake printed.
    fn build(&self, configuration: &str, ffmpeg: &Path) -> String {
        let build = self.project.join("build");
        let environment = |command: &mut Command| {
            command
                .env("MAYAFLUX_ROOT", &self.package)
                .env("FFMPEG_ROOT", ffmpeg);
        };
        let mut configure = Command::new("cmake");
        configure
            .arg("-S")
            .arg(&self.project)
            .arg("-B")
            .arg(&build)
            .arg(format!("-DCMAKE_BUILD_TYPE={configuration}"));
        environment(&mut configure);
        let mut compile = Command::new("cmake");
        compile
            .arg("--build")
            .arg(&build)
            .args(["--config", configuration]);
        environment(&mut compile);
        succeed(&mut configure) + &succeed(&mut compile)
    }

    /// Visual Studio generators add a folder per configuration and Ninja does not.
    fn output(&self, configuration: &str) -> PathBuf {
        let build = self.project.join("build");
        let nested = build.join(configuration);
        if nested.join("app.exe").is_file() {
            nested
        } else {
            build
        }
    }

    fn program(&self, configuration: &str) -> PathBuf {
        self.output(configuration).join("app.exe")
    }

    fn dlls(&self, configuration: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.output(configuration))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".dll"))
            .collect();
        names.sort_unstable();
        names
    }

    fn run(&self, configuration: &str) -> i32 {
        program_command(&self.program(configuration))
            .status()
            .unwrap()
            .code()
            .unwrap()
    }
}

/// The built program with nothing but Windows to find DLLs in.
fn program_command(program: &Path) -> Command {
    let windows = std::env::var("SystemRoot").unwrap();
    let mut command = Command::new(program);
    command.env("PATH", format!("{windows}\\System32;{windows}"));
    command
}

/// A program left running, as during live coding. Stopped when dropped.
struct Running(Child);

impl Running {
    fn start(program: &Path) -> Self {
        let mut child = program_command(program)
            .arg("wait")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let running = Self(child);
        assert_eq!(line.trim(), "ready", "the program did not start");
        running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn succeed(command: &mut Command) -> String {
    let output = command.output().unwrap_or_else(|error| {
        panic!("{command:?} did not start, these tests need CMake and MSVC: {error}")
    });
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{command:?} failed:\n{text}");
    text
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(label: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{label} {}-{sequence}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
