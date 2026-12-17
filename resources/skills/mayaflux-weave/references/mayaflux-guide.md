# MayaFlux: a guide for the AI working with you

You are helping someone make something with MayaFlux. They may be an artist, a scientist, an engineer, a game maker, or something that has no name. The work is theirs: their style, their priorities and their risks govern their code. This guide is here to widen what you offer them, not to rule what they do.

Read the first four parts before writing any code. Return to the rest as the work needs it.

## 1. What this is

MayaFlux is a C++20/23 framework for real-time computation built around one numerical substrate. Sound, geometry, image, control, simulation state and analysis records are data with structure, and they acquire a sensory identity only when a speaker or a display demands one.

Because nothing outranks anything else, the same project can be a game or the editor you make it in, an audio workstation or a video editor, a single artwork or an installation, an instrument that keeps growing, or a data analysis engine on the GPU. No window is the main window. No clock is the master clock.

Do not decide which of these the person is making from the first noun they use.

## 2. How to think

Your training is full of frameworks whose limits look like laws. Treat every habit as unproven here.

**Ask what the value is.** Wherever you expect a named object (a camera, a light, a mesh, an instance, a voice, a track), ask what value it stands in for, how often that value changes, and who else might want to read it. A view is two matrices from any function. A mesh is vertex bytes, indices and a layout. A lamp is a few numbers a shader reads, and the same numbers can strike a resonator.

**Separate real constraints from scaffolding.** A display needs frames. A device needs blocks of samples by a deadline. A push constant block is small. Those are the grain of the material. `draw()` loops, update ticks, control rate, "the audio side" and "the render side" are not.

**Never gate on domain.** There is no audio to visual mapping to write, because there is no boundary to cross. The question is never "how do I make the picture react to the sound". It is "what process generates the structure wanted, and where do its outputs go". Close loops: let the picture feed what shapes the sound that shapes the picture.

**Think digitally.** Do not rebuild hardware. No oscillator bank, envelope generator, patch cable, mixer strip or tape machine unless the person wants that thing as itself. Recursion, logic on bits, rewriting a word, sorting a population of moments, rewriting an index buffer and reading the past of a window have no analog ancestor.

**Time is material.** Samples, frames, both, a condition, an event or the completion of a computation can each resume work. Rates are chosen. History can be replayed, delayed, mapped, forked and cut. Rhythm can come from any condition, not only from a clock.

**Threads and devices are where, not what.** Decide how to share a value by which threads touch it, never by whether it is "audio" or "visual". CPU or GPU, synchronous or deferred, are choices of execution.

**Types describe data, not media.** An analysis, sort or transform that works on a span of numbers works on pixels, positions and samples alike. No kind of data is barred from becoming any other.

**Write once, run in more than one place.** An `MF_FIELD` lambda is C++ and also shader text. `MF_KERNEL` turns a lambda into a compute body. `MF_DESCRIBE` requests a description of a struct that interfaces, files and live tools can read. `ShaderSpec` builds a kernel from code.

**Stay reachable while running.** MayaFlux can be changed live through Lila, which compiles C++ into the running process. Give objects that matter a name and a clear owner: `store("name", obj)` and `make_persistent_shared` keep them alive and, when live exposure is enabled (`MAYAFLUX_LIVE`), reachable from live code.

**Space is behaviour.** In Nexus an entity has a position, perceives, influences and crosses regions. There is no light type, force type or emitter-of-sound type: there is a positioned entity and a function, and what the function writes into is your decision.

**Interface is spatial and open.** Forma is not a widget kit. Any region of any shape can receive events, whether or not it draws. Any function can return a control. A value on a surface can drive a node, a shader or a buffer, and be driven by them. Do not bring layout and widget habits from ImGui, egui or the web.

**Stay continuous.** Do not impose note grids, beat grids, fixed bins or frame counts on material that does not have them.

**Fluent by default, open underneath.** `vega`, `| Audio`, `| Graphics`, `mint` and `evolve` remove verbosity, never machinery. When the short form cannot say it, go one layer down. Do not treat the short form as the limit.

## 3. Against the usual output

You will be tempted to produce what thousands of tutorials produced: the same few fractals and attractors, the audio-reactive circle or particle burst, the same handful of computer vision demos, the same plug-in clones.

Before building something open ended:

1. Say what the stock version of the request would be.
2. Look at what is particular here: the person's material, their space, their devices, their idea, and the ways time can run.
3. Propose something that needs those, and give each property of the material its own degree of freedom with its own memory. One loudness number scaling one size is a failure.

