# Project and community workflows

Commands use `Weave` as shorthand for the executable described in [SKILL.md](../SKILL.md). Quote project and destination paths that contain spaces.

## First look at a project

1. A Weave project has `src/user_project.hpp`, `cmake/mayaflux.cmake` and `community.cmake`.
2. `Weave assist` shows whether MayaFlux is installed and whether an install is unfinished.
3. `Weave manage <project> --validate`; follow its `[FIX]` lines.
4. Build before changing anything, so later errors are known to be new.

## Add the skill

`Weave assist skill <claude|codex|copilot>` adds it for every project on the machine; `--project <folder>` adds it to one project, to be committed with it. `--with-skill <claude|codex|copilot>` on `Weave new` or `Weave manage` does the same for a project. `--to <folder>` writes to any other skills folder. Locally edited files are kept.

A project's copy is updated by `Weave manage <project> --refresh`. Preview the other template changes and skip unrelated files when the person only wants the skill updated.

## Create and build a project

Run `Weave new AudioDemo "/path/to/projects"` with an existing parent directory. Without a destination, Weave uses the current directory. The project name starts with a letter or underscore and uses letters, digits, and underscores. Add `--with-lila` for live coding, `--no-vscode` to omit editor files, `--copy-shader-sources` for local shader sources, `--fetch-docs` for project-local guides, or `--asset <id>` for selected entries of the installed MayaFlux manifest. `--fetch-assets` fetches the full applicable asset list. When Git is available, Weave initializes a new repository and stages the scaffold.

### Create from a folder

When the person has existing example code, such as an unzipped download, use `Weave new --from <folder> [destination]` or **Start from a folder** on the Create screen instead of copying files by hand. If top-level `Weave --help` does not list `--from`, the installed Weave is older. Copy the files into a new project as above.

An example is a folder with C++ files in `src/`. It may also hold shaders in `shaders/` or `data/shaders/` (not both) and an `assets.json` project asset list at its root. If the chosen folder is one example, Weave makes one project named after the folder, or after `--name <name>`. Otherwise Weave looks up to four folders down and makes one project for each example it finds, each named after its folder. `--name` is refused for several examples.

- Weave reads only C++ sources, shader files and `assets.json`, and reports how many other files it skipped. Build files, scripts and anything else in the folder are not copied.
- It refuses links inside the folder and a destination inside the folder, and it stops a folder of more than 2,000 files or 64 MiB. Names, existing projects and asset lists are all checked before the first project is made, so a refusal creates nothing.
- The asset list is copied into the project as `assets.json`. Weave fetches what it lists unless the person clears **Fetch the assets the examples list** or passes `--no-assets`. Fetch them later with `Weave manage <project> --fetch-project-assets assets.json` from the project folder. `--asset` and `--fetch-assets` still add entries from the installed MayaFlux manifest.
- Read the program before building. A folder's code is the person's to review like any other, and a missing asset is a common reason a created project fails at run time. Compare the paths it reads with the project's `data/` folder.

Work in `src/user_project.hpp` and other files under `src/`. `settings()` configures the engine before startup and `compose()` runs once to construct the work. When the task calls for a build, configure and build from the project root. Use a matching preset for both steps.

A Weave project is an ordinary CMake project:

- `src/user_project.hpp` is where the work starts; every `.cpp` under `src/` is built, so larger work goes in its own files there. `src/main.cpp` is the launcher; leave it alone.
- `data/` holds assets, `data/shaders/` holds GLSL that the project's CMake compiles to `.spv` beside each file, `data/log/` receives logs, and `mayaflux.json` (optional) holds engine settings.
- `cmake/mayaflux.cmake` is the integration (it defines the project root and shader folder for the program); leave it alone unless the task is about it.
- Community modules live in `community/` and are listed in `community.cmake`.

Complete example projects: the guides on mayaflux.org offer each card's programs as a zip (for example `https://mayaflux.org/downloads/examples/musician-examples.zip` and `visual-artist-examples.zip`). Unzip one and run `Weave new --from <folder> <destination>` to get one building project per example. They were written against MayaFlux 0.6 and are a reliable source of idioms.

```sh
cmake --preset release
cmake --build --preset release
```

