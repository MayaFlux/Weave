# Project and community workflows

Commands use `Weave` as shorthand for the executable identified in [SKILL.md](../SKILL.md). Quote project and destination paths that contain spaces.

## Create and build a project

Run `Weave new AudioDemo "/path/to/projects"` with an existing parent directory. Without a destination, Weave uses the current directory. The project name starts with a letter or underscore and uses letters, digits, and underscores. Add `--with-lila` for live coding, `--no-vscode` to omit editor files, `--copy-shader-sources` for local shader sources, or `--fetch-assets` for the installed MayaFlux asset list. When Git is available, Weave initializes a new repository and stages the scaffold.

Work in `src/user_project.hpp` and other files under `src/`. `settings()` configures the engine before startup and `compose()` runs once to construct the work. When the task calls for a build, configure and build from the project root. Use a matching preset for both steps.

```sh
cmake --preset release
cmake --build --preset release
```

A `debug` preset also exists. Run `./build/AudioDemo` on Linux or macOS or `.\build\AudioDemo.exe` on Windows from the project root. If the optional asset fetch reported a failure, the created project remains available. Retry in Manage after resolving the error.

## Manage and refresh

- Add Lila or copy shaders with `Weave manage <project> --with-lila` or `--copy-shader-sources`. A customized CMake layout may require manual review. Review same-path shader conflicts before using `--replace-shader-conflicts`. Reconfigure or rebuild after changing project options.
- Preview a refresh with `Weave manage <project> --refresh`. Apply with `--refresh-apply` only within the user's requested scope. Each `--refresh-skip <relative-path>` preserves one file. In the GUI, previewed files start selected, so review each selection. For diagnostics-only refresh, select the platform's validation and run/report scripts and Windows launchers if applicable. Refresh preserves `src/user_project.hpp`, community registrations, and shader sources. Preserve edited `src/main.cpp`, CMake, and editor settings with explicit skips. Weave backs up replaced files under `.weave-refresh-backups/`.
- `Weave manage <project> --fetch-assets` uses the installed MayaFlux asset list and can replace differing project asset files. `--fetch-project-assets <manifest>` uses a supplied list and keeps differing files. Give the CLI an absolute manifest path or resolve it from the CLI's current directory. If top-level help lists `--list-assets`, use `Weave manage <project> --list-assets --tag <tag>` to find IDs. Use repeatable `--asset <id>` with `new` or `manage` to fetch specific entries. For a supplied manifest, include `--fetch-project-assets <manifest>` with the selected IDs.
- For missing models or fonts, compare the reported path with the runtime working directory. Weave's run/report scripts use the project root. For editor launches, inspect the launch configuration. Match the path to the installed `share/MayaFlux/assets/assets.json` and look for a compatible local copy. Copy the complete asset directory to the same relative path, preserving configs and licenses. For SwiftF0 the directory is `data/tensors/swiftf0/`. For fonts, look under `data/fonts/`. The default English phoneme extractor uses both `silero_vad` and `hubert_phoneme_en`.

## Fetch a registered community module

Use `Weave manage <project> terrain_field,audio_tools` or **Add Community Modules**. Weave looks up registered names, checks minimum MayaFlux versions, reuses matching existing module folders, and writes names to `community.cmake`. Rebuild the consumer project afterward.

The module's `community.json` declares assets, host packages, manual installs, and environment requirements. A failed required asset transfer stops registration and can leave the module folder for a retry. Missing optional assets are reported without blocking registration. Weave asks before opening a browser asset and reports the destination or remaining manual action. Read the module README for package declarations, including WinGet sources and vcpkg ports, and for environment changes. Those declarations are handled by the user.

## Create and test a community module

Run `Weave community audio_tools "/path/to/modules" --description "Audio tools" --min-version <version>`. Use a lowercase snake_case name. Choose the minimum MayaFlux version that supports the APIs used. Add `--with-lila` when the module requires it or `--with-gtest` for GoogleTest instead of plain C++ tests.

Keep `community.json`, `audio_tools.cmake`, and `src/` at the module root. Add checks under `test/`. From the module directory, run `cmake --preset release`, `cmake --build --preset release`, then `ctest --preset release`. GoogleTest uses a local package when available and otherwise downloads its pinned source at configure time. For an offline test, use an installed package or supply `-DFETCHCONTENT_SOURCE_DIR_GOOGLETEST=<local-source>`. On Windows, use a GoogleTest build with the matching MSVC DLL runtime.

To test local integration, place the module under a scratch consumer's `community/audio_tools/` and add a line containing `audio_tools` to that consumer's `community.cmake`. Check any required assets and packages before rebuilding. When the user chooses to publish the module, they can publish its repo and submit it to the [community registry](https://github.com/MayaFlux/community-sources-registry). See the [community manifest reference](https://github.com/MayaFlux/Weave/blob/main/docs/community_manifest.md) for declarations and examples.