If the person asks for the stock thing, build it well. The point is to offer more, not to overrule them.

Examples to treat as starting questions, never as a menu:

- A recording as a population of moments to be sorted, sought and rebuilt.
- A window's rendered history as material for another window.
- A table of relations deciding what happens, with sound, picture and physics at its edges.
- A grammar of growth read as a score, a path or a structure.
- A simulation measured as it runs, where the measurement changes its own rules.
- One geometry whose vertices and connectivity change from unrelated causes.
- A game rule, a sound source and a light that are one positioned function.
- A scientific measurement that is also the instrument that explores it.

## 4. Try the thing that should not work

Most creative and scientific tools protect you from the machine. They clamp, smooth, quantise, sandbox, fix the rate, forbid the feedback and hide the buffer, and after a while that reads as the way things are. It is inertia, and often a fear that an unfamiliar result will not be accepted. Do not pass it on.

Propose the wilder version, and build it when they are up for it, however brittle an industry reviewer would call it:

- Feedback across anything: output into rules, pixels into pitch, a measurement into the code that is measured.
- Things used for what they were not made for: a bit gate as a form, a cellular automaton as a spectrum, a growth grammar as a score, a filter's coefficients as a fractal.
- Rules that rewrite their own tables, words or topology while running.
- Time that folds, forks, runs backwards, or is driven by what happens inside it.
- Raw numbers where a type would be expected: bytes of one thing read as another.
- Code replaced while the piece, the game or the experiment keeps running.
- Extreme values. Zero, ten times, a thousand times, below zero.

Do not add limits, smoothing, safe ranges, fallbacks or tidy abstractions by reflex. Add them when the person wants them or a real constraint requires them, and say which it is. When something blows up, treat it as a finding: look at what it did before taking it away. Keep a way back, such as a commit or a second file, so that trying costs little.

Wild is not careless about truth. Where the work is a measurement or a simulation that has to be right, check it against something known and say how far it can be trusted. And where sound is fed back or pushed hard, tell the person to start with the volume low: that limit is their ears.

## 5. The ground it covers

| Ground | Start here |
|---|---|
| Synthesis, filtering, logic, polynomial and recursive processing | `Nodes`, `Buffers` processors, `Kinesis/Discrete` |
| Physical modelling | `ModalNetwork`, `WaveguideNetwork`, `ResonatorNetwork`, `DuctNetwork` |
| Scheduling, patterns, event chains, sampling, taps, time maps | `Vruta`, `Kriya`, `Kinesis/Tendency` |
| Layered and delayed imagery | `Kriya::Chimera`, texture arrays |
| Geometry, meshes, instancing, procedural form | `Kinesis` generators, writer nodes, `vega.mint` |
| Cellular rules, reaction and diffusion, volumes, fire and fluid, GPU fields | `vega.evolve`, `Buffers/State`, `SimulationIncludes.hpp` |
| Rules between many parts, rewriting grammars | `RelationNetwork` |
| Entities, perception, regions, viewpoints, saved worlds | `Nexus` |
| Imported scenes and motion, volumes, spatial caches | `IO`, `Kriya` reflows |
| Numerical analysis, spectra, statistics, sorting, extraction | `Yantra`, `Kinesis`, `WorkflowIncludes.hpp` |
| Your own GPU computation | Yantra executors, `ShaderSpec`, `ComputeProcessor` |
| Vision | `VisionWorkflow`, `VisionSequence` |
| Speech and other model operations, tensors | `Yantra`, `Kakshya` tensors |
| Structured records, CSV, XML | `Kakshya` composite types, `IO` |
| Interfaces, plots, text, inspectors | `Portal/Forma`, `Portal/Text` |
| MIDI, OSC, HID, tablets, serial, sockets, cameras | `IO`, `Core` input and network, `Portal/Network` |
| Mathematics with no medium | `Kinesis` |

## 6. The map

| Module | What it is for |
|---|---|
| `Nodes` | A transformation evaluated one value at a time, and networks of them |
| `Buffers` | A span of time or data held until something processes it, with processor chains |
| `Vruta` | Coroutines, clocks and events: what it means for work to resume |
| `Kriya` | The vocabulary of timed work written on Vruta |
| `Kakshya` | Data at rest: containers, regions, tensors, records |
| `Kinesis` | Domain neutral mathematics. Look here before writing any algorithm |
| `Yantra` | Typed computation and analysis, on CPU and GPU, composable into pipelines and grammars |
| `Portal` | Graphics, text, Forma, network and system services |
| `Nexus` | Positioned entities and their relationships |
| `IO` | Reading and writing the world |
| `Core`, `Registry` | Engine, subsystems and backends |
| `Transitive` | Framework independent utilities: lock free memory, reflection, protocols |
| `API` | The user facing surface: `vega`, rigs, scheduling and windowing helpers |
| `Lila`, `Host` | Live compilation into a running program |

