---
name: mayaflux-weave
description: Use when creating, building, refreshing, or diagnosing a MayaFlux project with Weave, setting up its shell environment or dependencies, creating and adding community modules and assets, or finding MayaFlux documentation and version-matched API examples.
---

# MayaFlux Weave

Use Weave for project and installation operations. For MayaFlux API questions, identify the project's configured build and read `MayaFlux_DIR` from its `CMakeCache.txt`. Use the installation's `share/MayaFlux/.version` or its `MayaFluxConfigVersion.cmake`, then consult the matching headers and guides. `Weave --package-info` identifies Weave itself.

## Find the CLI

Use the capital W. Check `Weave --package-info` and top-level `Weave --help`. Help listing `update` without `manage` identifies the legacy CLI. If PATH resolves to the legacy CLI, call the packaged executable by its full path. On macOS try `/Applications/Weave.app/Contents/MacOS/Weave`; on Linux or Windows use the downloaded AppImage or EXE. Weave 0.6.0 may reject subcommand help, so use top-level help to verify flags. If the package cannot be found, use the project's bundled diagnostic scripts where available or locate the [official download](https://github.com/MayaFlux/Weave/releases).

## Pick the relevant instructions

- [Host setup and shell diagnostics](references/host-setup.md) covers MayaFlux installation and repair, macOS Homebrew and `ZDOTDIR`, Windows WinGet packages and the x64 toolchain, and how to compare persisted settings with an editor or terminal's environment.
- [Project and community workflows](references/project-workflows.md) covers create, configure, build, refresh, Lila, shaders, asset downloads and reuse, and scaffolding, testing, and adding community modules.
- [MayaFlux AI guide](references/mayaflux-guide.md) covers how to design with MayaFlux, find the right API, and verify it against the version in the user’s project. Read it before writing MayaFlux project code.

## Validate and diagnose

1. For setup problems, run `Weave manage <project> --validate` on the trusted project and read its `[FIX]` lines. Distinguish findings from an inability to launch validation. The script checks project files and host tools before any build is needed.
2. For runtime problems, read existing `mayaflux_run.txt` and `data/log/mayaflux_report.log` first. When asked to run the already built project, use `Weave manage <project> --run-report` with `--configuration`, `--executable`, or `--mayaflux-root` as needed. It launches from the project root. For an editor or manual launch, verify the working directory before resolving relative paths.
3. When Weave is unavailable, run the trusted project's `./validate.sh` or `./run-report.sh` on macOS and Linux or `.\validate.bat` or `.\run-report.bat` on Windows. Report the exact failed check, the selected executable or package path, and what the logs establish. A missing model does not establish the cause of an unrelated rendering failure.

Use the user's normal account for project commands. Install MayaFlux, change the CLI or persistent environment, or overwrite project files within the user's requested scope. Quote paths with spaces.
