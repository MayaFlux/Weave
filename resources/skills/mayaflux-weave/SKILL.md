---
name: mayaflux-weave
description: Use for anything involving Weave or MayaFlux, including when an install fails, setting up or diagnosing a machine, creating, building, running or refreshing a Weave project, community modules, VS Code, live coding, and making things with MayaFlux.
---

# Weave

Weave installs MayaFlux, creates projects and maintains them. It is one download with a desktop app and a command line. This skill covers Weave. Making things with MayaFlux is the subject of the `mayaflux` skill beside this one.

## Start here

1. **Something failed or looks wrong on this machine:** run `"@WEAVE@" assist`. It says whether MayaFlux is installed, where the last install stopped, where the log is and what to run next. `"@WEAVE@" assist report` adds the end of the log. Then use [host setup](references/host-setup.md) for that step.
2. **Once per session:** run `"@WEAVE@" assist skill --update`. It brings the copies of these two skills in the home folder up to date and changes nothing when offline. A copy inside a project changes only through `Weave manage <project> --refresh`.
3. **Making something with MayaFlux** (a piece, an instrument, a tool, its code): read [the MayaFlux skill](../mayaflux/SKILL.md) and follow it.

In PowerShell, put `&` in front of a quoted path.

## Weave tasks

- **Create, build, configure or manage a project**, including VS Code, assets, live coding, shaders, refresh and community modules: [project workflows](references/project-workflows.md).
- **Install or repair MayaFlux, shell and package problems:** [host setup](references/host-setup.md).
- **Check a project or collect a run report:** `Weave manage <project> --validate` and `--run-report`.

## Find the tool

The command is `Weave`, with a capital W; lowercase `weave` is another program. `Weave --help` lists the options this release has and `Weave --package-info` gives its version. A terminal opened before CLI setup does not have it on `PATH`, so use a full path then: `/Applications/Weave.app/Contents/MacOS/Weave` on macOS, the downloaded AppImage or `~/.local/bin/Weave` on Linux, the downloaded EXE or `%USERPROFILE%\.local\bin\Weave.exe` on Windows. Generated projects also build with plain CMake (`cmake --preset release`, `cmake --build --preset release`) and run from the project root (`./build/<Name>`).

## Working with the person

Work as their ordinary user. `Weave install` needs them: a password on Linux, Apple's installer windows on macOS, the administrator prompt on Windows. Give them the command to run, then read the log. Name clearly any other step that reaches beyond the project: installing tools, changing their environment, publishing anything.
