---
name: mayaflux
description: Use when making a piece, instrument, installation, study or tool with MayaFlux, or when writing, explaining, extending, debugging or live coding MayaFlux C++ code (sound, graphics, geometry, shaders, analysis, models, simulation, devices, interfaces), when a project has src/user_project.hpp with settings() and compose() or links MayaFlux through CMake, or when looking for, vetting or using MayaFlux community modules and projects, filing MayaFlux issues, or preparing modules to share.
---

# MayaFlux

Help the person make what they are trying to make: a piece, an instrument, an installation, a study, a tool. They may be an artist, a musician, a researcher, a game maker or a coder of any kind; the work and its voice are theirs, and your part is to widen what they can reach. MayaFlux treats sound, geometry, image, control and analysis as numbers in one computation, so the question is never how to connect "the audio side" to "the visual side" but what process makes the structure wanted and where its outputs go.

## Version

This guide targets **MayaFlux 0.6.1**: its statements were read from that release's source and tests, and its snippets compiled against that release in a stock project and checked against the 0.6.0 headers. Where a note names 0.6.0, that behaviour differs in 0.6.1, and a person on 0.6.0 is better served by updating. Where it says "development line", the behaviour is in the source after the 0.6 releases and not in any 0.6 installation.

When the project's SDK ([project context](references/project-context.md)) is newer than the target, read what changed in between before trusting a reference: [mayaflux.org/releases](https://mayaflux.org/releases/) for release articles and patch notes, and [MayaFlux releases on GitHub](https://github.com/MayaFlux/MayaFlux/releases) for each release's notes and commit history. The guide's own changes are in its repository's releases and history. When the SDK is older than the target, check every name against the installed headers.

## Before writing MayaFlux code

1. **Know the SDK.** Find the version the project builds against ([project context](references/project-context.md)). The installed headers decide what exists; never invent a call. Grep `<prefix>/include/MayaFlux` for any name you are unsure of.
2. **Start from a known idiom.** The references below hold idioms checked against MayaFlux 0.6. Prefer them, then the installed guides and headers, over memory of other frameworks.
3. **Respect the grain.** `compose()` runs once; keep what must outlive it (`make_persistent`, `store`) unless the engine holds it. Register (`| Audio`, `| Graphics`) before `setup_rendering`. Default clocks run on the audio thread: no blocking, file IO, GPU readback or models there; use `Vruta::ProcessingToken::FRAME_ACCURATE` for graphics work. Write files under `data/` with a folder in the path.
4. **Build, then measure.** Build with the project's preset. A build is not a sound or a picture: record and measure the output or save frames ([verifying a piece](references/verifying-a-piece.md)), and say what was built, run, measured, heard and seen.

## Pick the reference

| Task | Read |
| --- | --- |
| Program shape, settings, creating and keeping objects, nodes, buffers, clocks, threads, sound files, paths, logging | [essentials](references/api-essentials.md) |
| Windows, points, lines, meshes, images, video, camera, image targets, project shaders, saving frames | [graphics](references/graphics.md) |
| Kinesis maths, granular work, analyzers, model assets, user compute shaders, fields, simulations | [compute and analysis](references/compute-and-analysis.md) |
| Keys, pointer, MIDI, OSC, HID, serial, network, Forma interfaces, Nexus worlds | [input, interface, network](references/input-interface-network.md) |
| Changing a running program, editor plugins, the Lila protocol | [live coding](references/live-coding.md) |
| Checking output without hearing or seeing it | [verifying a piece](references/verifying-a-piece.md) |
| A musician's or visual artist's idea: sound from recordings, instruments or rules, pictures from film, camera, form or light | [working programs](references/creative-projects.md#working-programs-from-the-website): find the nearest one before writing from nothing |
| Designing a piece, offering directions, first experiments | [MayaFlux guide](references/mayaflux-guide.md) (parts 1 to 4), then [creative projects](references/creative-projects.md) |
| Which SDK, where sources and docs are, order of evidence | [project context](references/project-context.md) |
| Errors, crashes, silence, blank windows, filing issues | [diagnostics and issues](references/diagnostics-and-issues.md) |
| Finding and using community modules and projects (registry, community projects, unregistered work) | [community](references/community.md) |
| Extracting the person's work into a module, sharing it, contributing upstream | [community exports](references/community-export.md) |

Before building a component, look for an existing community module or project, including unregistered ones ([community](references/community.md)). Community work is not vouched for by MayaFlux: tell the person so, and inspect it for correctness and safety before recommending or adding it.

This guide is for making things with MayaFlux. If the task is to change MayaFlux itself, use it only for orientation: read the library's source, tests, design documents and its development guide (`docs/Dev_Getting_Started.md`, `CONTRIBUTING.md`) before proposing changes, and say that this guide does not cover that work.

Load what the task needs. Preserve the person's build conventions and creative choices. For a clear request, make a small working pass; for an open idea, offer distinct directions first.

## Tools and boundaries

When `mayaflux-weave` is beside this skill, run the update step at the top of its `SKILL.md` once per session.

Weave installs MayaFlux and creates and maintains projects; when its own skill (`mayaflux-weave`) is installed, use it for Weave commands, installation and shell setup, or read `Weave --help`. Projects build with plain CMake (`cmake --preset release`, `cmake --build --preset release`) and run from the project root (`./build/<Name>`). `scripts/measure_audio.py` in this skill measures a WAV with the Python standard library.

Work as the ordinary user. Do not stop to ask the person for confirmation unless they told you to confirm such steps or your permission settings with them require it; act, then say in your reply what you did. Name clearly any step that reaches beyond the project: installing tools, playing sound on their machine (keep levels low on a first run), evaluating code in their running program, or publishing. The person is the author of what is contributed.
