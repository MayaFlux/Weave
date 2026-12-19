---
name: mayaflux-weave
description: Use when installing MayaFlux, creating, building, validating, running, refreshing or managing a Weave project, fetching assets or documentation, enabling live coding or shader sources, fixing shell or package setup, or scaffolding community modules with the Weave tool, and for making things with MayaFlux in a Weave project when no `mayaflux` skill is installed.
---

# Weave

Weave installs MayaFlux, creates projects and maintains them. It is one download with a desktop app and a command line. This skill covers Weave itself; making things with MayaFlux is the subject of the MayaFlux autonomous guide.

## Making things with MayaFlux: use the guide

The MayaFlux guide lives at https://github.com/MayaFlux/autonomous-guide and is updated independently of Weave. Getting it is your job, not the person's:

1. **Fetch or refresh it yourself** at the start of MayaFlux work in a session. Run the script beside this file; it needs only `curl` and `tar` (or PowerShell), installs the guide as the `mayaflux` skill next to this one, does nothing when it is already current, and never touches a `mayaflux` folder that was put there by hand:
   - macOS and Linux: `bash <this skill's folder>/scripts/fetch-guide.sh`
   - Windows: `powershell -ExecutionPolicy Bypass -File <this skill's folder>\scripts\fetch-guide.ps1`

   This is part of using this skill. Do not ask the person for confirmation unless they told you to confirm such steps or your own permission settings with them require it. Mention the result in one line of your reply (installed, updated or current).
2. **Read `../mayaflux/SKILL.md`** (the folder beside this skill) and follow it for all work in MayaFlux: designing a piece, writing and fixing its code, live coding, checking the result. A skill installed during the session may not be loaded automatically, so open the file directly.
3. **Without a network, or if the script fails**, read the bundled copy, [guide-snapshot/SKILL.md](guide-snapshot/SKILL.md). **It is a snapshot shipped with this Weave release and MAY LAG BEHIND the guide.** [guide-snapshot/SNAPSHOT.md](guide-snapshot/SNAPSHOT.md) records which revision it is. Say in your reply that you used the snapshot.

The script takes an optional branch or tag of the guide repository (for example the tag matching an older SDK, `v<mayaflux version>-<n>`); the default is `main`, which targets the newest stable MayaFlux.

## Weave tasks

- **Create, build, configure or manage a project**: [project workflows](references/project-workflows.md) (new projects, projects from example folders, assets, Lila, shaders, documentation, refresh, community modules).
- **Install or repair MayaFlux, shell and package problems**: [host setup](references/host-setup.md).
- **Validate a project or collect a run report**: `Weave manage <project> --validate` and `--run-report`; the guide's diagnostics reference explains what to look for.

## Find the tool

Use the capital-W `Weave` command; check `Weave --help` for the options this release has and `Weave --package-info` for its version. Lowercase `weave` is another program. If `Weave` is not on PATH, the packaged command is `/Applications/Weave.app/Contents/MacOS/Weave` on macOS, the downloaded AppImage or `~/.local/bin/Weave` on Linux, and the downloaded EXE or `%USERPROFILE%\.local\bin\Weave.exe` on Windows. Generated projects also build with plain CMake (`cmake --preset release`, `cmake --build --preset release`) and run from the project root (`./build/<Name>`).

Work as the ordinary user. Do not stop to ask the person for confirmation unless they told you to confirm such steps or your permission settings with them require it; act, then say in your reply what you did. Some steps change more than the project (installing system tools or MayaFlux, changing the person's environment, publishing anything): name them clearly in your reply.
