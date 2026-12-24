# Weave

**Installer and project tool for [MayaFlux](https://github.com/MayaFlux/MayaFlux).**

Weave installs MayaFlux, creates CMake projects, and helps you maintain projects and community modules. Use the desktop app or the standalone CLI.

Much of Weave is there to make the first steps frictionless for people who are new to C++ and its tooling, whether they come from creative and modular tools or from science, machine learning and Python. If you already work with package managers and CMake, use Weave from the command line as your project harness and skip the hand-holding: see [Weave for experienced developers](docs/advanced.md).

## Download

Get the package for your platform from [Releases](https://github.com/MayaFlux/Weave/releases).

| Platform | Package | Requirements |
| --- | --- | --- |
| Windows | EXE | x64, Windows 10 22H2 (build 19045) or later |
| macOS | DMG | Apple Silicon, macOS 26 or later |
| Linux | AppImage | x86_64, glibc 2.43 or later, FUSE |

- **Windows:** download and open the Windows x64 EXE. Launch normally; Weave requests administrator consent only when installing host software.
- **macOS:** open the DMG and drag **Weave.app** to Applications. Weave does not run from the disk image itself. If Gatekeeper blocks the downloaded app, approve it through **System Settings > Privacy & Security > Open Anyway**.
- **Linux:** install your distribution's FUSE support if it is missing. In your file manager, open the AppImage's **Properties > Permissions**, enable **Allow executing file as program** (the wording varies by desktop), then open it. If it is already executable, just open it. From a terminal, you can instead run:

  ```sh
  chmod +x Weave-linux.AppImage
  ./Weave-linux.AppImage
  ```

Each download includes the executable, templates, and resources needed to run Weave. Your operating system supplies the display and graphics driver. Building generated projects requires MayaFlux, CMake, Ninja, and a C++ compiler.

## Install MayaFlux

Open Weave and choose **Install MayaFlux**, then select **Stable** or **Development**. Weave checks your system, installs MayaFlux and its build dependencies, and configures the environment where needed.

On a Mac without Apple's Command Line Tools, Weave asks first, then opens Apple's own installer. The download comes from Apple and its progress shows in Apple's window. Weave waits and carries on when it finishes; closing that window cancels. `Weave install` does the same from the command line.

**Make the Weave CLI available in new terminals** is selected by default. Leave it selected to use the `Weave` command after installation, then open a new terminal. Uncheck it to leave your existing CLI setup untouched. You can also run `Weave install-cli` separately.

To update MayaFlux, run installation again for your chosen stream. Development installs check build freshness and can reuse a recent, verified installation. Switching between Stable and Development requires confirmation before replacement.

Installation uses winget on Windows, Homebrew on macOS, and your distribution's package manager on supported Linux distributions. Follow any authorization prompts and restart your terminal or Windows if requested. Weave asks before replacing another MayaFlux edition. If installation fails, review the reported error and retry; project operations remain available.

On Windows, setup and project validation offer driver update advice when the Windows inventory identifies a single graphics adapter and Weave has a verified version cutoff. Advice includes a download link, remains visible when installation finishes or fails, and does not block setup or validation. Project validation lists installed adapters and driver versions in its Graphics section. For an existing project, use **Refresh Project Files** to update its copy of `validate.ps1`.

## Create a project

Choose **Projects > Create Project**, enter a name, and select an existing destination folder. You can enable live coding with Lila, set up VS Code, copy installed MayaFlux shader sources, and choose assets from the installed MayaFlux manifest. The picker can show the full list or just the entries with a selected tag. It keeps your selections while you browse other tags. Weave places verified files under the project's `data/` directory. If fetching fails, Weave keeps the project and shows how to retry from Manage Project. From the CLI, use `Weave new <name> [destination] --asset <id>` for a specific asset. Repeat `--asset` to fetch more, or use `--fetch-assets` for the full list.

**VS Code setup** is on by default. It installs the C/C++ and CMake Tools extensions from Microsoft's marketplace and adds project settings so that CMake Tools configures the project without asking anything. Build and run it from the play button in the bottom bar, or press F5 to run it with the debugger attached. For an existing project, choose **VS Code Setup** in Manage Project, or run `Weave manage <project-dir> --vscode-setup`. From the CLI, `Weave new` does this unless you pass `--no-vscode`.

### Create from a folder

To start from existing code, such as an unzipped download of examples, use **Start from a folder** on the Create screen, or `Weave new --from <folder> [destination]`. An example is a folder with C++ files in `src/`. It may also have shaders in `shaders/` or `data/shaders/` (not both) and an `assets.json` project asset list at its root. If the folder you choose is an example, Weave makes one project from it, named after the folder, or after the name you give (`--name` on the CLI). Otherwise Weave looks for examples up to four folders down and makes a project for each, named after its folder.

Weave reads only C++ sources, shader files and `assets.json`, and copies them into a normal new project. Build files, scripts and anything else in the folder are left alone, and the count of skipped files is reported. Links inside the folder are refused, the destination cannot be inside the folder, a folder may hold at most 2,000 files and 64 MiB, and every name and asset list is checked before the first project is made, so a problem creates nothing. The asset list is copied to the project as `assets.json`. Weave fetches what it lists unless you clear **Fetch the assets the examples list** or pass `--no-assets`; fetch them later with `Weave manage <project> --fetch-project-assets assets.json`. `--asset` and `--fetch-assets` still add assets from the installed MayaFlux list.

Your project is an ordinary CMake directory. Write your code in `src/user_project.hpp`:

- `settings()` configures the engine before it starts.
- `compose()` builds your audio and visual processing graph.

Configure and build from the project folder:

```sh
cmake --preset release
cmake --build --preset release
```

Run `./build/YourProject` on Linux and macOS, or `.\build\YourProject.exe` on Windows. A `debug` preset is also included. You can open the folder in your preferred CMake-capable editor or IDE and edit `CMakeLists.txt` as your project grows.

For live coding, enable **Live coding (Lila)** when creating the project, then connect [LilaCode](https://github.com/MayaFlux/LilaCode) for VS Code or [lila.nvim](https://github.com/MayaFlux/lila.nvim) for Neovim.

## Manage a project

Choose **Projects > Manage Project**, then select the project folder containing `CMakeLists.txt`. All Manage actions use that selected project.

### Add project options

Select **Add Lila live coding**, **Copy MayaFlux shader sources**, or both, then choose **Apply Selected Options**. Use the asset picker in the **Fetch Project Assets** section to download installed MayaFlux assets. Weave skips options already applied, identical shader files, and assets that match their SHA-256. Fetching assets replaces files that differ with the versions declared by the installed MayaFlux. From the CLI, use `Weave manage <project-dir> --list-assets --tag <tag>` to find asset IDs. Use `--asset <id>` to fetch specific entries or `--fetch-assets` to fetch the full list. If shader files differ, review the conflicts before choosing whether to keep or replace them. Customized Lila CMake layouts that cannot be identified safely are reported for manual review. Rebuild after changing project options.

### Fetch project assets

In **Fetch Project Assets**, browse the installed MayaFlux list or choose a project manifest JSON file. If you type a manifest path, choose **Load asset list**. Use the tag filter to narrow the displayed rows, then download your selection or the full list. The file uses MayaFlux's `schema_version: 1` asset-list format, with an `assets` array like the installed MayaFlux `assets.json`. Weave validates the list and fetches its HTTPS or pinned-Git files into the selected project's `data/` directory. Files with matching declared hashes are skipped; differing files are kept and reported. Existing files without a declared hash are treated as present. A required download failure can be retried with the same manifest. In the GUI, a relative manifest path is resolved from the selected project folder.

The CLI equivalent is `Weave manage <project-dir> --fetch-project-assets <manifest.json>`. Add repeatable `--asset <id>` to fetch specific entries. To browse that manifest, add `--list-assets` and optionally `--tag <tag>` and leave off the download options. The CLI resolves a relative manifest path from its current directory. This command does not use the installed MayaFlux asset list. For the asset fields and an example, see [Downloadable assets](docs/community_manifest.md#downloadable-assets); a project asset file wraps those entries in `{ "schema_version": 1, "assets": [...] }` and uses the project `data/` destination.

To reuse assets from a compatible project, copy the needed folders under `data/tensors/` or `data/fonts/` to the same relative paths. Copy the complete asset folder so companion files and licenses travel with it. If a runtime report names a missing file, match its destination in the manifest to an asset ID. For example, the default English phoneme extractor uses both Silero and HuBERT. Fetch them with `Weave manage <project-dir> --asset silero_vad --asset hubert_phoneme_en`.

### Validate the project

Choose **Validate Project** to check the project files, MayaFlux installation, tools, and environment. Read the diagnostics and copy the selectable output when asking for help. Follow any `[FIX]` instructions, then use **Retry**. **Cancel** stops an active check.

Validation does not build or run the project. Driver update advice and other informational messages do not by themselves make validation fail.

### Run and collect a report

Build your project first, then choose **Run & Report**. Leave the optional fields empty for automatic executable and MayaFlux discovery. If multiple builds exist, select a configuration or choose an executable explicitly. Select a MayaFlux installation folder if the project uses a different installation from your current environment.

Reproduce the problem while Weave displays the application's output. Choose **Stop and collect** to request a normal shutdown and finish collecting diagnostics, or close the application normally. If the application does not respond, use **Force stop**; a forced termination may leave its report incomplete.

Weave shows the paths of the reports that were created. Save or attach `mayaflux_run.txt` and, when available, `data/log/mayaflux_report.log`. Previous reports are saved with a `.previous-…` suffix before another run.

If **Stop and collect** is unavailable for an older project, refresh its run/report script as described below. Force stop remains available.

### Refresh project files

Choose **Refresh Project Files** to compare the project with the templates in your current Weave download. Review the list before applying: all listed files start selected. **Uncheck files containing your own code or settings, including `src/main.cpp`, if you want to keep them.** `src/user_project.hpp` is excluded from refresh, even when missing. To update only diagnostics, leave just the validation and run/report scripts and their Windows launchers selected.

Selected existing files are backed up under `.weave-refresh-backups/` before replacement. Community module registrations and shader sources are preserved. From the CLI, use `Weave manage <project-dir> --refresh` to preview, or `--refresh-apply` to apply; repeat `--refresh-skip <relative-path>` for each file you want to keep.

### Fetch MayaFlux docs

Select **Fetch MayaFlux docs** when creating a project, or choose **Fetch Docs** under **Project Files** in Manage Project. The CLI uses the same option for both:

```sh
Weave new AudioDemo /path/to/projects --fetch-docs
Weave manage /path/to/AudioDemo --fetch-docs
```

Read the installed guides and their local assets under `docs/installed/`. Weave checks the project's standard `build/CMakeCache.txt` for its MayaFlux package, then uses installation discovery for an unconfigured project. Check the snapshot's `.weave-docs.json` for the installed version when known.

The curated website Markdown is under `docs/website/`. Its `llms.txt` index lists releases, Foundations, and Starting as a Musician. Match a page's compatibility or release label to the SDK in use. Run Fetch Docs again to refresh these generated snapshots. If a source fails, Weave keeps its previous snapshot and reports the outcome for each source.


## Community modules

### Add modules to a project

Choose **Projects > Manage Project**, select your project folder, and enter one or more module names under **Add Community Modules**. Weave looks them up in the [community registry](https://github.com/MayaFlux/community-sources-registry), checks their MayaFlux requirements, downloads them into `community/`, and registers them in `community.cmake`. Rebuild your project afterward.

Existing module folders are checked and reused without replacing their contents. A module's unified `assets` list may fetch verified files from HTTPS or a pinned Git commit, or request a browser handoff. Weave asks before each browser launch. Complete any required steps in the browser and place downloaded files at the destination shown by Weave. You can decline and open the reported link later; module registration continues, but those actions remain pending. Weave does not wait for downloads or verify that browser actions are complete.

A module's `community.json` may also declare packages, manual installations, and environment settings. Weave validates those declarations but leaves their setup to you. A failed required asset download leaves the module folder in place for retry and prevents registration. A differing existing asset file is preserved and reported while registration proceeds.

### Create a module

Choose **Projects > Create Community Module**. Enter a snake_case name, description, minimum MayaFlux version, and whether the module needs Lila. Weave creates the source folder, CMake configuration, `community.json`, and a test project. The test project uses plain C++ by default. Select **Use GoogleTest for module tests** for named tests and assertions, or add `--with-gtest` to the CLI command.

The GoogleTest choice uses an installed GTest package when available. Otherwise CMake downloads the pinned 1.18.0 release during configuration. An offline build needs an installed GTest package or a local source directory passed as `-DFETCHCONTENT_SOURCE_DIR_GOOGLETEST=<path>` when configuring. This choice affects the module's standalone tests, not the module when another project uses it.

Build and test from the generated module folder:

```sh
cmake --preset release
cmake --build --preset release
ctest --preset release
```

See the [community manifest contract](docs/community_manifest.md) for the supported metadata and dependency declarations. To share a module, publish its repository and submit it to the community registry.

## Command line

The same download provides a CLI without opening the desktop app. The command is **`Weave` with a capital W**. Run `Weave --help` to see all options and `Weave --license` to read the license.

If the command is not on PATH, use the executable's full path. For example, run `.\Weave-windows.exe --help` on Windows, `/Applications/Weave.app/Contents/MacOS/Weave --help` on macOS, or `./Weave-linux.AppImage --help` on Linux. CI artifact filenames also include the version and architecture; use the filename you downloaded.

Run `Weave install-cli` to make the command available in new terminals. Windows installs it under `%USERPROFILE%\.local\bin`; Linux uses `~/.local/bin`; macOS uses the executable inside `/Applications/Weave.app`. Restart your terminal afterward. `Weave install stable --no-cli` installs MayaFlux without setting up CLI access.

Examples below use `Weave` as shorthand for that executable:

```sh
Weave new AudioDemo /path/to/projects --with-lila
Weave new AudioDemo /path/to/projects --with-skill codex
Weave new --from /path/to/unzipped/examples /path/to/projects
Weave new --from /path/to/one_example /path/to/projects --name Sketch --no-assets
Weave manage /path/to/AudioDemo --with-skill claude
Weave assist
Weave assist skill claude
Weave community audio_tools /path/to/modules --description "Audio helpers" --with-gtest
Weave manage /path/to/AudioDemo terrain_field,audio_tools
Weave manage /path/to/AudioDemo --with-lila --copy-shader-sources
Weave manage /path/to/AudioDemo --list-assets --tag pitch
Weave manage /path/to/AudioDemo --asset swiftf0
Weave manage /path/to/AudioDemo --copy-shader-sources --replace-shader-conflicts
Weave manage /path/to/AudioDemo --validate
Weave manage /path/to/AudioDemo --run-report --configuration Release
Weave manage /path/to/AudioDemo --run-report --executable "/path with spaces/AudioDemo"
Weave manage /path/to/AudioDemo --refresh
Weave install stable
Weave install-cli
Weave install development --replace-conflict
```

### The skill

Weave carries a skill for using Weave and MayaFlux, readable by Claude Code, Codex, Copilot and others that read `SKILL.md` skills.

```sh
Weave assist skill claude                     # or codex, or copilot
Weave assist skill codex --project .          # this project only
Weave assist skill --to /path/to/skills       # any other skills folder
Weave assist skill --update
```

The first form covers every project on the machine: `~/.claude/skills` for Claude (`CLAUDE_CONFIG_DIR` is honoured), `~/.agents/skills` for Codex and Copilot. It works before MayaFlux is installed and offline. It writes `mayaflux-weave` and the [MayaFlux guide](https://github.com/MayaFlux/autonomous-guide) as `mayaflux`. Weave keeps those copies current on later runs, checking for a newer guide at most once a day, and leaves any file you edited as it is.

`--with-skill <name>` on `new` or `manage` puts the same skill inside a project, to be committed with it. Project copies change only through **Refresh Project Files** or `Weave manage <project> --refresh`.

Quote paths containing spaces. When a community module requests a browser action, the CLI prompts for confirmation; answer `y` to open the link. A declined action is reported for manual completion.

## Diagnostics and bug reports

### A failed install

Weave sets up its command line before anything else, so it is there when an install fails. Every install is logged:

| OS | Install log |
| --- | --- |
| Windows | `%LOCALAPPDATA%\weave_install.log` |
| macOS | `~/Library/Logs/Weave/install.log` |
| Linux | `~/.local/state/weave/install.log`, under `XDG_STATE_HOME` if set |

`Weave assist` says where the install stopped and what to do next; `Weave assist report` adds the end of the log, for a bug report or for whoever is helping. In the app, a failed install offers **Copy report** and **Open log**.

### A project

Generated projects include scripts for checking the project and collecting a report:

| Task | Linux and macOS | Windows |
| --- | --- | --- |
| Check project and installation | `./validate.sh` | `.\validate.bat` |
| Run a built project and collect logs | `./run-report.sh` | `.\run-report.bat` |

Run these from the project folder. Build the project before using `run-report`, reproduce the problem, then stop the application normally. **Stop and collect** and **Force stop** are controls in Weave's GUI. The Windows `.bat` launchers call the accompanying PowerShell scripts.

For validation problems, copy the complete diagnostic output. For runtime problems, attach `mayaflux_run.txt` and `data/log/mayaflux_report.log` if it was created. A failed or forced run may produce only the console log. These scripts can be used without keeping Weave open.

Report Weave problems through [Issues](https://github.com/MayaFlux/Weave/issues). For project runtime problems, use the [MayaFlux issue templates](https://github.com/MayaFlux/MayaFlux/issues/new/choose).

## Development

To build or contribute to Weave itself, see the [development guide](docs/develop.md).

## License

GNU General Public License v3.0. See [LICENSE.txt](LICENSE.txt).