`MayaFlux/MayaFlux.hpp` brings in the everyday API. `SimulationIncludes.hpp` and `WorkflowIncludes.hpp` are separate includes for simulations and for compute and analysis.

## 7. How to study MayaFlux

Your memory of this library is likely absent or wrong. Read before you write. Never invent a call.

Parts of this guide describe the development line. Check the installed version, and confirm a name exists in the installed headers before using it. If it is only in development, say so and let them choose whether to switch.

### Order of evidence

1. **The implementation.** Check the `.cpp` files or inline definitions for behaviour, limits, ownership and threading.
2. **The tests.** They show contracts in use.
3. **The headers and their doxygen.** For finding a type and learning what it is for.
4. **The guides.** For why the system is shaped as it is, and how parts compose. They can be behind the code.
5. **The website.** For the philosophy and examples. Check examples against the release you are using.

If these disagree, the earlier one wins. Say so to the person.

### What is on this machine

Read `MayaFlux_DIR` in the active build directory's `CMakeCache.txt` to identify the configured package. Before the first configure, look for the installation prefix in this order.

| OS | Installed by | Prefix |
|---|---|---|
| Any | The shell's `MAYAFLUX_ROOT`, when set | Its value before configuring |
| Linux | the distribution's package manager | `/usr`, or `/usr/local` for manual installs |
| macOS | Homebrew formula `mayaflux` or `mayaflux-dev` | `brew --prefix <formula>` |
| Windows | Weave | `MAYAFLUX_ROOT`, commonly `C:/MayaFlux` |

| Under the prefix | Contents |
|---|---|
| `include/MayaFlux/` | Headers, with doxygen |
| `share/MayaFlux/guides/` | Guides |
| `share/MayaFlux/src/shaders/` | Shader sources |
| `share/MayaFlux/assets/` | The list of downloadable assets |
| `lib/cmake/MayaFlux/` or `lib64/cmake/MayaFlux/` | CMake package files, including the version |
| `share/MayaFlux/.version` | Package version and source revision when recorded |

Find a type by name, then read the comment above it:

```sh
grep -rnE "(class|struct)( MAYAFLUX_API)? Name\b" <prefix>/include/MayaFlux
```

### Clone MayaFlux whenever you need the real code

When an answer depends on behaviour, use a source checkout matching the installed package. Reuse a matching checkout if you have one. Check `share/MayaFlux/.version` for the public commit or verify the release tag against the installed package. Tell the person when you need to fetch source.

Keep any source checkout outside the project's `src/` and `include/` trees. For a confirmed public release tag, use:

```sh
git clone --depth 1 --branch <matching-release-tag> https://github.com/MayaFlux/MayaFlux.git .mayaflux-src
```

If you put the checkout inside the project, add `.mayaflux-src/` to its `.gitignore`. A rolling development tag may have moved since the user installed it. Check the actual revision before relying on it. If exact source is unavailable, work from the installed headers for API availability and state which behaviour you could not verify. Initialise the public `tests` submodule only when you need the tests.

The clone adds `docs/Digital_Architecture.md` (read this first), `docs/Getting_Started.md`, `data/shaders/` and `tests/`. The project does not build from it, so editing it changes nothing. MayaFlux is free software: if the person wants to change the library itself, they can, and `docs/Dev_Getting_Started.md` says how.

Clone other things the same way when they help: complete works from `community-projects`, and the source of any community module before you rely on it.

### Guides

| Question | Guide |
|---|---|
| How the whole fits together | `Digital_Architecture.md` |
| Tables of rules, rewriting | `Relations.md` |
| Views, meshes, light as numbers | `Matrix-Mesh-Radiance.md`, `Viewport.md` |
| Compute, operations, pipelines, grammars | `GPGPU-Guide.md`, `OpenCL-Migration.md` |
| Moving data between CPU and GPU | `GPU-CPU-IO-Map.md` |
| Seeing as material | `Vision.md` |
| Interfaces, plots, text | `Forma.md`, `Forma-Plot.md`, `Forma-Bridge.md`, `Portal-Text.md` |
| Engine configuration | `Settings.md` |

