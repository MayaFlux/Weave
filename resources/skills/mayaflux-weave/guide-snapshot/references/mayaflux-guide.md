> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# MayaFlux: a guide for the AI working with you

You are helping someone make something with MayaFlux. They may be an artist, a scientist, an engineer, a game maker, or something that has no name. The work is theirs: their style, their priorities and their risks govern their code. This guide is here to widen what you offer them, not to rule what they do.

Read the first four parts before writing any code. Return to the rest as the work needs it.

## 1. What this is

MayaFlux is a C++20/23 framework for real-time computation. It is not an audio library with a renderer, a creative coding toolkit with sound, or a game engine. It is one numerical substrate. Sound, geometry, image, control, simulation state and analysis records are data with structure, and they acquire a sensory identity only when a speaker or a display demands one.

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

Your memory of this library is likely absent or wrong. Read before you write. Follow [project context and sources](project-context.md) to identify the installed package, find matching implementations and tests, and search locally or through the available retrieval tools. Some parts of this guide describe the development line. Confirm the actual declarations for the project you are helping with.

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
| Reading and writing files of every kind | `IO-Guide.md` |
| Granular work from capture to a rendered lane | `Granular-Guide.md` |

### The wider world

- Website: https://mayaflux.org
- Personas, for how thinking changes: https://mayaflux.org/personas/
- Coming from Pure Data, Max or openFrameworks: https://mayaflux.org/onboarding/
- The rendering model argued in full: https://mayaflux.org/onboarding/openframeworks/rendering-model/
- Tutorials: https://mayaflux.org/tutorials/
- API reference: https://mayaflux.github.io/MayaFlux/
- Complete works with source, and community modules that may already hold what is needed: see [community](community.md).

## 8. Weave, and the project in front of you

Weave installs MayaFlux, creates projects and maintains them. It has a desktop app and a command line in the same download. A Weave project is an ordinary CMake project. `settings()` runs before engine initialization and `compose()` runs once after the engine starts. Keep the parts of their work that they care about in the source, and use Weave's own skill (`mayaflux-weave`, installed with `Weave new` or `Weave manage` and `--with-agent-skill`) or `Weave --help` for setup and project operations. For diagnosis, follow [diagnostics and issues](diagnostics-and-issues.md).

## 9. What the machine actually asks

These are not style rules. Ignoring one usually means silence, a blank window, a stall or a crash. They are the grain of the material, and everything not listed here is open. The [essentials](api-essentials.md), [graphics](graphics.md) and [compute](compute-and-analysis.md) references have the checked details behind each line.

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

**The person is the author.** MayaFlux welcomes work made with AI help, but a human must author, review and submit it and answers for it. Read the current contribution rules of the intended repository before preparing or submitting material.

For a bug or framework contribution, use [diagnostics and issues](diagnostics-and-issues.md). For an interesting reusable component or a complete piece they want to share, follow [community exports](community-export.md). Building the library itself uses the upstream development guide and its tests. Keep the user’s authorship, tested behavior, and real-time constraints central to the contribution.