A `debug` preset also exists. Run `./build/AudioDemo` on Linux or macOS or `.\build\AudioDemo.exe` on Windows from the project root. If the optional asset fetch reported a failure, the created project remains available. Retry in Manage after resolving the error.

## VS Code

- Setup is on by default for `Weave new`: it writes `.vscode/` and installs the C/C++ and CMake Tools extensions into the person's VS Code. `--no-vscode` skips both. For an existing project: `Weave manage <project> --vscode-setup`, which keeps edited files.
- Inside VS Code the CMake presets are off and CMake Tools builds into the same `build/` folder as the presets, Release by default.
- F5 debugs what was built. For breakpoints, choose the Debug variant first.
- A refresh offers the `.vscode` files even to a project created with `--no-vscode`; skip them there.

## Community modules

Add one from the registry with `Weave manage <project> <module>`, or several separated by commas. Weave checks compatibility and registers it in `community.cmake`; it does not review the code, so read it first. Rebuild afterwards. Finding, inspecting and writing modules: [community](../../mayaflux/references/community.md).

## Manage and refresh

These change more than the project or overwrite the person's files; follow your permission settings with the person for them, and say clearly in your reply when you ran one: `Weave install` (changes the machine, may need a password; moving between stable and development needs `--replace-conflict`), `--refresh-apply` (replaces project files with templates; preview with `--refresh` and skip every file holding the person's work), and `--replace-shader-conflicts` (overwrites their shaders of the same name).

- Add Lila or copy shaders with `Weave manage <project> --with-lila` or `--copy-shader-sources`. A customized CMake layout may require manual review. Review same-path shader conflicts before using `--replace-shader-conflicts`. Reconfigure or rebuild after changing project options.
- Preview a refresh with `Weave manage <project> --refresh`. Apply with `--refresh-apply` only within the user's requested scope. Each `--refresh-skip <relative-path>` preserves one file. In the GUI, previewed files start selected, so review each selection. For diagnostics-only refresh, select the platform's validation and run/report scripts and Windows launchers if applicable. Refresh preserves `src/user_project.hpp`, community registrations, and shader sources. Preserve edited `src/main.cpp`, CMake, and editor settings with explicit skips. Weave backs up replaced files under `.weave-refresh-backups/`.
- `Weave manage <project> --fetch-assets` uses the installed MayaFlux asset list and can replace differing project asset files. `--fetch-project-assets <manifest>` uses a supplied list and keeps differing files. Give the CLI an absolute manifest path or resolve it from the CLI's current directory. If top-level help lists `--list-assets`, use `Weave manage <project> --list-assets --tag <tag>` to find IDs. Use repeatable `--asset <id>` with `new` or `manage` to fetch specific entries. For a supplied manifest, include `--fetch-project-assets <manifest>` with the selected IDs.
- For missing models or fonts, compare the reported path with the runtime working directory. Weave's run/report scripts use the project root. For editor launches, inspect the launch configuration. Match the path to the installed `share/MayaFlux/assets/assets.json` and look for a compatible local copy. Copy the complete asset directory to the same relative path, preserving configs and licenses. For SwiftF0 the directory is `data/tensors/swiftf0/`. For fonts, look under `data/fonts/`. The default English phoneme extractor uses both `silero_vad` and `hubert_phoneme_en`.

## Live coding

Enable Lila with `Weave new ... --with-lila` or `Weave manage <project-dir> --with-lila`, then configure and build. That links the live coding host; the program must also start a session in `compose()` and define `MAYAFLUX_LIVE` to expose its objects. [Live coding](../../mayaflux/references/live-coding.md) has the code, the socket and protocol, both editor plugins ([LilaCode](https://github.com/MayaFlux/LilaCode) for VS Code, [lila.nvim](https://github.com/MayaFlux/lila.nvim) for Neovim) and diagnosis.

## Fetch documentation

See [project context and sources](../../mayaflux/references/project-context.md) for the installed and website documentation snapshots, compatibility checks and source lookup.

## Create a community module

Use [community exports](../../mayaflux/references/community-export.md) for the existing registry and module scaffolder workflow, extracting a reusable component from a project, manifest declarations, independent tests and preparation for publishing.