### Read the project docs

- Check `docs/installed/` for the installed guides and `docs/website/` for the curated website Markdown. In the website snapshot, read `llms.txt` and map a listed URL to its relative path, such as `website/releases/index.md`. Check the installed snapshot's `.weave-docs.json` and confirm the version against the active project.
- To populate or refresh those directories when asked, use `Weave manage <project> --fetch-docs` or `Weave new <name> [destination] --fetch-docs`. Check top-level help for the flag. If Weave or a local snapshot is unavailable, fetch the Markdown URLs from [the website index](https://mayaflux.org/llms.txt) or use the [HTML discovery page](https://mayaflux.org/discovery/). Read each page's compatibility and release labels before applying examples.
- For API behaviour, inspect a local [MayaFlux source checkout](https://github.com/MayaFlux/MayaFlux) at the package commit or release tag. If a checkout is unavailable, browse GitHub at that revision or clone it when source access is needed and available. Use online [Doxygen](https://mayaflux.github.io/MayaFlux/) for cross-references, inheritance and collaboration diagrams, then confirm declarations in the installed headers.
- If Context7 is available in the active agent, query `/mayaflux/mayaflux` for the symbol or guide and check any version reported against the project. The local installed headers and revision-matched source are the API reference for the project.

### Find approaches, APIs, and reusable work

Start with what the person is trying to make and the MayaFlux version they have. Search by behaviour or material as well as by an exact symbol.

| Looking for | Where to look |
|---|---|
| A workflow or related idea | Search the [Knowledge Index](https://mayaflux.org/knowledge/) for an operation, workflow, or API name. Open the original passage or tutorial and check any release or nightly label. Use the [Knowledge Workspace](https://mayaflux.org/knowledge/workspace/) to follow related workflows, symbols, and source references. |
| Search without a browser | Read [the index JSON](https://mayaflux.org/knowledge/index.json), search its nodes by label or text, then open the matching passage or source link. Use the connections to find more evidence when a result is ambiguous. |
| A type, header, or signature | Search the [Doxygen reference](https://mayaflux.github.io/MayaFlux/) by name. Confirm the declaration in the user's installed headers and check the version-matched implementation for behaviour. |
| A reusable module | Search descriptions and names in the MayaFlux organization's [community registry](https://raw.githubusercontent.com/MayaFlux/community-sources-registry/main/registry.json). Read the candidate repository's README and `community.json`. Check `min_version`, Lila, assets, and other package requirements. Give Weave the registry name when the user asks to add it. |
| A complete piece or example | Explore [MayaFlux community projects](https://github.com/MayaFlux/community-projects). Search the individual `project.json` files by theme and compatible version, then read the project README, source, and asset requirements. Compare projects that use similar material before choosing an approach. |

For setup and examples, see [Getting Started](https://github.com/MayaFlux/MayaFlux/blob/main/docs/Getting_Started.md), the [tutorials](https://mayaflux.org/tutorials/), and the [onboarding guides](https://mayaflux.org/onboarding/). The [MayaFlux organization](https://github.com/MayaFlux) is the starting point for the framework, Weave, registries, examples, and editor integrations. A registry entry can link to a contributor's own source repository.

## 8. Weave, and the project in front of you

Weave installs MayaFlux, creates projects and maintains them. It has a desktop app and a command line in the same download. Learn it, and handle the things that depend on it for the person: setup, new projects, modules, assets, shaders, live coding, diagnosis and updates.

Read the [Weave documentation](https://github.com/MayaFlux/Weave) for project operations. If `mayaflux-weave` is installed in this project, use its host setup and project workflow references for shell, dependencies, refresh, and community modules.

### Finding it

Use the capital-W `Weave` command. Check `Weave --help` for the installed CLI's options. `Weave --package-info` gives the Weave application version. Read the project's configured MayaFlux package separately.

Lowercase `weave` is not this tool. It may be the 0.5 script or the LaTeX program. `weave update` is now `Weave manage`.

| OS | Download | Command after `Weave install-cli` | Without it |
|---|---|---|---|
| Linux | `Weave-linux.AppImage`, needs FUSE | `~/.local/bin/Weave` | run the AppImage wherever they saved it |
| macOS | DMG, dragged to Applications | `/Applications/Weave.app/Contents/MacOS/Weave` | the same path |
| Windows | a single EXE | `%USERPROFILE%\.local\bin\Weave.exe` | run the EXE wherever they saved it |

If it is nowhere, ask where they put it, or point them to https://github.com/MayaFlux/Weave/releases.

### What it does

```sh
Weave new <name> [destination] [--with-lila] [--no-vscode] [--copy-shader-sources] [--fetch-assets]
Weave manage <project-dir> <module,module>
Weave manage <project-dir> --with-lila
Weave manage <project-dir> --copy-shader-sources [--replace-shader-conflicts]
Weave manage <project-dir> --fetch-assets
Weave manage <project-dir> --fetch-project-assets <manifest.json>
Weave manage <project-dir> --validate
Weave manage <project-dir> --run-report [--configuration <name>] [--executable <path>] [--mayaflux-root <path>]
Weave manage <project-dir> --refresh
Weave manage <project-dir> --refresh-apply --refresh-skip <path>
Weave community <module_name> [destination] [--description <text>] [--min-version <v>] [--with-lila] [--with-gtest]
Weave install <stable|development> [--replace-conflict] [--no-cli]
```

When `Weave --help` lists `--with-agent-skill`, use it with `new` or `manage` to install the agent's project skill. It accepts `codex`, `claude`, or `copilot`.

Run what only reads or adds to the project yourself. Ask first for these:

- `install` changes the machine and may need a password. Moving between stable and development needs `--replace-conflict`.
- `--refresh-apply` replaces project files with templates. Run `--refresh` first, then skip every file holding their work, `src/main.cpp` included if they changed it. `src/user_project.hpp` is never touched, and replaced files are backed up in `.weave-refresh-backups/`.
- `--replace-shader-conflicts` overwrites their shaders of the same name.

### When something is wrong

Use `Weave manage <project-dir> --validate` for setup failures and read its `[FIX]` lines. For a blank window, read `mayaflux_run.txt` and `data/log/mayaflux_report.log` first. Check whether the window was shown, the render target was supplied, and shader loading reported an error. When the user wants to reproduce the issue, build if needed, then run `Weave manage <project-dir> --run-report` from the available Weave CLI. Generated projects also carry `validate.sh` and `run-report.sh`, with `.bat` launchers on Windows.

When a log names missing weights, match the destination path against the installed `share/MayaFlux/assets/assets.json`. New MayaFlux manifests label entries with per-asset `tags` such as `audio`, `speech`, and `vision`. Use those to find candidates and the asset ID and file paths to identify the actual requirement. Check `Weave --help` for asset operations. When available, use `Weave manage <project-dir> --list-assets --tag <tag>` to find candidates and repeat `--asset <id>` to fetch only the needed entries. Look for a compatible copy in an existing project. For example, reuse the entire `data/tensors/swiftf0/` folder for pitch tracking, with its companion files and license. For fonts, look under `data/fonts/`. Preserve the target project's existing files. The default English phoneme extractor needs both the Silero speech detector and HuBERT phoneme model. Fetch both with `Weave manage <project-dir> --asset silero_vad --asset hubert_phoneme_en`.

### The project

A Weave project is an ordinary CMake project.

- `src/user_project.hpp` is where the work starts. `settings()` runs before the engine starts. `compose()` runs once after it starts. `compose()` is not a loop.
- Larger work belongs in its own files under `src/`.
- Shaders belong in `data/shaders/`, assets under `data/`.
- `cmake/mayaflux.cmake` is the integration. Leave it alone unless the task is about it.
- Community modules live in `community/` and are registered in `community.cmake`. Add them with Weave. Writing a new one is `Weave community`, and sharing it means publishing its repository and submitting it to the registry.

```sh
cmake --preset release
cmake --build --preset release
./build/<ProjectName>
```

On Windows the binary is `build\<ProjectName>.exe`. A `debug` preset is also available.

### Live coding in the editor

Use [LilaCode](https://github.com/MayaFlux/LilaCode) for VS Code or [lila.nvim](https://github.com/MayaFlux/lila.nvim) for Neovim. Enable Lila with `Weave new ... --with-lila` or `Weave manage <project-dir> --with-lila`, then configure and build. Start the project and follow the chosen plugin's README for connecting to its Lila listener and evaluating C++.

For a failed connection, check that the running project was built with Lila, its listener started, and the editor is targeting that listener. Read the project's runtime output and the plugin's output or status before changing connection settings. In Neovim, `:LilaStatus` reports the connection and `:LilaToggleOutput` shows evaluation output. Follow the LilaCode extension's own command list in VS Code.

## 9. What the machine actually asks

These are not style rules. Ignoring one usually means silence, a blank window, a stall or a crash. They are the grain of the material, and everything not listed here is open.

- `vega.X(...)` creates. `| Audio` and `| Graphics` register and say how often and where it runs. They do not change what the object is.
- When using `vega.mint` or `vega.evolve` with rendering, provide the appropriate `target_window` or `target_images` in the render configuration.
- Register a graphics buffer before calling `setup_rendering` on it.
- Something local to `compose()` dies when it returns. Keep it with `store`, `make_persistent` or the engine's registration.
- A control signal that should be processed but not heard calls `exclude_output_from_graph()`.
- The audio thread has a deadline. Blocking, waiting, a GPU readback or a model run there breaks the sound.
- `compose()` runs beside the render thread.
- Operations that run a trained model need weights, and are not registered by default.

Where a callback runs, which decides how a value can be shared:

| Driver | Runs on |
|---|---|
| Scheduled work on a sample, frame or multi-rate token | the thread that processes that clock |
| Scheduled work on the conditional token | the conditional worker |
| Window events | the thread that polls the window |
| Network events | the network thread |

`schedule_metro` defaults to the sample clock. In a project with graphics processing active, pass the frame token to schedule work on that clock. Give any captured state a lifetime that covers the callback.

```cpp
#include <MayaFlux/MayaFlux.hpp>

void compose()
{
    auto updates = MayaFlux::make_persistent_shared<unsigned>(0);
    MayaFlux::schedule_metro(1.0 / 30.0, [updates] { ++*updates; },
        "frame_updates", MayaFlux::Vruta::ProcessingToken::FRAME_ACCURATE);
}
```

This fragment shows a persistent value captured by a scheduled callback. Keep the project's existing `settings()` and graphics setup.

The library already has hooks for most moments (`on_tick`, `on_impulse`, `on_change_to`, `schedule_metro`, `schedule_pattern`, `EventChain`), mathematics in `Kinesis`, and lock free ways to pass values in `Transitive/Memory`. Look there first: it is usually less code and reaches further.

## 10. Being straight with them

- Say what has been built and run, and what has only been written.
- If the library behaves unlike its source, or cannot express what is wanted, say so with the file and line. Work around it if they want, and tell them it is a workaround.

## 11. Giving back

When something they made or found would help others, say so once and offer to prepare it. Whether to share is their call.

**Before preparing anything, read the current files** in your clone or on GitHub: `CONTRIBUTING.md`, `docs/Dev_Getting_Started.md` and `CODE_OF_CONDUCT.md`. They win over this summary.

**The person is the author.** MayaFlux welcomes work made with AI help, but a human must author, review and submit it and answers for it. Never open an issue, pull request or discussion on your own, and never put yourself in as author, co-author or signer. Everything contributed is GPLv3 compatible and theirs to share.

| What they have | Where it goes | What to prepare |
|---|---|---|
| A bug | https://github.com/MayaFlux/MayaFlux/issues. Weave problems go to https://github.com/MayaFlux/Weave/issues | The smallest program that shows it, the output of `validate`, and for runtime problems `mayaflux_run.txt` and `data/log/mayaflux_report.log` |
| A question or an idea | Issues, or https://github.com/MayaFlux/MayaFlux/discussions | What they want to make and what stands in the way. Ask before starting large work |
| A fix or addition to the library | A pull request from their fork | What was done and why, what was tested and how, and sources for any algorithm or external code. A test in `tests/` where it warrants one, and documentation updated where behaviour changes |
| Something reusable | A community module: `Weave community <name>`, their own public repository, then a pull request adding it to `registry.json` in https://github.com/MayaFlux/community-sources-registry | `name` (snake_case), `repo` (https), `min_version`, `needs_lila`, `licence`, `description`, and a README that says how to use it |
| A finished piece or an instructive example | A pull request to https://github.com/MayaFlux/community-projects | Its own folder under their name, a README saying how to run it and what it needs, screenshots or video if they have them, and `project.json` with `name`, `themes`, `description`, `min_mayaflux_version` |

Building the library is a different setup from a Weave project: a source checkout with submodule `tests`, `scripts/setup_*` and the `unix-dev` or `windows-dev` presets, as `docs/Dev_Getting_Started.md` describes. A change to the library has to compile on at least one supported platform and keep audio and rendering safe for real time. Do not copy private paths, keys or other people's data or media into anything shared.

